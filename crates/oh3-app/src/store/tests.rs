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
