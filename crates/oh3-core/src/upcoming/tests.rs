//! Tests of what counts as still to come and of what a deleted customer is refused.

use jiff::civil::date;
use rstest::rstest;
use uuid::Uuid;

use super::*;
use crate::{BookingId, BookingInfo};

const ANNA: CustomerId = CustomerId(Uuid::from_u128(1));
const BERT: CustomerId = CustomerId(Uuid::from_u128(2));
const BOOKING: BookingId = BookingId(Uuid::from_u128(3));
const TODAY: Date = date(2026, 6, 1);
const YESTERDAY: Date = date(2026, 5, 31);

#[rstest]
#[case::yesterday(YESTERDAY, false)]
#[case::today(TODAY, true)]
#[case::tomorrow(date(2026, 6, 2), true)]
fn bookings_are_upcoming_from_today_on(#[case] day: Date, #[case] upcoming: bool) {
    assert_eq!(is_upcoming(day, TODAY), upcoming);
}

#[rstest]
#[case::yesterday(YESTERDAY, true)]
#[case::today(TODAY, false)]
#[case::tomorrow(date(2026, 6, 2), false)]
fn bookings_are_overdue_before_today(#[case] day: Date, #[case] overdue: bool) {
    assert_eq!(is_overdue(day, TODAY), overdue);
}

#[rstest]
#[case::today(BookingStatus::Confirmed, TODAY, Some(ANNA))]
#[case::requested(BookingStatus::Requested, TODAY, Some(ANNA))]
#[case::done(BookingStatus::Done, TODAY, Some(ANNA))]
#[case::cancelled(BookingStatus::Cancelled, TODAY, None)]
#[case::yesterday(BookingStatus::Confirmed, YESTERDAY, None)]
fn a_booking_is_upcoming_for_its_customer_from_today_on_unless_it_is_cancelled(
    #[case] status: BookingStatus,
    #[case] day: Date,
    #[case] expected: Option<CustomerId>,
) {
    assert_eq!(booking_upcoming_for(ANNA, status, day, TODAY), expected);
}

fn range(start: &str, end: &str) -> TimeRange {
    TimeRange::new(start.parse().unwrap(), end.parse().unwrap()).unwrap()
}

// Today, 2026-06-01, begins at 2026-05-31 22:00 UTC in Berlin.
#[rstest]
#[case::today(Some(ANNA), range("2026-06-01T10:00Z", "2026-06-01T11:00Z"), Some(ANNA))]
#[case::for_nobody(None, range("2026-06-01T10:00Z", "2026-06-01T11:00Z"), None)]
#[case::until_midnight(Some(ANNA), range("2026-05-31T21:00Z", "2026-05-31T22:00Z"), None)]
#[case::into_today(Some(ANNA), range("2026-05-31T21:00Z", "2026-05-31T22:00:01Z"), Some(ANNA))]
fn an_entry_on_its_own_is_upcoming_for_its_customer_if_it_ends_after_today_began(
    #[case] customer: Option<CustomerId>,
    #[case] time: TimeRange,
    #[case] expected: Option<CustomerId>,
) {
    assert_eq!(
        entry_upcoming_for(EntryLink::Standalone(customer), &time, None, TODAY),
        expected
    );
}

fn booking(status: BookingStatus, day: Date) -> Booking {
    Booking {
        id: BOOKING,
        customer: ANNA,
        day,
        status,
        paid: false,
        details: BookingInfo::default(),
    }
}

// The booking alone decides: its time says the opposite in each case.
#[rstest]
#[case::upcoming(Some(booking(BookingStatus::Editing, TODAY)), "2026-05-01", Some(ANNA))]
#[case::cancelled(Some(booking(BookingStatus::Cancelled, TODAY)), "2026-06-01", None)]
#[case::past(Some(booking(BookingStatus::Editing, YESTERDAY)), "2026-06-01", None)]
#[case::unknown(None, "2026-06-01", None)]
fn an_entry_of_a_booking_is_upcoming_for_its_customer_as_the_booking_is(
    #[case] booking: Option<Booking>,
    #[case] day: &str,
    #[case] expected: Option<CustomerId>,
) {
    let time = range(&format!("{day}T10:00Z"), &format!("{day}T11:00Z"));

    assert_eq!(
        entry_upcoming_for(EntryLink::Booking(BOOKING), &time, booking.as_ref(), TODAY),
        expected
    );
}

#[rstest]
#[case::new_for_a_deleted_one(None, Some(ANNA), true, true)]
#[case::of_another_customer_before(Some(BERT), Some(ANNA), true, true)]
#[case::already_so_for_the_same_one(Some(ANNA), Some(ANNA), true, false)]
#[case::not_upcoming_afterwards(Some(ANNA), None, true, false)]
#[case::never_upcoming(None, None, true, false)]
#[case::for_a_customer_who_is_not_deleted(None, Some(ANNA), false, false)]
fn a_deleted_customer_gets_nothing_upcoming_that_was_not_so_for_them_before(
    #[case] before: Option<CustomerId>,
    #[case] after: Option<CustomerId>,
    #[case] deleted: bool,
    #[case] refused: bool,
) {
    assert_eq!(refused_for_deleted(before, after, deleted), refused);
}
