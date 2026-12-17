//! Tests of the `Database` booking methods.

use jiff::civil::{Date, date};
use oh3_core::{
    BookedEntry, Booking, BookingId, BookingInfo, BookingStatus, BookingSummary, CalendarEntry, CustomerId, EntryLink,
    NewBooking, NewEntry, StudioId, TimeRange,
};
use rstest::rstest;
use rusqlite::types::Value;

use crate::test_support::{
    DAY, TODAY, add_booking, add_customer, add_studio, archive_raw, archived_at, everything, new_booking, new_entry,
    open, range, ten_to_eleven,
};
use crate::{Database, StorageError};

/// The booking `new` as stored under `id`.
fn stored(id: BookingId, new: NewBooking) -> Booking {
    Booking {
        id,
        customer: new.customer,
        day: new.day,
        status: new.status,
        paid: new.paid,
        details: new.details,
    }
}

fn listed(db: &Database) -> Vec<Booking> {
    db.bookings()
        .unwrap()
        .into_iter()
        .map(|summary| summary.booking)
        .collect()
}

/// Stores an entry of `booking`.
fn enter(db: &Database, studio: StudioId, booking: BookingId, time: TimeRange) -> CalendarEntry {
    db.add_entry(
        &NewEntry {
            link: EntryLink::Booking(booking),
            ..new_entry(studio, None, time)
        },
        TODAY,
    )
    .unwrap()
}

/// Every entry's id and stored seconds, whatever its booking, by id.
fn stored_times(db: &Database) -> Vec<(Vec<u8>, i64, i64)> {
    db.connection()
        .prepare("SELECT id, starts_at, ends_at FROM calendar_entries ORDER BY id")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[rstest]
#[case::every_field(true)]
#[case::no_texts_and_no_people(false)]
fn an_added_booking_reads_back(#[case] filled: bool, #[values(false, true)] paid: bool) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let mut new = new_booking(add_customer(&db, "Anna"), DAY);
    new.status = BookingStatus::Editing;
    new.paid = paid;
    if !filled {
        new.details = BookingInfo::default();
    }

    let added = db.add_booking(&new).unwrap();

    assert_eq!(added, stored(added.id, new));
    assert_eq!(added.id.0.get_version_num(), 7);
    assert_eq!(
        db.bookings().unwrap(),
        [BookingSummary {
            booking: added,
            entries: Vec::new()
        }]
    );
}

#[test]
fn bookings_are_listed_by_day_then_id_without_the_archived_ones() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let anna = add_customer(&db, "Anna");
    let add = |day: Date, status: BookingStatus| {
        let new = NewBooking {
            status,
            ..new_booking(anna, day)
        };
        db.add_booking(&new).unwrap()
    };
    let later = add(date(2026, 12, 1), BookingStatus::Confirmed);
    let first = add(date(2026, 4, 1), BookingStatus::Cancelled);
    let second = add(date(2026, 4, 1), BookingStatus::Requested);
    let archived = add(date(2026, 4, 2), BookingStatus::Confirmed);
    archive_raw(&db, "bookings", archived.id.0);

    assert_eq!(listed(&db), [first, second, later]);
}

#[test]
fn every_booking_is_listed_with_its_own_entries_by_start() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let (a, b) = (add_studio(&db, "A"), add_studio(&db, "B"));
    let anna = add_customer(&db, "Anna");
    let (first, second, archived) = (add_booking(&db, anna), add_booking(&db, anna), add_booking(&db, anna));
    let late = enter(&db, a, first, range("2026-03-30T12:00:00Z", "2026-03-30T13:00:00Z"));
    let other = enter(&db, a, second, ten_to_eleven());
    let early = enter(&db, b, first, ten_to_eleven());
    let early_too = enter(&db, a, first, ten_to_eleven());
    enter(&db, a, archived, ten_to_eleven());
    archive_raw(&db, "bookings", archived.0);
    db.add_entry(&new_entry(a, None, ten_to_eleven()), TODAY).unwrap();

    let found: Vec<_> = db
        .bookings()
        .unwrap()
        .into_iter()
        .map(|s| (s.booking.id, s.entries))
        .collect();

    let booked = |entry: &CalendarEntry| BookedEntry {
        id: entry.id,
        studio: entry.studio,
        time: entry.time,
    };
    assert_eq!(
        found,
        [
            (first, vec![booked(&early), booked(&early_too), booked(&late)]),
            (second, vec![booked(&other)])
        ]
    );
}

