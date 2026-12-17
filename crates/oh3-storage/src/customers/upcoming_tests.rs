//! Tests of the rule that a deleted customer gets nothing upcoming again (ADR 0014), through every write that could give
//! it to them. Today is [`TODAY`], [`DAY`].

use jiff::civil::{Date, date};
use jiff::{SignedDuration, Timestamp};
use oh3_core::{
    BookingId, BookingStatus, CalendarEntry, CustomerId, EntryDetails, EntryId, EntryLink, NewBooking, NewEntry,
    StudioId, TimeRange,
};
use rstest::rstest;

use crate::test_support::{
    DAY, TODAY, add_customer, add_studio, archive_raw, new_booking, new_entry, open, range, ten_to_eleven,
};
use crate::{Database, StorageError};

const YESTERDAY: Date = date(2026, 3, 29);
const TOMORROW: Date = date(2026, 3, 31);

/// 12:00 to 13:00 in Berlin on `day`, which is in summer time.
fn noon(day: Date) -> TimeRange {
    range(&format!("{day}T10:00:00Z"), &format!("{day}T11:00:00Z"))
}

/// An open database with a studio and Anna.
struct Fixture {
    _dir: tempfile::TempDir,
    db: Database,
    studio: StudioId,
    anna: CustomerId,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let db = open(&dir);
        let studio = add_studio(&db, "A");
        let anna = add_customer(&db, "Anna");
        Self {
            _dir: dir,
            db,
            studio,
            anna,
        }
    }

    fn entry(&self, time: TimeRange, link: EntryLink) -> NewEntry {
        NewEntry {
            link,
            ..new_entry(self.studio, None, time)
        }
    }

    /// Stores an entry.
    fn enter(&self, time: TimeRange, link: EntryLink) -> CalendarEntry {
        self.db.add_entry(&self.entry(time, link), TODAY).unwrap()
    }

    /// Stores a booking of Anna's.
    fn book(&self, day: Date, status: BookingStatus) -> BookingId {
        self.db.add_booking(&self.booking(day, status)).unwrap().id
    }

    fn booking(&self, day: Date, status: BookingStatus) -> NewBooking {
        NewBooking {
            status,
            ..new_booking(self.anna, day)
        }
    }

    /// Deletes Anna as the app does, which refuses while she has anything upcoming.
    fn delete_anna(&self) {
        self.db
            .archive_customer(self.anna, TODAY, Timestamp::UNIX_EPOCH)
            .unwrap();
    }

    /// Every entry's start, end and link, whatever its booking, by id.
    fn entries(&self) -> Vec<(i64, i64, Option<CustomerId>, Option<BookingId>)> {
        let mut stmt = self
            .db
            .connection()
            .prepare("SELECT starts_at, ends_at, customer_id, booking_id FROM calendar_entries ORDER BY id")
            .unwrap();
        let rows = stmt.query_map([], |row| {
            let customer = row.get::<_, Option<_>>(2)?.map(CustomerId);
            let booking = row.get::<_, Option<_>>(3)?.map(BookingId);
            Ok((row.get(0)?, row.get(1)?, customer, booking))
        });
        rows.unwrap().collect::<Result<_, _>>().unwrap()
    }

    fn is_refused(&self, result: &Result<(), StorageError>) {
        assert!(
            matches!(result, Err(StorageError::UpcomingForDeletedCustomer { id }) if *id == self.anna),
            "{result:?}"
        );
    }
}

// The example the rule is for: her only entry was yesterday, she was deleted, and the entry is dragged to a later day.
#[rstest]
#[case::today(noon(DAY), false)]
#[case::tomorrow(noon(TOMORROW), false)]
#[case::past_midnight(range("2026-03-29T21:00:00Z", "2026-03-29T22:15:00Z"), false)]
#[case::until_midnight(range("2026-03-29T21:00:00Z", "2026-03-29T22:00:00Z"), true)]
#[case::to_the_day_before(noon(date(2026, 3, 28)), true)]
fn a_past_entry_of_a_deleted_customer_moves_only_within_the_past(#[case] to: TimeRange, #[case] allowed: bool) {
    let f = Fixture::new();
    let own = EntryLink::Standalone(Some(f.anna));
    let stored = f.enter(noon(YESTERDAY), own);
    f.delete_anna();
    let before = f.entries();

    let result = f.db.update_entry(stored.id, &f.entry(to, own), TODAY);

    if allowed {
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(f.entries()[0].1, to.end().as_second());
    } else {
        f.is_refused(&result);
        assert_eq!(f.entries(), before);
    }
}

