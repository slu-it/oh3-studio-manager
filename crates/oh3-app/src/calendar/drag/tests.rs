//! Tests of the drag's arithmetic.

use super::*;
use jiff::civil::{Date, date};
use oh3_core::{EntryDetails, EntryLink, StudioId, at};
use oh3_ui::test_support::quarter;
use rstest::rstest;

const MONDAY: Date = date(2026, 12, 14);

/// "HH:MM" as minutes since midnight.
fn minutes(text: &str) -> f32 {
    let (hour, minute) = text.split_once(':').unwrap();
    hour.parse::<f32>().unwrap() * 60.0 + minute.parse::<f32>().unwrap()
}

/// The combined Week: Monday to Sunday, every studio in each.
fn week() -> Vec<Column> {
    (14..=20)
        .map(|day| Column {
            date: date(2026, 12, day),
            studio: None,
        })
        .collect()
}

/// The combined Day: Monday in studios 1 to 3.
fn day() -> Vec<Column> {
    (1..=3)
        .map(|n| Column {
            date: MONDAY,
            studio: Some(StudioId(uuid::Uuid::from_u128(n))),
        })
        .collect()
}

#[rstest]
#[case::down("10:00", "11:40", "10:00", "11:45")]
#[case::down_onto_a_quarters_start("10:00", "11:45", "10:00", "12:00")]
#[case::up("10:00", "08:20", "08:15", "10:15")]
#[case::within_the_quarter_pressed("10:00", "10:14", "10:00", "10:15")]
#[case::above_midnight("00:30", "-1:00", "00:00", "00:45")]
#[case::below_24("23:15", "25:00", "23:15", "24:00")]
#[case::the_last_quarter("23:45", "23:59", "23:45", "24:00")]
fn a_selection_covers_the_quarter_pressed_and_the_one_under_the_pointer(
    #[case] pressed: &str,
    #[case] pointer: &str,
    #[case] start: &str,
    #[case] end: &str,
) {
    let drag = Drag::Select {
        column: week()[2],
        pressed: quarter(pressed),
    };

    let selected = drag.target(&week(), 5, minutes(pointer));

    assert_eq!(selected, Some(target(2, start, end)));
}

#[test]
fn a_selection_stands_for_nothing_once_its_column_is_gone() {
    let columns = day();
    let drag = Drag::Select {
        column: columns[2],
        pressed: quarter("10:00"),
    };

    assert_eq!(drag.target(&columns[..2], 0, 600.0), None);
}

/// An entry from `start` to `end`, each a day of December 2026 and "HH:MM", `seconds` later than these.
fn entry(start: (i8, &str), end: (i8, &str), seconds: i64) -> CalendarEntry {
    let instant =
        |(day, text): (i8, &str)| at(date(2026, 12, day), quarter(text)) + jiff::SignedDuration::from_secs(seconds);
    CalendarEntry {
        id: EntryId(uuid::Uuid::from_u128(7)),
        studio: StudioId(uuid::Uuid::from_u128(1)),
        kind: None,
        time: TimeRange::new(instant(start), instant(end)).unwrap(),
        link: oh3_core::EntryLink::Standalone(None),
        details: EntryDetails::default(),
    }
}

#[rstest]
#[case::on_the_quarters((14, "10:00"), (14, "12:15"), 0, true)]
#[case::the_shortest((14, "10:00"), (14, "10:15"), 0, true)]
#[case::until_24((14, "22:00"), (14, "24:00"), 0, true)]
#[case::the_whole_day((14, "00:00"), (14, "24:00"), 0, true)]
#[case::across_midnight((14, "22:00"), (15, "01:00"), 0, false)]
#[case::five_minutes_off((14, "10:00"), (14, "12:00"), 300, false)]
#[case::a_second_off((14, "10:00"), (14, "12:00"), 1, false)]
fn only_an_entry_on_the_quarters_of_one_day_can_be_dragged(
    #[case] start: (i8, &str),
    #[case] end: (i8, &str),
    #[case] seconds: i64,
    #[case] expected: bool,
) {
    let entry = entry(start, end, seconds);

    assert_eq!(is_draggable(&entry), expected);
    assert_eq!(
        Drag::of_entry(&entry, week()[0], Part::Middle, 660.0).is_some(),
        expected
    );
}

