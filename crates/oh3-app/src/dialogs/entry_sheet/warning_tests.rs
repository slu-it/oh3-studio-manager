//! The overlap warning box in a window too short for it: it stays small and the buttons stay in view.

use super::tests::*;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::{BookingId, BookingStatus, EntryLink};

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
