//! What a press in the day and week grid holds on to: the thing under the point pressed, wherever the pointer is when
//! egui hands the press out (it hit-tests with the last position of a frame).

use super::drag::{button, dragging, new_range, point, scroll_bar};
use super::*;
use crate::test_support::quarter;
use crate::test_support::{move_to, pointer_button, press_and_move};
use egui::Event;

const TUESDAY: Date = jiff::civil::date(2026, 12, 15);

/// Runs one frame with all of `events`.
fn frame(harness: &mut Harness<'static, Fixture>, events: Vec<Event>) {
    harness.input_mut().events.extend(events);
    harness.step();
}

fn primary(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

/// "Erster" on Monday and "Zweiter" on Tuesday, both from 10:00 to 12:00, and "Dritter" right after the first.
fn week() -> Harness<'static, Fixture> {
    Fixture::new()
        .bookings(vec![
            booking(7, 1, TODAY, "10:00", "12:00", "Erster", None),
            booking(8, 1, TUESDAY, "10:00", "12:00", "Zweiter", None),
            booking(9, 1, TODAY, "12:00", "14:00", "Dritter", None),
        ])
        .harness("de")
}

fn moved(n: u128, day: Date, start: &str, end: &str) -> CalendarAction {
    CalendarAction::Reschedule {
        id: BookingId(uuid::Uuid::from_u128(n)),
        time: TimeRange::new(at(day, quarter(start)), at(day, quarter(end))).unwrap(),
    }
}

#[rstest::rstest]
#[case::a_booking_onto_another(("Mo 14.12.", "11:00"), ("Di 15.12.", "11:30"), moved(7, TUESDAY, "10:30", "12:30"))]
#[case::empty_space_onto_a_booking(("Di 15.12.", "09:40"), ("Di 15.12.", "11:00"), new_range(None, TUESDAY, "09:30", "11:15"))]
#[case::a_top_edge_off_the_booking(("Di 15.12.", "10:03"), ("Di 15.12.", "08:33"), moved(8, TUESDAY, "08:30", "12:00"))]
#[case::a_bottom_edge_off_the_booking(("Di 15.12.", "11:57"), ("Di 15.12.", "13:12"), moved(8, TUESDAY, "10:00", "13:15"))]
fn a_flick_within_one_frame_drags_what_was_pressed(
    #[case] (from_day, from): (&str, &str),
    #[case] (to_day, to): (&str, &str),
    #[case] expected: CalendarAction,
    #[values(false, true)] released_at_once: bool,
) {
    let mut harness = week();
    // Above 09:00, so every place is in view.
    let from = point(&harness, from_day, from);
    harness.hover_at(from);
    harness.run();
    let to = point(&harness, to_day, to);

    frame(&mut harness, vec![primary(from, true), Event::PointerMoved(to)]);
    if !released_at_once {
        harness.run();
        assert!(dragging(&harness), "no drag");
    }
    button(&mut harness, to, false);
    harness.run();

    assert_eq!(harness.state().actions, [expected]);
}

#[test]
fn a_press_before_the_wheel_scrolls_keeps_its_booking_and_its_grab_point() {
    let mut harness = week();
    let hour = harness.state().state.hour_height();
    let from = point(&harness, "Di 15.12.", "10:40");
    harness.hover_at(from);
    harness.run();
    button(&mut harness, from, true);

    wheel(&mut harness, from, -1.5 * hour);
    let to = point(&harness, "Do 17.12.", "14:10");
    move_to(&mut harness, to);
    pointer_button(&mut harness, to, false);

    assert_eq!(
        harness.state().actions,
        [moved(8, date(2026, 12, 17), "13:30", "15:30")]
    );
}

#[rstest::rstest]
#[case::given_another_time(|fixture: &mut Fixture| {
    fixture.bookings = vec![booking(8, 1, TUESDAY, "10:30", "12:30", "Zweiter", None)];
})]
#[case::deleted(|fixture: &mut Fixture| fixture.bookings.clear())]
fn a_booking_that_changes_between_the_press_and_the_threshold_is_not_dragged(#[case] change: fn(&mut Fixture)) {
    let mut harness = week();
    let from = point(&harness, "Di 15.12.", "11:00");
    harness.hover_at(from);
    harness.run();
    button(&mut harness, from, true);

    change(harness.state_mut());
    harness.run();
    let to = from + vec2(0.0, 80.0);
    move_to(&mut harness, to);
    assert!(!dragging(&harness), "a drag");
    pointer_button(&mut harness, to, false);

    assert_eq!(harness.state().actions, []);
}

