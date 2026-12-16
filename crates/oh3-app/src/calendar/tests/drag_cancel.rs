//! What ends a drag in the day and week grid without an action, what starts none, and what else the calendar does
//! meanwhile.

use super::booking_sheet::{answer, week_watch};
use super::drag::{button, dragging, point, scroll_bar};
use super::drag_booking::app_showing;
use super::*;
use crate::test_support::quarter;
use crate::test_support::{drag, move_to, pointer_button, press, press_and_move};

fn shooting() -> Booking {
    booking(7, 1, TODAY, "10:00", "12:00", "Shooting", None)
}

/// The fixture with a booking on Monday, pressed at `time` on Monday and dragged some way down.
fn dragged(time: &str) -> Harness<'static, Fixture> {
    let mut harness = Fixture::new().bookings(vec![shooting()]).harness("de");
    let from = point(&harness, "Mo 14.12.", time);
    press_and_move(&mut harness, from, from + vec2(0.0, 60.0));
    assert!(dragging(&harness), "no drag to cancel");
    harness
}

/// Checks that the drag has ended and the rest of its press does nothing: no new drag, no click, no action.
fn assert_press_is_spent(harness: &mut Harness<'static, Fixture>) {
    harness.run();
    assert!(!dragging(harness), "still dragging");
    let pos = pos2(500.0, 400.0);
    move_to(harness, pos);
    assert!(!dragging(harness), "a new drag");
    pointer_button(harness, pos, false);
    assert_eq!(harness.state().actions, []);
}

#[rstest::rstest]
fn a_drag_given_up_or_lost_does_nothing_and_neither_does_the_rest_of_its_press(
    #[values("11:00", "14:00")] press_at: &str,
    #[values(
        egui::Event::PointerGone,
        egui::Event::WindowFocused(false),
        egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    )]
    event: egui::Event,
) {
    let mut harness = dragged(press_at);

    harness.event(event);

    assert_press_is_spent(&mut harness);
}

#[rstest::rstest]
#[case::range(|fixture: &mut Fixture| fixture.state.view.next())]
#[case::mode(|fixture: &mut Fixture| fixture.state.view.set_mode(CalendarMode::Day))]
#[case::scope(|fixture: &mut Fixture| fixture.scope = Scope::Studio(id(1)))]
#[case::no_studio_left(|fixture: &mut Fixture| fixture.studios.clear())]
fn a_drag_ends_when_the_calendar_shows_something_else(
    #[case] change: fn(&mut Fixture),
    #[values("11:00", "14:00")] press_at: &str,
) {
    let mut harness = dragged(press_at);

    change(harness.state_mut());

    assert_press_is_spent(&mut harness);
}

#[rstest::rstest]
#[case::range(|harness: &mut Harness<'static, Fixture>| harness.state_mut().state.view.next())]
#[case::escape(|harness: &mut Harness<'static, Fixture>| press(harness, egui::Key::Escape))]
#[case::pointer_gone(|harness: &mut Harness<'static, Fixture>| harness.event(egui::Event::PointerGone))]
fn a_press_that_ends_before_it_has_moved_does_nothing_either(
    #[case] end: fn(&mut Harness<'static, Fixture>),
    #[values("11:00", "14:00")] press_at: &str,
    #[values(0.0, 60.0)] moved: f32,
) {
    let mut harness = Fixture::new().bookings(vec![shooting()]).harness("de");
    let from = point(&harness, "Mo 14.12.", press_at);
    harness.hover_at(from);
    harness.run();
    button(&mut harness, from, true);

    end(&mut harness);
    harness.run();
    let to = from + vec2(0.0, moved);
    move_to(&mut harness, to);
    assert!(!dragging(&harness), "a drag");
    pointer_button(&mut harness, to, false);

    assert_eq!(harness.state().actions, []);
}

#[test]
fn a_press_during_a_drag_whose_release_was_lost_only_ends_it() {
    let mut harness = dragged("11:00");
    let from = point(&harness, "Mi 16.12.", "14:00");

    drag(&mut harness, from, from + vec2(0.0, 60.0));
    assert_eq!(harness.state().actions, []);

    drag(&mut harness, from, from);
    assert_eq!(harness.state().actions.len(), 1, "the next press");
}

#[test]
fn a_drag_ends_when_a_dialog_opens_over_it() {
    let mut harness = dragged("14:00");

    harness.state_mut().shortcuts = false;
    harness.run();
    harness.state_mut().shortcuts = true;

    assert_press_is_spent(&mut harness);
}

#[test]
fn a_drag_of_a_booking_that_leaves_the_list_sends_nothing_and_opens_no_sheet() {
    let (mut harness, worker) = app_showing(vec![shooting()]);
    let (from, to) = (
        point(&harness, "Mo 14.12.", "11:00"),
        point(&harness, "Mo 14.12.", "14:00"),
    );
    press_and_move(&mut harness, from, to);
    assert!(dragging(&harness));

    answer(&mut harness, &worker, week_watch(), Vec::new());

    assert!(!dragging(&harness), "still dragging");
    let to = point(&harness, "Mi 16.12.", "15:00");
    move_to(&mut harness, to);
    assert!(!dragging(&harness), "a new drag");
    pointer_button(&mut harness, to, false);
    assert_eq!(worker.commands(), []);
    assert!(!harness.state_mut().dialogs_mut().is_open(), "a sheet opened");
}

