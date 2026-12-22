//! Tests of the `planning` table's `Database` methods.

use oh3_core::{BreakLength, PeopleWorking, Planning};
use rstest::rstest;

use crate::StorageError;
use crate::test_support::open;

fn people(n: u8) -> PeopleWorking {
    PeopleWorking::new(n).unwrap()
}

fn minutes(n: u8) -> BreakLength {
    BreakLength::new(n).unwrap()
}

#[test]
fn a_new_database_plans_one_person_working_and_a_break_of_half_an_hour() {
    let tmp = tempfile::tempdir().unwrap();

    let read = open(&tmp).planning();

    let planned = Planning {
        people: people(1),
        break_length: minutes(30),
        ..Planning::default()
    };
    assert!(matches!(read, Ok(planning) if planning == planned), "{read:?}");
}

// From the one of a new database to the most, then to two and back to the fewest: each step stores the number.
#[test]
fn the_number_set_is_read_back_and_survives_reopening() {
    let tmp = tempfile::tempdir().unwrap();

    let mut read = Vec::new();
    for n in [9, 2, 1] {
        open(&tmp).set_people_working(people(n)).unwrap();
        read.push(
            open(&tmp)
                .planning()
                .map(|planning| planning.people.get())
                .map_err(|err| err.to_string()),
        );
    }

    assert_eq!(read, [Ok(9), Ok(2), Ok(1)]);
}

// From the default to the longest, then to five minutes: each step stores the break and keeps the people working.
#[test]
fn the_break_set_is_read_back_beside_the_people_working_and_survives_reopening() {
    let tmp = tempfile::tempdir().unwrap();
    open(&tmp).set_people_working(people(3)).unwrap();

    let mut read = Vec::new();
    for n in [60, 5] {
        open(&tmp).set_break_length(minutes(n)).unwrap();
        read.push(
            open(&tmp)
                .planning()
                .map(|planning| (planning.people.get(), planning.break_length.minutes()))
                .map_err(|err| err.to_string()),
        );
    }

    assert_eq!(read, [Ok((3, 60)), Ok((3, 5))]);
}

#[test]
fn without_its_row_the_planning_can_be_neither_read_nor_set_and_no_row_is_added() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    db.connection().execute("DELETE FROM planning", []).unwrap();

    let read = db.planning();
    let set = db.set_people_working(people(3));
    let set_break = db.set_break_length(minutes(45));

    assert!(matches!(read, Err(StorageError::PlanningMissing)), "{read:?}");
    assert!(matches!(set, Err(StorageError::PlanningMissing)), "{set:?}");
    assert!(matches!(set_break, Err(StorageError::PlanningMissing)), "{set_break:?}");
    let rows: i64 = db
        .connection()
        .query_row("SELECT count(*) FROM planning", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rows, 0);
}

// Only a file changed outside the app can hold these: the table's CHECK refuses them.
#[rstest]
#[case::nobody(0)]
#[case::ten(10)]
#[case::more_than_a_byte(257)]
#[case::negative(-1)]
fn a_stored_number_outside_one_to_nine_is_an_error_naming_it(#[case] stored: i64) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    db.connection()
        .execute_batch("PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    db.connection()
        .execute("UPDATE planning SET people_working = ?1", [stored])
        .unwrap();

    let read = db.planning();

    assert!(
        matches!(read, Err(StorageError::InvalidPeopleWorking { stored: found }) if found == stored),
        "{read:?}"
    );
}

// Only a file changed outside the app can hold these: the table's CHECK refuses them.
#[rstest]
#[case::nothing(0)]
#[case::seven(7)]
#[case::sixty_five(65)]
#[case::more_than_a_byte(261)]
#[case::negative(-5)]
fn a_stored_break_outside_five_to_sixty_in_steps_of_five_is_an_error_naming_it(#[case] stored: i64) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    db.connection()
        .execute_batch("PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    db.connection()
        .execute("UPDATE planning SET break_minutes = ?1", [stored])
        .unwrap();

    let read = db.planning();

    assert!(
        matches!(read, Err(StorageError::InvalidBreakLength { stored: found }) if found == stored),
        "{read:?}"
    );
}
