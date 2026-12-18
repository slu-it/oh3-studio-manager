//! Migration 4: a file of version 3 keeps its studios, types and entries, and the new tables refuse broken rows.

use oh3_core::{BookingStatus, SEED_ENTRY_TYPES};
use rstest::rstest;
use rusqlite::types::Value;
use rusqlite::{Connection, params};

use super::{MIGRATIONS, current_version, migrate};
use crate::database::DATABASE_FILE_NAME;
use crate::{Database, StorageError};

/// The id `n` as the tables store it.
pub(super) fn id(n: u128) -> [u8; 16] {
    n.to_be_bytes()
}

/// A custom type after the five seeds.
const CUSTOM_TYPE: u128 = 20;

/// 2026-03-30 10:00 Berlin in Unix seconds.
pub(super) const TEN_O_CLOCK: i64 = 1_774_857_600;

/// A database file as the app of schema version 3 left it: two studios, the seed types and a striped one of the user's,
/// three entries with every customer field filled, the last one without a type.
fn version_3_file(tmp: &tempfile::TempDir) -> Connection {
    let path = tmp.path().join(DATABASE_FILE_NAME);
    let mut conn = Connection::open(&path).unwrap();
    conn.pragma_update(None, "foreign_keys", true).unwrap();
    migrate(&mut conn, &path, &MIGRATIONS[..3]).unwrap();
    for (n, name, color, position) in [(1, "Loft", "green", 1), (2, "Keller", "red", 0)] {
        conn.execute(
            "INSERT INTO studios (id, name, color, position) VALUES (?1, ?2, ?3, ?4)",
            params![id(n), name, color, position],
        )
        .unwrap();
    }
    conn.execute(
        "INSERT INTO booking_types (id, name, striped, position) VALUES (?1, 'Casting', 1, 5)",
        [id(CUSTOM_TYPE)],
    )
    .unwrap();
    for (n, studio, kind) in [
        (11, 1, Some(*SEED_ENTRY_TYPES[0].0.0.as_bytes())),
        (12, 2, Some(id(CUSTOM_TYPE))),
        (13, 2, None),
    ] {
        let start = TEN_O_CLOCK + i64::try_from(n).unwrap() * 3600;
        conn.execute(
            "INSERT INTO bookings (id, studio_id, type_id, starts_at, ends_at, title, note,
                    customer_name, customer_phone, customer_email, people)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'Anna', '030 123', 'anna@example.de', 4)",
            params![
                id(n),
                id(studio),
                kind,
                start,
                start + 900,
                format!("Titel {n}"),
                format!("Zeile 1\nZeile {n}")
            ],
        )
        .unwrap();
    }
    conn
}

/// Every row of `sql`, or why it cannot be read.
pub(super) fn rows(conn: &Connection, sql: &str) -> Result<Vec<Vec<Value>>, String> {
    let read = || {
        let mut stmt = conn.prepare(sql)?;
        let columns = stmt.column_count();
        stmt.query_map([], |row| (0..columns).map(|i| row.get(i)).collect())?
            .collect::<rusqlite::Result<_>>()
    };
    read().map_err(|err| err.to_string())
}