#[test]
fn a_past_entry_of_a_deleted_customer_can_still_get_another_title() {
    let f = Fixture::new();
    let own = EntryLink::Standalone(Some(f.anna));
    let stored = f.enter(noon(YESTERDAY), own);
    f.delete_anna();
    let untitled = NewEntry {
        details: EntryDetails::default(),
        ..f.entry(noon(YESTERDAY), own)
    };

    f.db.update_entry(stored.id, &untitled, TODAY).unwrap();

    let details: Vec<EntryDetails> =
        f.db.entries_of_customer(f.anna)
            .unwrap()
            .into_iter()
            .map(|entry| entry.details)
            .collect();
    assert_eq!(details, [EntryDetails::default()]);
}

// Another running app can delete a customer between this one's question and its write.
#[rstest]
#[case::of_her_own(false)]
#[case::of_her_booking(true)]
fn an_entry_that_was_upcoming_for_a_deleted_customer_can_still_be_changed(#[case] booked: bool) {
    let f = Fixture::new();
    let own = EntryLink::Standalone(Some(f.anna));
    let before = if booked {
        EntryLink::Booking(f.book(DAY, BookingStatus::Confirmed))
    } else {
        own
    };
    let stored = f.enter(ten_to_eleven(), before);
    archive_raw(&f.db, "customers", f.anna.0);

    // Her booking's entry is taken out of it and stays hers.
    let result = f.db.update_entry(stored.id, &f.entry(noon(TOMORROW), own), TODAY);

    assert!(result.is_ok(), "{result:?}");
    let moved = noon(TOMORROW);
    assert_eq!(
        f.entries(),
        [(moved.start().as_second(), moved.end().as_second(), Some(f.anna), None)]
    );
}

// The other example: the cancelled booking did not keep her from being deleted.
#[rstest]
#[case::upcoming(TOMORROW, false)]
#[case::past(YESTERDAY, true)]
fn an_entry_taken_out_of_a_cancelled_booking_stays_a_deleted_customers_only_in_the_past(
    #[case] day: Date,
    #[case] allowed: bool,
) {
    let f = Fixture::new();
    let booking = f.book(day, BookingStatus::Cancelled);
    let stored = f.enter(noon(day), EntryLink::Booking(booking));
    f.delete_anna();
    let before = f.entries();
    let own = EntryLink::Standalone(Some(f.anna));

    let result = f.db.update_entry(stored.id, &f.entry(noon(day), own), TODAY);

    if allowed {
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(f.entries()[0].2, Some(f.anna));
    } else {
        f.is_refused(&result);
        assert_eq!(f.entries(), before);
    }
}

#[test]
fn an_entry_taken_out_of_a_deleted_customers_cancelled_booking_can_be_for_nobody_or_another_customer() {
    let f = Fixture::new();
    let booking = f.book(TOMORROW, BookingStatus::Cancelled);
    let stored = f.enter(noon(TOMORROW), EntryLink::Booking(booking));
    let bert = add_customer(&f.db, "Bert");
    f.delete_anna();

    for customer in [None, Some(bert)] {
        let alone = f.entry(noon(TOMORROW), EntryLink::Standalone(customer));
        f.db.update_entry(stored.id, &alone, TODAY).unwrap();

        assert_eq!(f.entries()[0].2, customer);
    }
}

/// The ways to put an entry into a booking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    Add,
    Update,
    Link,
}

// The booking is hers already; another entry in it would be one more of hers to come. A cancelled or a past one takes
// entries as ever.
#[rstest]
#[case::upcoming(DAY, BookingStatus::Confirmed, false)]
#[case::cancelled(DAY, BookingStatus::Cancelled, true)]
#[case::past(YESTERDAY, BookingStatus::Confirmed, true)]
fn an_upcoming_booking_of_a_deleted_customer_takes_no_more_entries(
    #[values(By::Add, By::Update, By::Link)] by: By,
    #[case] day: Date,
    #[case] status: BookingStatus,
    #[case] allowed: bool,
) {
    let f = Fixture::new();
    let booking = f.book(day, status);
    let alone = (by != By::Add).then(|| f.enter(noon(day), EntryLink::Standalone(None)).id);
    archive_raw(&f.db, "customers", f.anna.0);
    let before = f.entries();
    let new = f.entry(noon(day), EntryLink::Booking(booking));

    let result = match (by, alone) {
        (By::Link, Some(id)) => f.db.link_entry(id, booking, TODAY),
        (By::Update, Some(id)) => f.db.update_entry(id, &new, TODAY),
        _ => f.db.add_entry(&new, TODAY).map(|_| ()),
    };

    if allowed {
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(f.entries()[0].3, Some(booking));
    } else {
        f.is_refused(&result);
        assert_eq!(f.entries(), before);
    }
}

// What has a customer's booking already goes to another booking of theirs: it was upcoming for them before.
#[test]
fn an_entry_moves_between_upcoming_bookings_of_a_deleted_customer() {
    let f = Fixture::new();
    let (from, to) = (
        f.book(DAY, BookingStatus::Confirmed),
        f.book(DAY, BookingStatus::Requested),
    );
    let stored = f.enter(noon(DAY), EntryLink::Booking(from)).id;
    archive_raw(&f.db, "customers", f.anna.0);

    f.db.link_entry(stored, to, TODAY).unwrap();

    assert_eq!(f.entries()[0].3, Some(to));
}

