//! Tests of the `Database` customer methods.

use jiff::Timestamp;
use jiff::civil::{Date, date};
use oh3_core::{
    BookingId, BookingStatus, Customer, CustomerDetails, CustomerId, EntryDetails, EntryLink, NewEntry, RawCustomer,
    StudioColor, StudioName, TimeRange,
};
use rstest::rstest;
use rusqlite::params;

use super::Upcoming;
use crate::{Database, StorageError};

fn open(dir: &tempfile::TempDir) -> Database {
    Database::open_in(dir.path()).unwrap()
}

fn details(name: &str, email: &str) -> CustomerDetails {
    CustomerDetails::parse(&RawCustomer {
        name: name.to_owned(),
        email: email.to_owned(),
        ..RawCustomer::default()
    })
    .unwrap()
}

fn full_details() -> CustomerDetails {
    CustomerDetails::parse(&RawCustomer {
        name: "Anna Müller".to_owned(),
        email: "anna@example.de".to_owned(),
        phone: "+49 (30) 123-456".to_owned(),
        notes: "Erste Zeile\nzweite Zeile".to_owned(),
    })
    .unwrap()
}

/// Archives customer `id` past the app, at second 5.
fn archive_raw(db: &Database, id: CustomerId) {
    let changed = db
        .connection()
        .execute("UPDATE customers SET archived_at = 5 WHERE id = ?1", [id.0])
        .unwrap();
    assert_eq!(changed, 1);
}

/// When customer `id` was archived, as stored.
fn archived_at(db: &Database, id: CustomerId) -> Option<i64> {
    db.connection()
        .query_row("SELECT archived_at FROM customers WHERE id = ?1", [id.0], |r| r.get(0))
        .unwrap()
}

#[test]
fn an_added_customer_reads_back_with_every_field() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);

    let added = db.add_customer(&full_details()).unwrap();

    let expected = Customer {
        id: added.id,
        details: full_details(),
        archived: false,
    };
    assert_eq!(added, expected);
    assert_eq!(added.id.0.get_version_num(), 7);
    assert_eq!(db.customers().unwrap(), [expected]);
}

#[test]
fn customers_are_listed_by_id_with_the_archived_ones_flagged() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let first = db.add_customer(&details("Zoe", "")).unwrap();
    let second = db.add_customer(&details("Anna", "")).unwrap();
    archive_raw(&db, first.id);

    let archived = Customer {
        archived: true,
        ..first
    };
    assert_eq!(db.customers().unwrap(), [archived, second]);
}

#[test]
fn a_stored_customer_breaking_the_rules_is_an_error_naming_it() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let id = CustomerId::new();
    db.connection()
        .execute(
            "INSERT INTO customers (id, name, email) VALUES (?1, 'Anna', 'x')",
            [id.0],
        )
        .unwrap();

    let result = db.customers();

    assert!(
        matches!(&result, Err(StorageError::InvalidCustomer { id: found, reason })
            if *found == id && reason.contains("email: Some(InvalidEmail)")),
        "{result:?}"
    );
}

#[test]
fn adding_a_customer_with_anothers_email_fails_and_writes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let anna = db.add_customer(&details("Anna", "anna@example.de")).unwrap();

    let result = db.add_customer(&details("Otto", "ANNA@example.de"));

    assert!(
        matches!(&result, Err(StorageError::DuplicateCustomerEmail { email }) if email == "ANNA@example.de"),
        "{result:?}"
    );
    assert_eq!(db.customers().unwrap(), [anna]);
}

#[test]
fn an_archived_customers_email_is_free_again() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let old = db.add_customer(&details("Anna", "anna@example.de")).unwrap();
    archive_raw(&db, old.id);

    let added = db.add_customer(&details("Anna", "anna@example.de")).unwrap();

    assert_eq!(db.customers().unwrap().last(), Some(&added));
}

#[test]
fn update_changes_every_field_of_only_that_customer() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let first = db.add_customer(&details("Anna", "anna@example.de")).unwrap();
    let second = db.add_customer(&details("Otto", "otto@example.de")).unwrap();

    db.update_customer(first.id, &full_details()).unwrap();

    let updated = Customer {
        details: full_details(),
        ..first
    };
    assert_eq!(db.customers().unwrap(), [updated, second]);
}

