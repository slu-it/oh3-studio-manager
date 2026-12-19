//! The day view on a booking's page: all studios, the booking's entries in front of all others, zoom and nothing else in
//! the toolbar.

use super::drag::{button, dragging, new_range, point};
use super::drag_touch::{lift, put_down, slide};
use super::*;
use crate::calendar::block::Look;
use egui::{Key, Modifiers};
use oh3_core::{BookingStatus, EntryLink};
use oh3_ui::style::{BEHIND_OPACITY, FADED_OPACITY};
use oh3_ui::test_support::{booked, booking_id, cursor, customer, drag, entry_id, press_and_move, quarter, with_entry};
use oh3_ui::{booking_status, studio_colors};
use rstest::rstest;

const OWN: &str = "Shooting, 10:00–12:00, A, Buchung bestätigt";
const OTHER: &str = "Miete, 10:00–12:00, B";

/// "Shooting" in studio A from 10:00 to 12:00, part of the booking 5.
fn own() -> CalendarEntry {
    CalendarEntry {
        link: EntryLink::Booking(booking_id(5)),
        ..entry(1, 1, TODAY, "10:00", "12:00", "Shooting", None)
    }
}

/// "Miete" in studio B at the same time, on its own.
fn other() -> CalendarEntry {
    entry(2, 2, TODAY, "10:00", "12:00", "Miete", None)
}

/// The day view of Anna's booking 5, which has `status`, with [`own`] and [`other`].
fn fixture(status: BookingStatus) -> Fixture {
    Fixture {
        directory: Directory::of(
            vec![customer(1, "Anna", "", "")],
            vec![with_entry(booked(5, 1, TODAY, status, "", ""), 1, 10, 12)],
        ),
        ..Fixture::new().of_booking(5).entries(vec![own(), other()])
    }
}

fn day() -> Harness<'static, Fixture> {
    fixture(BookingStatus::Confirmed).harness("de")
}

fn names(harness: &Harness<'static, Fixture>, role: Role) -> Vec<String> {
    // A label is named by its value.
    let name = |node: egui_kittest::Node<'_>| node.accesskit_node().label().or_else(|| node.value());
    let found = harness.query_all_by_role(role);
    found.filter_map(name).collect()
}

#[test]
fn every_studio_is_a_column_and_the_toolbar_has_only_the_zoom() {
    let harness = day();

    assert_eq!(names(&harness, Role::Label), ["A", "B"]);
    assert_eq!(names(&harness, Role::Button), ["Verkleinern", "Vergrößern", OWN, OTHER]);
    assert_eq!(names(&harness, Role::CheckBox), [""; 0], "a filter");
    let zoom = rect_of(&harness, Role::Button, "Vergrößern");
    assert!(
        (zoom.right() - harness.ctx.content_rect().right() + 8.0).abs() < 1.0,
        "{zoom:?}"
    );
    for name in ["Verkleinern", "Vergrößern"] {
        let rect = rect_of(&harness, Role::Button, name);
        assert!(rect.width() >= 44.0 && rect.height() >= 44.0, "{name}: {rect:?}");
    }
}

#[test]
fn the_zoom_buttons_and_keys_zoom_around_the_middle() {
    let mut harness = day();
    let span = |harness: &Harness<'static, Fixture>| harness.state().state.span().hours();

    click(&mut harness, "Vergrößern");
    assert!((span(&harness) - 11.2).abs() < 0.01, "{}", span(&harness));
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Plus);
    harness.run();
    assert!((span(&harness) - 8.96).abs() < 0.01, "{}", span(&harness));
    click(&mut harness, "Verkleinern");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Minus);
    harness.run();
    assert!((span(&harness) - 14.0).abs() < 0.01, "{}", span(&harness));
}

#[rstest]
fn the_keys_for_the_date_and_the_mode_do_nothing(
    #[values(Key::ArrowLeft, Key::ArrowRight, Key::T, Key::D, Key::W, Key::M)] key: Key,
) {
    // From another day, where "today" would be seen too.
    let mut fixture = fixture(BookingStatus::Confirmed);
    fixture.state.set_date(date(2026, 12, 16));
    let mut harness = fixture.harness("de");

    oh3_ui::test_support::press(&mut harness, key);

    let state = &harness.state().state;
    assert_eq!((state.mode(), state.date()), (CalendarMode::Day, date(2026, 12, 16)));
    assert_eq!(harness.state().actions, []);
}

#[test]
fn cmd_or_ctrl_n_asks_for_a_new_entry() {
    let mut harness = day();

    harness.key_press_modifiers(Modifiers::COMMAND, Key::N);
    harness.run();

    assert_eq!(harness.state().actions, [CalendarAction::NewEntry]);
}

/// How a block is drawn: in its full colour, see-through (the old place of one that is dragged), or behind the booking's own.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Drawn {
    Full,
    SeeThrough,
    Behind,
}

