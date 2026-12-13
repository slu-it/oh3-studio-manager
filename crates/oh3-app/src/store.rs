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
mod tests {
    use super::*;
    use crate::test_support::{id, name};
    use oh3_core::NameError;
    use rstest::rstest;
    use std::sync::mpsc::Receiver;
    use std::time::Duration;

    /// How long a test waits for the worker before it counts as failed.
    const DEADLINE: Duration = Duration::from_secs(10);

    /// Starts a store whose `notify` sends a signal per call.
    fn start(db: Database) -> (Store, Receiver<()>) {
        let (signal, signals) = mpsc::channel();
        let store = Store::start(db, move || signal.send(()).unwrap());
        (store, signals)
    }

    /// Waits for `count` notify calls, then drains the events.
    fn events(store: &Store, signals: &Receiver<()>, count: usize) -> Vec<StoreEvent> {
        for _ in 0..count {
            assert_eq!(signals.recv_timeout(DEADLINE), Ok(()), "notify");
        }
        store.try_events()
    }

    #[test]
    fn start_sends_the_current_list() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in(tmp.path()).unwrap();
        let a = db.add_studio(&name("A"), StudioColor::Blue).unwrap();
        let b = db.add_studio(&name("B"), StudioColor::Blue).unwrap();

        let (store, signals) = start(db);