// Only a file changed outside the app holds such rows; the CHECKs are switched off to write them.
#[rstest]
#[case::day("day", Value::Text("2026-02-30".to_owned()), "day")]
#[case::status("status", Value::Text("deleted".to_owned()), "unknown status \"deleted\"")]
#[case::title("title", Value::Text("x".repeat(101)), "title: Some(TooLong { max: 100 })")]
#[case::people("people", Value::Integer(1000), "people: Some(InvalidPeople)")]
fn a_stored_booking_breaking_the_rules_is_an_error_naming_it(
    #[case] column: &str,
    #[case] value: Value,
    #[case] reason_part: &str,
) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let id = add_booking(&db, add_customer(&db, "Anna"));
    db.connection()
        .execute_batch("PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    db.connection()
        .execute(&format!("UPDATE bookings SET {column} = ?1"), [value])
        .unwrap();

    let result = db.bookings();

    assert!(
        matches!(&result, Err(StorageError::InvalidBooking { id: found, reason })
            if *found == id && reason.contains(reason_part)),
        "{result:?}"
    );
}

#[test]
fn a_booking_with_a_broken_entry_is_an_error_naming_the_entry() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let booking = add_booking(&db, add_customer(&db, "Anna"));
    let entry = enter(&db, add_studio(&db, "A"), booking, ten_to_eleven());
    db.connection()
        .execute_batch("PRAGMA ignore_check_constraints = ON; UPDATE calendar_entries SET ends_at = starts_at;")
        .unwrap();

    let result = db.bookings();

    assert!(
        matches!(&result, Err(StorageError::InvalidEntry { id, reason })
            if *id == entry.id && reason == "the end is not after the start"),
        "{result:?}"
    );
}

/// The customer a booking may not have: unknown, or archived.
fn missing_customer(db: &Database, archived: bool) -> CustomerId {
    if archived {
        let id = add_customer(db, "Old");
        archive_raw(db, "customers", id.0);
        id
    } else {
        CustomerId::new()
    }
}

#[rstest]
fn adding_a_booking_for_a_customer_who_is_not_there_fails_and_writes_nothing(#[values(false, true)] archived: bool) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let customer = missing_customer(&db, archived);

    let result = db.add_booking(&new_booking(customer, DAY));

    assert!(
        matches!(&result, Err(StorageError::CustomerNotFound { id }) if *id == customer),
        "{result:?}"
    );
    assert_eq!(db.bookings().unwrap(), []);
}

#[test]
fn update_changes_every_field_of_only_that_booking() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let (anna, otto) = (add_customer(&db, "Anna"), add_customer(&db, "Otto"));
    let (first, second) = (add_booking(&db, anna), add_booking(&db, anna));
    let changed = NewBooking {
        customer: otto,
        day: date(2026, 4, 1),
        status: BookingStatus::Cancelled,
        paid: true,
        details: BookingInfo::default(),
    };

    db.update_booking(first, &changed, TODAY).unwrap();

    assert_eq!(
        listed(&db),
        [stored(second, new_booking(anna, DAY)), stored(first, changed)]
    );
}

#[rstest]
#[case::unknown(false)]
#[case::archived(true)]
fn updating_a_booking_that_is_not_there_fails_and_changes_nothing(#[case] archived: bool) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let anna = add_customer(&db, "Anna");
    let kept = add_booking(&db, anna);
    let id = if archived {
        archive_raw(&db, "bookings", kept.0);
        kept
    } else {
        BookingId::new()
    };

    let result = db.update_booking(id, &new_booking(anna, date(2026, 4, 1)), TODAY);

    assert!(
        matches!(&result, Err(StorageError::BookingNotFound { id: found }) if *found == id),
        "{result:?}"
    );
    let day: String = db
        .connection()
        .query_row("SELECT day FROM bookings", [], |r| r.get(0))
        .unwrap();
    assert_eq!(day, "2026-03-30");
}

