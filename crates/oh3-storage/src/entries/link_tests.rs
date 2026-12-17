//! Tests of who an entry is for: a customer, nobody, or a booking, and what storing a link checks.

use jiff::civil::date;
use oh3_core::{
    BookingId, BookingStatus, CalendarEntry, CustomerId, EntryId, EntryLink, NewBooking, NewEntry, StudioId, TimeRange,
};
use rstest::rstest;
use rusqlite::types::Value;

use crate::entries::{OF_CUSTOMER, select};
use crate::test_support::{
    DAY, TODAY, add_booking, add_customer, add_studio, archive_raw, everything, new_booking, new_entry, open, range,
    ten_to_eleven,
};
use crate::{Database, StorageError};

fn linked(studio: StudioId, time: TimeRange, link: EntryLink) -> NewEntry {
    NewEntry {
        link,
        ..new_entry(studio, None, time)
    }
}

#[rstest]
#[case::nobody(|_, _| EntryLink::Standalone(None))]
#[case::a_customer(|customer, _| EntryLink::Standalone(Some(customer)))]
#[case::a_booking(|_, booking| EntryLink::Booking(booking))]
fn an_entry_reads_back_with_its_link(
    #[case] link: fn(CustomerId, BookingId) -> EntryLink,
    #[values(false, true)] by_update: bool,
) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let customer = add_customer(&db, "Anna");
    let link = link(customer, add_booking(&db, customer));
    let new = linked(studio, ten_to_eleven(), link);

    if by_update {
        // From another link, so a save that leaves the link alone shows.
        let other = match link {
            EntryLink::Standalone(None) => EntryLink::Standalone(Some(customer)),
            _ => EntryLink::Standalone(None),
        };
        let stored = db.add_entry(&linked(studio, ten_to_eleven(), other), TODAY).unwrap();
        db.update_entry(stored.id, &new, TODAY).unwrap();
    } else {
        assert_eq!(db.add_entry(&new, TODAY).unwrap().link, link);
    }

    let links: Vec<EntryLink> = db
        .entries_in(&everything())
        .unwrap()
        .iter()
        .map(|entry| entry.link)
        .collect();
    assert_eq!(links, [link]);
}

/// The ways to store an entry's link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    Add,
    Update,
    Link,
}

/// Stores an entry at `time` in `booking`, starting from an entry on its own for `By::Update` and `By::Link`.
fn into_booking(db: &Database, by: By, time: TimeRange, booking: BookingId) -> Result<(), StorageError> {
    let studio = add_studio(db, "A");
    let new = linked(studio, time, EntryLink::Booking(booking));
    if by == By::Add {
        return db.add_entry(&new, TODAY).map(|_| ());
    }
    let stored = db.add_entry(&new_entry(studio, None, time), TODAY).unwrap();
    match by {
        By::Update => db.update_entry(stored.id, &new, TODAY),
        _ => db.link_entry(stored.id, booking, TODAY),
    }
}

/// The links of every entry.
fn links(db: &Database) -> Vec<EntryLink> {
    let all = TimeRange::new(jiff::Timestamp::MIN, jiff::Timestamp::MAX).unwrap();
    db.entries_in(&all).unwrap().iter().map(|entry| entry.link).collect()
}

/// The links after a refused [`into_booking`]: no entry was added, the one there stands alone as before.
fn links_after_refusal(by: By) -> Vec<EntryLink> {
    match by {
        By::Add => Vec::new(),
        By::Update | By::Link => vec![EntryLink::Standalone(None)],
    }
}

#[rstest]
fn a_booking_that_is_not_there_takes_no_entry(
    #[values(By::Add, By::Update, By::Link)] by: By,
    #[values(false, true)] archived: bool,
) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let booking = if archived {
        let id = add_booking(&db, add_customer(&db, "Anna"));
        archive_raw(&db, "bookings", id.0);
        id
    } else {
        BookingId::new()
    };

    let result = into_booking(&db, by, ten_to_eleven(), booking);

    assert!(
        matches!(&result, Err(StorageError::BookingNotFound { id }) if *id == booking),
        "{result:?}"
    );
    assert_eq!(links(&db), links_after_refusal(by));
}

