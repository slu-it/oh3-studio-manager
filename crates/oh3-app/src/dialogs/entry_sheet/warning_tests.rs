//! The overlap warning box and the staffing warning box under it: their lines, and that they stay small in a window too
//! short for them and the buttons stay in view.

use super::tests::*;
use crate::test_support::type_id;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::{BookingId, BookingStatus, CalendarEntry, EntryDraft, EntryLink, PeopleWorking};

use super::super::sheet::{PADDING, WINDOW_GAP};
use super::super::tests::Fixture;

const WINDOW: egui::Vec2 = egui::vec2(800.0, 500.0);

/// The sheet of a new entry at 12:00 to 13:00 in a window of `size`, with `count` entries of the same hour in
/// studio A with a title of 100 characters each.
pub(super) fn crowded(size: egui::Vec2, count: u128) -> Harness<'static, Fixture> {
    let entries = (1..=count)
        .map(|n| entry(n + 10, 1, "12:00", "13:00", &"x".repeat(100)))
        .collect();
    let mut harness = sheet_in("de", size, |d| d.open_new_entry(new_draft()), entries);
    harness.run_steps(8);
    harness
}

fn warning_lines(harness: &Harness<'static, Fixture>) -> Vec<egui::Rect> {
    harness
        .query_all_by_role(Role::Label)
        .filter(|node| {
            node.accesskit_node()
                .value()
                .is_some_and(|label| label.starts_with("12:00–13:00 x"))
        })
        .map(|node| node.rect())
        .collect()
}

#[test]
fn six_overlaps_show_three_single_row_lines_and_the_rest_as_a_count() {
    let harness = crowded(WINDOW, 6);

    let lines = warning_lines(&harness);

    assert_eq!(lines.len(), 3, "{lines:?}");
    let row = harness.get_by_label("Überschneidet sich mit:").rect().height();
    assert!(
        lines.iter().all(|line| line.height() < 1.5 * row),
        "{lines:?} are not one row"
    );
    let box_right = harness.get_by_label("Überschneidet sich mit:").rect().left() + 440.0;
    assert!(lines.iter().all(|line| line.right() <= box_right), "{lines:?} overflow");
    harness.get_by_label("+3 weitere");
}

#[test]
fn up_to_three_overlaps_show_every_line_and_no_count() {
    let harness = crowded(WINDOW, 3);

    assert_eq!(warning_lines(&harness).len(), 3);
    assert!(harness.query_by_label_contains("weitere").is_none());
}

#[test]
fn the_buttons_stay_in_the_window_with_six_long_overlaps_in_a_short_window() {
    let harness = crowded(WINDOW, 6);

    let save = harness.get_by_role_and_label(Role::Button, "Speichern").rect();
    let warning = harness.get_by_label("Überschneidet sich mit:").rect();

    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, WINDOW);
    assert!(window.contains_rect(save), "{save:?} outside {window:?}");
    assert!(warning.bottom() < save.top(), "{warning:?} above {save:?}");
    assert!(
        (save.bottom() - (WINDOW.y - WINDOW_GAP - PADDING)).abs() <= 1.0,
        "{save:?} is not at the sheet's bottom edge"
    );
}

#[test]
fn the_english_count_reads_more() {
    rust_i18n::set_locale("en");
    let entries = (1..=5).map(|n| entry(n + 10, 1, "12:00", "13:00", "T")).collect();
    let mut harness = sheet_in("en", WINDOW, |d| d.open_new_entry(new_draft()), entries);
    harness.run_steps(5);

    harness.get_by_label("+2 more");
}

#[test]
fn a_short_window_with_an_overlap_warning_still_shows_the_warning_and_the_buttons() {
    let size = egui::vec2(800.0, 520.0);
    let mut harness = sheet_in(
        "de",
        size,
        |d| d.open_new_entry(new_draft()),
        vec![
            entry(8, 1, "12:00", "13:00", "Eins"),
            entry(9, 1, "12:30", "13:30", "Zwei"),
        ],
    );
    harness.run_steps(3);

    let save = harness.get_by_role_and_label(Role::Button, "Speichern").rect();
    let warning = harness.get_by_label("Überschneidet sich mit:").rect();

    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
    assert!(
        window.contains_rect(save) && window.contains_rect(warning),
        "{save:?} {warning:?}"
    );
    assert!(warning.bottom() < save.top(), "{warning:?} above {save:?}");
}

