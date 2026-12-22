//! Store tests for the planning settings (people working, break, rest days), with a real database.

use oh3_core::RestDays;
use rstest::rstest;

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

/// `n` people working and a break of `minutes`.
fn planning(n: u8, minutes: u8) -> Planning {
    Planning {
        people: people(n),
        break_length: BreakLength::new(minutes).unwrap(),
        ..Planning::default()
    }
}

#[test]
fn setting_the_people_working_stores_the_number_and_sends_it() {
    let tmp = tempfile::tempdir().unwrap();
    let (store, signals) = started(&tmp);

    let received = answers(&store, &signals, StoreCommand::SetPeopleWorking(people(9)));

    assert_eq!(received, [StoreEvent::Planning(planning(9, 30))]);
}

#[test]
fn setting_the_break_stores_it_and_sends_the_planning() {
    let tmp = tempfile::tempdir().unwrap();
    let (store, signals) = started(&tmp);

    let received = answers(&store, &signals, StoreCommand::SetBreakLength(BreakLength::MAX));

    assert_eq!(received, [StoreEvent::Planning(planning(1, 60))]);
    assert_eq!(
        Database::open_in(tmp.path())
            .unwrap()
            .planning()
            .map_err(|err| err.to_string()),
        Ok(planning(1, 60))
    );
}

/// Two people working and a break of 45 minutes, none of them the default, with `days` as the rest days.
fn resting_on(days: &[Weekday]) -> Planning {
    Planning {
        rest_days: days.iter().fold(RestDays::NONE, |set, day| set.with(*day, true)),
        ..planning(2, 45)
    }
}

/// [`started`] on a database that holds [`resting_on`] `days`.
fn started_resting_on(tmp: &tempfile::TempDir, days: &[Weekday]) -> (Store, std::sync::mpsc::Receiver<()>) {
    let db = Database::open_in(tmp.path()).unwrap();
    let before = resting_on(days);
    db.set_people_working(before.people).unwrap();
    db.set_break_length(before.break_length).unwrap();
    for day in days {
        db.set_rest_day(*day, true).unwrap();
    }
    drop(db);
    started(tmp)
}

#[rstest]
#[case::on(Weekday::Sunday, true, &[Weekday::Monday, Weekday::Wednesday, Weekday::Sunday])]
#[case::off(Weekday::Monday, false, &[Weekday::Wednesday])]
fn setting_a_rest_day_stores_that_day_and_sends_the_planning_once(
    #[case] day: Weekday,
    #[case] rest: bool,
    #[case] expected: &[Weekday],
) {
    let tmp = tempfile::tempdir().unwrap();
    let (store, signals) = started_resting_on(&tmp, &[Weekday::Monday, Weekday::Wednesday]);

    let received = answers(&store, &signals, StoreCommand::SetRestDay { day, rest });

    assert_eq!(received, [StoreEvent::Planning(resting_on(expected))]);
    assert_eq!(
        Database::open_in(tmp.path())
            .unwrap()
            .planning()
            .map_err(|err| err.to_string()),
        Ok(resting_on(expected))
    );
}

#[test]
fn two_rest_days_set_without_waiting_for_an_answer_are_both_stored() {
    let tmp = tempfile::tempdir().unwrap();
    let (store, signals) = started_resting_on(&tmp, &[]);

    for day in [Weekday::Monday, Weekday::Sunday] {
        store.send(StoreCommand::SetRestDay { day, rest: true });
    }

    let received = super::tests::until_now(&store, &signals);
    assert_eq!(
        received,
        [
            StoreEvent::Planning(resting_on(&[Weekday::Monday])),
            StoreEvent::Planning(resting_on(&[Weekday::Monday, Weekday::Sunday])),
        ]
    );
}

#[rstest]
#[case::people_working(StoreCommand::SetPeopleWorking(people(4)))]
#[case::rest_day(StoreCommand::SetRestDay { day: Weekday::Monday, rest: true })]
fn a_failed_set_sends_the_failure_then_the_planning_stored(#[case] command: StoreCommand) {
    let tmp = tempfile::tempdir().unwrap();
    let (store, signals) = started(&tmp);
    // A change the app never makes: every update of the row fails, while reading it still works.
    raw(&tmp)
        .execute_batch("CREATE TRIGGER refuse BEFORE UPDATE ON planning BEGIN SELECT RAISE(ABORT, 'refused'); END;")
        .unwrap();

    let received = answers(&store, &signals, command);

    let failure = Failure::new(FailureKind::Save, "database query failed: refused");
    assert_eq!(
        received,
        [StoreEvent::Failed(failure), StoreEvent::Planning(planning(1, 30))]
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