// The booking's day, 2026-03-30, is 2026-03-29 22:00 UTC to 2026-03-30 22:00 UTC in Berlin.
#[rstest]
#[case::the_days_first_quarter(range("2026-03-29T22:00:00Z", "2026-03-29T22:15:00Z"), true)]
#[case::the_days_last_quarter(range("2026-03-30T21:45:00Z", "2026-03-30T22:00:00Z"), true)]
#[case::the_evening_before(range("2026-03-29T21:45:00Z", "2026-03-29T22:15:00Z"), false)]
#[case::the_next_midnight(range("2026-03-30T22:00:00Z", "2026-03-30T22:15:00Z"), false)]
fn an_entry_of_a_booking_starts_on_its_day(
    #[values(By::Add, By::Update, By::Link)] by: By,
    #[case] time: TimeRange,
    #[case] on_the_day: bool,
) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let booking = add_booking(&db, add_customer(&db, "Anna"));

    let result = into_booking(&db, by, time, booking);

    if on_the_day {
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(links(&db), [EntryLink::Booking(booking)]);
    } else {
        assert!(
            matches!(&result, Err(StorageError::EntryNotOnBookingDay { day }) if *day == DAY),
            "{result:?}"
        );
        assert_eq!(links(&db), links_after_refusal(by));
    }
}

#[rstest]
fn a_customer_who_is_not_there_gets_no_entry(
    #[values(false, true)] by_update: bool,
    #[values(false, true)] archived: bool,
) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let customer = if archived {
        let id = add_customer(&db, "Anna");
        archive_raw(&db, "customers", id.0);
        id
    } else {
        CustomerId::new()
    };
    // The entry to update has a customer, another one, so that having one does not decide.
    let before = EntryLink::Standalone(Some(add_customer(&db, "Otto")));
    let new = linked(studio, ten_to_eleven(), EntryLink::Standalone(Some(customer)));

    let result = if by_update {
        let stored = db.add_entry(&linked(studio, ten_to_eleven(), before), TODAY).unwrap();
        db.update_entry(stored.id, &new, TODAY)
    } else {
        db.add_entry(&new, TODAY).map(|_| ())
    };

    assert!(
        matches!(&result, Err(StorageError::CustomerNotFound { id }) if *id == customer),
        "{result:?}"
    );
    assert_eq!(links(&db), if by_update { vec![before] } else { Vec::new() });
}

// Editing an old entry keeps its customer; taking it out of a booking gives it the booking's.
#[rstest]
#[case::its_own(false)]
#[case::its_bookings(true)]
fn an_entry_may_keep_the_archived_customer_it_is_for(#[case] from_booking: bool) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let anna = add_customer(&db, "Anna");
    let own = EntryLink::Standalone(Some(anna));
    let before = if from_booking {
        EntryLink::Booking(add_booking(&db, anna))
    } else {
        own
    };
    let stored = db.add_entry(&linked(studio, ten_to_eleven(), before), TODAY).unwrap();
    archive_raw(&db, "customers", anna.0);
    let later = range("2026-03-30T12:00:00Z", "2026-03-30T13:00:00Z");

    let result = db.update_entry(stored.id, &linked(studio, later, own), TODAY);

    assert!(result.is_ok(), "{result:?}");
    assert_eq!(
        db.entries_in(&everything()).unwrap(),
        [CalendarEntry {
            time: later,
            link: own,
            ..stored
        }]
    );
}

#[test]
fn linking_changes_only_the_link_of_only_that_entry() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let anna = add_customer(&db, "Anna");
    let booking = add_booking(&db, anna);
    let own = linked(studio, ten_to_eleven(), EntryLink::Standalone(Some(anna)));
    let (first, second) = (db.add_entry(&own, TODAY).unwrap(), db.add_entry(&own, TODAY).unwrap());

    db.link_entry(first.id, booking, TODAY).unwrap();

    let linked = CalendarEntry {
        link: EntryLink::Booking(booking),
        ..first
    };
    assert_eq!(db.entries_in(&everything()).unwrap(), [linked, second]);
}

#[test]
fn linking_an_unknown_entry_fails() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let booking = add_booking(&db, add_customer(&db, "Anna"));
    let unknown = EntryId::new();

    let result = db.link_entry(unknown, booking, TODAY);

    assert!(
        matches!(&result, Err(StorageError::EntryNotFound { id }) if *id == unknown),
        "{result:?}"
    );
}

/// Every entry's row as stored, hidden ones included, without the checks of a read.
fn stored_rows(db: &Database) -> Vec<Vec<Value>> {
    let mut stmt = db
        .connection()
        .prepare("SELECT * FROM calendar_entries ORDER BY id")
        .unwrap();
    let columns = stmt.column_count();
    let rows = stmt
        .query_map([], |row| (0..columns).map(|i| row.get(i)).collect())
        .unwrap();
    rows.collect::<Result<_, _>>().unwrap()
}

