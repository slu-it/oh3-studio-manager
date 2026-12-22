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
fn a_new_database_is_at_the_version_of_the_four_migrations_and_has_exactly_these_tables() {
    let tmp = tempfile::tempdir().unwrap();

    let db = Database::open_in(tmp.path()).unwrap();

    // A tripwire: each new migration updates this test (released ones are never edited, ADR 0019).
    assert_eq!(MIGRATIONS.len(), 4);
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
fn planning_holds_one_row_with_one_person_working_a_break_of_half_an_hour_and_no_rest_day() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Database::open_in(tmp.path()).unwrap();

    assert_eq!(
        rows(db.connection(), "SELECT * FROM planning"),
        Ok(vec![[1, 1, 30, 0].map(Value::Integer).to_vec()])
    );
}

/// Every row of every table but `planning`, in a fixed order: what the second and the fourth migration, which only add
/// a column to `planning`, must leave as they are. (The third changes `entry_types`: `KEPT_BY_THE_THIRD`.)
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

    migrate(&mut conn, &path, &MIGRATIONS[..2]).unwrap();

    assert_eq!(current_version(&conn, &path).unwrap(), 2);
    assert_eq!(
        rows(&conn, "SELECT id, people_working, break_minutes FROM planning"),
        Ok(vec![vec![Value::Integer(1), Value::Integer(3), Value::Integer(30)]])
    );
    assert_eq!(UNCHANGED.map(|sql| rows(&conn, sql)), before);
}

#[test]
fn a_new_database_has_the_seed_types_as_binding_needing_somebody_free_or_marking() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Database::open_in(tmp.path()).unwrap();

    let column = |name: &str| vec![text(name)];
    assert_eq!(
        rows(
            db.connection(),
            "SELECT name FROM pragma_table_info('entry_types') ORDER BY cid"
        ),
        Ok(["id", "name", "position", "pattern", "staffing"].map(column).to_vec())
    );
    let seed = |name: &str, role: &str| vec![text(name), text(role)];
    assert_eq!(
        rows(
            db.connection(),
            "SELECT name, staffing FROM entry_types ORDER BY position"
        ),
        Ok(vec![
            seed("Fotoshooting", "binds"),
            seed("Mietstudio", "free"),
            seed("All-You-Can-Shoot", "free"),
            seed("Blockiert", "marker"),
            seed("Event", "free"),
        ])
    );
}

/// The rows the third migration must leave as they are: every table's but the entry types' roles, in a fixed order.
const KEPT_BY_THE_THIRD: [&str; 6] = [
    "SELECT * FROM studios ORDER BY id",
    "SELECT id, name, position, pattern FROM entry_types ORDER BY id",
    "SELECT * FROM customers ORDER BY id",
    "SELECT * FROM bookings ORDER BY id",
    "SELECT * FROM calendar_entries ORDER BY id",
    KEPT_PLANNING,
];

/// The planning columns that no migration after the third changes: the fourth adds one beside them.
const KEPT_PLANNING: &str = "SELECT id, people_working, break_minutes FROM planning";

/// Two people working, a studio, a customer with a booking, a type of the user that binds ("Eigener") and one that does
/// not ("Anderer"), and an entry of each type (the first type's in the booking): a file the studio may hold.
const USER_ROWS: &str = "UPDATE planning SET people_working = 2;
    INSERT INTO studios (id, name, position) VALUES (x'00000000000000000000000000000007', 'A', 0);
    INSERT INTO customers (id, name) VALUES (x'00000000000000000000000000000008', 'Anna');
    INSERT INTO bookings (id, customer_id, day, status)
        VALUES (x'00000000000000000000000000000009', x'00000000000000000000000000000008', '2026-12-20', 'confirmed');
    INSERT INTO entry_types (id, name, position, pattern, needs_person) VALUES
        (x'00000000000000000000000000000020', 'Eigener', 5, 'dots', 1),
        (x'00000000000000000000000000000021', 'Anderer', 6, 'stripes', 0);
    INSERT INTO calendar_entries (id, studio_id, type_id, starts_at, ends_at, title, booking_id)
        SELECT id, x'00000000000000000000000000000007', id, 1798000000 + position * 3600,
            1798000000 + position * 3600 + 1800, name, CASE position WHEN 0
            THEN x'00000000000000000000000000000009' END
        FROM entry_types;";