/// The names of the file's tables or indexes, the ones SQLite makes itself left out.
fn names(conn: &Connection, kind: &str) -> Vec<String> {
    conn.prepare("SELECT name FROM sqlite_master WHERE type = ?1 AND name NOT LIKE 'sqlite_%' ORDER BY name")
        .unwrap()
        .query_map([kind], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

const STUDIOS: &str = "SELECT id, name, position, color FROM studios ORDER BY id";

#[test]
fn a_filled_version_3_file_keeps_studios_types_and_entries() {
    let tmp = tempfile::tempdir().unwrap();
    let old = version_3_file(&tmp);
    let studios = rows(&old, STUDIOS).unwrap();
    let types = rows(
        &old,
        "SELECT id, name, striped, position FROM booking_types ORDER BY id",
    )
    .unwrap();
    let entries = rows(
        &old,
        "SELECT id, studio_id, type_id, starts_at, ends_at, title, note, NULL, NULL FROM bookings ORDER BY id",
    )
    .unwrap();
    drop(old);
    assert_eq!((studios.len(), types.len(), entries.len()), (2, 6, 3));

    let db = Database::open_in(tmp.path()).unwrap();

    let conn = db.connection();
    assert_eq!(rows(conn, STUDIOS), Ok(studios));
    // Migration 5 turned `striped` into `pattern`; a striped type has `stripes`.
    assert_eq!(
        rows(
            conn,
            "SELECT id, name, pattern = 'stripes', position FROM entry_types ORDER BY id"
        ),
        Ok(types)
    );
    // The last two columns: standing alone and for no customer.
    assert_eq!(
        rows(
            conn,
            "SELECT id, studio_id, type_id, starts_at, ends_at, title, note, customer_id, booking_id
                FROM calendar_entries ORDER BY id"
        ),
        Ok(entries)
    );
    assert_eq!(
        rows(conn, "SELECT id FROM customers UNION ALL SELECT id FROM bookings"),
        Ok(vec![])
    );
    assert_eq!(rows(conn, "PRAGMA foreign_key_check"), Ok(vec![]));
    assert_eq!(
        names(conn, "table"),
        // `planning` since migration 7.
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
fn the_new_tables_have_their_indexes() {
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

// The file holds a table the migration wants to create, so it fails after it has dropped the old entries' table.
#[test]
fn a_failure_in_the_middle_leaves_version_3_and_every_row() {
    let tmp = tempfile::tempdir().unwrap();
    let old = version_3_file(&tmp);
    old.execute_batch("CREATE TABLE calendar_entries (x);").unwrap();
    let everything = |conn: &Connection| {
        [STUDIOS, "SELECT * FROM booking_types", "SELECT * FROM bookings"].map(|sql| rows(conn, sql))
    };
    let (before, tables) = (everything(&old), names(&old, "table"));
    drop(old);

    let failed = Database::open_in(tmp.path()).map(|db| db.path().to_path_buf());

    assert!(
        matches!(&failed, Err(StorageError::Migrate { version: 4, source, .. })
            if source.to_string().contains("calendar_entries already exists")),
        "{failed:?}"
    );
    let path = tmp.path().join(DATABASE_FILE_NAME);
    let conn = Connection::open(&path).unwrap();
    assert_eq!(current_version(&conn, &path).unwrap(), 3);
    assert_eq!(everything(&conn), before);
    assert_eq!(names(&conn, "table"), tables);
}

/// The customer of the rows below.
const CUSTOMER: u128 = 5;
/// The booking of the rows below.
const BOOKING: u128 = 6;
/// The studio of the rows below.
const STUDIO: u128 = 7;

/// A new file with one studio, one customer and one booking.
fn filled(tmp: &tempfile::TempDir) -> Database {
    let db = Database::open_in(tmp.path()).unwrap();
    insert(
        &db,
        "studios",
        &[
            ("id", blob(STUDIO)),
            ("name", text("A")),
            ("position", Value::Integer(0)),
        ],
    )
    .unwrap();
    insert_row(&db, "customers", CUSTOMER, &[]).unwrap();
    insert_row(&db, "bookings", BOOKING, &[]).unwrap();
    db
}

fn blob(n: u128) -> Value {
    Value::Blob(id(n).to_vec())
}

fn text(text: &str) -> Value {
    Value::Text(text.to_owned())
}

fn insert(db: &Database, table: &str, columns: &[(&str, Value)]) -> rusqlite::Result<usize> {
    let names: Vec<&str> = columns.iter().map(|(name, _)| *name).collect();
    let marks = vec!["?"; columns.len()].join(", ");
    db.connection().execute(
        &format!("INSERT INTO {table} ({}) VALUES ({marks})", names.join(", ")),
        rusqlite::params_from_iter(columns.iter().map(|(_, value)| value.clone())),
    )
}

/// Inserts row `n` into `table` past the app: valid values for the columns without a default, except what `changes`
/// gives.
fn insert_row(db: &Database, table: &str, n: u128, changes: &[(&str, Value)]) -> rusqlite::Result<usize> {
    let mut columns = match table {
        "customers" => vec![("id", blob(n)), ("name", text("Anna"))],
        "bookings" => vec![
            ("id", blob(n)),
            ("customer_id", blob(CUSTOMER)),
            ("day", text("2026-03-30")),
            ("status", text("confirmed")),
        ],
        _ => vec![
            ("id", blob(n)),
            ("studio_id", blob(STUDIO)),
            ("starts_at", Value::Integer(TEN_O_CLOCK)),
            ("ends_at", Value::Integer(TEN_O_CLOCK + 3600)),
        ],
    };
    for (name, value) in changes {
        match columns.iter_mut().find(|(column, _)| column == name) {
            Some(column) => column.1 = value.clone(),
            None => columns.push((name, value.clone())),
        }
    }
    insert(db, table, &columns)
}

#[test]
fn texts_left_out_are_empty_and_everything_else_is_unset() {
    let tmp = tempfile::tempdir().unwrap();
    let db = filled(&tmp);
    insert_row(&db, "calendar_entries", 8, &[]).unwrap();

    let empty = || text("");
    assert_eq!(
        rows(
            db.connection(),
            "SELECT email, phone, notes, archived_at FROM customers"
        ),
        Ok(vec![vec![empty(), empty(), empty(), Value::Null]])
    );
    assert_eq!(
        rows(db.connection(), "SELECT title, note, people, archived_at FROM bookings"),
        Ok(vec![vec![empty(), empty(), Value::Null, Value::Null]])
    );
    assert_eq!(
        rows(
            db.connection(),
            "SELECT title, note, type_id, customer_id, booking_id FROM calendar_entries"
        ),
        Ok(vec![vec![empty(), empty(), Value::Null, Value::Null, Value::Null]])
    );
}

#[rstest]
#[case::customer_id_of_15_bytes("customers", "id", Value::Blob(vec![7; 15]))]
#[case::customer_id_text_of_16_chars("customers", "id", text("0123456789abcdef"))]
#[case::customer_without_a_name("customers", "name", text(""))]
#[case::customer_name_of_101_chars("customers", "name", Value::Text("ä".repeat(101)))]
// SQLite's length() stops at a NUL, so the length alone would let this one through.
#[case::customer_name_with_nul("customers", "name", text("a\0b"))]
#[case::customer_archived_at_a_text("customers", "archived_at", text("yesterday"))]
#[case::customer_archived_at_a_fraction("customers", "archived_at", Value::Real(1.5))]
#[case::booking_id_of_15_bytes("bookings", "id", Value::Blob(vec![7; 15]))]
#[case::booking_id_text_of_16_chars("bookings", "id", text("0123456789abcdef"))]
#[case::day_that_does_not_exist("bookings", "day", text("2026-02-30"))]
#[case::day_without_leading_zeros("bookings", "day", text("2026-2-3"))]
#[case::empty_day("bookings", "day", text(""))]
#[case::day_with_a_time("bookings", "day", text("2026-03-30 10:00"))]
#[case::day_as_a_julian_number("bookings", "day", Value::Real(2_461_130.5))]
#[case::no_people("bookings", "people", Value::Integer(0))]
#[case::too_many_people("bookings", "people", Value::Integer(1000))]
#[case::people_as_word("bookings", "people", text("drei"))]
#[case::people_as_fraction("bookings", "people", Value::Real(2.5))]
#[case::unknown_status("bookings", "status", text("deleted"))]
#[case::status_in_capitals("bookings", "status", text("Paid"))]
#[case::booking_archived_at_a_text("bookings", "archived_at", text("yesterday"))]
fn the_new_tables_refuse_values_outside_the_rules(#[case] table: &str, #[case] column: &str, #[case] value: Value) {
    let tmp = tempfile::tempdir().unwrap();
    let db = filled(&tmp);

    let result = insert_row(&db, table, 99, &[(column, value)]);

    assert!(
        matches!(&result, Err(err) if err.to_string().contains("CHECK constraint failed")),
        "{result:?}"
    );
}

#[rstest]
#[case::customer_without_a_name("customers", "name")]
#[case::customer_without_an_email("customers", "email")]
#[case::customer_without_a_phone("customers", "phone")]
#[case::customer_without_notes("customers", "notes")]
#[case::booking_without_a_customer("bookings", "customer_id")]
#[case::booking_without_a_day("bookings", "day")]
#[case::booking_without_a_status("bookings", "status")]
#[case::booking_without_a_title("bookings", "title")]
#[case::booking_without_a_note("bookings", "note")]
fn the_new_tables_refuse_null_where_a_value_is_needed(#[case] table: &str, #[case] column: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let db = filled(&tmp);

    let result = insert_row(&db, table, 99, &[(column, Value::Null)]);

    assert!(
        matches!(&result, Err(err) if err.to_string().contains("NOT NULL constraint failed")),
        "{result:?}"
    );
}

// The column's INTEGER affinity turns the text into the number before the CHECK runs.
#[test]
fn people_given_as_a_digit_text_are_stored_as_an_integer() {
    let tmp = tempfile::tempdir().unwrap();
    let db = filled(&tmp);

    insert_row(&db, "bookings", 99, &[("people", text("3"))]).unwrap();

    let stored = rows(db.connection(), "SELECT people FROM bookings WHERE people IS NOT NULL").unwrap();
    assert_eq!(stored, [[Value::Integer(3)]]);
}

#[test]
fn an_entry_cannot_have_both_a_customer_and_a_booking() {
    let tmp = tempfile::tempdir().unwrap();
    let db = filled(&tmp);
    let (customer, booking) = (("customer_id", blob(CUSTOMER)), ("booking_id", blob(BOOKING)));

    let with_customer = insert_row(&db, "calendar_entries", 1, std::slice::from_ref(&customer));
    let with_booking = insert_row(&db, "calendar_entries", 2, std::slice::from_ref(&booking));
    let with_both = insert_row(&db, "calendar_entries", 3, &[customer, booking]);

    assert_eq!(
        (
            with_customer.map_err(|e| e.to_string()),
            with_booking.map_err(|e| e.to_string())
        ),
        (Ok(1), Ok(1))
    );
    assert!(
        matches!(&with_both, Err(err) if err.to_string().contains("CHECK constraint failed")),
        "{with_both:?}"
    );
}

// The days at the edges of a month, a leap year and the range.
#[rstest]
#[case("0000-01-01")]
#[case("2026-02-28")]
#[case("2028-02-29")]
#[case("2026-12-31")]
#[case("9999-12-31")]
fn the_bookings_table_accepts_every_day_that_exists(#[case] day: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let db = filled(&tmp);

    let result = insert_row(&db, "bookings", 99, &[("day", text(day))]);

    assert_eq!(result.map_err(|err| err.to_string()), Ok(1));
}

#[test]
fn the_bookings_table_accepts_every_status_of_the_app() {
    let tmp = tempfile::tempdir().unwrap();
    let db = filled(&tmp);

    let results: Vec<_> = (100..)
        .zip(BookingStatus::ALL)
        .map(|(n, status)| insert_row(&db, "bookings", n, &[("status", text(status.key()))]).map_err(|e| e.to_string()))
        .collect();

    assert_eq!(results, vec![Ok(1); BookingStatus::ALL.len()]);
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
