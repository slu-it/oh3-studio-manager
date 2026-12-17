//! Migration 6: a file of version 5 keeps its bookings and their entries; the status `paid` becomes `confirmed` with
//! the paid flag set, every other status stays and is not paid (ADR 0016).

use oh3_core::BookingStatus;
use rstest::rstest;
use rusqlite::types::Value;
use rusqlite::{Connection, params};

use super::version_4_tests::{TEN_O_CLOCK, id, rows};
use super::{MIGRATIONS, current_version, known_version, migrate};
use crate::Database;
use crate::database::DATABASE_FILE_NAME;

/// The customer of every booking.
const ANNA: u128 = 1;
/// The studio of every entry.
const LOFT: u128 = 2;

/// The bookings of the version 5 file: id, status, whether archived.
const BOOKINGS: [(u128, &str, bool); 7] = [
    (11, "requested", false),
    (12, "confirmed", false),
    (13, "paid", false),
    (14, "done", false),
    (15, "cancelled", false),
    (16, "paid", true),
    (17, "requested", true),
];

/// A database file as the app of schema version 5 left it: a customer with a booking of each status, a paid and a
/// requested one of them archived, an entry of three of the bookings and one of the customer's own.
fn version_5_file(tmp: &tempfile::TempDir) -> Connection {
    let path = tmp.path().join(DATABASE_FILE_NAME);
    let mut conn = Connection::open(&path).unwrap();
    conn.pragma_update(None, "foreign_keys", true).unwrap();
    migrate(&mut conn, &path, &MIGRATIONS[..5]).unwrap();
    conn.execute(
        "INSERT INTO studios (id, name, color, position) VALUES (?1, 'Loft', 'green', 0)",
        [id(LOFT)],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO customers (id, name, email) VALUES (?1, 'Anna', 'anna@example.de')",
        [id(ANNA)],
    )
    .unwrap();
    for (n, status, archived) in BOOKINGS {
        let day = format!("2026-04-{n:02}");
        let people = (n % 2 == 0).then_some(n);
        let archived_at = archived.then_some(1_700_000_000 + i64::try_from(n).unwrap());
        conn.execute(
            "INSERT INTO bookings (id, customer_id, day, people, title, note, status, archived_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                id(n),
                id(ANNA),
                day,
                people.map(|n| i64::try_from(n).unwrap()),
                format!("Titel {n}"),
                format!("Zeile 1\nZeile {n}"),
                status,
                archived_at
            ],
        )
        .unwrap();
    }
    for (n, booking) in [(21, Some(13)), (22, Some(16)), (23, Some(11)), (24, None)] {
        let start = TEN_O_CLOCK + i64::try_from(n).unwrap() * 3600;
        let customer = booking.is_none().then(|| id(ANNA));
        conn.execute(
            "INSERT INTO calendar_entries (id, studio_id, starts_at, ends_at, title, customer_id, booking_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                id(n),
                id(LOFT),
                start,
                start + 900,
                format!("Termin {n}"),
                customer,
                booking.map(id)
            ],
        )
        .unwrap();
    }
    conn
}

fn text(text: &str) -> Value {
    Value::Text(text.to_owned())
}

/// The id `n` as hex digits, for a blob literal.
fn hex(n: u128) -> String {
    format!("{n:032x}")
}

/// Every column of `bookings` the migration keeps as it is.
const KEPT: &str = "SELECT id, customer_id, day, people, title, note, archived_at FROM bookings ORDER BY id";
const ENTRIES: &str = "SELECT * FROM calendar_entries ORDER BY id";
const CUSTOMERS: &str = "SELECT * FROM customers ORDER BY id";

#[test]
fn a_version_5_file_keeps_its_bookings_customers_and_entries() {
    let tmp = tempfile::tempdir().unwrap();
    let old = version_5_file(&tmp);
    let before = [KEPT, ENTRIES, CUSTOMERS].map(|sql| rows(&old, sql).unwrap());
    drop(old);
    assert_eq!(before.each_ref().map(Vec::len), [BOOKINGS.len(), 4, 1]);

    let db = Database::open_in(tmp.path()).unwrap();

    let conn = db.connection();
    assert_eq!(current_version(conn, db.path()).unwrap(), known_version(MIGRATIONS));
    assert_eq!([KEPT, ENTRIES, CUSTOMERS].map(|sql| rows(conn, sql).unwrap()), before);
    assert_eq!(rows(conn, "PRAGMA foreign_key_check"), Ok(vec![]));
}

