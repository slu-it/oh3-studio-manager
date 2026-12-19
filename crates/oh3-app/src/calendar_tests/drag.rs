//! Dragging in the day and week grid: a range on empty space, an entry to another time or day, its edges; in the
//! calendar alone (what it reports and paints) and in the app (the sheet, the command, the new place at once).

use super::app::app;
use super::entry_sheet::{expect, sheet};
use super::*;
use crate::test_support::click_sidebar;
use oh3_ui::test_support::drag;

#[test]
fn a_range_dragged_in_the_combined_week_opens_the_sheet_with_it_in_the_first_studio() {
    let (mut harness, _worker) = app();
    let (from, to) = (
        point(&harness, "Di 15.12.", "10:20"),
        point(&harness, "Di 15.12.", "12:20"),
    );

    drag(&mut harness, from, to);

    assert_eq!(
        sheet(&harness),
        expect("A", "Datum, Dienstag, 15. Dezember 2026", "10:15", "12:30")
    );
}

#[test]
fn a_range_dragged_on_a_studio_page_opens_the_sheet_in_that_studio() {
    let (mut harness, _worker) = app();
    click_sidebar(&mut harness, "Studios");
    click_sidebar(&mut harness, "B");
    // A point just inside each quarter: the hour height here puts a quarter's edge where rounding could tip it over.
    let (from, to) = (
        point(&harness, "Mi 16.12.", "15:00") + vec2(0.0, 1.0),
        point(&harness, "Mi 16.12.", "14:00") + vec2(0.0, 1.0),
    );

    drag(&mut harness, from, to);

    assert_eq!(
        sheet(&harness),
        expect("B", "Datum, Mittwoch, 16. Dezember 2026", "14:00", "15:15")
    );
}