#[rstest]
fn updating_to_a_customer_who_is_not_there_fails_and_changes_nothing(#[values(false, true)] archived: bool) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let anna = add_customer(&db, "Anna");
    let id = add_booking(&db, anna);
    let customer = missing_customer(&db, archived);

    let result = db.update_booking(id, &new_booking(customer, date(2026, 4, 1)), TODAY);

    assert!(
        matches!(&result, Err(StorageError::CustomerNotFound { id }) if *id == customer),
        "{result:?}"
    );
    assert_eq!(listed(&db), [stored(id, new_booking(anna, DAY))]);
}

#[test]
fn a_booking_keeps_its_archived_customer_when_edited() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let anna = add_customer(&db, "Anna");
    let id = add_booking(&db, anna);
    archive_raw(&db, "customers", anna.0);
    let changed = new_booking(anna, date(2026, 4, 1));

    let result = db.update_booking(id, &changed, TODAY);

    assert!(result.is_ok(), "{result:?}");
    assert_eq!(listed(&db), [stored(id, changed)]);
}

#[rstest]
fn paid_alone_is_changed_either_way(#[values(false, true)] paid: bool) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let anna = add_customer(&db, "Anna");
    let unchanged = new_booking(anna, DAY);
    let id = db
        .add_booking(&NewBooking {
            paid: !paid,
            ..unchanged.clone()
        })
        .unwrap()
        .id;
    let changed = NewBooking { paid, ..unchanged };

    db.update_booking(id, &changed, TODAY).unwrap();

    assert_eq!(listed(&db), [stored(id, changed)]);
}

// The rule for deleted customers (ADR 0014) looks at the customer, the status and the day only: the payment of an
// upcoming booking of a deleted customer can still be recorded or taken back.
#[rstest]
fn paid_alone_is_changed_on_an_upcoming_booking_of_an_archived_customer(#[values(false, true)] paid: bool) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let anna = add_customer(&db, "Anna");
    let upcoming = new_booking(anna, TODAY);
    let id = db
        .add_booking(&NewBooking {
            paid: !paid,
            ..upcoming.clone()
        })
        .unwrap()
        .id;
    archive_raw(&db, "customers", anna.0);
    let changed = NewBooking { paid, ..upcoming };

    let result = db.update_booking(id, &changed, TODAY);

    assert!(result.is_ok(), "{result:?}");
    assert_eq!(listed(&db), [stored(id, changed)]);
}

// From a day in winter time to one in summer time: 11:07 in Berlin is 10:07 UTC, then 09:07 UTC.
#[test]
fn changing_the_day_moves_every_entry_of_the_booking_at_the_same_wall_clock_times() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let anna = add_customer(&db, "Anna");
    let winter = date(2026, 3, 28);
    let id = db.add_booking(&new_booking(anna, winter)).unwrap().id;
    let other = db.add_booking(&new_booking(anna, winter)).unwrap().id;
    let morning = range("2026-03-28T10:07:00Z", "2026-03-28T11:00:00Z");
    let to_midnight = range("2026-03-28T21:00:00Z", "2026-03-28T23:00:00Z");
    let moving = [enter(&db, studio, id, morning), enter(&db, studio, id, to_midnight)];
    let staying = [
        enter(&db, studio, other, morning),
        db.add_entry(&new_entry(studio, None, morning), TODAY).unwrap(),
    ];

    db.update_booking(id, &new_booking(anna, date(2026, 3, 30)), TODAY)
        .unwrap();

    let times = [
        range("2026-03-30T09:07:00Z", "2026-03-30T10:00:00Z"),
        range("2026-03-30T20:00:00Z", "2026-03-30T22:00:00Z"),
    ];
    let [first, second] = moving;
    let moved = [
        CalendarEntry {
            time: times[0],
            ..first
        },
        CalendarEntry {
            time: times[1],
            ..second
        },
    ];
    assert_eq!(db.entries_of_booking(id).unwrap(), moved);
    let [others, alone] = staying;
    assert_eq!(db.entries_in(&everything()).unwrap()[..2], [others, alone]);
}