#[test]
fn the_rebuilt_table_has_no_rowid_the_paid_column_and_its_indexes_and_the_copy_is_gone() {
    let tmp = tempfile::tempdir().unwrap();
    drop(version_5_file(&tmp));

    let db = Database::open_in(tmp.path()).unwrap();

    let conn = db.connection();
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
        rows(conn, "SELECT name FROM pragma_table_info('bookings') ORDER BY cid"),
        Ok(columns.to_vec())
    );
    assert_eq!(
        rows(
            conn,
            "SELECT name FROM sqlite_master WHERE type = 'index' AND tbl_name = 'bookings' AND sql IS NOT NULL
                ORDER BY name"
        ),
        Ok(vec![column("bookings_by_customer"), column("bookings_by_day")])
    );
    assert_eq!(
        rows(conn, "SELECT wr FROM pragma_table_list WHERE name = 'bookings'"),
        Ok(vec![vec![Value::Integer(1)]]),
        "WITHOUT ROWID"
    );
    assert_eq!(
        rows(conn, "SELECT name FROM sqlite_master WHERE name = 'bookings_copy'"),
        Ok(vec![])
    );
}

#[rstest]
#[case::requested(11, "requested", false)]
#[case::confirmed(12, "confirmed", false)]
#[case::paid(13, "confirmed", true)]
#[case::done(14, "done", false)]
#[case::cancelled(15, "cancelled", false)]
#[case::archived_paid(16, "confirmed", true)]
#[case::archived_requested(17, "requested", false)]
fn each_booking_gets_its_status_and_paid_flag(#[case] n: u128, #[case] status: &str, #[case] paid: bool) {
    let tmp = tempfile::tempdir().unwrap();
    drop(version_5_file(&tmp));

    let db = Database::open_in(tmp.path()).unwrap();

    let sql = format!("SELECT status, paid FROM bookings WHERE id = x'{}'", hex(n));
    assert_eq!(
        rows(db.connection(), &sql),
        Ok(vec![vec![text(status), Value::Integer(i64::from(paid))]])
    );
}

#[rstest]
#[case::status_paid("status", "'paid'")]
#[case::status_in_capitals("status", "'Editing'")]
#[case::paid_two("paid", "2")]
#[case::paid_minus_one("paid", "-1")]
fn the_table_refuses_a_status_that_is_no_key_and_a_paid_that_is_no_flag(#[case] column: &str, #[case] value: &str) {
    let tmp = tempfile::tempdir().unwrap();
    drop(version_5_file(&tmp));
    let db = Database::open_in(tmp.path()).unwrap();

    let result = db.connection().execute(
        &format!("UPDATE bookings SET {column} = {value} WHERE id = ?1"),
        [id(12)],
    );

    assert!(
        matches!(&result, Err(err) if err.to_string().contains("CHECK constraint failed")),
        "{result:?}"
    );
}

#[test]
fn the_app_reads_the_migrated_bookings_that_are_not_archived_with_their_paid_flags() {
    let tmp = tempfile::tempdir().unwrap();
    drop(version_5_file(&tmp));

    let db = Database::open_in(tmp.path()).unwrap();

    let read: Result<Vec<(u128, BookingStatus, bool)>, String> = db
        .bookings()
        .map(|bookings| {
            bookings
                .into_iter()
                .map(|summary| {
                    let booking = summary.booking;
                    (booking.id.0.as_u128(), booking.status, booking.paid)
                })
                .collect()
        })
        .map_err(|err| err.to_string());
    assert_eq!(
        read,
        Ok(vec![
            (11, BookingStatus::Requested, false),
            (12, BookingStatus::Confirmed, false),
            (13, BookingStatus::Confirmed, true),
            (14, BookingStatus::Done, false),
            (15, BookingStatus::Cancelled, false),
        ])
    );
}
