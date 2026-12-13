//! Tests of the `bookings` table: its schema and the `Database` booking methods.

use oh3_core::{BookingId, BookingTypeId, StudioColor, StudioId, StudioName};
use rstest::rstest;
use rusqlite::types::Value;

use crate::Database;

fn open(dir: &tempfile::TempDir) -> Database {
    Database::open_in(dir.path()).unwrap()
}

fn add_studio(db: &Database, text: &str) -> StudioId {
    db.add_studio(&StudioName::parse(text).unwrap(), StudioColor::Blue)
        .unwrap()
        .id
}

/// 2026-03-30 10:00 Berlin (08:00 UTC) in Unix seconds.
const TEN_O_CLOCK: i64 = 1_774_857_600;

/// Inserts a booking row past the app: valid values for every column except the ones `changes` gives.
fn insert_raw(db: &Database, studio: StudioId, changes: &[(&str, Value)]) -> rusqlite::Result<usize> {
    let mut columns: Vec<(&str, Value)> = vec![
        ("id", Value::Blob(BookingId::new().0.as_bytes().to_vec())),
        ("studio_id", Value::Blob(studio.0.as_bytes().to_vec())),
        ("type_id", Value::Null),
        ("starts_at", Value::Integer(TEN_O_CLOCK)),
        ("ends_at", Value::Integer(TEN_O_CLOCK + 3600)),
        ("people", Value::Null),
    ];
    for (name, value) in changes {
        if let Some(column) = columns.iter_mut().find(|(column, _)| column == name) {
            column.1 = value.clone();
        }
    }
    let names: Vec<&str> = columns.iter().map(|(name, _)| *name).collect();
    let marks = vec!["?"; columns.len()].join(", ");
    db.connection().execute(
        &format!("INSERT INTO bookings ({}) VALUES ({marks})", names.join(", ")),
        rusqlite::params_from_iter(columns.into_iter().map(|(_, value)| value)),
    )
}

// A table-rebuild migration drops `studios` or `booking_types` while foreign keys are on: ON DELETE CASCADE would
// delete every booking, SET NULL untype them (ADR 0012). Plain references are only checked.
#[test]
fn the_references_of_bookings_have_no_actions() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);

    let mut stmt = db
        .connection()
        .prepare(
            "SELECT \"table\", \"from\", \"to\", on_update, on_delete FROM pragma_foreign_key_list('bookings')
             ORDER BY \"from\"",
        )
        .unwrap();
    let references: Vec<(String, String, String, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();

    let no_action = |table: &str, from: &str| {
        (
            table.to_owned(),
            from.to_owned(),
            "id".to_owned(),
            "NO ACTION".to_owned(),
            "NO ACTION".to_owned(),
        )
    };
    assert_eq!(
        references,
        [no_action("studios", "studio_id"), no_action("booking_types", "type_id")]
    );
}

#[rstest]
#[case::one_hour(3600)]
#[case::the_longest_day(25 * 3600)]
fn a_row_with_valid_values_is_accepted(#[case] seconds: i64) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");

    let inserted = insert_raw(&db, studio, &[("ends_at", Value::Integer(TEN_O_CLOCK + seconds))]);

    assert_eq!(inserted.map_err(|err| err.to_string()), Ok(1));
}

#[rstest]
#[case::unknown_studio("studio_id", StudioId::new().0.as_bytes().to_vec())]
#[case::unknown_type("type_id", BookingTypeId::new().0.as_bytes().to_vec())]
fn the_table_refuses_references_to_unknown_rows(#[case] column: &str, #[case] unknown: Vec<u8>) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");

    let result = insert_raw(&db, studio, &[(column, Value::Blob(unknown))]);

    assert!(
        matches!(&result, Err(err) if err.to_string().contains("FOREIGN KEY constraint failed")),
        "{result:?}"
    );
}

#[rstest]
#[case::id_of_15_bytes("id", Value::Blob(vec![7; 15]))]
#[case::id_text_of_16_chars("id", Value::Text("0123456789abcdef".to_owned()))]
#[case::end_equal_to_start("ends_at", Value::Integer(TEN_O_CLOCK))]
#[case::end_before_start("ends_at", Value::Integer(TEN_O_CLOCK - 1))]
// A booking lies within one Berlin day (ADR 0013), at most 25 hours on the fall-back day.
#[case::longer_than_25_hours("ends_at", Value::Integer(TEN_O_CLOCK + 25 * 3600 + 1))]
#[case::text_start("starts_at", Value::Text("2026-03-30 10:00".to_owned()))]
#[case::text_end("ends_at", Value::Text("2026-03-30 11:00".to_owned()))]
#[case::real_start("starts_at", Value::Real(1.5))]
#[case::no_people("people", Value::Integer(0))]
#[case::too_many_people("people", Value::Integer(1000))]
#[case::people_as_word("people", Value::Text("drei".to_owned()))]
#[case::people_as_fraction("people", Value::Real(2.5))]
fn the_table_refuses_values_outside_the_rules(#[case] column: &str, #[case] value: Value) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");

    let result = insert_raw(&db, studio, &[(column, value)]);

    assert!(
        matches!(&result, Err(err) if err.to_string().contains("CHECK constraint failed")),
        "{result:?}"
    );
}

// The column's INTEGER affinity turns a text that is a whole number into an integer before the CHECK runs, so a
// digit text is stored as the number, never as text.
#[test]
fn people_given_as_a_digit_text_are_stored_as_an_integer() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let inserted = insert_raw(&db, studio, &[("people", Value::Text("3".to_owned()))]);

    let stored: rusqlite::Result<(String, i64)> =
        db.connection()
            .query_row("SELECT typeof(people), people FROM bookings", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            });

    assert!(inserted.is_ok(), "{inserted:?}");
    assert_eq!(stored.map_err(|err| err.to_string()), Ok(("integer".to_owned(), 3)));
}
