//! Store tests for the number of people working, with a real database.

use super::tests::{START, answers, events, raw, start};
use super::*;

/// Starts the worker on a new database in `tmp` and drains the start events.
fn started(tmp: &tempfile::TempDir) -> (Store, std::sync::mpsc::Receiver<()>) {
    let (store, signals) = start(Database::open_in(tmp.path()).unwrap());
    events(&store, &signals, START);
    (store, signals)
}

fn people(n: u8) -> PeopleWorking {
    PeopleWorking::new(n).unwrap()
}

#[test]
fn setting_the_people_working_stores_the_number_and_sends_it() {
    let tmp = tempfile::tempdir().unwrap();
    let (store, signals) = started(&tmp);

    let received = answers(&store, &signals, StoreCommand::SetPeopleWorking(people(9)));

    assert_eq!(received, [StoreEvent::PeopleWorking(people(9))]);
}

#[test]
fn a_failed_set_sends_the_failure_then_the_number_stored() {
    let tmp = tempfile::tempdir().unwrap();
    let (store, signals) = started(&tmp);
    // A change the app never makes: every update of the row fails, while reading it still works.
    raw(&tmp)
        .execute_batch("CREATE TRIGGER refuse BEFORE UPDATE ON planning BEGIN SELECT RAISE(ABORT, 'refused'); END;")
        .unwrap();

    let received = answers(&store, &signals, StoreCommand::SetPeopleWorking(people(4)));

    let failure = Failure::new(FailureKind::Save, "database query failed: refused");
    assert_eq!(
        received,
        [StoreEvent::Failed(failure), StoreEvent::PeopleWorking(people(1))]
    );
}

#[test]
fn a_number_that_cannot_be_read_at_start_is_a_load_failure_in_its_place() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Database::open_in(tmp.path()).unwrap();
    raw(&tmp).execute("DELETE FROM planning", []).unwrap();

    let (store, signals) = start(db);

    let received = super::tests::until_now(&store, &signals);
    let failure = Failure::new(FailureKind::Load, StorageError::PlanningMissing);
    assert_eq!(received.len(), START, "{received:?}");
    assert_eq!(received.last(), Some(&StoreEvent::Failed(failure)));
}
