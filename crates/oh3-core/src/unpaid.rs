//! The bookings still to be paid, for the Overview's panel (ADR 0017).

use crate::{BookingStatus, BookingSummary};

/// The bookings not paid and not cancelled, past and future, earliest first: by day, then by the start of the first
/// entry (a booking without entries after those with), then by id; the Bookings table's tie rule.
/// The first entry is `entries[0]`: it relies on `BookingSummary.entries` being earliest first.
pub fn unpaid(bookings: &[BookingSummary]) -> Vec<&BookingSummary> {
    let mut listed: Vec<&BookingSummary> = bookings
        .iter()
        .filter(|summary| !summary.booking.paid && summary.booking.status != BookingStatus::Cancelled)
        .collect();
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