#[test]
fn the_title_is_between_the_heading_and_the_overlap_warning_when_the_warning_is_known_at_opening() {
    let harness = crowded(WINDOW, 1);

    let heading = harness.get_by_role_and_label(Role::Label, "Neuer Termin").rect();
    let warning = harness.get_by_label("Überschneidet sich mit:").rect();
    let title = harness.get_by_role_and_label(Role::TextInput, "Titel").rect();

    assert!(title.is_positive(), "{title:?}");
    assert!(
        title.top() >= heading.bottom() && title.bottom() <= warning.top(),
        "{title:?} not between {heading:?} and {warning:?}"
    );
}

#[rstest::rstest]
#[case::cancelled(BookingStatus::Cancelled, false)]
#[case::requested(BookingStatus::Requested, true)]
fn an_entry_of_a_cancelled_booking_overlaps_nothing(#[case] status: BookingStatus, #[case] warns: bool) {
    // The app's list still has it: the worker's next one, which leaves it out, is yet to come.
    let other = oh3_core::CalendarEntry {
        link: EntryLink::Booking(BookingId(uuid::Uuid::from_u128(5))),
        ..entry(10, 1, "12:00", "13:00", "Andere")
    };
    let mut harness = new_sheet("de", new_draft());
    harness.state_mut().entries = vec![other];
    let booking = crate::test_support::booked(5, 1, DAY, status, "", "");
    harness.state_mut().directory.replace_bookings(vec![booking]);
    harness.run_steps(8);

    assert_eq!(has_text(&harness, "12:00–13:00 Andere"), warns);
    assert_eq!(has_text(&harness, "Überschneidet sich mit:"), warns);
}

const STAFFING_TITLE: &str = "Nicht genug Personen im Dienst (1):";

/// A flagged-type entry (the type Event, which needs a person) of studio `studio` from `start` to `end`.
fn staffed(n: u128, studio: u128, start: &str, end: &str, title: &str) -> CalendarEntry {
    CalendarEntry {
        kind: Some(type_id(1)),
        ..entry(n, studio, start, end, title)
    }
}

/// The sheet of a new entry of the type Event in `size`, with one person working and `entries` known.
fn staffing_sheet(size: egui::Vec2, entries: Vec<CalendarEntry>) -> Harness<'static, Fixture> {
    let draft = EntryDraft {
        kind: Some(type_id(1)),
        ..new_draft()
    };
    let mut harness = sheet_in("de", size, |d| d.open_new_entry(draft), entries);
    let state = harness.state_mut();
    state.types[0].needs_person = true;
    state.people = PeopleWorking::new(1);
    harness.run_steps(8);
    harness
}

/// The lines of the staffing box, top first: the labels below its title that start with a time.
fn staffing_box(harness: &Harness<'static, Fixture>) -> Vec<String> {
    let Some(title) = harness.query_by_label_contains("Nicht genug Personen im Dienst") else {
        return Vec::new();
    };
    let top = title.rect().top();
    let mut lines: Vec<(f32, String)> = harness
        .query_all_by_role(Role::Label)
        .filter(|node| node.rect().top() > top)
        .filter_map(|node| node.accesskit_node().value().map(|text| (node.rect().top(), text)))
        .filter(|(_, text)| text.starts_with("Überschneidung: ") || text.starts_with("Keine 15 Min. Pause: "))
        .collect();
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    lines.into_iter().map(|(_, text)| text).collect()
}

#[test]
fn the_staffing_box_names_the_people_working_and_each_partner() {
    let harness = staffing_sheet(
        egui::vec2(800.0, 1400.0),
        vec![staffed(10, 2, "12:30", "13:30", "Hochzeit Müller")],
    );

    assert_eq!(
        staffing_box(&harness),
        ["Überschneidung: 12:30–13:30 Hochzeit Müller, B"]
    );
}

