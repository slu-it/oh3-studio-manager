//! The app's side of the website thread `oh3-website` (ADR 0026, "When it generates"): the commands it takes, the
//! events it answers with and the [`Website`] handle that holds both channels. The thread decides when the public
//! calendars are due (`schedule.rs`), asks the app for their data, runs the rule and writes the files (`worker.rs`); it
//! has no database connection of its own: the app hands it the storage worker's answer. With an upload configured, it
//! mirrors the files to the server after each write and tries a failed upload again (`retry.rs`, ADR 0027).

#[cfg(any(test, feature = "test-support"))]
mod fake;
mod retry;
mod schedule;
mod worker;

use std::cell::Cell;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use jiff::ZonedDateTime;
use jiff::civil::Date;

use oh3_upload::{HostKey, Password, Report, Target, UploadError, UploadMap};

#[cfg(any(test, feature = "test-support"))]
pub use fake::FakeWebsiteThread;

use crate::backup::berlin_now;
use crate::store::{Failure, PublicCalendarData};

/// How long the calendar data must stay unchanged before the calendars are due: every change starts it again.
pub const QUIET: Duration = Duration::from_secs(180);

/// How long the thread waits for the answer to a [`WebsiteEvent::Due`] before it gives it up and asks again.
pub(crate) const ANSWER_TIMEOUT: Duration = Duration::from_secs(300);

/// How often the thread looks at the clock at least: the wall clock goes on while the Mac sleeps, `Instant` does not
/// (ADR 0024, as the backups).
const TICK: Duration = Duration::from_secs(60);

/// How long a whole upload may take (ADR 0027).
pub const UPLOAD_TIMEOUT: Duration = Duration::from_secs(60);

/// How long after a failed upload that trying again can help the upload alone is tried again (ADR 0027).
pub const RETRY: Duration = Duration::from_secs(300);

/// How long the exit may take for making and uploading the files together (ADR 0027, "At exit").
pub const EXIT_BUDGET: Duration = Duration::from_secs(15);

/// The wall clock the thread reads: now in Europe/Berlin. Injected, so tests move time on.
type Clock = Arc<dyn Fn() -> ZonedDateTime + Send + Sync>;

/// Mirrors the files of the folder to the configured server, as [`oh3_upload::upload()`] does, with the upload map of
/// the session and the deadline of the whole run. Injected, so tests upload to a fake.
type Uploader = Arc<dyn Fn(&UploadConfig, &Path, &mut UploadMap, Instant) -> Result<Report, UploadError> + Send + Sync>;

/// Where the files go and how to log in: the saved settings' target and trusted key, and the stored password. Its
/// `Debug` shows the password as `***`.
#[derive(Debug, Clone)]
pub struct UploadConfig {
    pub target: Target,
    pub password: Password,
    /// The trusted host key; none yet: the first upload stops at the unknown key.
    pub trusted: Option<HostKey>,
}

/// Starts a thread that runs the given work.
type Spawn = fn(Box<dyn FnOnce() + Send>) -> io::Result<JoinHandle<()>>;

/// Waits up to the time given for the thread's answer to [`WebsiteCommand::Exit`]: the channel's own wait for a
/// thread, the fake's answer for [`Website::fake`].
type AwaitExit = fn(&mpsc::Receiver<ExitWork>, Duration) -> Result<ExitWork, mpsc::RecvTimeoutError>;

/// What the thread has left to do at exit, as it answers [`WebsiteCommand::Exit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitWork {
    /// Nothing: the files are as the last data, and no failed upload waits.
    Nothing,
    /// A change waits for its quiet time, or a `Due` for its answer: the app reads the calendars' data for this
    /// Berlin date and hands it over; the thread writes the files and uploads them.
    Data(Date),
    /// Only a failed upload waits to be tried again.
    UploadOnly,
}

/// How [`Website::finish`] ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebsiteExit {
    /// The thread ended within the budget, or had ended before.
    Ended,
    /// The budget ran out: the thread is left running on its own.
    Detached,
}

/// What the UI tells the website thread.
#[derive(Debug, Clone)]
pub enum WebsiteCommand {
    /// The calendar data changed (the store sent studios, entry types, bookings or the planning).
    Changed,
    /// "Jetzt erzeugen".
    Now,
    /// The store's answer to the read a [`WebsiteEvent::Due`] asked for.
    Answer(Result<PublicCalendarData, Failure>),
    /// Uploads to this server from the next run on (`None`: no uploads). The upload map is emptied, so the next upload
    /// sends all files, and a pending retry and a stop end. Nothing goes up at once.
    SetUpload(Option<UploadConfig>),
    /// The app closes: the thread answers what is left on the exit channel ([`ExitWork`]), does it by `deadline` and
    /// ends.
    Exit { deadline: Instant },
}

