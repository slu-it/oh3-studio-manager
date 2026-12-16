//! Dragging an entry that is part of a booking: it stays on the booking's day. And while its booking is watched too, it is
//! in two of the app's lists.

use super::drag::{button, point};
use super::drag_entry::{app_showing, range, update_of};
use super::drag_touch::{lift, put_down, slide};
use super::entry_sheet::week_watch;
use super::*;
use crate::store::{StoreCommand, StoreEvent, Watch};
use crate::test_support::{drag, filled_rects, pointer_button, press_and_move, quarter};
use oh3_core::{BookingId, EntryLink};

const BOOKING: BookingId = BookingId(uuid::Uuid::from_u128(5));
const THURSDAY: Date = date(2026, 12, 17);

/// [`super::drag_entry::shooting`], part of [`BOOKING`].
fn shooting() -> CalendarEntry {
    linked(EntryLink::Booking(BOOKING))
}

fn linked(link: EntryLink) -> CalendarEntry {
    CalendarEntry {
        link,
        ..super::drag_entry::shooting()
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

/// The calendar alone with `entry` in studio B.
fn week(entry: CalendarEntry) -> Harness<'static, Fixture> {
    Fixture::new().entries(vec![entry]).harness("de")
}

#[test]
fn the_preview_of_a_bookings_entry_stays_in_its_column() {
    let mut harness = week(shooting());
    let orange = crate::studio_colors::fill(StudioColor::Orange, harness.ctx.global_style().visuals.dark_mode);
    let (from, to) = (
        point(&harness, "Mo 14.12.", "10:40"),
        point(&harness, "Do 17.12.", "14:10"),
    );

    press_and_move(&mut harness, from, to);

    let monday = rect_of(&harness, Role::Label, "Mo 14.12.");
    let previews = filled_rects(&harness, orange);
    assert!(!previews.is_empty(), "no preview");
    assert!(
        previews.iter().all(|rect| monday.x_range().contains(rect.center().x)),
        "{previews:?} not in {monday:?}"
    );
    assert_eq!(painted(&harness, "13:30–15:30").len(), 1);
}

/// What a finger resting on the entry at 11:00 on Monday and then sliding to Thursday 15:00 asks for.
fn dragged_by_touch(entry: CalendarEntry) -> Vec<CalendarAction> {
    let mut harness = week(entry);
    let (from, to) = (
        point(&harness, "Mo 14.12.", "11:00"),
        point(&harness, "Do 17.12.", "15:00"),
    );
    put_down(&mut harness, from, 0.5);
    slide(&mut harness, from, to);
    lift(&mut harness, to);
    harness.state().actions.clone()
}

fn moved(day: Date, start: &str, end: &str) -> CalendarAction {
    CalendarAction::Reschedule {
        id: shooting().id,
        time: TimeRange::new(at(day, quarter(start)), at(day, quarter(end))).unwrap(),
    }
}

#[rstest::rstest]
#[case::of_a_booking(EntryLink::Booking(BOOKING), TODAY)]
#[case::on_its_own(EntryLink::Standalone(None), THURSDAY)]
fn a_finger_moves_a_bookings_entry_in_its_column_and_another_to_any_day(#[case] link: EntryLink, #[case] day: Date) {
    assert_eq!(dragged_by_touch(linked(link)), [moved(day, "14:00", "16:00")]);
}

#[rstest::rstest]
#[case::put_into_a_booking(EntryLink::Standalone(None), EntryLink::Booking(BOOKING), TODAY)]
#[case::taken_out_of_it(EntryLink::Booking(BOOKING), EntryLink::Standalone(None), THURSDAY)]
fn the_link_counts_as_it_is_when_the_press_becomes_a_drag(
    #[case] pressed: EntryLink,
    #[case] dragged: EntryLink,
    #[case] day: Date,
) {
    let mut harness = week(linked(pressed));
    let (from, to) = (
        point(&harness, "Mo 14.12.", "11:00"),
        point(&harness, "Do 17.12.", "15:00"),
    );
    harness.hover_at(from);
    harness.run();
    button(&mut harness, from, true);
    // The worker's list comes before the pointer moves.
    harness.state_mut().entries = vec![linked(dragged)];
    harness.step();

    crate::test_support::move_to(&mut harness, to);
    // And another one during the drag, which decides nothing any more. An entry put into a booking only now may so be
    // dropped on another day: storage refuses that (`EntryNotOnBookingDay`), a failed save like any other.
    harness.state_mut().entries = vec![linked(pressed)];
    harness.step();
    pointer_button(&mut harness, to, false);

    assert_eq!(harness.state().actions, [moved(day, "14:00", "16:00")]);
}

#[test]
fn a_dropped_entry_is_at_its_new_time_at_once_in_the_calendars_and_the_bookings_list() {
    let booking = BOOKING;
    let mut later = entry(8, 1, TODAY, "12:00", "13:00", "Abbau", None);
    later.link = EntryLink::Booking(booking);
    let both = vec![shooting(), later.clone()];
    let (mut harness, worker) = app_showing(both.clone());
    let watch = Watch {
        booking: Some(booking),
        ..week_watch()
    };
    harness.state_mut().watch(watch);
    worker.emit(StoreEvent::BookingEntries(booking, both.clone()));
    harness.run();
    assert_eq!(worker.commands(), [StoreCommand::Watch(watch)], "setup");
    assert_eq!(harness.state().booking_entries(), both, "setup");
    let (from, to) = (
        point(&harness, "Mo 14.12.", "10:40"),
        point(&harness, "Mo 14.12.", "14:10"),
    );

    drag(&mut harness, from, to);

    // The worker has not answered.
    let moved = CalendarEntry {
        time: range(TODAY, "13:30", "15:30"),
        ..shooting()
    };
    let shown = [later, moved];
    assert_eq!(harness.state().entries(), shown);
    assert_eq!(harness.state().booking_entries(), shown);
}