/// How the blocks of studio A (blue) and of B (orange) are drawn.
fn drawn(harness: &Harness<'static, Fixture>) -> [Vec<Drawn>; 2] {
    let visuals = harness.ctx.global_style().visuals.clone();
    [StudioColor::Blue, StudioColor::Orange].map(|color| {
        let full = studio_colors::fill(color, visuals.dark_mode);
        let mut found = Vec::new();
        for (fill, how) in [
            (full, Drawn::Full),
            (full.gamma_multiply(FADED_OPACITY), Drawn::SeeThrough),
            (visuals.panel_fill.lerp_to_gamma(full, BEHIND_OPACITY), Drawn::Behind),
        ] {
            let count = oh3_ui::test_support::filled_rects(harness, fill).len();
            found.extend(std::iter::repeat_n(how, count));
        }
        found
    })
}

#[test]
fn only_the_bookings_own_entries_are_in_full_colour_the_others_behind_them_with_whole_text() {
    let harness = day();

    assert_eq!(drawn(&harness), [vec![Drawn::Full], vec![Drawn::Behind]]);
    // Its text is as readable as the contrast of the look says: not see-through.
    let visuals = harness.ctx.global_style().visuals.clone();
    let look = Look::new(StudioColor::Orange, TypePattern::Plain, None, &visuals).behind(&visuals);
    assert_eq!(painted_one(&harness, "Miete").1, look.mark);
}

#[test]
fn an_entry_of_another_booking_stands_behind_them_too() {
    let mut fixture = fixture(BookingStatus::Confirmed);
    fixture.entries[1].link = EntryLink::Booking(booking_id(6));

    assert_eq!(drawn(&fixture.harness("de")), [vec![Drawn::Full], vec![Drawn::Behind]]);
}

#[rstest]
#[case::its_own(OWN, 1)]
#[case::another_one(OTHER, 2)]
fn a_click_opens_any_entry(#[case] label: &str, #[case] id: u128) {
    let mut harness = day();

    click(&mut harness, label);

    assert_eq!(harness.state().actions, [CalendarAction::OpenEntry(entry_id(id))]);
}

fn reschedule(id: u128, start: &str, end: &str) -> CalendarAction {
    CalendarAction::Reschedule {
        id: entry_id(id),
        time: TimeRange::new(at(TODAY, quarter(start)), at(TODAY, quarter(end))).unwrap(),
    }
}

#[rstest]
#[case::own_moved("A", "11:00", "14:00", vec![reschedule(1, "13:00", "15:00")])]
#[case::own_resized("A", "11:57", "12:57", vec![reschedule(1, "10:00", "13:00")])]
#[case::other_not_moved("B", "11:00", "14:00", vec![])]
#[case::other_not_resized("B", "11:57", "12:57", vec![])]
#[case::empty_space("B", "14:05", "15:10", vec![new_range(Some(2), TODAY, "14:00", "15:15")])]
fn only_the_bookings_own_entries_and_empty_space_can_be_dragged(
    #[case] column: &str,
    #[case] from: &str,
    #[case] to: &str,
    #[case] expected: Vec<CalendarAction>,
) {
    let mut harness = day();
    let (from, to) = (point(&harness, column, from), point(&harness, column, to));

    drag(&mut harness, from, to);

    assert_eq!(harness.state().actions, expected);
}

#[rstest]
#[case::own("A", egui::CursorIcon::ResizeVertical)]
#[case::another_one("B", egui::CursorIcon::Default)]
fn only_the_edges_of_the_bookings_own_entries_show_the_resize_cursor(
    #[case] column: &str,
    #[case] expected: egui::CursorIcon,
) {
    let mut harness = day();
    let edge = point(&harness, column, "11:57");

    harness.hover_at(edge);
    harness.run();

    assert_eq!(cursor(&harness), expected);
}

#[test]
fn a_finger_resting_on_another_entry_scrolls_and_does_not_drag_it() {
    let mut harness = day();
    let before = harness.state().state.offset();
    let from = point(&harness, "B", "11:30");
    let to = from + vec2(0.0, 90.0);

    put_down(&mut harness, from, 0.5);
    slide(&mut harness, from, to);
    lift(&mut harness, to);

    assert_eq!(harness.state().actions, []);
    let moved = before - harness.state().state.offset();
    assert!(moved > 50.0, "scrolled by {moved}");
}

/// The worker's list comes after the press and before the pointer moves.
#[rstest]
#[case::taken_out_of_the_booking("A", EntryLink::Standalone(None), false)]
#[case::still_in_it("A", EntryLink::Booking(booking_id(5)), true)]
fn whose_entry_it_is_counts_when_the_press_becomes_a_drag(
    #[case] column: &str,
    #[case] link: EntryLink,
    #[case] drags: bool,
) {
    let mut harness = day();
    let (from, to) = (point(&harness, column, "11:00"), point(&harness, column, "14:00"));
    harness.hover_at(from);
    harness.run();
    button(&mut harness, from, true);
    harness.state_mut().entries[0].link = link;
    harness.step();

    oh3_ui::test_support::move_to(&mut harness, to);

    assert_eq!(painted(&harness, "13:00–15:00").len(), usize::from(drags));
    button(&mut harness, to, false);
    assert_eq!(harness.state().actions.len(), usize::from(drags));
}