/// What an entry in column `own` of `columns`, 10:00 to 12:00 and pressed at 10:40, becomes with the pointer over
/// column `under` at `pointer`.
fn moved(columns: &[Column], own: usize, under: usize, pointer: &str) -> Option<Target> {
    let entry = entry((14, "10:00"), (14, "12:00"), 0);
    Drag::of_entry(&entry, columns[own], Part::Middle, minutes("10:40"))?.target(columns, under, minutes(pointer))
}

fn target(column: usize, start: &str, end: &str) -> Target {
    Target {
        column,
        start: quarter(start),
        end: quarter(end),
    }
}

#[rstest]
#[case::not_yet_moved("10:40", "10:00", "12:00")]
#[case::under_half_a_quarter_snaps_back("10:47", "10:00", "12:00")]
#[case::over_half_a_quarter_snaps_on("10:48", "10:15", "12:15")]
#[case::down("15:10", "14:30", "16:30")]
#[case::up("08:10", "07:30", "09:30")]
#[case::stops_at_midnight("00:10", "00:00", "02:00")]
#[case::stops_at_midnight_above_the_day("-1:00", "00:00", "02:00")]
#[case::stops_at_24("23:30", "22:00", "24:00")]
#[case::stops_at_24_below_the_day("25:00", "22:00", "24:00")]
fn a_moved_entry_keeps_its_duration_and_its_grab_point_inside_the_day(
    #[case] pointer: &str,
    #[case] start: &str,
    #[case] end: &str,
) {
    assert_eq!(moved(&week(), 0, 0, pointer), Some(target(0, start, end)));
}

#[test]
fn an_entry_of_the_whole_day_stays_where_it_is() {
    let entry = entry((14, "00:00"), (14, "24:00"), 0);
    let drag = Drag::of_entry(&entry, week()[0], Part::Middle, 600.0).unwrap();

    assert_eq!(drag.target(&week(), 0, 900.0), Some(target(0, "00:00", "24:00")));
}

#[test]
fn an_entry_moves_to_the_day_under_the_pointer_but_never_to_another_studio() {
    assert_eq!(moved(&week(), 0, 3, "11:40"), Some(target(3, "11:00", "13:00")), "week");
    assert_eq!(
        moved(&day(), 1, 2, "11:40"),
        Some(target(1, "11:00", "13:00")),
        "combined day"
    );
}

#[rstest]
#[case::of_a_booking(EntryLink::Booking(oh3_core::BookingId(uuid::Uuid::from_u128(5))), 0)]
#[case::on_its_own(EntryLink::Standalone(None), 3)]
fn an_entry_of_a_booking_keeps_its_column_and_another_takes_the_one_under_the_pointer(
    #[case] link: EntryLink,
    #[case] column: usize,
) {
    let columns = week();
    let entry = entry((14, "10:00"), (14, "12:00"), 0);
    let pressed = Pressed::Entry {
        id: entry.id,
        time: entry.time,
        drag: Drag::of_entry(&entry, columns[0], Part::Middle, minutes("10:40")),
    };

    // The link it has when the press becomes a drag.
    let drag = pressed.drag(&[CalendarEntry { link, ..entry }]).unwrap();

    assert_eq!(
        drag.target(&columns, 3, minutes("11:40")),
        Some(target(column, "11:00", "13:00"))
    );
    assert_eq!(
        drag.target(&columns[1..], 2, minutes("11:40")),
        None,
        "its column is gone"
    );
    assert_eq!(drag.cursor(), Some(CursorIcon::Grabbing));
}

#[rstest]
fn a_dragged_entry_stands_for_nothing_once_its_column_is_gone(
    #[values(Part::Middle, Part::Start, Part::End)] part: Part,
) {
    let columns = day();
    let entry = entry((14, "10:00"), (14, "12:00"), 0);
    let drag = Drag::of_entry(&entry, columns[2], part, 600.0).unwrap();

    assert_eq!(drag.target(&columns[..2], 0, 600.0), None);
}

