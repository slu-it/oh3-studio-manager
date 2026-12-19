//! The app's side of the backup thread `oh3-backup` (ADR 0024): the commands it takes, the events it answers with and
//! the [`Backups`] handle that holds both channels. The thread owns its own connection to the database file, the clock
//! and the interval timer (`worker.rs`, `schedule.rs`); it never touches the storage worker (ADR 0008).

mod schedule;
mod worker;

use std::cell::Cell;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

use jiff::{Timestamp, ZonedDateTime};
use oh3_storage::{BackupKind, BackupName, BackupSource, BackupTarget, StorageError, Written};

use crate::settings::BackupSettings;

/// The wall clock the thread reads: now in Europe/Berlin. Injected, so tests move time on.
pub type Clock = Arc<dyn Fn() -> ZonedDateTime + Send + Sync>;

/// How often the thread looks at the clock at least: the wall clock goes on while the Mac sleeps, `Instant` does not
/// (ADR 0024).
const TICK: Duration = Duration::from_secs(60);

/// What the UI asks the backup thread to do.
#[derive(Debug, Clone, PartialEq)]
pub enum BackupCommand {
    /// The folder or the interval changed: a changed interval counts from the last backup, a changed folder is answered
    /// with [`BackupEvent::Latest`] for it.
    SetSettings(BackupSettings),
    /// "Back up now": a manual backup, always written.
    Now,
}

/// What the backup thread reports.
#[derive(Debug, Clone, PartialEq)]
pub enum BackupEvent {
    /// The newest backup in the folder, at start and after a folder change; `None` when there is none or the folder
    /// cannot be read.
    Latest(Option<BackupName>),
    /// A backup of this kind is being written.
    Running(BackupKind),
    /// A backup was written.
    Done { name: BackupName, path: PathBuf },
    /// An interval backup was due, but nothing changed since the last backup of this session.
    Skipped,
    /// A backup failed, or (`kind` `None`) the database could not be opened at start. `detail` is the technical text.
    Failed { kind: Option<BackupKind>, detail: String },
}

/// How the exit backup of [`Backups::finish_with_exit`] ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExitOutcome {
    /// The exit backup was written to this file.
    Done(PathBuf),
    /// It failed, with the technical text.
    Failed(String),
    /// No answer within the timeout; the thread is left running on its own.
    TimedOut,
    /// The thread had ended (it panicked or never started).
    Gone,
}

/// What goes over the command channel: a command, or the exit with the channel its outcome goes back on.
#[derive(Debug)]
enum Message {
    Command(BackupCommand),
    Exit(mpsc::Sender<Result<PathBuf, String>>),
}

/// Writes one backup from the source; the real one is [`BackupSource::write`], a test's may wait or panic.
type Write =
    Box<dyn Fn(&BackupSource, &BackupTarget, BackupKind, &ZonedDateTime) -> Result<Written, StorageError> + Send>;

/// Waits up to the timeout for the answer to the exit and says how it ended.
type AwaitExit = fn(&mpsc::Receiver<Result<PathBuf, String>>, Duration) -> ExitOutcome;

/// Starts a thread that runs the given work.
type Spawn = fn(Box<dyn FnOnce() + Send>) -> io::Result<JoinHandle<()>>;

/// The UI thread's handle on the backup thread.
#[derive(Debug)]
pub struct Backups {
    /// `None` once taken: taking it closes the channel, which ends the thread's loop.
    commands: Option<mpsc::Sender<Message>>,
    events: mpsc::Receiver<BackupEvent>,
    thread: Option<JoinHandle<()>>,
    /// Waits for the answer to the exit: [`await_exit`] for a thread, the fake's own for [`Backups::fake`].
    await_exit: AwaitExit,
    /// Set once a send failed or the event channel was found disconnected: the thread has ended.
    gone: Cell<bool>,
}

impl Backups {
    /// Spawns the thread `oh3-backup` for the database in `data_dir`, with the real clock (Berlin) and tick (60 s).
    /// After every event it calls `notify` (the app passes `request_repaint`).
    pub fn start(data_dir: PathBuf, settings: BackupSettings, notify: impl Fn() + Send + 'static) -> Self {
        Self::start_with(data_dir, settings, notify, Arc::new(berlin_now), TICK)
    }

    /// [`Backups::start`] with the clock and the tick as parameters (tests pass milliseconds).
    pub fn start_with(
        data_dir: PathBuf,
        settings: BackupSettings,
        notify: impl Fn() + Send + 'static,
        clock: Clock,
        tick: Duration,
    ) -> Self {
        let setup = worker::Setup {
            data_dir,
            settings,
            clock,
            tick,
            write: Box::new(BackupSource::write),
        };
        Self::launch(setup, notify, spawn_thread)
    }

    /// Spawns the thread with `spawn`, so a test can make spawning fail or the write wait.
    fn launch(setup: worker::Setup, notify: impl Fn() + Send + 'static, spawn: Spawn) -> Self {
        let (commands, messages) = mpsc::channel();
        let (event_tx, events) = mpsc::channel();
        // Kept here: if spawning fails, the work (and its sender) is dropped, but the UI must still learn why.
        let failure = event_tx.clone();
        let thread = match spawn(Box::new(move || worker::run(setup, &messages, &event_tx, &notify))) {
            Ok(thread) => Some(thread),
            Err(err) => {
                tracing::error!(%err, "cannot start the backup thread");
                // The receiver is in the handle built below, so sending cannot fail.
                let _ = failure.send(BackupEvent::Failed {
                    kind: None,
                    detail: err.to_string(),
                });
                None
            }
        };
        Self {
            commands: Some(commands),
            events,
            thread,
            await_exit,
            gone: Cell::new(false),
        }
    }