// Without this an entry nobody sees any more could come back, alone or in another booking.
#[rstest]
fn an_entry_of_an_archived_booking_cannot_be_changed(#[values(By::Update, By::Link)] by: By) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let anna = add_customer(&db, "Anna");
    let (archived, other) = (add_booking(&db, anna), add_booking(&db, anna));
    let entry = db
        .add_entry(&linked(studio, ten_to_eleven(), EntryLink::Booking(archived)), TODAY)
        .unwrap();
    archive_raw(&db, "bookings", archived.0);
    let before = stored_rows(&db);

    let result = match by {
        By::Link => db.link_entry(entry.id, other, TODAY),
        _ => db.update_entry(entry.id, &new_entry(studio, None, ten_to_eleven()), TODAY),
    };

    assert!(
        matches!(&result, Err(StorageError::EntryNotFound { id }) if *id == entry.id),
        "{result:?}"
    );
    assert_eq!(stored_rows(&db), before);
}

#[test]
fn a_cancelled_bookings_entries_leave_the_calendar_but_not_the_booking() {
    for status in BookingStatus::ALL {
        let tmp = tempfile::tempdir().unwrap();
        let db = open(&tmp);
        let studio = add_studio(&db, "A");
        let booking = NewBooking {
            status,
            ..new_booking(add_customer(&db, "Anna"), DAY)
        };
        let booking = db.add_booking(&booking).unwrap().id;
        let new = linked(studio, ten_to_eleven(), EntryLink::Booking(booking));
        let entry = db.add_entry(&new, TODAY).unwrap();
        let alone = db.add_entry(&new_entry(studio, None, ten_to_eleven()), TODAY).unwrap();

        let expected = if status == BookingStatus::Cancelled {
            vec![alone]
        } else {
            vec![entry.clone(), alone]
        };
        assert_eq!(db.entries_in(&everything()).unwrap(), expected, "{status:?}");
        assert_eq!(db.entries_of_booking(booking).unwrap(), [entry], "{status:?}");
    }
}

#[test]
fn a_bookings_entries_are_only_its_own_by_start_then_id() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let anna = add_customer(&db, "Anna");
    let (booking, other) = (add_booking(&db, anna), add_booking(&db, anna));
    let add = |time, booking| {
        db.add_entry(&linked(studio, time, EntryLink::Booking(booking)), TODAY)
            .unwrap()
    };
    let late = add(range("2026-03-30T12:00:00Z", "2026-03-30T13:00:00Z"), booking);
    let early = add(ten_to_eleven(), booking);
    let early_too = add(ten_to_eleven(), booking);
    add(ten_to_eleven(), other);

    assert_eq!(db.entries_of_booking(booking).unwrap(), [early, early_too, late]);
    assert_eq!(db.entries_of_booking(BookingId::new()).unwrap(), []);
}

#[test]
fn a_customers_entries_are_their_standalone_ones_and_those_of_their_live_bookings_by_start_then_id() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let (anna, bert) = (add_customer(&db, "Anna"), add_customer(&db, "Bert"));
    let add = |time, link| db.add_entry(&linked(studio, time, link), TODAY).unwrap();
    // An entry lies on its booking's day, so a past entry needs a booking of a past day.
    let booking_on = |customer, status, day| {
        db.add_booking(&NewBooking {
            status,
            ..new_booking(customer, day)
        })
        .unwrap()
        .id
    };
    let booking_with = |customer, status| booking_on(customer, status, DAY);
    let late_time = range("2026-03-30T12:00:00Z", "2026-03-30T13:00:00Z");
    let past_time = range("2026-03-01T12:00:00Z", "2026-03-01T13:00:00Z");
    let confirmed = booking_with(anna, BookingStatus::Confirmed);
    let done = booking_with(anna, BookingStatus::Done);
    let cancelled = booking_with(anna, BookingStatus::Cancelled);
    let archived = booking_with(anna, BookingStatus::Confirmed);
    let past_booking = booking_on(anna, BookingStatus::Confirmed, date(2026, 3, 1));
    let berts = booking_with(bert, BookingStatus::Confirmed);

    let late = add(late_time, EntryLink::Standalone(Some(anna)));
    let early = add(ten_to_eleven(), EntryLink::Standalone(Some(anna)));
    let early_too = add(ten_to_eleven(), EntryLink::Booking(confirmed));
    let past = add(past_time, EntryLink::Booking(past_booking));
    let of_done = add(late_time, EntryLink::Booking(done));
    add(ten_to_eleven(), EntryLink::Standalone(Some(bert)));
    add(ten_to_eleven(), EntryLink::Standalone(None));
    add(ten_to_eleven(), EntryLink::Booking(cancelled));
    add(ten_to_eleven(), EntryLink::Booking(archived));
    add(ten_to_eleven(), EntryLink::Booking(berts));
    archive_raw(&db, "bookings", archived.0);

    let found = db.entries_of_customer(anna).unwrap();

    assert_eq!(found, [past, early, early_too, late, of_done]);
    assert_eq!(db.entries_of_customer(CustomerId::new()).unwrap(), []);
}

