//! The storage worker: one thread owns the [`Database`], executes studio commands and sends the studio list back, so
//! the UI thread never touches SQLite (ADR 0008).

use std::sync::mpsc;
use std::thread::JoinHandle;

use oh3_core::{Studio, StudioId, StudioName};
use oh3_storage::{Database, StorageError};

/// A change the UI asks the worker to make.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum StoreCommand {
    Add(StudioName),
    Rename(StudioId, StudioName),
    Delete(StudioId),
    Reorder(Vec<StudioId>),
}

/// What the worker reports back.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum StoreEvent {
    /// All studios in the user's order, as the database holds them now.
    Studios(Vec<Studio>),
    /// A command or reading the list failed; the technical text of the `StorageError`.
    Failed(String),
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
        let (commands, command_rx) = mpsc::channel();
        let (event_tx, events) = mpsc::channel();
        let worker = std::thread::spawn(move || run(&db, &command_rx, &event_tx, &notify));
        Store {
            commands: Some(commands),
            events,
            worker: Some(worker),
        }
    }

    /// Queues a command; never blocks.
    pub(crate) fn send(&self, command: StoreCommand) {
        if let Some(commands) = &self.commands {
            let _ = commands.send(command);
        }
    }

    /// Drains all events received so far; never blocks.
    pub(crate) fn try_events(&self) -> Vec<StoreEvent> {
        self.events.try_iter().collect()
    }
}

/// The worker's loop: sends the list, then executes commands until the [`Store`] closes the channel.
fn run(db: &Database, commands: &mpsc::Receiver<StoreCommand>, events: &mpsc::Sender<StoreEvent>, notify: &dyn Fn()) {
    let emit = |event| {
        // The receiver lives in the `Store`, which joins this thread before dropping it, so sending cannot fail.
        let _ = events.send(event);
        notify();
    };
    let send_list = || {
        if let Ok(studios) = db.studios() {
            emit(StoreEvent::Studios(studios));
        }
    };
    send_list();
    for command in commands {
        let _ = execute(db, command);
        send_list();
    }
}

/// Runs one command on the database.
fn execute(db: &Database, command: StoreCommand) -> Result<(), StorageError> {
    match command {
        StoreCommand::Add(name) => db.add_studio(&name).map(drop),
        StoreCommand::Rename(id, name) => db.rename_studio(id, &name),
        StoreCommand::Delete(id) => db.delete_studio(id),
        StoreCommand::Reorder(order) => db.reorder_studios(&order),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;
    use std::sync::mpsc::Receiver;
    use std::time::Duration;

    /// How long a test waits for the worker before it counts as failed.
    const DEADLINE: Duration = Duration::from_secs(10);

    fn name(text: &str) -> StudioName {
        StudioName::parse(text).unwrap()
    }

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
        let a = db.add_studio(&name("A")).unwrap();
        let b = db.add_studio(&name("B")).unwrap();

        let (store, signals) = start(db);

        assert_eq!(events(&store, &signals, 1), vec![StoreEvent::Studios(vec![a, b])]);
    }

    /// The names of `studios`, in order; the fixtures use unique names, so they identify the studios.
    fn names(studios: &[Studio]) -> Vec<&str> {
        studios.iter().map(|s| s.name.as_str()).collect()
    }

    #[rstest]
    #[case::add(|_: &[Studio]| StoreCommand::Add(name("E")), &["A", "B", "C", "D", "E"])]
    #[case::rename(|s: &[Studio]| StoreCommand::Rename(s[1].id, name("X")), &["A", "X", "C", "D"])]
    #[case::delete(|s: &[Studio]| StoreCommand::Delete(s[1].id), &["A", "C", "D"])]
    #[case::reorder(
        |s: &[Studio]| StoreCommand::Reorder(vec![s[3].id, s[0].id, s[2].id, s[1].id]),
        &["D", "A", "C", "B"],
    )]
    fn each_command_is_executed_and_the_new_list_sent(
        #[case] command: fn(&[Studio]) -> StoreCommand,
        #[case] expected: &[&str],
    ) {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in(tmp.path()).unwrap();
        let stored: Vec<Studio> = ["A", "B", "C", "D"]
            .iter()
            .map(|n| db.add_studio(&name(n)).unwrap())
            .collect();
        let (store, signals) = start(db);
        events(&store, &signals, 1);

        store.send(command(&stored));

        let events = events(&store, &signals, 1);
        let [StoreEvent::Studios(studios)] = events.as_slice() else {
            panic!("expected one list, got {events:?}");
        };
        assert_eq!(names(studios), expected);
    }
}
