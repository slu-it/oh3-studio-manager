//! Tests of the `planning` table's `Database` methods.

use jiff::civil::Weekday;
use oh3_core::{BreakLength, PeopleWorking, Planning, RestDays};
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
fn a_new_database_plans_one_person_working_a_break_of_half_an_hour_and_no_rest_day() {
    let tmp = tempfile::tempdir().unwrap();

    let read = open(&tmp).planning();

    let planned = Planning {
        people: people(1),
        break_length: minutes(30),
        rest_days: RestDays::NONE,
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

// Each step changes one weekday and keeps the others, the people working and the break: Monday, then Sunday beside it,
// Sunday again, Monday off, Wednesday beside Sunday, and a day off that was not on.
#[test]
fn a_rest_day_set_changes_only_that_weekday_and_survives_reopening() {
    use Weekday::{Friday, Monday, Sunday, Wednesday};
    let tmp = tempfile::tempdir().unwrap();
    open(&tmp).set_people_working(people(3)).unwrap();
    open(&tmp).set_break_length(minutes(45)).unwrap();

    let mut read = Vec::new();
    for (day, rest) in [
        (Monday, true),
        (Sunday, true),
        (Sunday, true),
        (Monday, false),
        (Wednesday, true),
        (Friday, false),
    ] {
        open(&tmp).set_rest_day(day, rest).unwrap();
        read.push(open(&tmp).planning().map_err(|err| err.to_string()));
    }

    let planned = |days: &[Weekday]| {
        Ok(Planning {
            people: people(3),
            break_length: minutes(45),
            rest_days: days.iter().fold(RestDays::NONE, |set, day| set.with(*day, true)),
        })
    };
    assert_eq!(
        read,
        [
            planned(&[Monday]),
            planned(&[Monday, Sunday]),
            planned(&[Monday, Sunday]),
            planned(&[Sunday]),
            planned(&[Wednesday, Sunday]),
            planned(&[Wednesday, Sunday]),
        ]
    );
}

#[test]
fn without_its_row_the_planning_can_be_neither_read_nor_set_and_no_row_is_added() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    db.connection().execute("DELETE FROM planning", []).unwrap();

    let read = db.planning();
    let set = db.set_people_working(people(3));
    let set_break = db.set_break_length(minutes(45));
    let set_rest_day = db.set_rest_day(Weekday::Monday, true);
    let clear_rest_day = db.set_rest_day(Weekday::Monday, false);

    assert!(matches!(read, Err(StorageError::PlanningMissing)), "{read:?}");
    assert!(matches!(set, Err(StorageError::PlanningMissing)), "{set:?}");
    assert!(matches!(set_break, Err(StorageError::PlanningMissing)), "{set_break:?}");
    assert!(
        matches!(set_rest_day, Err(StorageError::PlanningMissing)),
        "{set_rest_day:?}"
    );
    assert!(
        matches!(clear_rest_day, Err(StorageError::PlanningMissing)),
        "{clear_rest_day:?}"
    );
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

// Only a file changed outside the app can hold these: the table's CHECK refuses them.
#[rstest]
#[case::a_bit_past_sunday(128)]
#[case::negative(-1)]
#[case::more_than_a_byte(256)]
fn stored_rest_days_that_are_no_set_of_weekdays_are_an_error_naming_them(#[case] stored: i64) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    db.connection()
        .execute_batch("PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    db.connection()
        .execute("UPDATE planning SET rest_days = ?1", [stored])
        .unwrap();

    let read = db.planning();

    assert!(
        matches!(read, Err(StorageError::InvalidRestDays { stored: found }) if found == stored),
        "{read:?}"
    );
}