// Each guard on its own: the booking is the customer's, and only its status or its archiving leaves the entry out.
#[rstest]
#[case::cancelled(BookingStatus::Cancelled, false)]
#[case::archived(BookingStatus::Confirmed, true)]
fn an_entry_of_a_booking_that_takes_no_time_is_not_the_customers(
    #[case] status: BookingStatus,
    #[case] archived: bool,
) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let anna = add_customer(&db, "Anna");
    let booking = NewBooking {
        status,
        ..new_booking(anna, DAY)
    };
    let booking = db.add_booking(&booking).unwrap().id;
    db.add_entry(&linked(studio, ten_to_eleven(), EntryLink::Booking(booking)), TODAY)
        .unwrap();
    if archived {
        archive_raw(&db, "bookings", booking.0);
    }

    assert_eq!(db.entries_of_customer(anna).unwrap(), []);
}

// The page of a customer reads this after every change of entries (ADR 0008): it searches the customer's index.
#[test]
fn a_customers_entries_are_searched_by_the_customer_index() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);

    let mut stmt = db
        .connection()
        .prepare(&format!("EXPLAIN QUERY PLAN {}", select(OF_CUSTOMER)))
        .unwrap();
    let plan: Vec<String> = stmt
        .query_map((0, BookingStatus::Cancelled.key()), |r| r.get(3))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();

    assert_eq!(
        plan,
        [
            "MULTI-INDEX OR",
            "INDEX 1",
            "SEARCH calendar_entries USING INDEX entries_by_customer (customer_id=?)",
            "INDEX 2",
            "LIST SUBQUERY 1",
            "SEARCH bookings USING INDEX bookings_by_customer (customer_id=?)",
            "SEARCH calendar_entries USING INDEX entries_by_booking (booking_id=?)",
            "USE TEMP B-TREE FOR ORDER BY"
        ]
    );
}

// Deletes and counts take every row, whatever the booking's state: nothing may be left behind that names the studio or
// the type.
#[rstest]
#[case::cancelled(false)]
#[case::archived(true)]
fn the_hidden_entries_of_a_booking_are_counted_and_deleted_with_their_studio(#[case] archived: bool) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let kind = oh3_core::SEED_ENTRY_TYPES[0].0;
    let anna = add_customer(&db, "Anna");
    let booking = add_booking(&db, anna);
    let new = NewEntry {
        kind: Some(kind),
        ..linked(studio, ten_to_eleven(), EntryLink::Booking(booking))
    };
    let first = db.add_entry(&new, TODAY).unwrap();
    db.add_entry(&new, TODAY).unwrap();
    if archived {
        archive_raw(&db, "bookings", booking.0);
    } else {
        let cancelled = NewBooking {
            status: BookingStatus::Cancelled,
            ..new_booking(anna, DAY)
        };
        db.update_booking(booking, &cancelled, TODAY).unwrap();
    }
    assert_eq!(links(&db), [], "setup: hidden");

    let counts = || {
        (
            db.entry_count_for_studio(studio).unwrap(),
            db.entry_count_for_type(kind).unwrap(),
        )
    };
    assert_eq!(counts(), (2, 2));
    db.delete_entry(first.id).unwrap();
    assert_eq!(counts(), (1, 1));
    db.delete_entry_type(kind).unwrap();
    assert_eq!(counts(), (1, 0));
    db.delete_studio(studio).unwrap();
    assert_eq!(counts(), (0, 0));
}

// The day the booking has now decides, not the one the entry was made on.
#[test]
fn an_entry_moved_with_its_booking_can_be_saved_on_the_new_day_only() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let anna = add_customer(&db, "Anna");
    let booking = add_booking(&db, anna);
    let new = linked(studio, ten_to_eleven(), EntryLink::Booking(booking));
    let entry = db.add_entry(&new, TODAY).unwrap();
    db.update_booking(booking, &new_booking(anna, date(2026, 12, 1)), TODAY)
        .unwrap();

    let on_the_old_day = db.update_entry(entry.id, &new, TODAY);

    assert!(
        matches!(&on_the_old_day, Err(StorageError::EntryNotOnBookingDay { day }) if *day == date(2026, 12, 1)),
        "{on_the_old_day:?}"
    );
    // Later than the 10:00 to 11:00 it was moved to, so the save shows.
    let later = range("2026-12-01T12:00:00Z", "2026-12-01T13:00:00Z");
    db.update_entry(entry.id, &linked(studio, later, EntryLink::Booking(booking)), TODAY)
        .unwrap();
    assert_eq!(
        db.entries_of_booking(booking).unwrap(),
        [CalendarEntry { time: later, ..entry }]
    );
}
