//! The structure of the schema a new database gets: its tables, indexes, references and the rows it starts with. The
//! rules of the columns are in `schema_rule_tests`.

use rstest::rstest;
use rusqlite::types::Value;

use super::schema_rule_tests::{rows, text};
use super::{MIGRATIONS, current_version, known_version};
use crate::Database;

/// The names of the file's tables or indexes, the ones SQLite makes itself left out.
fn names(conn: &rusqlite::Connection, kind: &str) -> Vec<String> {
    conn.prepare("SELECT name FROM sqlite_master WHERE type = ?1 AND name NOT LIKE 'sqlite_%' ORDER BY name")
        .unwrap()
        .query_map([kind], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn a_new_database_is_at_the_version_of_the_one_migration_and_has_exactly_these_tables() {
    let tmp = tempfile::tempdir().unwrap();

    let db = Database::open_in(tmp.path()).unwrap();

    // A tripwire: the first migration after release 1.0 updates this test.
    assert_eq!(MIGRATIONS.len(), 1);
    assert_eq!(
        current_version(db.connection(), db.path()).unwrap(),
        known_version(MIGRATIONS)
    );
    assert_eq!(
        names(db.connection(), "table"),
        [
            "bookings",
            "calendar_entries",
            "customers",
            "entry_types",
            "planning",
            "studios"
        ]
    );
}

#[test]
fn the_tables_have_their_indexes() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Database::open_in(tmp.path()).unwrap();

    assert_eq!(
        names(db.connection(), "index"),
        [
            "bookings_by_customer",
            "bookings_by_day",
            "entries_by_booking",
            "entries_by_customer",
            "entries_by_start",
            "entries_by_studio",
            "entries_by_type"
        ]
    );
}

#[test]
fn every_table_but_planning_is_without_rowid() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Database::open_in(tmp.path()).unwrap();

    let table = |name: &str, wr: i64| vec![text(name), Value::Integer(wr)];
    assert_eq!(
        rows(
            db.connection(),
            "SELECT name, wr FROM pragma_table_list WHERE schema = 'main' AND name NOT LIKE 'sqlite_%' ORDER BY name"
        ),
        Ok(vec![
            table("bookings", 1),
            table("calendar_entries", 1),
            table("customers", 1),
            table("entry_types", 1),
            table("planning", 0),
            table("studios", 1),
        ])
    );
}

#[test]
fn the_bookings_table_has_the_paid_column_last_and_its_indexes() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Database::open_in(tmp.path()).unwrap();

    let column = |name: &str| vec![text(name)];
    let columns = [
        "id",
        "customer_id",
        "day",
        "people",
        "title",
        "note",
        "status",
        "archived_at",
        "paid",
    ]
    .map(column);
    assert_eq!(
        rows(
            db.connection(),
            "SELECT name FROM pragma_table_info('bookings') ORDER BY cid"
        ),
        Ok(columns.to_vec())
    );
    assert_eq!(
        rows(
            db.connection(),
            "SELECT name FROM sqlite_master WHERE type = 'index' AND tbl_name = 'bookings' AND sql IS NOT NULL
                ORDER BY name"
        ),
        Ok(vec![column("bookings_by_customer"), column("bookings_by_day")])
    );
}

#[rstest]
#[case::bookings("bookings", &["customer_id -> customers"])]
#[case::entries(
    "calendar_entries",
    &["booking_id -> bookings", "customer_id -> customers", "studio_id -> studios", "type_id -> entry_types"]
)]
// A migration that rebuilds a referenced table drops it while foreign keys are on: ON DELETE CASCADE would delete every
// row that names it, SET NULL unlink them (the rebuild rule of `MIGRATIONS`). Plain references are only checked.
fn references_have_no_actions(#[case] table: &str, #[case] expected: &[&str]) {
    let tmp = tempfile::tempdir().unwrap();
    let db = Database::open_in(tmp.path()).unwrap();

    let references = rows(
        db.connection(),
        &format!(
            "SELECT \"from\" || ' -> ' || \"table\", \"to\", on_update, on_delete
                FROM pragma_foreign_key_list('{table}') ORDER BY \"from\""
        ),
    );

    let expected: Vec<Vec<Value>> = expected
        .iter()
        .map(|reference| vec![text(reference), text("id"), text("NO ACTION"), text("NO ACTION")])
        .collect();
    assert_eq!(references, Ok(expected));
}

#[test]
fn planning_holds_one_row_with_one_person_working() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Database::open_in(tmp.path()).unwrap();

    assert_eq!(
        rows(db.connection(), "SELECT * FROM planning"),
        Ok(vec![vec![Value::Integer(1), Value::Integer(1)]])
    );
}