#[test]
fn updating_to_anothers_email_fails_and_changes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let anna = db.add_customer(&details("Anna", "anna@example.de")).unwrap();
    let otto = db.add_customer(&details("Otto", "")).unwrap();

    let result = db.update_customer(otto.id, &details("Otto Neu", "Anna@example.de"));

    assert!(
        matches!(&result, Err(StorageError::DuplicateCustomerEmail { email }) if email == "Anna@example.de"),
        "{result:?}"
    );
    assert_eq!(db.customers().unwrap(), [anna, otto]);
}

#[rstest]
#[case::unknown(false)]
#[case::archived(true)]
fn updating_a_customer_who_is_not_there_fails_and_changes_nothing(#[case] archived: bool) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let anna = db.add_customer(&details("Anna", "")).unwrap();
    let id = if archived {
        archive_raw(&db, anna.id);
        anna.id
    } else {
        CustomerId::new()
    };
    let before = db.customers().unwrap();

    let result = db.update_customer(id, &details("Neu", ""));

    assert!(
        matches!(&result, Err(StorageError::CustomerNotFound { id: found }) if *found == id),
        "{result:?}"
    );
    assert_eq!((before.len(), db.customers().unwrap()), (1, before));
}

/// Today in these tests; Berlin's midnight is at 22:00 UTC the day before.
const TODAY: Date = date(2026, 6, 10);

/// A moment of today.
fn now() -> Timestamp {
    "2026-06-10T12:00:00.5Z".parse().unwrap()
}

/// Stores a booking of `customer` past the app.
fn book(db: &Database, customer: CustomerId, day: &str, status: BookingStatus, archived: bool) -> BookingId {
    let id = BookingId::new();
    db.connection()
        .execute(
            "INSERT INTO bookings (id, customer_id, day, status, archived_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id.0, customer.0, day, status.key(), archived.then_some(5)],
        )
        .unwrap();
    id
}

/// Stores an entry from an hour before `end` to `end`.
fn enter(db: &Database, link: EntryLink, end: &str) {
    let studio = db
        .add_studio(&StudioName::parse("A").unwrap(), StudioColor::Blue)
        .unwrap()
        .id;
    let end: Timestamp = end.parse().unwrap();
    db.add_entry(&NewEntry {
        studio,
        kind: None,
        time: TimeRange::new(end - jiff::SignedDuration::from_hours(1), end).unwrap(),
        link,
        details: EntryDetails::default(),
    })
    .unwrap();
}

#[rstest]
#[case::yesterday("2026-06-09", BookingStatus::Confirmed, false, 0)]
#[case::today("2026-06-10", BookingStatus::Confirmed, false, 1)]
#[case::a_later_year("2027-01-01", BookingStatus::Confirmed, false, 1)]
#[case::requested("2026-06-11", BookingStatus::Requested, false, 1)]
#[case::done("2026-06-11", BookingStatus::Done, false, 1)]
#[case::cancelled("2026-06-11", BookingStatus::Cancelled, false, 0)]
#[case::archived("2026-06-11", BookingStatus::Confirmed, true, 0)]
fn a_booking_from_today_on_is_upcoming_unless_cancelled_or_archived(
    #[case] day: &str,
    #[case] status: BookingStatus,
    #[case] archived: bool,
    #[case] bookings: u64,
) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let anna = db.add_customer(&details("Anna", "")).unwrap().id;
    let otto = db.add_customer(&details("Otto", "")).unwrap().id;
    book(&db, anna, day, status, archived);

    let upcoming = [anna, otto].map(|id| db.customer_upcoming(id, TODAY).unwrap());

    let none = Upcoming {
        bookings: 0,
        entries: 0,
    };
    assert_eq!(upcoming, [Upcoming { bookings, ..none }, none]);
}

