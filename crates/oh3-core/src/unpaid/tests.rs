//! Tests of which bookings are unpaid and in which order they come.

use jiff::civil::{Date, date};
use rstest::rstest;
use uuid::Uuid;

use super::*;
use crate::{BookedEntry, Booking, BookingId, BookingInfo, BookingStatus, CustomerId, EntryId, StudioId, TimeRange};

/// The booking `n` on `day`, unpaid and confirmed, without entries.
fn booking(n: u128, day: Date) -> BookingSummary {
    BookingSummary {
        booking: Booking {
            id: BookingId(Uuid::from_u128(n)),
            customer: CustomerId(Uuid::from_u128(1)),
            day,
            status: BookingStatus::Confirmed,
            paid: false,
            details: BookingInfo::default(),
        },
        entries: Vec::new(),
    }
}

/// `summary` with one entry from `start` to `end`.
fn starting(mut summary: BookingSummary, start: &str, end: &str) -> BookingSummary {
    summary.entries.push(BookedEntry {
        id: EntryId(Uuid::from_u128(9)),
        studio: StudioId(Uuid::from_u128(9)),
        time: TimeRange::new(start.parse().unwrap(), end.parse().unwrap()).unwrap(),
    });
    summary
}

fn ids(list: &[&BookingSummary]) -> Vec<u128> {
    list.iter().map(|summary| summary.booking.id.0.as_u128()).collect()
}

const DAY: Date = date(2026, 6, 1);

#[test]
fn no_bookings_list_none() {
    assert_eq!(ids(&unpaid(&[])), Vec::<u128>::new());
}

#[test]
fn a_paid_booking_is_left_out() {
    let mut paid = booking(1, DAY);
    paid.booking.paid = true;
    let bookings = [paid, booking(2, DAY)];

    assert_eq!(ids(&unpaid(&bookings)), [2]);
}

#[test]
fn an_unpaid_cancelled_booking_is_left_out() {
    let mut cancelled = booking(1, DAY);
    cancelled.booking.status = BookingStatus::Cancelled;
    let bookings = [cancelled, booking(2, DAY)];

    assert_eq!(ids(&unpaid(&bookings)), [2]);
}

#[rstest]
#[case::requested(BookingStatus::Requested)]
#[case::confirmed(BookingStatus::Confirmed)]
#[case::editing(BookingStatus::Editing)]
#[case::done(BookingStatus::Done)]
fn an_unpaid_booking_of_any_other_status_is_listed(#[case] status: BookingStatus) {
    let mut summary = booking(1, DAY);
    summary.booking.status = status;
    let bookings = [summary];

    assert_eq!(ids(&unpaid(&bookings)), [1]);
}

#[test]
fn bookings_come_by_day_whatever_the_input_order() {
    let bookings = [
        booking(1, date(2026, 6, 3)),
        booking(2, date(2026, 5, 1)),
        booking(3, date(2026, 6, 2)),
    ];

    assert_eq!(ids(&unpaid(&bookings)), [2, 3, 1]);
}

#[test]
fn bookings_of_a_day_come_by_the_start_of_their_first_entry() {
    let bookings = [
        starting(booking(1, DAY), "2026-06-01T12:00:00Z", "2026-06-01T13:00:00Z"),
        starting(booking(2, DAY), "2026-06-01T08:00:00Z", "2026-06-01T09:00:00Z"),
    ];

    assert_eq!(ids(&unpaid(&bookings)), [2, 1]);
}

#[test]
fn a_booking_comes_by_its_first_entry_not_its_last() {
    let early_and_late = starting(
        starting(booking(1, DAY), "2026-06-01T08:00:00Z", "2026-06-01T09:00:00Z"),
        "2026-06-01T14:00:00Z",
        "2026-06-01T15:00:00Z",
    );
    let bookings = [
        starting(booking(2, DAY), "2026-06-01T10:00:00Z", "2026-06-01T11:00:00Z"),
        early_and_late,
    ];

    assert_eq!(ids(&unpaid(&bookings)), [1, 2]);
}

#[test]
fn a_booking_without_entries_comes_after_those_with_on_its_day() {
    let bookings = [
        booking(1, DAY),
        starting(booking(2, DAY), "2026-06-01T12:00:00Z", "2026-06-01T13:00:00Z"),
    ];

    assert_eq!(ids(&unpaid(&bookings)), [2, 1]);
}

#[test]
fn bookings_of_a_day_and_start_come_by_id() {
    let bookings = [
        starting(booking(2, DAY), "2026-06-01T08:00:00Z", "2026-06-01T09:00:00Z"),
        starting(booking(1, DAY), "2026-06-01T08:00:00Z", "2026-06-01T10:00:00Z"),
    ];

    assert_eq!(ids(&unpaid(&bookings)), [1, 2]);
}

#[test]
fn bookings_without_entries_on_a_day_come_by_id() {
    let bookings = [booking(2, DAY), booking(1, DAY)];

    assert_eq!(ids(&unpaid(&bookings)), [1, 2]);
}