/// What the website thread reports.
#[derive(Debug)]
pub enum WebsiteEvent {
    /// The calendars are due for this Berlin date: the app reads their data from the store
    /// (`StoreCommand::PublicCalendar`) and hands the answer back with [`Website::answer`]. No other `Due` comes until
    /// then, or until the thread gave the answer up (5 minutes).
    Due(Date),
    /// The calendars were written at `at`.
    Done {
        at: ZonedDateTime,
        written: oh3_website::Written,
    },
    /// The data could not be read or the files not written; `detail` is the technical text, `manual` whether "Jetzt
    /// erzeugen" asked for this run.
    Failed { detail: String, manual: bool },
    /// The files went up at `at`: `uploaded` files written, `removed` stale ones removed. `manual`: whether "Jetzt
    /// erzeugen" asked for the run (never for a retry).
    Uploaded {
        at: ZonedDateTime,
        uploaded: usize,
        removed: usize,
        manual: bool,
    },
    /// The upload failed at `at`. An error that [`UploadError::retries()`] is tried again 5 minutes later; any other
    /// stops the uploads until the next [`WebsiteCommand::SetUpload`].
    UploadFailed {
        at: ZonedDateTime,
        error: UploadError,
        manual: bool,
    },
}

/// The UI thread's handle on the website thread. Dropping it closes the channel and waits for the thread to end.
#[derive(Debug)]
pub struct Website {
    /// `None` once taken: taking it closes the channel, which ends the thread's loop.
    commands: Option<mpsc::Sender<WebsiteCommand>>,
    events: mpsc::Receiver<WebsiteEvent>,
    /// The thread's answer to [`WebsiteCommand::Exit`].
    exits: mpsc::Receiver<ExitWork>,
    await_exit: AwaitExit,
    thread: Option<JoinHandle<()>>,
    /// Set once a send failed or the event channel was found disconnected: the thread has ended.
    gone: Cell<bool>,
}

impl Website {
    /// Spawns the thread `oh3-website` writing into `folder` (the app passes `<data dir>/website`), with the real clock
    /// (Berlin), tick (60 s), quiet ([`QUIET`]) and answer timeout (5 minutes). After every event it calls
    /// `notify` (the app passes `request_repaint`).
    pub fn start(folder: PathBuf, notify: impl Fn() + Send + 'static) -> Website {
        let setup = worker::Setup {
            folder,
            clock: Arc::new(berlin_now),
            tick: TICK,
            quiet: QUIET,
            answer_timeout: ANSWER_TIMEOUT,
            uploader: Arc::new(upload_over_sftp),
            retry: RETRY,
        };
        Self::launch(setup, notify, spawn_thread)
    }

    /// Spawns the thread with `spawn`, so a test can make spawning fail.
    fn launch(setup: worker::Setup, notify: impl Fn() + Send + 'static, spawn: Spawn) -> Website {
        let (commands, received) = mpsc::channel();
        let (event_tx, events) = mpsc::channel();
        let (exit_tx, exits) = mpsc::channel();
        // Kept here: if spawning fails, the work (and its sender) is dropped, but the UI must still learn why.
        let failure = event_tx.clone();
        let channels = worker::Channels {
            commands: received,
            events: event_tx,
            exits: exit_tx,
        };
        let thread = match spawn(Box::new(move || worker::run(&setup, &channels, &notify))) {
            Ok(thread) => Some(thread),
            Err(err) => {
                tracing::error!(%err, "cannot start the website thread");
                // The receiver is in the handle built below, so sending cannot fail.
                let _ = failure.send(WebsiteEvent::Failed {
                    detail: err.to_string(),
                    manual: false,
                });
                None
            }
        };
        Website {
            commands: Some(commands),
            events,
            exits,
            await_exit: mpsc::Receiver::recv_timeout,
            thread,
            gone: Cell::new(false),
        }
    }

    /// The calendar data changed: they are due [`QUIET`] after the last change. Never blocks.
    pub fn changed(&self) {
        self.send(WebsiteCommand::Changed);
    }

    /// "Jetzt erzeugen": due at once, or at once after the answer to the `Due` that is out. Never blocks.
    pub fn generate_now(&self) {
        self.send(WebsiteCommand::Now);
    }

    /// Hands the store's answer to the read a [`WebsiteEvent::Due`] asked for to the thread, which writes the calendars
    /// and answers with [`WebsiteEvent::Done`] or [`WebsiteEvent::Failed`]. Never blocks.
    pub fn answer(&self, result: Result<PublicCalendarData, Failure>) {
        self.send(WebsiteCommand::Answer(result));
    }

    /// Uploads to `config`'s server from the next run on, all files the first time; `None` ends the uploads. Never
    /// blocks.
    pub fn set_upload(&self, config: Option<UploadConfig>) {
        self.send(WebsiteCommand::SetUpload(config));
    }