        assert_eq!(events(&store, &signals, 1), vec![StoreEvent::Studios(vec![a, b])]);
    }

    #[rstest]
    #[case::add(|_: &[Studio]| StoreCommand::Add(name("E"), StudioColor::Green), &[("A", StudioColor::Blue), ("B", StudioColor::Blue), ("C", StudioColor::Blue), ("D", StudioColor::Blue), ("E", StudioColor::Green)])]
    #[case::update(|s: &[Studio]| StoreCommand::Update(s[1].id, name("X"), StudioColor::Red), &[("A", StudioColor::Blue), ("X", StudioColor::Red), ("C", StudioColor::Blue), ("D", StudioColor::Blue)])]
    #[case::delete(|s: &[Studio]| StoreCommand::Delete(s[1].id), &[("A", StudioColor::Blue), ("C", StudioColor::Blue), ("D", StudioColor::Blue)])]
    #[case::reorder(
        |s: &[Studio]| StoreCommand::Reorder(vec![s[3].id, s[0].id, s[2].id, s[1].id]),
        &[("D", StudioColor::Blue), ("A", StudioColor::Blue), ("C", StudioColor::Blue), ("B", StudioColor::Blue)],
    )]
    fn each_command_is_executed_and_the_new_list_sent(
        #[case] command: fn(&[Studio]) -> StoreCommand,
        #[case] expected: &[(&str, StudioColor)],
    ) {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in(tmp.path()).unwrap();
        let stored: Vec<Studio> = ["A", "B", "C", "D"]
            .iter()
            .map(|n| db.add_studio(&name(n), StudioColor::Blue).unwrap())
            .collect();
        let (store, signals) = start(db);
        events(&store, &signals, 1);

        store.send(command(&stored));

        let events = events(&store, &signals, 1);
        let [StoreEvent::Studios(studios)] = events.as_slice() else {
            panic!("expected one list, got {events:?}");
        };
        let listed: Vec<(&str, StudioColor)> = studios.iter().map(|s| (s.name.as_str(), s.color)).collect();
        assert_eq!(listed, expected);
    }

    #[test]
    fn a_failing_command_sends_the_failure_then_the_unchanged_list() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in(tmp.path()).unwrap();
        let a = db.add_studio(&name("A"), StudioColor::Blue).unwrap();
        let (store, signals) = start(db);
        events(&store, &signals, 1);
        let unknown = StudioId::new();

        store.send(StoreCommand::Update(unknown, name("X"), StudioColor::Blue));

        let failure = StorageError::StudioNotFound { id: unknown }.to_string();
        assert_eq!(
            events(&store, &signals, 2),
            vec![
                StoreEvent::Failed(Failure::new(FailureKind::Save, failure)),
                StoreEvent::Studios(vec![a])
            ]
        );
    }

    /// A second connection to the database file, for changes the app itself never makes.
    fn raw(dir: &tempfile::TempDir) -> rusqlite::Connection {
        rusqlite::Connection::open(dir.path().join(oh3_storage::DATABASE_FILE_NAME)).unwrap()
    }

    #[test]
    fn a_list_that_cannot_be_read_after_a_command_sends_only_the_failure() {
        let tmp = tempfile::tempdir().unwrap();
        let (store, signals) = start(Database::open_in(tmp.path()).unwrap());
        events(&store, &signals, 1);
        // Passes the table's CHECK, but is no valid StudioName, so reading the list fails.
        let raw = raw(&tmp);
        let blank = StudioId::new();
        raw.execute(
            "INSERT INTO studios (id, name, position) VALUES (?1, '   ', 0)",
            [blank.0],
        )
        .unwrap();

        store.send(StoreCommand::Add(name("A"), StudioColor::Blue));

        let failure = StorageError::InvalidStudioName {
            id: blank,
            reason: NameError::Empty,
        }
        .to_string();
        assert_eq!(
            events(&store, &signals, 1),
            vec![StoreEvent::Failed(Failure::new(FailureKind::Load, failure))]
        );
        drop(store);
        // The worker ends once the store is dropped; a further event would arrive as a signal before that.
        assert_eq!(
            signals.recv_timeout(DEADLINE),
            Err(mpsc::RecvTimeoutError::Disconnected),
            "no further event"
        );
    }

    #[test]
    fn a_list_that_cannot_be_read_at_start_is_a_load_failure() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in(tmp.path()).unwrap();
        raw(&tmp).execute("DROP TABLE studios", []).unwrap();

        let (store, signals) = start(db);

        let events = events(&store, &signals, 1);
        let [StoreEvent::Failed(failure)] = events.as_slice() else {
            panic!("expected one failure, got {events:?}");
        };
        assert_eq!(failure.kind, FailureKind::Load);
        assert!(failure.detail.contains("no such table: studios"), "{failure:?}");
    }

    #[test]
    fn when_command_and_list_both_fail_both_failures_are_sent_and_no_list() {
        let tmp = tempfile::tempdir().unwrap();
        let (store, signals) = start(Database::open_in(tmp.path()).unwrap());
        events(&store, &signals, 1);
        raw(&tmp).execute("DROP TABLE studios", []).unwrap();

        store.send(StoreCommand::Delete(id(1)));

        let events = events(&store, &signals, 2);
        let failures: Vec<&Failure> = events
            .iter()
            .map(|event| match event {
                StoreEvent::Failed(failure) => failure,
                StoreEvent::Studios(_) => panic!("expected only failures, got {events:?}"),
            })
            .collect();
        let kinds: Vec<FailureKind> = failures.iter().map(|failure| failure.kind).collect();
        assert_eq!(kinds, [FailureKind::Save, FailureKind::Load]);
        let texts: Vec<&str> = failures.iter().map(|failure| failure.detail.as_str()).collect();
        assert_eq!(texts.len(), 2, "{events:?}");
        // With foreign keys on, `delete_studio` first deletes the studio's bookings, and SQLite then names the missing
        // parent `main.studios`.
        assert!(texts[0].contains("no such table: main.studios"), "{texts:?}");
        assert!(texts[1].contains("no such table: studios"), "{texts:?}");
        drop(store);
        assert_eq!(
            signals.recv_timeout(DEADLINE),
            Err(mpsc::RecvTimeoutError::Disconnected),
            "no further event"
        );
    }

    #[test]
    fn dropping_the_store_returns_only_after_the_worker_has_ended() {
        let tmp = tempfile::tempdir().unwrap();
        let (store, signals) = start(Database::open_in(tmp.path()).unwrap());
        // Keeps the worker busy while the store is dropped.
        store.send(StoreCommand::Add(name("A"), StudioColor::Blue));

        drop(store);

        // The notify closure, and with it the signal sender, is dropped when the worker thread ends.
        signals.try_iter().for_each(drop);
        assert_eq!(signals.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    }

    #[test]
    fn the_worker_thread_is_named_oh3_storage() {
        let tmp = tempfile::tempdir().unwrap();
        let (thread_name, thread_names) = mpsc::channel();
        let _store = Store::start(Database::open_in(tmp.path()).unwrap(), move || {
            thread_name
                .send(std::thread::current().name().map(str::to_owned))
                .unwrap();
        });

        assert_eq!(thread_names.recv_timeout(DEADLINE), Ok(Some("oh3-storage".to_owned())));
    }

    #[test]
    fn a_worker_that_cannot_start_is_reported_as_a_failure() {
        let tmp = tempfile::tempdir().unwrap();

        let store = Store::start_with(
            Database::open_in(tmp.path()).unwrap(),
            || {},
            |_| Err(io::Error::other("no threads left")),
        );

        assert_eq!(
            store.try_events(),
            vec![StoreEvent::Failed(Failure::new(FailureKind::Load, "no threads left"))]
        );
    }

    #[test]
    fn a_command_sent_right_before_dropping_the_store_is_still_executed() {
        let tmp = tempfile::tempdir().unwrap();
        let (store, _signals) = start(Database::open_in(tmp.path()).unwrap());

        store.send(StoreCommand::Add(name("A"), StudioColor::Blue));
        drop(store);

        // A plain read: under WAL it does not wait for a writer (opening a `Database` would, via its migration lock).
        let stored: Vec<String> = raw(&tmp)
            .prepare("SELECT name FROM studios")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(stored, ["A"]);
    }

    #[test]
    fn notify_is_called_once_per_event() {
        let tmp = tempfile::tempdir().unwrap();
        let (store, signals) = start(Database::open_in(tmp.path()).unwrap());
        // One event at start, two for a failing command.
        let mut received = events(&store, &signals, 1);
        store.send(StoreCommand::Delete(id(1)));
        received.extend(events(&store, &signals, 2));

        drop(store);

        assert_eq!(received.len(), 3, "{received:?}");
        assert_eq!(signals.try_iter().count(), 0, "notify calls beyond the events");
    }

    #[test]
    fn fake_events_arrive_via_try_events() {
        let (store, worker) = Store::fake();
        let failed = StoreEvent::Failed(Failure::new(FailureKind::Save, "x"));
        let studios = StoreEvent::Studios(Vec::new());

        worker.emit(failed.clone());
        worker.emit(studios.clone());

        assert_eq!(store.try_events(), vec![failed, studios]);
        assert_eq!(store.try_events(), vec![]);
    }

    #[test]
    fn fake_sees_the_commands_sent() {
        let (store, worker) = Store::fake();

        store.send(StoreCommand::Delete(id(1)));
        store.send(StoreCommand::Add(name("A"), StudioColor::Blue));

        assert_eq!(
            worker.commands(),
            vec![
                StoreCommand::Delete(id(1)),
                StoreCommand::Add(name("A"), StudioColor::Blue)
            ]
        );
        assert_eq!(worker.commands(), vec![]);
    }
}
