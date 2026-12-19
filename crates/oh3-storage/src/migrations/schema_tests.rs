//! The structure of the schema a new database gets: its tables, indexes, references and the rows it starts with. The
//! rules of the columns are in `schema_rule_tests`.

use rstest::rstest;
use rusqlite::types::Value;

use super::schema_rule_tests::{rows, text};
use super::{MIGRATIONS, current_version, known_version, migrate};
use crate::{DATABASE_FILE_NAME, Database};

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
fn a_new_database_is_at_the_version_of_the_two_migrations_and_has_exactly_these_tables() {
    let tmp = tempfile::tempdir().unwrap();

    let db = Database::open_in(tmp.path()).unwrap();

    // A tripwire: each new migration updates this test (released ones are never edited, ADR 0019).
    assert_eq!(MIGRATIONS.len(), 2);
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
fn planning_holds_one_row_with_one_person_working_and_a_break_of_half_an_hour() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Database::open_in(tmp.path()).unwrap();

    assert_eq!(
        rows(db.connection(), "SELECT * FROM planning"),
        Ok(vec![vec![Value::Integer(1), Value::Integer(1), Value::Integer(30)]])
    );
}

/// The rows of every table but `planning`, whose rows the second migration changes, in a fixed order.
const UNCHANGED: [&str; 5] = [
    "SELECT * FROM studios ORDER BY id",
    "SELECT * FROM entry_types ORDER BY id",
    "SELECT * FROM customers ORDER BY id",
    "SELECT * FROM bookings ORDER BY id",
    "SELECT * FROM calendar_entries ORDER BY id",
];

// The file of release 1.0: the baseline only, with three people working, a studio and an entry type of the user.
#[test]
fn a_file_of_the_first_version_gets_a_break_of_half_an_hour_and_keeps_its_rows() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join(DATABASE_FILE_NAME);
    let mut conn = rusqlite::Connection::open(&path).unwrap();
    migrate(&mut conn, &path, &MIGRATIONS[..1]).unwrap();
    conn.execute_batch(
        "UPDATE planning SET people_working = 3;
        INSERT INTO studios (id, name, position) VALUES (x'00000000000000000000000000000007', 'A', 0);
        INSERT INTO entry_types (id, name, position, needs_person)
            VALUES (x'00000000000000000000000000000020', 'Eigener', 5, 1);",
    )
    .unwrap();
    let before = UNCHANGED.map(|sql| rows(&conn, sql));
    drop(conn);

    let db = Database::open_in(tmp.path()).unwrap();

    assert_eq!(current_version(db.connection(), db.path()).unwrap(), 2);
    assert_eq!(
        rows(
            db.connection(),
            "SELECT id, people_working, break_minutes FROM planning"
        ),
        Ok(vec![vec![Value::Integer(1), Value::Integer(3), Value::Integer(30)]])
    );
    assert_eq!(UNCHANGED.map(|sql| rows(db.connection(), sql)), before);
}
