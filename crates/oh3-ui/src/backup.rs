//! The app's side of the backup thread `oh3-backup` (ADR 0024): the commands it takes, the events it answers with and
//! the [`Backups`] handle that holds both channels. The thread owns its own connection to the database file, the clock
//! and the interval timer (`worker.rs`, `schedule.rs`); it never touches the storage worker (ADR 0008), except during a
//! restore, when the app hands it the [`Store`] (`restore.rs`).

mod restore;
mod schedule;
mod worker;

use std::cell::Cell;
#[cfg(any(test, feature = "test-support"))]
use std::cell::RefCell;
#[cfg(any(test, feature = "test-support"))]
use std::collections::VecDeque;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

use jiff::{Timestamp, ZonedDateTime};
use oh3_storage::{BackupKind, BackupName, BackupSource, BackupTarget, StorageError, Written};

use crate::settings::BackupSettings;
use crate::store::Store;

/// The wall clock the thread reads: now in Europe/Berlin. Injected, so tests move time on.
type Clock = Arc<dyn Fn() -> ZonedDateTime + Send + Sync>;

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

/// What the backup thread reports. Neither `Clone` nor `PartialEq`: [`BackupEvent::Restored`] may carry the [`Store`].
#[derive(Debug)]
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
    /// The answer to [`Backups::restore`], after the pre-restore backup's own events.
    Restored(RestoreOutcome),
}

/// How a restore ended (ADR 0024, Restore). Every outcome but `Lost` gives the app a [`Store`] again.
#[derive(Debug)]
pub enum RestoreOutcome {
    /// The picked file is the database now, migrated if it was older; `store` runs on it. `restored` is the picked
    /// file's name, `pre_restore` the backup of the data it replaced.
    Done {
        store: Store,
        restored: String,
        pre_restore: BackupName,
    },
    /// The picked file was refused, or the pre-restore backup failed: nothing changed, and `store` is a store on the
    /// unchanged data. It is the one handed over, untouched, only when the file was refused; after a failed pre-restore
    /// backup it is a new one, since the one handed over was closed for that backup.
    /// `reopened` says which: `false` for the store handed over, `true` for a new one. Writes the handed-over store
    /// still had queued were finished when it closed, and it answers no save any more.
    Refused {
        store: Store,
        detail: String,
        reopened: bool,
    },
    /// The restore failed after the store was closed; `store` is a new one on the old data. `put_back` says whether the
    /// picked file was already the database and the pre-restore backup was put back in its place; `detail` is the
    /// first error.
    Failed {
        store: Store,
        detail: String,
        put_back: bool,
    },
    /// The old database did not open again after a failed step: there is no store. `old_data` is where the old data
    /// is: the database file itself when the pre-restore backup failed (the restore changed nothing then), else the
    /// pre-restore backup (the swap failed, or the restored file did not open and putting the backup back failed).
    Lost { detail: String, old_data: PathBuf },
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

/// What goes over the command channel: a command, a restore with the store handed over, or the exit with the channel
/// its outcome goes back on.
#[derive(Debug)]
enum Message {
    Command(BackupCommand),
    Restore { picked: PathBuf, store: Store },
    Exit(mpsc::Sender<Result<PathBuf, String>>),
}

/// The notify the thread calls after every event and hands to the [`Store`] a restore starts: called from the backup
/// thread and from that store's worker.
type Notify = Arc<dyn Fn() + Send + Sync>;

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
    fn start_with(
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
        let notify = shared(notify);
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

    /// Hands `store` to the thread, which restores the backup `picked` in place of the database (ADR 0024, Restore) and
    /// answers with one [`BackupEvent::Restored`], after the pre-restore backup's events (`Running`, then `Done` or
    /// `Failed`), if one was written.
    /// Never blocks. Until the answer the app has no store. If the thread is gone, the store comes back at once.
    ///
    /// # Errors
    /// The store, when the thread has ended (it panicked or never started).
    // Its one `expect` cannot fail: see there.
    #[allow(clippy::missing_panics_doc)]
    pub fn restore(&self, picked: PathBuf, store: Store) -> Result<(), Store> {
        let Some(commands) = &self.commands else {
            return Err(store);
        };
        let Err(mpsc::SendError(message)) = commands.send(Message::Restore { picked, store }) else {
            return Ok(());
        };
        tracing::error!("the backup thread is gone; restore not started");
        self.gone.set(true);
        let store = match message {
            Message::Restore { store, .. } => Some(store),
            Message::Command(_) | Message::Exit(_) => None,
        };
        // `send` gives back the very message it could not send: the restore built above.
        #[allow(clippy::expect_used)]
        Err(store.expect("send gives back the restore it was handed"))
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
                commands: RefCell::default(),
                restores: RefCell::default(),
            },
        )
    }
}