// Today starts at 2026-06-09 22:00 UTC, midnight in Berlin.
#[rstest]
#[case::ended_as_today_began("2026-06-09T22:00:00Z", 0)]
#[case::ended_in_todays_first_second("2026-06-09T22:00:01Z", 1)]
#[case::ended_earlier_today("2026-06-10T08:00:00Z", 1)]
#[case::next_week("2026-06-17T08:00:00Z", 1)]
fn a_standalone_entry_that_ends_today_or_later_is_upcoming(#[case] end: &str, #[case] entries: u64) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let anna = db.add_customer(&details("Anna", "")).unwrap().id;
    let otto = db.add_customer(&details("Otto", "")).unwrap().id;
    enter(&db, EntryLink::Standalone(Some(anna)), end);
    enter(&db, EntryLink::Standalone(None), end);

    let upcoming = [anna, otto].map(|id| db.customer_upcoming(id, TODAY).unwrap());

    let none = Upcoming {
        bookings: 0,
        entries: 0,
    };
    assert_eq!(upcoming, [Upcoming { entries, ..none }, none]);
}

// A cancelled booking counts for nothing, and so does its entry: only the customer's own entries do.
#[test]
fn an_entry_of_a_booking_is_not_counted_for_its_customer() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let anna = db.add_customer(&details("Anna", "")).unwrap().id;
    let booking = book(&db, anna, "2026-06-17", BookingStatus::Cancelled, false);
    enter(&db, EntryLink::Booking(booking), "2026-06-17T08:00:00Z");

    assert_eq!(
        db.customer_upcoming(anna, TODAY).unwrap(),
        Upcoming {
            bookings: 0,
            entries: 0
        }
    );
}

#[test]
fn archiving_keeps_the_row_and_notes_the_time() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let anna = db.add_customer(&full_details()).unwrap();
    let otto = db.add_customer(&details("Otto", "")).unwrap();
    book(&db, anna.id, "2026-06-09", BookingStatus::Done, false);

    db.archive_customer(anna.id, TODAY, now()).unwrap();

    assert_eq!(
        archived_at(&db, anna.id),
        Some(1_781_092_800),
        "2026-06-10 12:00:00 UTC"
    );
    let archived = Customer { archived: true, ..anna };
    assert_eq!(db.customers().unwrap(), [archived, otto]);
}

#[rstest]
#[case::a_booking(true, 1, 0)]
#[case::an_entry(false, 0, 1)]
fn a_customer_with_something_upcoming_is_not_archived(
    #[case] booking: bool,
    #[case] bookings: u64,
    #[case] entries: u64,
) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let anna = db.add_customer(&details("Anna", "")).unwrap().id;
    if booking {
        book(&db, anna, "2026-06-10", BookingStatus::Confirmed, false);
    } else {
        enter(&db, EntryLink::Standalone(Some(anna)), "2026-06-10T08:00:00Z");
    }

    let result = db.archive_customer(anna, TODAY, now());

    assert!(
        matches!(&result, Err(StorageError::CustomerHasUpcoming { bookings: b, entries: e })
            if (*b, *e) == (bookings, entries)),
        "{result:?}"
    );
    assert_eq!(archived_at(&db, anna), None);
}

#[test]
fn archiving_an_unknown_customer_fails_and_archives_nobody() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let anna = db.add_customer(&details("Anna", "")).unwrap().id;
    let unknown = CustomerId::new();

    let result = db.archive_customer(unknown, TODAY, now());

    assert!(
        matches!(&result, Err(StorageError::CustomerNotFound { id }) if *id == unknown),
        "{result:?}"
    );
    assert_eq!(archived_at(&db, anna), None);
}

// An archived customer can have an upcoming booking: one it already had may be moved to a later day.
#[rstest]
#[case::with_nothing_upcoming(false)]
#[case::with_an_upcoming_booking(true)]
fn an_archived_customer_is_not_archived_again(#[case] upcoming: bool) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let anna = db.add_customer(&details("Anna", "")).unwrap().id;
    archive_raw(&db, anna);
    if upcoming {
        book(&db, anna, "2026-06-11", BookingStatus::Confirmed, false);
    }

    let result = db.archive_customer(anna, TODAY, now());

    assert!(
        matches!(&result, Err(StorageError::CustomerNotFound { id }) if *id == anna),
        "{result:?}"
    );
    assert_eq!(archived_at(&db, anna), Some(5), "the first time stays");
}