    /// Queues a command; never blocks. If the thread is gone, logs and drops it.
    pub fn send(&self, command: BackupCommand) {
        if let Some(commands) = &self.commands
            && let Err(mpsc::SendError(command)) = commands.send(Message::Command(command))
        {
            tracing::error!(?command, "the backup thread is gone; command dropped");
            self.gone.set(true);
        }
    }

    /// Drains all events received so far; never blocks. Finding the channel disconnected after them means the thread
    /// ended, which [`Backups::gone`] then says.
    pub fn try_events(&self) -> Vec<BackupEvent> {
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

    /// Asks for the exit backup and closes the command channel, so the thread writes it after the commands already
    /// queued, closes its connection (the last one, so `-wal` and `-shm` go) and ends. Waits for the answer up to
    /// `timeout` (the app passes 30 s), then joins the thread; after a timeout it is left running on its own.
    pub fn finish_with_exit(mut self, timeout: Duration) -> ExitOutcome {
        let (reply, answer) = mpsc::channel();
        let sent = self
            .commands
            .take()
            .is_some_and(|commands| commands.send(Message::Exit(reply)).is_ok());
        let outcome = if sent {
            (self.await_exit)(&answer, timeout)
        } else {
            ExitOutcome::Gone
        };
        if outcome == ExitOutcome::TimedOut {
            tracing::error!(
                ?timeout,
                "the exit backup did not finish in time; the app exits without waiting"
            );
            // Dropping the handle detaches the thread.
            drop(self.thread.take());
        }
        outcome
    }
}

#[cfg(any(test, feature = "test-support"))]
impl Backups {
    /// A handle without a thread, for view tests: the [`FakeBackupThread`] holds the other channel ends, so a test
    /// pushes events and reads the commands a view sent.
    pub fn fake() -> (Backups, FakeBackupThread) {
        let (commands, messages) = mpsc::channel();
        let (event_tx, events) = mpsc::channel();
        let backups = Backups {
            commands: Some(commands),
            events,
            thread: None,
            await_exit: FakeBackupThread::answer_exit,
            gone: Cell::new(false),
        };
        (
            backups,
            FakeBackupThread {
                messages,
                events: event_tx,
            },
        )
    }
}

/// The thread's side of a [`Backups::fake`].
// Behaves like the thread on the channel level because it holds the very channel ends `launch` hands the thread (same
// `mpsc::channel` calls, same `Backups` fields): events reach `try_events`, commands sent with `send` arrive in order,
// and dropping it makes the handle gone. The exit is answered at once as written (`answer_exit`), and as `Gone` once
// it was dropped, as a thread that wrote it or had ended. Checked by the fake tests in `backup/exit_tests.rs`, which
// use the same `Backups` calls as the thread tests.
#[cfg(any(test, feature = "test-support"))]
#[derive(Debug)]
pub struct FakeBackupThread {
    messages: mpsc::Receiver<Message>,
    events: mpsc::Sender<BackupEvent>,
}

#[cfg(any(test, feature = "test-support"))]
impl FakeBackupThread {
    /// The file a fake's exit backup was written to, as [`Backups::finish_with_exit`] answers it.
    pub const EXIT_FILE: &str = "oh3-backup_fake_exit.sqlite3";

    /// The fake's answer to the exit: written at once, as a thread that wrote it would answer, so a test that drops
    /// an app on a fake does not wait for the timeout. A fake whose thread side was dropped is gone before this (the
    /// exit cannot be sent), as a thread that ended.
    fn answer_exit(_: &mpsc::Receiver<Result<PathBuf, String>>, _: Duration) -> ExitOutcome {
        ExitOutcome::Done(PathBuf::from(Self::EXIT_FILE))
    }

    /// Sends `event` as the thread would (without a notify: tests run the UI themselves).
    // A test hook: a panic fails the test, as `unwrap` in `#[cfg(test)]` code, which clippy does not see in this cfg.
    #[allow(clippy::unwrap_used, clippy::missing_panics_doc)]
    pub fn emit(&self, event: BackupEvent) {
        self.events.send(event).unwrap();
    }

    /// Drains the commands sent so far.
    pub fn commands(&self) -> Vec<BackupCommand> {
        self.messages
            .try_iter()
            .filter_map(|message| match message {
                Message::Command(command) => Some(command),
                Message::Exit(_) => None,
            })
            .collect()
    }
}

/// Closes the command channel, so the thread ends after the commands already queued, with no exit backup, and waits
/// for it.
impl Drop for Backups {
    fn drop(&mut self) {
        drop(self.commands.take());
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::error!("the backup thread panicked");
        }
    }
}

/// The real [`AwaitExit`]: the thread's answer, or `TimedOut` when none came within `timeout`, or `Gone` when the
/// thread ended without one.
fn await_exit(answer: &mpsc::Receiver<Result<PathBuf, String>>, timeout: Duration) -> ExitOutcome {
    match answer.recv_timeout(timeout) {
        Ok(Ok(path)) => ExitOutcome::Done(path),
        Ok(Err(detail)) => ExitOutcome::Failed(detail),
        Err(mpsc::RecvTimeoutError::Timeout) => ExitOutcome::TimedOut,
        Err(mpsc::RecvTimeoutError::Disconnected) => ExitOutcome::Gone,
    }
}

/// The real clock: now in Europe/Berlin.
fn berlin_now() -> ZonedDateTime {
    Timestamp::now().to_zoned_datetime(oh3_core::berlin().clone())
}

/// The real [`Spawn`]: a thread named "oh3-backup".
fn spawn_thread(work: Box<dyn FnOnce() + Send>) -> io::Result<JoinHandle<()>> {
    std::thread::Builder::new().name("oh3-backup".to_owned()).spawn(work)
}

#[cfg(test)]
mod exit_tests;
#[cfg(test)]
mod tests;