#[rstest]
#[case::another_time(date(2026, 12, 14), "11:00", "13:00", Some(("2026-12-14T10:00:00Z", "2026-12-14T12:00:00Z")))]
#[case::another_day(date(2026, 12, 15), "10:00", "12:00", Some(("2026-12-15T09:00:00Z", "2026-12-15T11:00:00Z")))]
#[case::its_own_time(date(2026, 12, 14), "10:00", "12:00", None)]
#[case::in_the_spring_forward_gap(date(2026, 3, 29), "02:00", "03:00", None)]
// 02:30 is 03:30 that day: the entry would be shown somewhere else than it was dropped.
#[case::from_the_spring_forward_gap(date(2026, 3, 29), "02:30", "04:00", None)]
#[case::into_the_spring_forward_gap(date(2026, 3, 29), "01:00", "02:30", None)]
#[case::across_the_spring_forward_gap(date(2026, 3, 29), "01:00", "04:00", Some(("2026-03-29T00:00:00Z", "2026-03-29T02:00:00Z")))]
fn a_drop_gives_a_new_time_unless_it_is_the_old_one_or_none_on_that_day(
    #[case] day: Date,
    #[case] start: &str,
    #[case] end: &str,
    #[case] expected: Option<(&str, &str)>,
) {
    let entry = entry((14, "10:00"), (14, "12:00"), 0);

    let time = new_time(&entry, day, quarter(start), quarter(end));

    let expected = expected.map(|(start, end)| TimeRange::new(start.parse().unwrap(), end.parse().unwrap()).unwrap());
    assert_eq!(time, expected);
}

#[rstest]
#[case::tall_top(100.0, 200.0, 107.9, Part::Start)]
#[case::tall_at_the_top_handle_s_end(100.0, 200.0, 108.0, Part::Middle)]
#[case::tall_at_the_bottom_handle_s_start(100.0, 200.0, 192.0, Part::Middle)]
#[case::tall_bottom(100.0, 200.0, 192.1, Part::End)]
#[case::short_top(100.0, 112.0, 102.9, Part::Start)]
#[case::short_keeps_a_middle(100.0, 112.0, 103.1, Part::Middle)]
#[case::short_keeps_a_middle_to_its_end(100.0, 112.0, 108.9, Part::Middle)]
#[case::short_bottom(100.0, 112.0, 109.1, Part::End)]
#[case::its_top(100.0, 200.0, 100.0, Part::Start)]
#[case::its_bottom(100.0, 200.0, 200.0, Part::End)]
fn the_handles_are_eight_points_but_at_most_a_quarter_of_the_block(
    #[case] top: f32,
    #[case] bottom: f32,
    #[case] y: f32,
    #[case] expected: Part,
) {
    assert_eq!(part_at(Rangef::new(top, bottom), y), Some(expected));
}

#[rstest]
#[case::a_little_above(99.9)]
#[case::a_little_below(200.1)]
fn a_point_above_or_below_a_block_is_on_no_part_of_it(#[case] y: f32) {
    assert_eq!(part_at(Rangef::new(100.0, 200.0), y), None);
}

/// What an entry from 10:00 to 12:00 becomes when `part` is dragged from `pressed` to `pointer`, over another day.
fn resized(part: Part, pressed: &str, pointer: &str) -> Option<Target> {
    let entry = entry((14, "10:00"), (14, "12:00"), 0);
    Drag::of_entry(&entry, week()[1], part, minutes(pressed))?.target(&week(), 4, minutes(pointer))
}

#[rstest]
#[case::not_yet_moved("10:05", "10:00")]
#[case::earlier("08:40", "08:30")]
#[case::later("11:10", "11:00")]
#[case::past_the_end_stops_a_quarter_before_it("15:00", "11:45")]
#[case::above_midnight("-1:00", "00:00")]
fn dragging_the_top_edge_changes_the_start(#[case] pointer: &str, #[case] start: &str) {
    assert_eq!(resized(Part::Start, "10:05", pointer), Some(target(1, start, "12:00")));
}