#[test]
fn the_old_place_of_the_bookings_own_entry_fades_while_it_is_dragged() {
    let mut harness = day();
    let (from, to) = (point(&harness, "A", "11:00"), point(&harness, "A", "14:00"));

    press_and_move(&mut harness, from, to);

    assert!(dragging(&harness));
    assert!(drawn(&harness)[0].contains(&Drawn::SeeThrough), "{:?}", drawn(&harness));
}

/// The grid's first hour, in hours from midnight, with the booking's entries `entries`.
fn top_of(entries: &[(u8, u8)]) -> f32 {
    let mut fixture = fixture(BookingStatus::Confirmed);
    let mut summary = booked(5, 1, TODAY, BookingStatus::Confirmed, "", "");
    for &(from, to) in entries {
        summary = with_entry(summary, 1, from, to);
    }
    fixture.directory.replace_bookings(vec![summary]);
    // Three hours show, so that no offset but the last hours' is cut off at the end of the day.
    let harness = fixture.span(3.0).harness("de");
    let state = &harness.state().state;
    state.offset() / state.hour_height()
}

#[rstest]
#[case::an_hour_before_the_first(&[(16, 17), (13, 14), (18, 20)], 12.0)]
#[case::without_entries(&[], 9.0)]
#[case::not_before_midnight(&[(0, 2)], 0.0)]
fn it_opens_an_hour_before_the_bookings_first_entry(#[case] entries: &[(u8, u8)], #[case] hour: f32) {
    let top = top_of(entries);

    assert!((top - hour).abs() < 0.01, "{top}");
}

#[test]
fn another_first_entry_does_not_scroll_the_open_page() {
    let mut harness = fixture(BookingStatus::Confirmed).span(3.0).harness("de");
    let before = harness.state().state.offset();

    let later = with_entry(booked(5, 1, TODAY, BookingStatus::Confirmed, "", ""), 1, 15, 16);
    harness.state_mut().directory.replace_bookings(vec![later]);
    harness.run();

    assert_eq!(harness.state().state.offset(), before);
}

#[rstest]
#[case::german("de", "Storniert: Die Einträge stehen nicht im Kalender.")]
#[case::english("en", "Cancelled: the entries are not in the calendar.")]
fn above_the_day_of_a_cancelled_booking_stands_that_its_entries_are_in_no_calendar(
    #[case] locale: &str,
    #[case] note: &str,
) {
    let harness = fixture(BookingStatus::Cancelled).harness(locale);

    let line = harness.get_by_label(note).rect();
    assert!(line.bottom() <= rect_of(&harness, Role::Label, "A").top(), "{line:?}");
    assert_eq!(
        painted(&harness, booking_status::glyph(BookingStatus::Cancelled)).len(),
        1,
        "its entry"
    );
    let confirmed = fixture(BookingStatus::Confirmed).harness(locale);
    assert!(confirmed.query_by_label(note).is_none());
}

#[rstest]
#[case::two_lines(400.0, 2.0)]
#[case::more_than_the_buttons_are_tall(260.0, 3.0)]
fn in_a_narrow_window_the_line_wraps_beside_the_zoom(#[case] window: f32, #[case] lines: f32) {
    let harness = fixture(BookingStatus::Cancelled).harness_sized("de", vec2(window, 500.0));

    let line = harness.get_by_label_contains("Storniert: ").rect();
    let zoom = rect_of(&harness, Role::Button, "Verkleinern");
    assert!(line.height() > lines * oh3_ui::style::BODY, "too few lines: {line:?}");
    assert!(line.top() >= zoom.top() - 0.5, "{line:?} {zoom:?}");
    assert!(line.right() <= zoom.left(), "{line:?} {zoom:?}");
    assert!(line.bottom() <= rect_of(&harness, Role::Label, "A").top(), "{line:?}");
}

#[test]
fn the_line_never_comes_nearer_to_the_zoom_than_the_space_between_two_controls() {
    // At some of these widths the last word that fits ends close to the room's end.
    for window in (380..440).step_by(4) {
        let size = vec2(f32::from(u16::try_from(window).unwrap()), 500.0);
        let harness = fixture(BookingStatus::Cancelled).harness_sized("de", size);

        let line = harness.get_by_label_contains("Storniert: ").rect();
        let zoom = rect_of(&harness, Role::Button, "Verkleinern");
        assert!(zoom.left() - line.right() >= 5.9, "{window}: {line:?} {zoom:?}");
    }
}

#[test]
fn without_studios_it_says_so() {
    let mut harness = fixture(BookingStatus::Confirmed).studios(Vec::new()).harness("de");

    harness.get_by_label("Lege zuerst ein Studio an");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::N);
    harness.run();
    assert_eq!(harness.state().actions, []);
}
