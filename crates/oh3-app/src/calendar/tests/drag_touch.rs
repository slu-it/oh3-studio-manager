//! A finger on the day and week grid: a swipe scrolls, a press held for 0.4 s drags, a tap clicks.

use super::drag::{dragging, point, scroll_bar};
use super::*;
use egui::{Event, PointerButton, TouchPhase};
use oh3_ui::style::MIN_STUDIO_COLUMN;
use oh3_ui::test_support::drag;
use oh3_ui::test_support::quarter;

/// Length of a frame, in seconds.
const FRAME: f64 = 1.0 / 60.0;

/// Runs one frame of 1/60 s with `events` (`Harness::step` gives each event a frame of its own, of 1/4 s).
fn frame(harness: &mut Harness<'static, Fixture>, events: Vec<Event>) {
    let time = harness.ctx.input(|input| input.time) + FRAME;
    let input = harness.input_mut();
    input.time = Some(time);
    input.events.extend(events);
    harness.step();
}

fn touch(finger: u64, phase: TouchPhase, pos: Pos2) -> Event {
    Event::Touch {
        device_id: egui::TouchDeviceId(1),
        id: egui::TouchId::from(finger),
        phase,
        pos,
        force: None,
    }
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

// The events of a finger here and below are the ones egui-winit 0.38 emits for it (`State::on_touch`): the touch and,
// for the first finger, the pointer events of a mouse, with `PointerGone` right after the release.
/// Puts a finger down at `pos` and keeps it there for `held` seconds.
pub(super) fn put_down(harness: &mut Harness<'static, Fixture>, pos: Pos2, held: f64) {
    let start = touch(1, TouchPhase::Start, pos);
    frame(harness, vec![start, Event::PointerMoved(pos), button(pos, true)]);
    let pressed = harness.ctx.input(|input| input.time);
    while harness.ctx.input(|input| input.time) < pressed + held {
        frame(harness, Vec::new());
    }
}

/// Moves the finger from `from` to `to` in ten frames.
pub(super) fn slide(harness: &mut Harness<'static, Fixture>, from: Pos2, to: Pos2) {
    for step in 1..=10u8 {
        let pos = from.lerp(to, f32::from(step) / 10.0);
        frame(harness, vec![touch(1, TouchPhase::Move, pos), Event::PointerMoved(pos)]);
    }
}

pub(super) fn lift(harness: &mut Harness<'static, Fixture>, pos: Pos2) {
    let end = touch(1, TouchPhase::End, pos);
    frame(harness, vec![end, button(pos, false), Event::PointerGone]);
    for _ in 0..3 {
        frame(harness, Vec::new());
    }
}

fn shooting() -> CalendarEntry {
    entry(7, 1, TODAY, "12:00", "14:00", "Shooting", None)
}

/// The Week with "Shooting" on Monday from 12:00 to 14:00 and an entry across midnight on Tuesday from 12:00.
fn week() -> Harness<'static, Fixture> {
    let across = entry_between(
        8,
        1,
        (date(2026, 12, 15), "12:00"),
        (date(2026, 12, 16), "01:00"),
        "Nacht",
        None,
    );
    Fixture::new().entries(vec![shooting(), across]).harness("de")
}

#[rstest::rstest]
#[case::on_an_entry("Mo 14.12.", "13:00", 0.0)]
#[case::on_empty_space("Mi 16.12.", "13:00", 0.0)]
#[case::on_empty_space_after_a_short_press("Mi 16.12.", "13:00", 0.3)]
#[case::on_an_entry_that_cannot_be_dragged_however_long("Di 15.12.", "14:00", 0.5)]
fn a_swipe_scrolls_the_grid_and_changes_nothing(#[case] header: &str, #[case] time: &str, #[case] held: f64) {
    let mut harness = week();
    let before = harness.state().state.offset();
    let from = point(&harness, header, time);
    let to = from + vec2(0.0, 150.0);

    put_down(&mut harness, from, held);
    slide(&mut harness, from, to);
    assert!(!dragging(&harness), "a drag");
    lift(&mut harness, to);

    // The content follows the finger, less the way until egui takes it for a drag.
    let scrolled = before - harness.state().state.offset();
    assert!((135.0..=150.0).contains(&scrolled), "scrolled by {scrolled}");
    assert_eq!(harness.state().actions, []);
}