// The live file of release 1.0 goes from version 1 to 4 in one opening: it gets the break, the roles and no rest day,
// and keeps its people working and every other row.
#[test]
fn a_file_of_the_first_version_gets_the_break_and_a_role_per_type_and_keeps_its_rows() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join(DATABASE_FILE_NAME);
    let mut conn = rusqlite::Connection::open(&path).unwrap();
    migrate(&mut conn, &path, &MIGRATIONS[..1]).unwrap();
    conn.execute_batch(USER_ROWS).unwrap();
    let kept = &KEPT_BY_THE_THIRD[..5];
    let before: Vec<_> = kept.iter().map(|sql| rows(&conn, sql)).collect();
    drop(conn);

    let db = Database::open_in(tmp.path()).unwrap();

    assert_eq!(current_version(db.connection(), db.path()).unwrap(), 4);
    assert_eq!(
        rows(
            db.connection(),
            "SELECT id, people_working, break_minutes, rest_days FROM planning"
        ),
        Ok(vec![[1, 2, 30, 0].map(Value::Integer).to_vec()])
    );
    let kind = |name: &str, role: &str| vec![text(name), text(role)];
    assert_eq!(
        rows(
            db.connection(),
            "SELECT name, staffing FROM entry_types ORDER BY position"
        ),
        Ok(vec![
            kind("Fotoshooting", "binds"),
            kind("Mietstudio", "free"),
            kind("All-You-Can-Shoot", "free"),
            kind("Blockiert", "marker"),
            kind("Event", "free"),
            kind("Eigener", "binds"),
            kind("Anderer", "free"),
        ])
    );
    let after: Vec<_> = kept.iter().map(|sql| rows(db.connection(), sql)).collect();
    assert_eq!(after, before);
    assert_eq!(rows(db.connection(), "PRAGMA foreign_key_check"), Ok(vec![]));
}

// A file of the second version: Fotoshooting binds, Blockiert renamed (binding or not), a type of the user that binds
// and one that does not, an entry of each type (one of a booking) and two people working.
#[rstest]
#[case::blocked_marks(0, "marker")]
#[case::blocked_binds(1, "binds")]
fn a_file_of_the_second_version_gets_a_role_per_type_and_keeps_its_rows(#[case] blocked: i64, #[case] role: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join(DATABASE_FILE_NAME);
    let mut conn = rusqlite::Connection::open(&path).unwrap();
    migrate(&mut conn, &path, &MIGRATIONS[..2]).unwrap();
    conn.execute_batch(USER_ROWS).unwrap();
    conn.execute_batch("UPDATE entry_types SET name = 'Gesperrt' WHERE id = X'01a26cb3000070008000000000000004';")
        .unwrap();
    conn.execute(
        "UPDATE entry_types SET needs_person = ?1 WHERE id = X'01a26cb3000070008000000000000004'",
        [blocked],
    )
    .unwrap();
    let before = KEPT_BY_THE_THIRD.map(|sql| rows(&conn, sql));
    drop(conn);

    let db = Database::open_in(tmp.path()).unwrap();

    assert_eq!(current_version(db.connection(), db.path()).unwrap(), 4);
    let kind = |name: &str, role: &str| vec![text(name), text(role)];
    assert_eq!(
        rows(
            db.connection(),
            "SELECT name, staffing FROM entry_types ORDER BY position"
        ),
        Ok(vec![
            kind("Fotoshooting", "binds"),
            kind("Mietstudio", "free"),
            kind("All-You-Can-Shoot", "free"),
            kind("Gesperrt", role),
            kind("Event", "free"),
            kind("Eigener", "binds"),
            kind("Anderer", "free"),
        ])
    );
    assert_eq!(KEPT_BY_THE_THIRD.map(|sql| rows(db.connection(), sql)), before);
    assert_eq!(rows(db.connection(), "PRAGMA foreign_key_check"), Ok(vec![]));
}

// The rows go in at version 2, which they are written for (`needs_person`), and on to a file of the third version.
#[test]
fn a_file_of_the_third_version_gets_no_rest_day_and_keeps_its_rows() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join(DATABASE_FILE_NAME);
    let mut conn = rusqlite::Connection::open(&path).unwrap();
    migrate(&mut conn, &path, &MIGRATIONS[..2]).unwrap();
    conn.execute_batch(USER_ROWS).unwrap();
    conn.execute_batch("UPDATE planning SET break_minutes = 45;").unwrap();
    migrate(&mut conn, &path, &MIGRATIONS[..3]).unwrap();
    assert_eq!(current_version(&conn, &path).unwrap(), 3);
    let before = UNCHANGED.map(|sql| rows(&conn, sql).unwrap());
    // Studio, types (five seeds and two), customer, booking and an entry per type.
    assert_eq!(before.each_ref().map(Vec::len), [1, 7, 1, 1, 7]);
    assert_eq!(
        rows(&conn, "SELECT * FROM planning"),
        Ok(vec![[1, 2, 45].map(Value::Integer).to_vec()])
    );
    drop(conn);

    let db = Database::open_in(tmp.path()).unwrap();

    assert_eq!(current_version(db.connection(), db.path()).unwrap(), 4);
    assert_eq!(
        rows(db.connection(), "SELECT * FROM planning"),
        Ok(vec![[1, 2, 45, 0].map(Value::Integer).to_vec()])
    );
    assert_eq!(UNCHANGED.map(|sql| rows(db.connection(), sql).unwrap()), before);
    assert_eq!(rows(db.connection(), "PRAGMA foreign_key_check"), Ok(vec![]));
}
