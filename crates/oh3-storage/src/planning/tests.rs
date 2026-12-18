//! Tests of the `planning` table's `Database` methods.

use oh3_core::PeopleWorking;
use rstest::rstest;

use crate::StorageError;
use crate::test_support::open;

fn people(n: u8) -> PeopleWorking {
    PeopleWorking::new(n).unwrap()
}

#[test]
fn a_new_database_has_one_person_working() {
    let tmp = tempfile::tempdir().unwrap();

    let read = open(&tmp).people_working();

    assert!(matches!(read, Ok(n) if n == people(1)), "{read:?}");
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
                .people_working()
                .map(PeopleWorking::get)
                .map_err(|err| err.to_string()),
        );
    }

    assert_eq!(read, [Ok(9), Ok(2), Ok(1)]);
}

#[test]
fn without_its_row_the_number_can_be_neither_read_nor_set_and_no_row_is_added() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    db.connection().execute("DELETE FROM planning", []).unwrap();

    let read = db.people_working();
    let set = db.set_people_working(people(3));

    assert!(matches!(read, Err(StorageError::PlanningMissing)), "{read:?}");
    assert!(matches!(set, Err(StorageError::PlanningMissing)), "{set:?}");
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

    let read = db.people_working();

    assert!(
        matches!(read, Err(StorageError::InvalidPeopleWorking { stored: found }) if found == stored),
        "{read:?}"
    );
}