#[test]
fn a_swipe_scrolls_sideways_too() {
    let studios = (1..=10)
        .map(|n| coloured(n, &format!("S{n}"), StudioColor::Blue))
        .collect();
    let mut harness = Fixture::new().mode(CalendarMode::Day).studios(studios).harness("de");
    let before = rect_of(&harness, Role::Label, "S5").left();
    let from = point(&harness, "S5", "13:00");
    let to = from - vec2(MIN_STUDIO_COLUMN, 0.0);

    put_down(&mut harness, from, 0.0);
    slide(&mut harness, from, to);
    lift(&mut harness, to);

    let scrolled = before - rect_of(&harness, Role::Label, "S5").left();
    assert!(
        (MIN_STUDIO_COLUMN - 15.0..=MIN_STUDIO_COLUMN).contains(&scrolled),
        "scrolled by {scrolled}"
    );
}

#[rstest::rstest]
#[case::just_long_enough(0.42)]
#[case::longer_than_egui_s_default_for_a_click(1.2)]
fn a_held_press_then_moves_the_entry_and_selects_on_empty_space(#[case] held: f64) {
    let mut harness = week();
    let offset = harness.state().state.offset();
    let (from, to) = (
        point(&harness, "Mo 14.12.", "13:00"),
        point(&harness, "Mo 14.12.", "16:00"),
    );

    put_down(&mut harness, from, held);
    slide(&mut harness, from, to);
    assert!(dragging(&harness), "no drag");
    lift(&mut harness, to);

    let time = TimeRange::new(at(TODAY, quarter("15:00")), at(TODAY, quarter("17:00"))).unwrap();
    let moved = CalendarAction::Reschedule {
        id: shooting().id,
        time,
    };
    assert_eq!(harness.state().actions, [moved]);

    let (from, to) = (
        point(&harness, "Mi 16.12.", "13:00"),
        point(&harness, "Mi 16.12.", "16:00"),
    );
    put_down(&mut harness, from, held);
    slide(&mut harness, from, to);
    lift(&mut harness, to);

    let selected = CalendarAction::NewRange {
        studio: None,
        date: date(2026, 12, 16),
        start: quarter("13:00"),
        end: quarter("16:15"),
    };
    assert_eq!(harness.state().actions, [moved, selected]);
    assert_eq!(harness.state().state.offset(), offset, "scrolled");
}

#[rstest::rstest]
#[case::short(0.1)]
#[case::longer_than_a_drag_needs(0.5)]
#[case::longer_than_egui_s_default_for_a_click(1.2)]
fn a_tap_of_any_length_is_a_click(#[case] held: f64) {
    let mut harness = week();
    let (block, slot) = (
        point(&harness, "Mo 14.12.", "13:00"),
        point(&harness, "Mi 16.12.", "13:00"),
    );

    for pos in [block, slot] {
        put_down(&mut harness, pos, held);
        assert!(!dragging(&harness), "a drag");
        lift(&mut harness, pos);
    }

    let new = CalendarAction::NewAt {
        studio: None,
        date: date(2026, 12, 16),
        start: quarter("13:00"),
    };
    assert_eq!(harness.state().actions, [CalendarAction::OpenEntry(shooting().id), new]);
}

