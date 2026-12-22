//! What the day view on a booking's page takes from the booking: where it starts, and the line above it.

use oh3_core::{BookingId, DEFAULT_TOP_HOUR, clip_to_day};
use rust_i18n::t;

use oh3_ui::directory::Directory;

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

/// The line above the day: a cancelled booking's entries are drawn here, but in no calendar; then, with `rest`, that
/// the day is a rest day.
pub(super) fn note(booking: BookingId, directory: &Directory, rest: bool) -> Option<String> {
    let cancelled = directory
        .booking(booking)
        .is_some_and(|summary| !summary.booking.status.occupies());
    let parts: Vec<_> = [
        cancelled.then(|| t!("calendar.booking_cancelled")),
        rest.then(|| t!("calendar.rest_day")),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use oh3_core::{BookingSummary, moved_to_day};
    use oh3_ui::test_support::{booking, booking_id, with_entry};

    /// The booking 1 with entries from and to these hours.
    fn with(entries: &[(u8, u8)]) -> BookingSummary {
        let booking = booking(1, 1, date(2026, 12, 18));
        entries
            .iter()
            .fold(booking, |booking, &(from, to)| with_entry(booking, 1, from, to))
    }

    #[rstest::rstest]
    #[case::the_earliest_whatever_the_order(&[(16, 17), (13, 14), (18, 20)], Some(1), 12.0)]
    #[case::before_midnight_is_left_to_the_scroll_range(&[(0, 1)], Some(1), -1.0)]
    #[case::no_entry(&[], Some(1), 9.0)]
    #[case::a_booking_still_to_come(&[(13, 14)], Some(2), 9.0)]
    #[case::no_booking(&[(13, 14)], None, 9.0)]
    fn the_top_hour_is_one_before_the_bookings_first_entry(
        #[case] entries: &[(u8, u8)],
        #[case] page: Option<u128>,
        #[case] hour: f32,
    ) {
        let directory = Directory::of(vec![], vec![with(entries)]);

        assert!((top_hour(page.map(booking_id), &directory) - hour).abs() < 1e-6);
    }

    #[test]
    fn an_entry_off_the_bookings_day_does_not_count() {
        let mut summary = with(&[(8, 9), (13, 14)]);
        summary.entries[0].time = moved_to_day(&summary.entries[0].time, date(2026, 12, 17)).unwrap();

        assert!((top_hour(Some(booking_id(1)), &Directory::of(vec![], vec![summary])) - 12.0).abs() < 1e-6);
    }
}