// The clock skips 02:00 to 03:00 on 2026-03-29. The entry that could move is stored first.
#[test]
fn a_day_that_lacks_the_times_of_an_entry_is_refused_and_nothing_moves() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let anna = add_customer(&db, "Anna");
    let id = add_booking(&db, anna);
    enter(&db, studio, id, range("2026-03-29T22:30:00Z", "2026-03-29T23:00:00Z"));
    let stuck = enter(&db, studio, id, range("2026-03-30T00:15:00Z", "2026-03-30T02:00:00Z"));
    let before = stored_times(&db);
    let skipping = date(2026, 3, 29);

    let result = db.update_booking(id, &new_booking(anna, skipping), TODAY);

    assert!(
        matches!(&result, Err(StorageError::EntryCannotMove { id, day }) if (*id, *day) == (stuck.id, skipping)),
        "{result:?}"
    );
    assert_eq!(listed(&db), [stored(id, new_booking(anna, DAY))]);
    assert_eq!(stored_times(&db), before);
}

// The clock shows 02:15 to 02:45 twice on 2026-10-25. Moving an entry of the second time onto its own day would put it
// an hour earlier, so an edit that keeps the day must not move at all.
#[test]
fn an_edit_that_keeps_the_day_leaves_the_entries_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let anna = add_customer(&db, "Anna");
    let day = date(2026, 10, 25);
    let id = db.add_booking(&new_booking(anna, day)).unwrap().id;
    let second_time = range("2026-10-25T01:15:00Z", "2026-10-25T01:45:00Z");
    let entry = enter(&db, add_studio(&db, "A"), id, second_time);

    db.update_booking(
        id,
        &NewBooking {
            status: BookingStatus::Done,
            ..new_booking(anna, day)
        },
        TODAY,
    )
    .unwrap();

    assert_eq!(db.entries_of_booking(id).unwrap(), [entry]);
}

#[test]
fn archiving_hides_the_booking_and_its_entries_and_keeps_every_row() {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let studio = add_studio(&db, "A");
    let anna = add_customer(&db, "Anna");
    let (gone, kept) = (add_booking(&db, anna), add_booking(&db, anna));
    enter(&db, studio, gone, ten_to_eleven());
    let before = stored_times(&db);

    db.archive_booking(gone, "2026-06-10T12:00:00.5Z".parse().unwrap())
        .unwrap();

    assert_eq!(listed(&db), [stored(kept, new_booking(anna, DAY))]);
    assert_eq!(db.entries_of_booking(gone).unwrap(), []);
    assert_eq!(db.entries_in(&everything()).unwrap(), []);
    assert_eq!(
        archived_at(&db, "bookings", gone.0),
        Some(1_781_092_800),
        "2026-06-10 12:00 UTC"
    );
    assert_eq!(archived_at(&db, "bookings", kept.0), None);
    assert_eq!(stored_times(&db), before);
}

#[rstest]
#[case::unknown(false)]
#[case::archived(true)]
fn archiving_a_booking_that_is_not_there_fails_and_changes_nothing(#[case] archived: bool) {
    let tmp = tempfile::tempdir().unwrap();
    let db = open(&tmp);
    let stored = add_booking(&db, add_customer(&db, "Anna"));
    let id = if archived {
        archive_raw(&db, "bookings", stored.0);
        stored
    } else {
        BookingId::new()
    };
    let before = archived_at(&db, "bookings", stored.0);

    let result = db.archive_booking(id, "2026-06-10T12:00:00Z".parse().unwrap());

    assert!(
        matches!(&result, Err(StorageError::BookingNotFound { id: found }) if *found == id),
        "{result:?}"
    );
    assert_eq!(archived_at(&db, "bookings", stored.0), before);
}
