//! The bookings still to be paid and the bookings in editing, for the Overview's to-do panel (ADR 0017, ADR 0025).

use crate::{BookingStatus, BookingSummary};

/// The bookings not paid and not cancelled, past and future, earliest first: by day, then by the start of the first
/// entry (a booking without entries after those with), then by id; the Bookings table's tie rule.
pub fn unpaid(bookings: &[BookingSummary]) -> Vec<&BookingSummary> {
    earliest_first(
        bookings
            .iter()
            .filter(|summary| !summary.booking.paid && summary.booking.status != BookingStatus::Cancelled),
    )
}

/// The bookings with the status Editing, paid or not, past and future, earliest first, in the order of [`unpaid()`].
pub fn editing(bookings: &[BookingSummary]) -> Vec<&BookingSummary> {
    earliest_first(
        bookings
            .iter()
            .filter(|summary| summary.booking.status == BookingStatus::Editing),
    )
}

/// `listed` earliest first: by day, then by the start of the first entry (a booking without entries after those with),
/// then by id; the Bookings table's tie rule.
/// The first entry is `entries[0]`: it relies on `BookingSummary.entries` being earliest first.
fn earliest_first<'a>(listed: impl Iterator<Item = &'a BookingSummary>) -> Vec<&'a BookingSummary> {
    let mut listed: Vec<&BookingSummary> = listed.collect();
    listed.sort_by_key(|summary| {
        let first_start = summary.entries.first().map(|entry| entry.time.start());
        (
            summary.booking.day,
            first_start.is_none(),
            first_start,
            summary.booking.id,
        )
    });
    listed
}

#[cfg(test)]
mod tests;