/// Every booking's day and status as stored.
fn bookings(db: &Database) -> Vec<(Date, BookingStatus)> {
    let summaries = db.bookings().unwrap().into_iter();
    summaries
        .map(|summary| (summary.booking.day, summary.booking.status))
        .collect()
}

#[rstest]
#[case::confirmed((DAY, BookingStatus::Cancelled), (DAY, BookingStatus::Confirmed), false)]
#[case::requested((TOMORROW, BookingStatus::Cancelled), (TOMORROW, BookingStatus::Requested), false)]
#[case::moved_to_today((YESTERDAY, BookingStatus::Done), (DAY, BookingStatus::Done), false)]
#[case::moved_while_cancelled((YESTERDAY, BookingStatus::Cancelled), (TOMORROW, BookingStatus::Cancelled), true)]
#[case::confirmed_in_the_past((YESTERDAY, BookingStatus::Cancelled), (YESTERDAY, BookingStatus::Confirmed), true)]
#[case::cancelled_on_its_day((YESTERDAY, BookingStatus::Editing), (YESTERDAY, BookingStatus::Cancelled), true)]
fn a_booking_of_a_deleted_customer_does_not_become_an_upcoming_one(
    #[case] before: (Date, BookingStatus),
    #[case] after: (Date, BookingStatus),
    #[case] allowed: bool,
) {
    let f = Fixture::new();
    let id = f.book(before.0, before.1);
    f.delete_anna();

    let result = f.db.update_booking(id, &f.booking(after.0, after.1), TODAY);

    if allowed {
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(bookings(&f.db), [after]);
    } else {
        f.is_refused(&result);
        assert_eq!(bookings(&f.db), [before]);
    }
}

#[test]
fn a_booking_that_was_upcoming_for_a_deleted_customer_can_still_be_changed() {
    let f = Fixture::new();
    let id = f.book(DAY, BookingStatus::Confirmed);
    archive_raw(&f.db, "customers", f.anna.0);

    f.db.update_booking(id, &f.booking(TOMORROW, BookingStatus::Editing), TODAY)
        .unwrap();

    assert_eq!(bookings(&f.db), [(TOMORROW, BookingStatus::Editing)]);
}

/// Anna with one item, and that item as it would be on another time or with another status.
enum Item {
    Entry(EntryId),
    Booking(BookingId),
}

// The count that blocks the deletion is made in SQL, the rule in oh3-core: they must not part.
#[rstest]
#[case::entry_until_midnight(0, None)]
#[case::entry_until_the_first_second_of_today(1, None)]
#[case::entry_of_today(40_000, None)]
#[case::booking_of_yesterday(0, Some((YESTERDAY, BookingStatus::Confirmed)))]
#[case::booking_of_today(0, Some((DAY, BookingStatus::Confirmed)))]
#[case::cancelled_booking_of_today(0, Some((DAY, BookingStatus::Cancelled)))]
fn what_a_deleted_customer_cannot_get_is_what_keeps_a_customer_from_being_deleted(
    #[case] ends_after_midnight: i64,
    #[case] booked: Option<(Date, BookingStatus)>,
) {
    let f = Fixture::new();
    let own = EntryLink::Standalone(Some(f.anna));
    let midnight: Timestamp = "2026-03-29T22:00:00Z".parse().unwrap();
    let end = midnight + SignedDuration::from_secs(ends_after_midnight);
    let time = TimeRange::new(midnight - SignedDuration::from_hours(1), end).unwrap();
    let write = |item: &Item| match (item, booked) {
        (Item::Booking(id), Some((day, status))) => f.db.update_booking(*id, &f.booking(day, status), TODAY),
        (Item::Entry(id), _) => f.db.update_entry(*id, &f.entry(time, own), TODAY),
        (Item::Booking(_), None) => unreachable!(),
    };
    let item = if booked.is_some() {
        Item::Booking(f.book(YESTERDAY, BookingStatus::Cancelled))
    } else {
        Item::Entry(f.enter(noon(YESTERDAY), own).id)
    };
    write(&item).unwrap();
    let upcoming = f.db.customer_upcoming(f.anna, TODAY).unwrap();
    let blocks = upcoming.bookings + upcoming.entries > 0;
    // Back into the past, so that she can be deleted.
    match &item {
        Item::Booking(id) => {
            f.db.update_booking(*id, &f.booking(YESTERDAY, BookingStatus::Cancelled), TODAY)
        }
        Item::Entry(id) => f.db.update_entry(*id, &f.entry(noon(YESTERDAY), own), TODAY),
    }
    .unwrap();
    f.delete_anna();

    let refused = write(&item).is_err();

    assert_eq!(refused, blocks);
}
