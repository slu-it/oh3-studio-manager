use super::booking_tests::new_booking;
use super::customer_tests::details;
use super::entry_tests::everything;
use super::*;
use crate::test_support::{id, name};
use oh3_core::{BookingStatus, NameError, SEED_ENTRY_TYPES};
use oh3_storage::StorageError;
use rstest::rstest;
use std::sync::mpsc::Receiver;
use std::time::Duration;

/// How long a test waits for the worker before it counts as failed.
const DEADLINE: Duration = Duration::from_secs(10);

/// Starts a store whose `notify` sends a signal per call.
pub(super) fn start(db: Database) -> (Store, Receiver<()>) {
    let (signal, signals) = mpsc::channel();
    let store = Store::start(db, move || signal.send(()).unwrap());
    (store, signals)
}

/// How many events the worker sends when it starts: one per list.
pub(super) const START: usize = lists::AT_START.len();

/// Today, for the commands that carry it: the day of most entries of the store's tests.
pub(super) const TODAY: Date = jiff::civil::date(2026, 3, 30);

/// Everything the worker sends up to now: asks for a count that only this function asks for and takes the events before
/// its answer, so an event too many shows as well. Takes as many notify calls as events.
pub(super) fn until_now(store: &Store, signals: &Receiver<()>) -> Vec<StoreEvent> {
    let marker = CountOf::Studio(StudioId(uuid::Uuid::max()));
    store.send(StoreCommand::CountEntries(marker));
    let mut received = Vec::new();
    let mut notified = 0;
    while received.last() != Some(&StoreEvent::EntryCount(marker, 0)) || notified < received.len() {
        assert_eq!(signals.recv_timeout(DEADLINE), Ok(()), "notify");
        notified += 1;
        received.extend(store.try_events());
    }
    received.pop();
    received
}

/// Everything the worker sends for `command`.
pub(super) fn answers(store: &Store, signals: &Receiver<()>, command: StoreCommand) -> Vec<StoreEvent> {
    store.send(command);
    until_now(store, signals)
}

/// Waits for `count` notify calls, then drains the events.
pub(super) fn events(store: &Store, signals: &Receiver<()>, count: usize) -> Vec<StoreEvent> {
    for _ in 0..count {
        assert_eq!(signals.recv_timeout(DEADLINE), Ok(()), "notify");
    }
    store.try_events()
}

#[test]
fn start_sends_the_studios_types_customers_bookings_and_planning_and_no_entries() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Database::open_in(tmp.path()).unwrap();
    let studios = vec![
        db.add_studio(&name("A"), StudioColor::Blue).unwrap(),
        db.add_studio(&name("B"), StudioColor::Blue).unwrap(),
    ];
    let customer = db.add_customer(&details("Kunde", "")).unwrap();
    let booking = db
        .add_booking(&new_booking(customer.id, BookingStatus::Confirmed))
        .unwrap();

    let (store, signals) = start(db);

    let received = until_now(&store, &signals);
    let [
        StoreEvent::Studios(sent),
        StoreEvent::EntryTypes(types),
        StoreEvent::Customers(customers),
        StoreEvent::Bookings(bookings),
        StoreEvent::Planning(planning),
    ] = received.as_slice()
    else {
        panic!("expected studios, types, customers, bookings, planning, got {received:?}");
    };
    assert_eq!(sent, &studios);
    let ids: Vec<EntryTypeId> = types.iter().map(|kind| kind.id).collect();
    assert_eq!(ids, SEED_ENTRY_TYPES.map(|(id, _)| id));
    assert_eq!(customers, &[customer]);
    assert_eq!(
        bookings,
        &[BookingSummary {
            booking,
            entries: vec![]
        }]
    );
    assert_eq!((planning.people.get(), planning.break_length.minutes()), (1, 30));
}

#[rstest]
#[case::add(|_: &[Studio]| StoreCommand::Add(name("E"), StudioColor::Green), &[("A", StudioColor::Blue), ("B", StudioColor::Blue), ("C", StudioColor::Blue), ("D", StudioColor::Blue), ("E", StudioColor::Green)])]
#[case::update(|s: &[Studio]| StoreCommand::Update(s[1].id, name("X"), StudioColor::Red), &[("A", StudioColor::Blue), ("X", StudioColor::Red), ("C", StudioColor::Blue), ("D", StudioColor::Blue)])]
#[case::delete(|s: &[Studio]| StoreCommand::Delete(s[1].id), &[("A", StudioColor::Blue), ("C", StudioColor::Blue), ("D", StudioColor::Blue)])]
#[case::reorder(
    |s: &[Studio]| StoreCommand::Reorder(vec![s[3].id, s[0].id, s[2].id, s[1].id]),
    &[("D", StudioColor::Blue), ("A", StudioColor::Blue), ("C", StudioColor::Blue), ("B", StudioColor::Blue)],
)]
fn each_studio_command_is_executed_and_the_studios_sent_first(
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
    events(&store, &signals, START);

    let received = answers(&store, &signals, command(&stored));

    let Some(StoreEvent::Studios(studios)) = received.first() else {
        panic!("expected the studios, got {received:?}");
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
    events(&store, &signals, START);
    let unknown = StudioId::new();

    let received = answers(
        &store,
        &signals,
        StoreCommand::Update(unknown, name("X"), StudioColor::Blue),
    );

    let failure = StorageError::StudioNotFound { id: unknown }.to_string();
    assert_eq!(
        received,
        vec![
            StoreEvent::Failed(Failure::new(FailureKind::Save, failure)),
            StoreEvent::Studios(vec![a]),
        ]
    );
}

/// A second connection to the database file, for changes the app itself never makes.
pub(super) fn raw(dir: &tempfile::TempDir) -> rusqlite::Connection {
    rusqlite::Connection::open(dir.path().join(oh3_storage::DATABASE_FILE_NAME)).unwrap()
}

#[test]
fn a_list_that_cannot_be_read_after_a_command_sends_the_failure_instead_of_the_list() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Database::open_in(tmp.path()).unwrap();
    let (store, signals) = start(db);
    events(&store, &signals, START);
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

    let received = until_now(&store, &signals);
    let [
        StoreEvent::Failed(failure),
        StoreEvent::EntryTypes(_),
        StoreEvent::Customers(_),
        StoreEvent::Bookings(_),
        StoreEvent::Planning(_),
    ] = received.as_slice()
    else {
        panic!("expected the failure, then the other lists, got {received:?}");
    };
    assert_eq!(failure.kind, FailureKind::Load);
    assert!(failure.detail.contains("no such table: studios"), "{failure:?}");
}