/// The thread's side of a [`Backups::fake`].
// Behaves like the thread on the channel level because it holds the very channel ends `launch` hands the thread (same
// `mpsc::channel` calls, same `Backups` fields): events reach `try_events`, commands sent with `send` arrive in order,
// and dropping it makes the handle gone. The exit is answered at once as written (`answer_exit`), and as `Gone` once
// it was dropped, as a thread that wrote it or had ended. A restore request holds the store as the thread would, until
// a test takes it; a test answers it with `emit`. Checked by the fake tests in `backup/exit_tests.rs`, which use the
// same `Backups` calls as the thread tests.
#[cfg(any(test, feature = "test-support"))]
#[derive(Debug)]
pub struct FakeBackupThread {
    messages: mpsc::Receiver<Message>,
    events: mpsc::Sender<BackupEvent>,
    /// Commands drained from the channel while looking for a restore request, not taken yet.
    commands: RefCell<Vec<BackupCommand>>,
    /// Restore requests drained from the channel while looking for commands, not taken yet.
    restores: RefCell<VecDeque<(PathBuf, Store)>>,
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
        self.drain();
        self.commands.take()
    }

    /// Takes the oldest restore request not taken yet: the picked file and the store handed over. A test answers it
    /// with [`FakeBackupThread::emit`] of a [`BackupEvent::Restored`] (a store for it: [`Store::fake`]).
    pub fn take_restore(&self) -> Option<(PathBuf, Store)> {
        self.drain();
        self.restores.borrow_mut().pop_front()
    }

    /// Sorts what was sent so far into the commands and the restore requests; the exit is answered by `answer_exit`.
    fn drain(&self) {
        for message in self.messages.try_iter() {
            match message {
                Message::Command(command) => self.commands.borrow_mut().push(command),
                Message::Restore { picked, store } => self.restores.borrow_mut().push_back((picked, store)),
                Message::Exit(_) => {}
            }
        }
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

/// `notify` callable from two threads at once: the backup thread and the storage worker of a store a restore started.
fn shared(notify: impl Fn() + Send + 'static) -> Notify {
    let notify = Mutex::new(notify);
    // A panic inside `notify` poisons the lock but leaves the closure as it was.
    Arc::new(move || (notify.lock().unwrap_or_else(PoisonError::into_inner))())
}

/// The real clock: now in Europe/Berlin. The one place the backups read it; `oh3-app` names the pre-update backup
/// with it too.
pub fn berlin_now() -> ZonedDateTime {
    Timestamp::now().to_zoned_datetime(oh3_core::berlin().clone())
}

/// The real [`Spawn`]: a thread named "oh3-backup".
fn spawn_thread(work: Box<dyn FnOnce() + Send>) -> io::Result<JoinHandle<()>> {
    std::thread::Builder::new().name("oh3-backup".to_owned()).spawn(work)
}

#[cfg(test)]
mod exit_tests;
#[cfg(test)]
mod lost_tests;
#[cfg(test)]
mod restore_tests;
#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod tests;