#[rstest::rstest]
#[case::a_moved_entry("Mo 14.12.", 0.5)]
#[case::a_selected_range("Mi 16.12.", 0.5)]
#[case::a_swipe("Mi 16.12.", 0.0)]
fn a_second_finger_ends_the_gesture_and_the_rest_of_the_press_does_nothing(#[case] header: &str, #[case] held: f64) {
    let mut harness = week();
    let from = point(&harness, header, "13:00");
    let to = from + vec2(0.0, 60.0);
    put_down(&mut harness, from, held);
    slide(&mut harness, from, to);
    assert_eq!(dragging(&harness), held > 0.4);

    let second = from + vec2(100.0, 0.0);
    frame(&mut harness, vec![touch(2, TouchPhase::Start, second)]);
    frame(&mut harness, vec![touch(2, TouchPhase::End, second)]);
    let offset = harness.state().state.offset();
    slide(&mut harness, to, to + vec2(0.0, 60.0));
    assert!(!dragging(&harness), "still a drag");
    lift(&mut harness, to + vec2(0.0, 60.0));

    assert_eq!(harness.state().actions, []);
    assert_eq!(harness.state().state.offset(), offset, "still scrolling");
}

#[test]
fn a_flick_of_a_finger_lifted_in_the_next_frame_does_nothing() {
    let mut harness = week();
    let from = point(&harness, "Mo 14.12.", "13:00");
    let to = from + vec2(0.0, 60.0);

    let start = touch(1, TouchPhase::Start, from);
    frame(
        &mut harness,
        vec![
            start,
            Event::PointerMoved(from),
            button(from, true),
            Event::PointerMoved(to),
        ],
    );
    lift(&mut harness, to);

    assert_eq!(harness.state().actions, []);
}

#[test]
fn a_pinch_that_begins_slowly_drags_no_entry() {
    let mut harness = week();
    let from = point(&harness, "Mo 14.12.", "13:00");
    let second = from + vec2(0.0, 100.0);

    put_down(&mut harness, from, 0.5);
    frame(&mut harness, vec![touch(2, TouchPhase::Start, second)]);
    slide(&mut harness, from, from - vec2(0.0, 60.0));
    assert!(!dragging(&harness));
    frame(&mut harness, vec![touch(2, TouchPhase::End, second)]);
    lift(&mut harness, from - vec2(0.0, 60.0));

    assert_eq!(harness.state().actions, []);
}

#[test]
fn a_swipe_ends_with_the_window_s_focus_and_the_next_press_drags_the_scroll_bar() {
    let mut harness = week();
    let from = point(&harness, "Mi 16.12.", "13:00");
    let to = from + vec2(0.0, 50.0);
    put_down(&mut harness, from, 0.0);
    slide(&mut harness, from, to);
    frame(&mut harness, vec![Event::WindowFocused(false)]);
    frame(&mut harness, Vec::new()); // the offset follows a scroll by a frame
    let before = harness.state().state.offset();
    slide(&mut harness, to, from);
    assert_eq!(harness.state().state.offset(), before, "still scrolling");

    let bar = scroll_bar(&harness);
    drag(&mut harness, bar, bar + vec2(0.0, 60.0));

    assert!(harness.state().state.offset() > before + 20.0, "it did not scroll");
    assert_eq!(harness.state().actions, []);
}

#[test]
fn a_cancelled_swipe_is_over_and_the_mouse_drags_at_once_afterwards() {
    let mut harness = week();
    let from = point(&harness, "Mi 16.12.", "13:00");
    put_down(&mut harness, from, 0.0);
    slide(&mut harness, from, from + vec2(0.0, 50.0));
    // The system takes the touch over: no release.
    let cancel = touch(1, TouchPhase::Cancel, from + vec2(0.0, 50.0));
    frame(&mut harness, vec![cancel, Event::PointerGone]);
    // The mouse moves right away, no button down.
    frame(&mut harness, vec![Event::PointerMoved(from)]);
    harness.run();
    assert!(!dragging(&harness), "the mouse drags without a press");
    let offset = harness.state().state.offset();

    let (from, to) = (
        point(&harness, "Fr 18.12.", "13:00"),
        point(&harness, "Fr 18.12.", "14:00"),
    );
    drag(&mut harness, from, to);

    assert_eq!(harness.state().state.offset(), offset, "still scrolling");
    assert_eq!(
        harness.state().actions,
        [CalendarAction::NewRange {
            studio: None,
            date: date(2026, 12, 18),
            start: quarter("13:00"),
            end: quarter("14:15"),
        }]
    );
}