#[test]
fn when_command_and_list_both_fail_both_failures_are_sent_and_no_studio_list() {
    let tmp = tempfile::tempdir().unwrap();
    let (store, signals) = start(Database::open_in(tmp.path()).unwrap());
    events(&store, &signals, START);
    raw(&tmp).execute("DROP TABLE studios", []).unwrap();

    store.send(StoreCommand::Delete(id(1)));

    let events = events(&store, &signals, 3);
    let [first, second, StoreEvent::Bookings(_)] = events.as_slice() else {
        panic!("expected two failures, then the bookings, got {events:?}");
    };
    let failures: Vec<&Failure> = [first, second]
        .into_iter()
        .map(|event| match event {
            StoreEvent::Failed(failure) => failure,
            _ => panic!("expected failures first, got {events:?}"),
        })
        .collect();
    let kinds: Vec<FailureKind> = failures.iter().map(|failure| failure.kind).collect();
    assert_eq!(kinds, [FailureKind::Save, FailureKind::Load]);
    let texts: Vec<&str> = failures.iter().map(|failure| failure.detail.as_str()).collect();
    assert_eq!(texts.len(), 2, "{events:?}");
    // With foreign keys on, `delete_studio` first deletes the studio's entries, and SQLite then names the missing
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
    // The events at start, one for a watch, one for a count, four for a failing command (failure, studios, bookings,
    // entries).
    let mut received = events(&store, &signals, START);
    store.send(StoreCommand::Watch(Watch {
        calendar: Some(everything()),
        ..Watch::default()
    }));
    received.extend(events(&store, &signals, 1));
    store.send(StoreCommand::CountEntries(CountOf::Studio(id(1))));
    received.extend(events(&store, &signals, 1));
    store.send(StoreCommand::Delete(id(1)));
    received.extend(events(&store, &signals, 4));

    drop(store);

    assert_eq!(received.len(), START + 6, "{received:?}");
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

/// Polls until the worker's end shows (a panicked thread drops its channel ends a moment after the panic), within the
/// deadline.
fn gone_within_deadline(store: &Store) -> bool {
    let deadline = std::time::Instant::now() + DEADLINE;
    while std::time::Instant::now() < deadline {
        store.try_events();
        if store.worker_gone() {
            return true;
        }
        std::thread::yield_now();
    }
    false
}

#[test]
fn a_worker_that_never_started_is_gone_once_its_events_are_read() {
    let tmp = tempfile::tempdir().unwrap();
    let store = Store::start_with(
        Database::open_in(tmp.path()).unwrap(),
        || {},
        |_| Err(io::Error::other("no threads left")),
    );

    assert!(store.try_events().len() == 1, "the load failure");

    assert!(store.worker_gone());
}

#[test]
fn a_worker_that_panicked_is_gone() {
    let tmp = tempfile::tempdir().unwrap();
    // The thread panics before it runs the work; unwinding drops the work and with it the worker's channel ends, as
    // a panic in the middle of a command does.
    let store = Store::start_with(
        Database::open_in(tmp.path()).unwrap(),
        || {},
        |work| {
            std::thread::Builder::new().spawn(move || {
                let _work = work;
                panic!("the worker panics");
            })
        },
    );

    assert!(gone_within_deadline(&store));
}

#[test]
fn a_running_worker_is_not_gone() {
    let tmp = tempfile::tempdir().unwrap();
    let (store, signals) = start(Database::open_in(tmp.path()).unwrap());
    events(&store, &signals, START);

    assert!(!store.worker_gone());
    assert!(store.send(StoreCommand::Delete(id(1))), "queued");
    events(&store, &signals, 3);
    assert!(!store.worker_gone());
}

#[test]
fn a_command_for_a_worker_that_is_gone_is_not_queued_and_says_so() {
    let tmp = tempfile::tempdir().unwrap();
    let store = Store::start_with(
        Database::open_in(tmp.path()).unwrap(),
        || {},
        |_| Err(io::Error::other("no threads left")),
    );

    assert!(!store.send(StoreCommand::Delete(id(1))));

    assert!(store.worker_gone());
}

#[test]
fn a_fake_store_is_gone_when_its_worker_is_dropped() {
    let (store, worker) = Store::fake();
    store.try_events();
    assert!(!store.worker_gone());

    drop(worker);

    store.try_events();
    assert!(store.worker_gone());
}