#[rstest::rstest]
#[case::a_booking_onto_the_next(-2.0, CalendarAction::OpenBooking(BookingId(uuid::Uuid::from_u128(7))))]
#[case::a_booking_onto_the_one_before(2.0, CalendarAction::OpenBooking(BookingId(uuid::Uuid::from_u128(9))))]
fn a_click_that_slips_onto_another_booking_opens_the_one_pressed(
    #[case] from: f32,
    #[case] expected: CalendarAction,
    #[values(false, true)] in_one_frame: bool,
) {
    let mut harness = week();
    let edge = point(&harness, "Mo 14.12.", "12:00");
    let (from, to) = (edge + vec2(0.0, from), edge - vec2(0.0, from));
    harness.hover_at(from);
    harness.run();

    let events = vec![primary(from, true), Event::PointerMoved(to), primary(to, false)];
    if in_one_frame {
        frame(&mut harness, events);
    } else {
        for event in events {
            frame(&mut harness, vec![event]);
        }
    }
    harness.run();

    assert_eq!(harness.state().actions, [expected]);
}

#[rstest::rstest]
#[case::empty_space_onto_a_booking(-3.0, CalendarAction::NewAt { studio: None, date: TUESDAY, start: quarter("09:45") })]
#[case::a_booking_onto_empty_space(3.0, CalendarAction::OpenBooking(BookingId(uuid::Uuid::from_u128(8))))]
fn a_click_that_slips_over_a_booking_s_edge_in_one_frame_does_what_was_pressed(
    #[case] from: f32,
    #[case] expected: CalendarAction,
) {
    let mut harness = week();
    let edge = point(&harness, "Di 15.12.", "10:00");
    let (from, to) = (edge + vec2(0.0, from), edge - vec2(0.0, from));
    harness.hover_at(from);
    harness.run();

    frame(
        &mut harness,
        vec![primary(from, true), Event::PointerMoved(to), primary(to, false)],
    );
    harness.run();

    assert_eq!(harness.state().actions, [expected]);
}

/// The vertical scroll bar lies over the right edge of the body.
#[test]
fn a_press_on_the_scroll_bar_scrolls_and_selects_nothing() {
    let mut harness = week();
    let before = harness.state().state.offset();
    let from = scroll_bar(&harness);
    let to = from + vec2(0.0, 60.0);
    press_and_move(&mut harness, from, to);
    assert!(!dragging(&harness), "a range");
    pointer_button(&mut harness, to, false);

    assert_eq!(harness.state().actions, []);
    assert!(harness.state().state.offset() > before + 20.0, "it did not scroll");
}

#[test]
fn a_flick_onto_the_scroll_bar_selects_and_does_not_go_on_scrolling() {
    let mut harness = week();
    let from = point(&harness, "So 20.12.", "15:00");
    harness.hover_at(from);
    harness.run();
    let bar = scroll_bar(&harness);

    frame(&mut harness, vec![primary(from, true), Event::PointerMoved(bar)]);
    harness.run();
    let offset = harness.state().state.offset();
    move_to(&mut harness, bar + vec2(0.0, 60.0));

    assert!(dragging(&harness), "no range");
    assert_eq!(harness.state().state.offset(), offset, "the scroll bar goes on");
}

#[test]
fn a_drag_in_a_sheet_over_the_grid_stays_the_sheet_s() {
    let (mut harness, _worker) = super::drag_booking::app_showing(Vec::new());
    click(&mut harness, "Neuer Termin");
    let title = |harness: &Harness<'static, crate::app::OH3App>| {
        let node = harness.get_by_role_and_label(Role::TextInput, "Titel");
        (node.rect(), node.value().unwrap_or_default())
    };
    harness.get_by_role_and_label(Role::TextInput, "Titel").focus();
    harness.run();
    harness.event(Event::Text("Hochzeit".to_owned()));
    harness.run();
    let (field, text) = title(&harness);
    assert_eq!(text, "Hochzeit");

    // Selects the whole text; what is typed next replaces it.
    let (from, to) = (
        field.left_center() + vec2(2.0, 0.0),
        field.right_center() - vec2(4.0, 0.0),
    );
    press_and_move(&mut harness, from, to);
    pointer_button(&mut harness, to, false);
    harness.event(Event::Text("X".to_owned()));
    harness.run();

    assert_eq!(title(&harness).1, "X");
}