    /// The app's exit (ADR 0027, "At exit"): asks the thread what is left and lets it do that within `budget` (the
    /// app passes [`EXIT_BUDGET`]), then waits for it to end. For [`ExitWork::Data`], `read` gets the date and the
    /// deadline and returns the store's answer (`None`: no store, or none in time); the thread writes and uploads the
    /// files, or with no data only uploads a failed upload again. Nothing left: the thread ends at once. When the
    /// budget runs out, the thread is left running on its own: the transport cannot bound a name lookup or a dead
    /// host by itself, so the app never waits longer than the budget.
    pub fn finish(
        mut self,
        budget: Duration,
        read: impl FnOnce(Date, Instant) -> Option<Result<PublicCalendarData, Failure>>,
    ) -> WebsiteExit {
        let deadline = Instant::now() + budget;
        let Some(commands) = self.commands.take() else {
            return WebsiteExit::Ended;
        };
        if commands.send(WebsiteCommand::Exit { deadline }).is_err() {
            // The thread has ended: nothing to wait for.
            return WebsiteExit::Ended;
        }
        match (self.await_exit)(&self.exits, left(deadline)) {
            Ok(ExitWork::Data(today)) => {
                if let Some(answer) = read(today, deadline) {
                    // A thread gone meanwhile is found below.
                    let _ = commands.send(WebsiteCommand::Answer(answer));
                }
            }
            // A thread that ended without an answer (it panicked) is joined below.
            Ok(ExitWork::Nothing | ExitWork::UploadOnly) | Err(mpsc::RecvTimeoutError::Disconnected) => {}
            Err(mpsc::RecvTimeoutError::Timeout) => return self.detach(),
        }
        // Closed: with no data handed over, the thread knows none comes.
        drop(commands);
        self.await_end(deadline)
    }

    /// Waits until `deadline` for the thread to end (its event channel closes), logging what it reports meanwhile.
    fn await_end(&mut self, deadline: Instant) -> WebsiteExit {
        let Some(thread) = self.thread.take() else {
            return WebsiteExit::Ended;
        };
        loop {
            match self.events.recv_timeout(left(deadline)) {
                Ok(event) => tracing::info!(?event, "website thread at exit"),
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    if thread.join().is_err() {
                        tracing::error!("the website thread panicked");
                    }
                    return WebsiteExit::Ended;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    self.thread = Some(thread);
                    return self.detach();
                }
            }
        }
    }

    /// Leaves the thread running on its own: the budget is over.
    fn detach(&mut self) -> WebsiteExit {
        tracing::warn!("the website files were not done within the exit's time; the app exits without waiting");
        // Dropping the handle detaches the thread.
        drop(self.thread.take());
        WebsiteExit::Detached
    }

    /// Queues a command; never blocks. If the thread is gone, logs and drops it.
    fn send(&self, command: WebsiteCommand) {
        if let Some(commands) = &self.commands
            && let Err(mpsc::SendError(command)) = commands.send(command)
        {
            tracing::error!(?command, "the website thread is gone; command dropped");
            self.gone.set(true);
        }
    }

    /// Drains all events received so far; never blocks. Finding the channel disconnected after them means the thread
    /// ended, which [`Website::gone`] then says.
    pub fn try_events(&self) -> Vec<WebsiteEvent> {
        let mut events = Vec::new();
        loop {
            match self.events.try_recv() {
                Ok(event) => events.push(event),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.gone.set(true);
                    break;
                }
            }
        }
        events
    }

    /// Whether the thread is known to be gone: a command could not be queued, or `try_events` found the event channel
    /// disconnected. Never blocks.
    pub fn gone(&self) -> bool {
        self.gone.get()
    }
}

/// Closes the command channel, so the thread ends after what it is doing, and waits for it.
impl Drop for Website {
    fn drop(&mut self) {
        drop(self.commands.take());
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::error!("the website thread panicked");
        }
    }
}

/// The time from now until `deadline`, zero once it is past.
fn left(deadline: Instant) -> Duration {
    deadline.saturating_duration_since(Instant::now())
}

/// The real [`Uploader`]: SFTP to the configured server ([`oh3_upload::upload()`]).
fn upload_over_sftp(
    config: &UploadConfig,
    folder: &Path,
    map: &mut UploadMap,
    deadline: Instant,
) -> Result<Report, UploadError> {
    oh3_upload::upload(
        &config.target,
        &config.password,
        config.trusted.as_ref(),
        folder,
        map,
        deadline,
        &Instant::now,
    )
}

/// The real [`Spawn`]: a thread named "oh3-website".
fn spawn_thread(work: Box<dyn FnOnce() + Send>) -> io::Result<JoinHandle<()>> {
    std::thread::Builder::new().name("oh3-website".to_owned()).spawn(work)
}

#[cfg(test)]
mod exit_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod upload_tests;