#[rstest]
#[case::not_yet_moved("11:55", "12:00")]
#[case::earlier("10:40", "10:45")]
#[case::later("14:10", "14:15")]
#[case::past_the_start_stops_a_quarter_after_it("08:00", "10:15")]
#[case::below_24("25:00", "24:00")]
fn dragging_the_bottom_edge_changes_the_end(#[case] pointer: &str, #[case] end: &str) {
    assert_eq!(resized(Part::End, "11:55", pointer), Some(target(1, "10:00", end)));
}

const HERE: Pos2 = Pos2::new(300.0, 400.0);

fn button(button: PointerButton, pressed: bool) -> Event {
    Event::PointerButton {
        pos: HERE,
        button,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

fn finger(phase: egui::TouchPhase) -> Event {
    Event::Touch {
        device_id: egui::TouchDeviceId(1),
        id: egui::TouchId::from(1u64),
        phase,
        pos: HERE,
        force: None,
    }
}

fn escape(pressed: bool) -> Event {
    Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

#[rstest]
#[case::moved(vec![Event::PointerMoved(HERE)], None)]
#[case::released(vec![Event::PointerMoved(HERE), button(PointerButton::Primary, false)], Some(End::Drop(HERE)))]
// egui-winit's events for a lifted finger: a drop, although the pointer is gone.
#[case::finger_lifted(vec![button(PointerButton::Primary, false), Event::PointerGone], Some(End::Drop(HERE)))]
#[case::pointer_gone(vec![Event::PointerGone], Some(End::Cancel))]
#[case::gone_before_the_release(vec![Event::PointerGone, button(PointerButton::Primary, false)], Some(End::Cancel))]
#[case::escape(vec![escape(true)], Some(End::Cancel))]
#[case::escape_before_the_release(vec![escape(true), button(PointerButton::Primary, false)], Some(End::Cancel))]
#[case::escape_let_go(vec![escape(false)], None)]
#[case::another_press(vec![button(PointerButton::Primary, true)], Some(End::Cancel))]
#[case::another_button(vec![button(PointerButton::Secondary, true)], Some(End::Cancel))]
#[case::another_finger(vec![finger(egui::TouchPhase::Start)], Some(End::Cancel))]
#[case::the_finger_moves(vec![finger(egui::TouchPhase::Move)], None)]
#[case::the_finger_lifts(vec![finger(egui::TouchPhase::End), button(PointerButton::Primary, false)], Some(End::Drop(HERE)))]
#[case::another_button_let_go(vec![button(PointerButton::Secondary, false)], Some(End::Cancel))]
fn the_first_event_that_ends_a_drag_decides_whether_it_drops(
    #[case] events: Vec<Event>,
    #[case] expected: Option<End>,
) {
    assert_eq!(end(&events), expected);
}

#[rstest]
#[case::mouse(None, true, Some(true))]
#[case::mouse_on_what_cannot_be_dragged(None, false, None)]
#[case::finger_at_once(Some(0.0), true, Some(false))]
#[case::finger_just_too_short(Some(0.39), true, Some(false))]
#[case::finger_just_long_enough(Some(TOUCH_HOLD), true, Some(true))]
#[case::finger_on_what_cannot_be_dragged(Some(1.0), false, Some(false))]
fn a_finger_swipes_until_it_has_rested_and_a_mouse_never_does(
    #[case] touch_held: Option<f64>,
    #[case] can_drag: bool,
    #[case] drags: Option<bool>,
) {
    let drag = Drag::Select {
        column: Column {
            date: date(2026, 12, 14),
            studio: None,
        },
        pressed: quarter("10:00"),
    };
    let expected = drags.map(|drags| if drags { Gesture::Drag(drag) } else { Gesture::Swipe });

    assert_eq!(gesture(touch_held, can_drag.then_some(drag)), expected);
}
