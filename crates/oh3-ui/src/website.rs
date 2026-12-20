//! The app's side of the website thread `oh3-website` (ADR 0026, "When it generates"): the commands it takes, the
//! events it answers with and the [`Website`] handle that holds both channels. The thread decides when the public
//! calendars are due (`schedule.rs`), asks the app for their data, runs the rule and writes the files (`worker.rs`); it
//! has no database connection of its own: the app hands it the storage worker's answer.

mod schedule;
mod worker;

use std::cell::Cell;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

use jiff::ZonedDateTime;
use jiff::civil::Date;

use crate::backup::berlin_now;
use crate::store::{Failure, PublicCalendarData};

/// How long the calendar data must stay unchanged before the calendars are due: every change starts it again.
pub const QUIET: Duration = Duration::from_secs(180);

/// How long the thread waits for the answer to a [`WebsiteEvent::Due`] before it gives it up and asks again.
pub const ANSWER_TIMEOUT: Duration = Duration::from_secs(300);

/// How often the thread looks at the clock at least: the wall clock goes on while the Mac sleeps, `Instant` does not
/// (ADR 0024, as the backups).
const TICK: Duration = Duration::from_secs(60);

/// The wall clock the thread reads: now in Europe/Berlin. Injected, so tests move time on.
type Clock = Arc<dyn Fn() -> ZonedDateTime + Send + Sync>;

/// Starts a thread that runs the given work.
type Spawn = fn(Box<dyn FnOnce() + Send>) -> io::Result<JoinHandle<()>>;

/// What the UI tells the website thread.
#[derive(Debug, Clone, PartialEq)]
pub enum WebsiteCommand {
    /// The calendar data changed (the store sent studios, entry types, bookings or the planning).
    Changed,
    /// "Jetzt erzeugen".
    Now,
    /// The store's answer to the read a [`WebsiteEvent::Due`] asked for.
    Answer(Result<PublicCalendarData, Failure>),
}

/// What the website thread reports.
#[derive(Debug, Clone, PartialEq)]
pub enum WebsiteEvent {
    /// The calendars are due for this Berlin date: the app reads their data from the store
    /// (`StoreCommand::PublicCalendar`) and hands the answer back with [`Website::answer`]. No other `Due` comes until
    /// then, or until the thread gave the answer up ([`ANSWER_TIMEOUT`]).
    Due(Date),
    /// The calendars were written at `at`.
    Done {
        at: ZonedDateTime,
        written: oh3_website::Written,
    },
    /// The data could not be read or the files not written; `detail` is the technical text, `manual` whether "Jetzt
    /// erzeugen" asked for this run.
    Failed { detail: String, manual: bool },
}

/// The UI thread's handle on the website thread. Dropping it closes the channel and waits for the thread to end.
#[derive(Debug)]
pub struct Website {
    /// `None` once taken: taking it closes the channel, which ends the thread's loop.
    commands: Option<mpsc::Sender<WebsiteCommand>>,
    events: mpsc::Receiver<WebsiteEvent>,
    thread: Option<JoinHandle<()>>,
    /// Set once a send failed or the event channel was found disconnected: the thread has ended.
    gone: Cell<bool>,
}

impl Website {
    /// Spawns the thread `oh3-website` writing into `folder` (the app passes `<data dir>/website`), with the real clock
    /// (Berlin), tick (60 s), quiet ([`QUIET`]) and answer timeout ([`ANSWER_TIMEOUT`]). After every event it calls
    /// `notify` (the app passes `request_repaint`).
    pub fn start(folder: PathBuf, notify: impl Fn() + Send + 'static) -> Website {
        let setup = worker::Setup {
            folder,
            clock: Arc::new(berlin_now),
            tick: TICK,
            quiet: QUIET,
            answer_timeout: ANSWER_TIMEOUT,
        };
        Self::launch(setup, notify, spawn_thread)
    }

    /// Spawns the thread with `spawn`, so a test can make spawning fail.
    fn launch(setup: worker::Setup, notify: impl Fn() + Send + 'static, spawn: Spawn) -> Website {
        let (commands, received) = mpsc::channel();
        let (event_tx, events) = mpsc::channel();
        // Kept here: if spawning fails, the work (and its sender) is dropped, but the UI must still learn why.
        let failure = event_tx.clone();
        let thread = match spawn(Box::new(move || worker::run(&setup, &received, &event_tx, &notify))) {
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

#[cfg(any(test, feature = "test-support"))]
impl Website {
    /// A handle without a thread, for view tests: the [`FakeWebsiteThread`] holds the other channel ends, so a test
    /// pushes events and reads the commands a view sent.
    pub fn fake() -> (Website, FakeWebsiteThread) {
        let (commands, received) = mpsc::channel();
        let (event_tx, events) = mpsc::channel();
        let website = Website {
            commands: Some(commands),
            events,
            thread: None,
            gone: Cell::new(false),
        };
        (
            website,
            FakeWebsiteThread {
                commands: received,
                events: event_tx,
            },
        )
    }
}

/// The thread's side of a [`Website::fake`].
// Behaves like the thread on the channel level because it holds the very channel ends `launch` hands the thread (same
// `mpsc::channel` calls, same `Website` fields): events reach `try_events`, commands arrive in order, and dropping it
// makes the handle gone. Checked by the fake tests in `website/tests.rs`, which use the same `Website` calls as the
// thread tests.
#[cfg(any(test, feature = "test-support"))]
#[derive(Debug)]
pub struct FakeWebsiteThread {
    commands: mpsc::Receiver<WebsiteCommand>,
    events: mpsc::Sender<WebsiteEvent>,
}

#[cfg(any(test, feature = "test-support"))]
impl FakeWebsiteThread {
    /// Sends `event` as the thread would (without a notify: tests run the UI themselves).
    // A test hook: a panic fails the test, as `unwrap` in `#[cfg(test)]` code, which clippy does not see in this cfg.
    #[allow(clippy::unwrap_used, clippy::missing_panics_doc)]
    pub fn emit(&self, event: WebsiteEvent) {
        self.events.send(event).unwrap();
    }

    /// Drains the commands sent so far.
    pub fn commands(&self) -> Vec<WebsiteCommand> {
        self.commands.try_iter().collect()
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

/// The real [`Spawn`]: a thread named "oh3-website".
fn spawn_thread(work: Box<dyn FnOnce() + Send>) -> io::Result<JoinHandle<()>> {
    std::thread::Builder::new().name("oh3-website".to_owned()).spawn(work)
}

#[cfg(test)]
mod tests;