#[test]
fn after_a_lost_release_the_next_press_drags_what_it_is_on() {
    let mut harness = dragged("11:00");
    harness.event(egui::Event::WindowFocused(false));
    harness.run();
    harness.event(egui::Event::WindowFocused(true));

    // Released in another window: no event. Then a range on Wednesday.
    let (from, to) = (
        point(&harness, "Mi 16.12.", "14:00"),
        point(&harness, "Mi 16.12.", "15:00"),
    );
    drag(&mut harness, from, to);

    assert_eq!(
        harness.state().actions,
        [CalendarAction::NewRange {
            studio: None,
            date: date(2026, 12, 16),
            start: quarter("14:00"),
            end: quarter("15:15"),
        }]
    );
}

#[test]
fn after_a_lost_release_the_next_press_drags_the_scroll_bar_too() {
    let mut harness = dragged("11:00");
    harness.event(egui::Event::WindowFocused(false));
    harness.run();
    let before = harness.state().state.offset();

    let bar = scroll_bar(&harness);
    drag(&mut harness, bar, bar + vec2(0.0, 60.0));

    assert!(harness.state().state.offset() > before + 20.0, "it did not scroll");
    assert_eq!(harness.state().actions, []);
}

#[test]
fn a_press_whose_window_lost_the_focus_starts_no_drag() {
    let mut harness = Fixture::new().bookings(vec![shooting()]).harness("de");
    let from = point(&harness, "Mo 14.12.", "11:00");
    harness.hover_at(from);
    harness.run();
    button(&mut harness, from, true);
    harness.event(egui::Event::WindowFocused(false));
    harness.run();

    move_to(&mut harness, from + vec2(0.0, 100.0));

    assert!(!dragging(&harness));
}

#[rstest::rstest]
#[case::empty_space("17:00")]
#[case::a_booking("11:00")]
fn a_press_that_closes_the_month_picker_starts_no_drag_however_far_it_moves(#[case] time: &str) {
    let week = "KW 51 · 14.–20. Dez. 2026";
    let mut fixture = Fixture::new();
    fixture.bookings = vec![booking(7, 1, date(2026, 12, 20), "10:00", "12:00", "Shooting", None)];
    let mut harness = fixture.harness("de");
    click(&mut harness, week);
    let from = point(&harness, "So 20.12.", time);

    press_and_move(&mut harness, from, from + vec2(0.0, 100.0));
    assert!(!dragging(&harness), "with the picker's press");
    // However the picker closes while the button is held.
    press(&mut harness, egui::Key::Escape);
    move_to(&mut harness, from + vec2(0.0, 40.0));
    assert!(!dragging(&harness), "after the picker closed");
    pointer_button(&mut harness, from + vec2(0.0, 40.0), false);

    assert_eq!(harness.state().actions, []);
    // The next press drags again.
    drag(&mut harness, from, from + vec2(0.0, 100.0));
    assert_eq!(harness.state().actions.len(), 1);
}

#[test]
fn no_drag_starts_while_a_dialog_is_open() {
    let mut harness = Fixture::new()
        .bookings(vec![shooting()])
        .without_shortcuts()
        .harness("de");
    let from = point(&harness, "Mo 14.12.", "11:00");

    press_and_move(&mut harness, from, from + vec2(0.0, 60.0));
    assert!(!dragging(&harness));
    pointer_button(&mut harness, from + vec2(0.0, 60.0), false);

    assert_eq!(harness.state().actions, []);
}

#[test]
fn no_drag_starts_without_studios() {
    let mut harness = Fixture::new().studios(Vec::new()).harness("de");
    let from = point(&harness, "Di 15.12.", "10:00");

    press_and_move(&mut harness, from, from + vec2(0.0, 60.0));
    assert!(!dragging(&harness));
    pointer_button(&mut harness, from + vec2(0.0, 60.0), false);

    assert_eq!(harness.state().actions, []);
}

#[test]
fn the_shortcuts_the_zoom_keys_and_a_pinch_do_nothing_during_a_drag() {
    let mut harness = dragged("11:00");
    let before = harness.state().state.clone();

    for key in [egui::Key::D, egui::Key::M, egui::Key::ArrowRight, egui::Key::T] {
        press(&mut harness, key);
    }
    for key in [egui::Key::Plus, egui::Key::Minus, egui::Key::N] {
        harness.key_press_modifiers(egui::Modifiers::COMMAND, key);
        harness.run();
    }
    harness.event(egui::Event::Zoom(1.5));
    harness.run();

    let state = &harness.state().state;
    assert_eq!((state.view, state.span()), (before.view, before.span()));
    assert_eq!(harness.state().actions, []);
    assert!(dragging(&harness), "the drag ended");
}

#[test]
fn the_wheel_scrolls_during_a_drag_and_the_preview_follows_the_content_under_the_pointer() {
    let mut harness = Fixture::new().bookings(vec![shooting()]).harness("de");
    let hour = harness.state().state.hour_height();
    let from = point(&harness, "Mo 14.12.", "11:00");
    let to = point(&harness, "Mo 14.12.", "14:00");
    press_and_move(&mut harness, from, to);
    assert_eq!(painted(&harness, "13:00–15:00").len(), 1);
    let before = harness.state().state.offset();

    // Two hours up: the same point of the screen is now 12:00.
    wheel(&mut harness, to, -2.0 * hour);

    assert!((before - harness.state().state.offset() - 2.0 * hour).abs() < 1.0);
    assert_eq!(painted(&harness, "11:00–13:00").len(), 1);
    pointer_button(&mut harness, to, false);
    let expected = TimeRange::new(at(TODAY, quarter("11:00")), at(TODAY, quarter("13:00"))).unwrap();
    assert_eq!(
        harness.state().actions,
        [CalendarAction::Reschedule {
            id: shooting().id,
            time: expected
        }]
    );
}
