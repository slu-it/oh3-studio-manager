//! The rules of the schema a new database gets: what each table's CHECKs, NOT NULLs, defaults and column affinities
//! refuse, accept or turn into. The structure (tables, indexes, references, seeds) is in `schema_tests`.

use oh3_core::BookingStatus;
use rstest::rstest;
use rusqlite::params;
use rusqlite::types::Value;

use crate::Database;

/// The id `n` as the tables store it.
pub(super) fn id(n: u128) -> [u8; 16] {
    n.to_be_bytes()
}

/// A custom type after the five seeds.
const CUSTOM_TYPE: u128 = 20;

/// 2026-03-30 10:00 Berlin in Unix seconds.
pub(super) const TEN_O_CLOCK: i64 = 1_774_857_600;

/// Every row of `sql`, or why it cannot be read.
pub(super) fn rows(conn: &rusqlite::Connection, sql: &str) -> Result<Vec<Vec<Value>>, String> {
    let read = || {
        let mut stmt = conn.prepare(sql)?;
        let columns = stmt.column_count();
        stmt.query_map([], |row| (0..columns).map(|i| row.get(i)).collect())?
            .collect::<rusqlite::Result<_>>()
    };
    read().map_err(|err| err.to_string())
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

pub(super) fn text(text: &str) -> Value {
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
fn the_tables_refuse_values_outside_the_rules(#[case] table: &str, #[case] column: &str, #[case] value: Value) {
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
fn the_tables_refuse_null_where_a_value_is_needed(#[case] table: &str, #[case] column: &str) {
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
#[case::capitalised("Dots")]
#[case::unknown("grey")]
#[case::empty("")]
fn the_table_refuses_patterns_that_are_no_key(#[case] pattern: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let db = Database::open_in(tmp.path()).unwrap();

    let result = db.connection().execute(
        "INSERT INTO entry_types (id, name, position, pattern) VALUES (?1, 'Umbau', 5, ?2)",
        params![id(CUSTOM_TYPE), pattern],
    );

    assert!(
        matches!(&result, Err(err) if err.to_string().contains("CHECK constraint failed")),
        "{result:?}"
    );
}

#[rstest]
#[case::status_paid("status", "'paid'")]
#[case::status_in_capitals("status", "'Editing'")]
#[case::paid_two("paid", "2")]
#[case::paid_minus_one("paid", "-1")]
fn the_table_refuses_a_status_that_is_no_key_and_a_paid_that_is_no_flag(#[case] column: &str, #[case] value: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let db = filled(&tmp);

    let result = db.connection().execute(
        &format!("UPDATE bookings SET {column} = {value} WHERE id = ?1"),
        [id(BOOKING)],
    );

    assert!(
        matches!(&result, Err(err) if err.to_string().contains("CHECK constraint failed")),
        "{result:?}"
    );
}

/// Each entry type's name and staffing role, in the user's order.
const ROLES: &str = "SELECT name, staffing FROM entry_types ORDER BY position, id";
const PLANNING: &str = "SELECT * FROM planning";

#[rstest]
#[case::role_capitalised("UPDATE entry_types SET staffing = 'Binds'")]
#[case::role_empty("UPDATE entry_types SET staffing = ''")]
#[case::role_unknown("UPDATE entry_types SET staffing = 'needs'")]
#[case::role_null("UPDATE entry_types SET staffing = NULL")]
#[case::role_as_the_old_flag("UPDATE entry_types SET staffing = 1")]
#[case::nobody_working("UPDATE planning SET people_working = 0")]
#[case::ten_working("UPDATE planning SET people_working = 10")]
#[case::a_fraction_working("UPDATE planning SET people_working = 2.5")]
#[case::a_word_working("UPDATE planning SET people_working = 'drei'")]
#[case::null_working("UPDATE planning SET people_working = NULL")]
#[case::no_break("UPDATE planning SET break_minutes = 0")]
#[case::a_break_of_four("UPDATE planning SET break_minutes = 4")]
#[case::a_break_of_sixty_one("UPDATE planning SET break_minutes = 61")]
#[case::a_break_of_seven("UPDATE planning SET break_minutes = 7")]
#[case::a_break_of_a_fraction("UPDATE planning SET break_minutes = 2.5")]
#[case::a_break_as_word("UPDATE planning SET break_minutes = 'dreißig'")]
#[case::a_null_break("UPDATE planning SET break_minutes = NULL")]
#[case::rest_days_past_sunday("UPDATE planning SET rest_days = 128")]
#[case::rest_days_below_none("UPDATE planning SET rest_days = -1")]
#[case::rest_days_as_a_fraction("UPDATE planning SET rest_days = 2.5")]
#[case::rest_days_as_word("UPDATE planning SET rest_days = 'x'")]
#[case::null_rest_days("UPDATE planning SET rest_days = NULL")]
#[case::a_second_row("INSERT INTO planning (id, people_working) VALUES (2, 3)")]
#[case::a_row_without_id("INSERT INTO planning (people_working) VALUES (3)")]
fn the_tables_refuse_a_role_that_is_no_key_a_number_outside_one_to_nine_and_a_second_row(#[case] sql: &str) {
    let tmp = tempfile::tempdir().unwrap();
    let db = Database::open_in(tmp.path()).unwrap();
    let before = [ROLES, PLANNING].map(|sql| rows(db.connection(), sql));

    let result = db.connection().execute(sql, []);

    let refused = |err: &rusqlite::Error| {
        let text = err.to_string();
        text.contains("CHECK constraint failed") || text.contains("NOT NULL constraint failed")
    };
    assert!(matches!(&result, Err(err) if refused(err)), "{result:?}");
    assert_eq!([ROLES, PLANNING].map(|sql| rows(db.connection(), sql)), before);
}

// The columns' INTEGER affinity turns a text of digits into its number before the CHECK runs (as for
// `bookings.people`), so such a text is stored as the integer it spells, which the app reads like any other.
#[rstest]
#[case::people_working(
    "UPDATE planning SET people_working = '3'",
    "SELECT typeof(people_working), people_working FROM planning",
    3
)]
#[case::break_minutes(
    "UPDATE planning SET break_minutes = '45'",
    "SELECT typeof(break_minutes), break_minutes FROM planning",
    45
)]
#[case::rest_days_on_every_weekday(
    "UPDATE planning SET rest_days = '127'",
    "SELECT typeof(rest_days), rest_days FROM planning",
    127
)]
fn a_text_of_digits_is_stored_as_the_integer_it_spells(#[case] sql: &str, #[case] read: &str, #[case] stored: i64) {
    let tmp = tempfile::tempdir().unwrap();
    let db = Database::open_in(tmp.path()).unwrap();

    assert_eq!(db.connection().execute(sql, []).map_err(|err| err.to_string()), Ok(1));

    assert_eq!(
        rows(db.connection(), read),
        Ok(vec![vec![text("integer"), Value::Integer(stored)]])
    );
}
