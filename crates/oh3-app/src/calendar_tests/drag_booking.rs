//! Dragging an entry that is part of a booking: it stays on the booking's day. (On the booking's page:
//! `booking_page.rs`.)

use super::drag_entry::app_showing;
use super::*;
use oh3_core::{BookingId, EntryLink};
use oh3_ui::test_support::drag;

const BOOKING: BookingId = BookingId(uuid::Uuid::from_u128(5));

/// [`oh3_calendar::test_support::shooting`], part of [`BOOKING`].
fn shooting() -> CalendarEntry {
    CalendarEntry {
        link: EntryLink::Booking(BOOKING),
        ..oh3_calendar::test_support::shooting()
    }
}

#[rstest::rstest]
#[case::sideways_and_down("Do 17.12.", "14:10", Some(("13:30", "15:30")))]
#[case::sideways_alone("Do 17.12.", "10:40", None)]
#[case::down("Mo 14.12.", "14:10", Some(("13:30", "15:30")))]
fn a_bookings_entry_moved_in_the_week_stays_in_its_column(
    #[case] header: &str,
    #[case] drop: &str,
    #[case] expected: Option<(&str, &str)>,
) {
    let (mut harness, worker) = app_showing(vec![shooting()]);
    let (from, to) = (point(&harness, "Mo 14.12.", "10:40"), point(&harness, header, drop));

    drag(&mut harness, from, to);

    let update = expected.map(|(start, end)| update_of(shooting(), range(TODAY, start, end)));
    assert_eq!(worker.commands(), Vec::from_iter(update));
    let shown = expected.unwrap_or(("10:00", "12:00"));
    assert_eq!(harness.state().entries()[0].time, range(TODAY, shown.0, shown.1));
}

#[rstest::rstest]
#[case::an_edge("11:57", "13:12", "10:00", "13:15")]
#[case::the_top_edge("10:03", "08:33", "08:30", "12:00")]
fn a_bookings_entry_is_resized_as_any_other(
    #[case] press: &str,
    #[case] drop: &str,
    #[case] start: &str,
    #[case] end: &str,
) {
    let (mut harness, worker) = app_showing(vec![shooting()]);
    let (from, to) = (point(&harness, "Mo 14.12.", press), point(&harness, "Do 17.12.", drop));

    drag(&mut harness, from, to);

    assert_eq!(worker.commands(), [update_of(shooting(), range(TODAY, start, end))]);
}
