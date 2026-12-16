//! What the day view on a booking's page takes from the booking: where it starts, and the line above it.

use oh3_core::{BookingId, DEFAULT_TOP_HOUR, clip_to_day};
use rust_i18n::t;

use crate::app::directory::Directory;

/// The hour at the top when the calendar opens: an hour before the first entry of `booking` as far as the app knows any,
/// else the default one, as without a booking. It may be before midnight: the scroll range ends there. The list of bookings
/// has the times, and is there when the page opens, unlike the entries.
pub(super) fn top_hour(booking: Option<BookingId>, directory: &Directory) -> f32 {
    let summary = booking.and_then(|id| directory.booking(id));
    let starts = summary.into_iter().flat_map(|summary| {
        let times = summary.entries.iter().map(|entry| entry.time);
        times.filter_map(|time| clip_to_day(&time, summary.booking.day))
    });
    let first = starts.map(|(start, _)| start).min();
    first.map_or(f32::from(DEFAULT_TOP_HOUR), |start| f32::from(start) / 60.0 - 1.0)
}

/// The line above the day: a cancelled booking's entries are drawn here, but in no calendar.
pub(super) fn note(booking: BookingId, directory: &Directory) -> Option<String> {
    let cancelled = !directory.booking(booking)?.booking.status.occupies();
    cancelled.then(|| t!("calendar.booking_cancelled").into_owned())
}