#[test]
fn the_staffing_box_speaks_english() {
    let draft = EntryDraft {
        kind: Some(type_id(1)),
        ..new_draft()
    };
    let mut harness = sheet_in(
        "en",
        egui::vec2(800.0, 1400.0),
        |d| d.open_new_entry(draft),
        vec![staffed(10, 2, "13:00", "14:00", "Wedding")],
    );
    harness.state_mut().types[0].needs_person = true;
    harness.state_mut().people = PeopleWorking::new(1);
    harness.run_steps(8);

    harness.get_by_label("Not enough people working (1):");
    harness.get_by_label("No 15-min break: 13:00–14:00 Wedding, B");
}

#[test]
fn the_staffing_box_is_below_the_studio_overlap_box_when_both_show() {
    let harness = staffing_sheet(
        egui::vec2(800.0, 1400.0),
        vec![staffed(10, 1, "12:30", "13:30", "Eins")],
    );

    let overlap = harness.get_by_label("Überschneidet sich mit:").rect();
    let staffing = harness.get_by_label(STAFFING_TITLE).rect();

    assert!(overlap.bottom() <= staffing.top(), "{overlap:?} not above {staffing:?}");
    harness.get_by_label("Überschneidung: 12:30–13:30 Eins, A");
}

#[test]
fn five_partners_show_three_lines_and_the_rest_as_a_count() {
    let entries = (1..=5).map(|n| staffed(n + 10, 2, "12:00", "13:00", "T")).collect();
    let harness = staffing_sheet(egui::vec2(800.0, 1400.0), entries);

    assert_eq!(staffing_box(&harness).len(), 3);
    harness.get_by_label("+2 weitere");
}

#[test]
fn the_box_comes_with_a_type_that_needs_a_person_and_goes_with_one_that_does_not() {
    let mut harness = sheet_in(
        "de",
        egui::vec2(800.0, 1400.0),
        |d| d.open_new_entry(new_draft()),
        vec![staffed(10, 2, "12:30", "13:30", "Eins")],
    );
    harness.state_mut().types[0].needs_person = true;
    harness.state_mut().people = PeopleWorking::new(1);
    harness.run_steps(3);
    assert!(!has_text(&harness, STAFFING_TITLE), "untyped");

    pick(&mut harness, "Terminart", "Event");
    assert!(has_text(&harness, STAFFING_TITLE), "after picking Event");

    pick(&mut harness, "Terminart", "Blockiert");
    assert!(
        !has_text(&harness, STAFFING_TITLE),
        "after picking a type that needs nobody"
    );
}

#[test]
fn saving_still_sends_with_the_staffing_box_shown() {
    let mut harness = staffing_sheet(
        egui::vec2(800.0, 1400.0),
        vec![staffed(10, 2, "12:30", "13:30", "Eins")],
    );
    assert!(has_text(&harness, STAFFING_TITLE), "setup");

    crate::test_support::click_button(&mut harness, "Speichern");

    assert_eq!(harness.state().sent.len(), 1, "{:?}", harness.state().sent);
}

/// With three lines in each box the 800 × 500 window is too short: the fields keep their three rows (`layout_tests`), so the
/// buttons end 11 points below it.
#[test]
fn the_buttons_stay_in_a_short_window_with_both_boxes_of_two_long_lines_each() {
    let entries = (1..=2)
        .map(|n| staffed(n + 10, 1, "12:00", "13:00", &"x".repeat(100)))
        .collect();
    let harness = staffing_sheet(WINDOW, entries);

    let save = harness.get_by_role_and_label(Role::Button, "Speichern").rect();
    let overlap = harness.get_by_label("Überschneidet sich mit:").rect();
    let staffing = harness.get_by_label(STAFFING_TITLE).rect();

    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, WINDOW);
    assert!(window.contains_rect(save), "{save:?} outside {window:?}");
    assert!(overlap.bottom() <= staffing.top(), "{overlap:?} {staffing:?}");
    assert!(staffing.bottom() < save.top(), "{staffing:?} above {save:?}");
}

#[test]
fn the_staffing_title_names_the_number_of_people_working() {
    let mut harness = staffing_sheet(
        egui::vec2(800.0, 1400.0),
        vec![
            staffed(10, 2, "12:30", "13:30", "Eins"),
            staffed(11, 2, "12:30", "13:30", "Zwei"),
        ],
    );
    harness.state_mut().people = PeopleWorking::new(2);
    harness.run_steps(3);

    harness.get_by_label("Nicht genug Personen im Dienst (2):");
    assert_eq!(staffing_box(&harness).len(), 2);
}
