//! The storage worker: one thread owns the [`Database`], executes studio commands and sends the studio list back, so
//! the UI thread never touches SQLite (ADR 0008).

use std::io;
use std::sync::mpsc;
use std::thread::JoinHandle;

use oh3_core::{Studio, StudioColor, StudioId, StudioName};
use oh3_storage::{Database, StorageError};

/// A change the UI asks the worker to make.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum StoreCommand {
    Add(StudioName, StudioColor),
    /// Sets the name and the colour of a studio together.
    Update(StudioId, StudioName, StudioColor),
    Delete(StudioId),
    Reorder(Vec<StudioId>),
}

/// What the worker reports back.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum StoreEvent {
    /// All studios in the user's order, as the database holds them now.
    Studios(Vec<Studio>),
    /// A command or reading the list failed.
    Failed(Failure),
}

/// What kind of work failed, so the UI can word the message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FailureKind {
    /// The studio list could not be read (at start, or after a command), or the worker could not be started.
    Load,
    /// A command (add, update, delete, reorder) failed.
    Save,
}

/// A failure the worker reports: its kind and the technical text (the `StorageError`'s or the OS error's).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Failure {
    pub(crate) kind: FailureKind,
    pub(crate) detail: String,
}

impl Failure {
    pub(crate) fn new(kind: FailureKind, detail: impl std::fmt::Display) -> Self {
        Self {
            kind,
            detail: detail.to_string(),
        }
    }
}

/// The UI thread's handle on the storage worker.
#[derive(Debug)]
pub(crate) struct Store {
    /// `None` only while dropping: taking it closes the channel, which ends the worker's loop.
    commands: Option<mpsc::Sender<StoreCommand>>,
    events: mpsc::Receiver<StoreEvent>,
    worker: Option<JoinHandle<()>>,
}

impl Store {
    /// Spawns the worker thread (name "oh3-storage"), which owns `db`. It first sends the current list. After every
    /// event it calls `notify` (the app passes `request_repaint`).
    pub(crate) fn start(db: Database, notify: impl Fn() + Send + 'static) -> Store {
        Self::start_with(db, notify, spawn_worker)
    }

    /// [`Store::start`] with the thread spawner as a parameter, so a test can make spawning fail.
    fn start_with(db: Database, notify: impl Fn() + Send + 'static, spawn: Spawn) -> Store {
        let (commands, command_rx) = mpsc::channel();
        let (event_tx, events) = mpsc::channel();
        // Kept here: if spawning fails, the work (and its sender) is dropped, but the UI must still learn why.
        let failure = event_tx.clone();
        let worker = match spawn(Box::new(move || run(&db, &command_rx, &event_tx, &notify))) {
            Ok(worker) => Some(worker),
            Err(err) => {
                tracing::error!(%err, "cannot start the storage worker");
                // The receiver is in the store built below, so sending cannot fail. The first frame shows it as a
                // load failure; the command channel is closed, so `send` logs every command it drops.
                let _ = failure.send(StoreEvent::Failed(Failure::new(FailureKind::Load, err)));
                None
            }
        };
        Store {
            commands: Some(commands),
            events,
            worker,
        }
    }

    /// Queues a command; never blocks. If the worker is gone (it panicked or never started), logs and drops it.
    pub(crate) fn send(&self, command: StoreCommand) {
        if let Some(commands) = &self.commands
            && let Err(mpsc::SendError(command)) = commands.send(command)
        {
            tracing::error!(?command, "the storage worker is gone; command dropped");
        }
    }

    /// Drains all events received so far; never blocks.
    pub(crate) fn try_events(&self) -> Vec<StoreEvent> {
        self.events.try_iter().collect()
    }
}

#[cfg(test)]
impl Store {
    /// A store without a worker, for view tests: the [`FakeWorker`] holds the other channel ends, so a test pushes
    /// events and reads the commands a view sent.
    pub(crate) fn fake() -> (Store, FakeWorker) {
        let (commands, command_rx) = mpsc::channel();
        let (event_tx, events) = mpsc::channel();
        let store = Store {
            commands: Some(commands),
            events,
            worker: None,
        };
        (
            store,
            FakeWorker {
                commands: command_rx,
                events: event_tx,
            },
        )
    }
}

/// The worker's side of a [`Store::fake`].
// Behaves like the worker on the channel level because it holds the very channel ends `start` hands the worker (same
// `mpsc::channel` calls, same `Store` fields): events reach `try_events`, commands sent with `send` arrive in order.
// Checked by `fake_events_arrive_via_try_events` and `fake_sees_the_commands_sent`, which use the same `Store` calls as
// the worker tests.
#[cfg(test)]
#[derive(Debug)]
pub(crate) struct FakeWorker {
    commands: mpsc::Receiver<StoreCommand>,
    events: mpsc::Sender<StoreEvent>,
}

#[cfg(test)]
impl FakeWorker {
    /// Sends `event` as the worker would (without a notify: tests run the UI themselves).
    pub(crate) fn emit(&self, event: StoreEvent) {
        self.events.send(event).unwrap();
    }

    /// Drains the commands sent so far.
    pub(crate) fn commands(&self) -> Vec<StoreCommand> {
        self.commands.try_iter().collect()
    }
}

/// Closes the command channel, so the worker ends after the commands already queued, and waits for it: a running write
/// finishes before the app exits.
impl Drop for Store {
    fn drop(&mut self) {
        drop(self.commands.take());
        if let Some(worker) = self.worker.take()
            && worker.join().is_err()
        {
            tracing::error!("the storage worker panicked");
        }
    }
}

/// Starts a thread that runs the given work.
type Spawn = fn(Box<dyn FnOnce() + Send>) -> io::Result<JoinHandle<()>>;

/// The real [`Spawn`]: a thread named "oh3-storage".
fn spawn_worker(work: Box<dyn FnOnce() + Send>) -> io::Result<JoinHandle<()>> {
    std::thread::Builder::new().name("oh3-storage".to_owned()).spawn(work)
}

/// The worker's loop: sends the list, then executes commands until the [`Store`] closes the channel.
fn run(db: &Database, commands: &mpsc::Receiver<StoreCommand>, events: &mpsc::Sender<StoreEvent>, notify: &dyn Fn()) {
    let emit = |event| {
        // The receiver lives in the `Store`, which joins this thread before dropping it, so sending cannot fail.
        let _ = events.send(event);
        notify();
    };
    let send_list = || {
        emit(match db.studios() {
            Ok(studios) => StoreEvent::Studios(studios),
            Err(err) => StoreEvent::Failed(Failure::new(FailureKind::Load, err)),
        });
    };
    send_list();
    for command in commands {
        if let Err(err) = execute(db, command) {
            emit(StoreEvent::Failed(Failure::new(FailureKind::Save, err)));
        }
        send_list();
    }
}

/// Runs one command on the database.
fn execute(db: &Database, command: StoreCommand) -> Result<(), StorageError> {
    match command {
        StoreCommand::Add(name, color) => db.add_studio(&name, color).map(drop),
        StoreCommand::Update(id, name, color) => db.update_studio(id, &name, color),
        StoreCommand::Delete(id) => db.delete_studio(id),
        StoreCommand::Reorder(order) => db.reorder_studios(&order),
    }
}

#[cfg(test)]
mod tests;
