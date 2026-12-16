//! Tests of scrolling the table and of moving the focus through it.

use super::*;

// The rows have 356 points: 7.4 rows. Scrolled by 100.5 rows, the rows 100 to 107 are visible.
#[rstest]
#[case::at_the_top(0.0, 0..10)]
#[case::scrolled(100.5 * 48.0, 98..110)]
#[case::at_the_end(480_000.0, 9_990..10_000)]
fn only_the_rows_visible_and_two_above_and_below_are_drawn(#[case] points: f32, #[case] rows: std::ops::Range<usize>) {
    let mut harness = long_table(10_000);

    scroll(&mut harness, points);

    // A cell for each of the two columns shown.
    let cells: Vec<usize> = rows.clone().flat_map(|row| [row, row]).collect();
    let rows: Vec<usize> = rows.collect();
    let state = harness.state();
    assert_eq!(*state.asked.borrow(), cells, "cells");
    assert_eq!(*state.asked_keys.borrow(), rows, "keys");
    assert_eq!(*state.asked_labels.borrow(), rows, "labels");
}

/// The accessible names of the Tab stops of row `row` in the narrow table.
fn stops(row: usize) -> [String; 3] {
    let phone = if row == 1 { String::new() } else { format!(", 0{row}") };
    [
        format!("Name {row}{phone}"),
        format!("Edit {row}"),
        format!("Delete {row}"),
    ]
}

#[test]
fn tab_moves_through_all_rows_and_each_stop_scrolls_into_view_below_the_header() {
    let mut harness = long_table(30);
    harness.get_by_role_and_label(Role::Button, &stops(0)[0]).focus();
    harness.run();

    for name in (0..30).flat_map(stops).skip(1) {
        press(&mut harness, egui::Key::Tab);

        let (focused, rect) = focused(&harness);
        assert_eq!(focused, name);
        let body = body(&harness);
        assert!(body.contains_rect(rect), "{name}: {rect:?} outside {body:?}");
    }
}

// At 60 frames a second, a key held down repeats every second frame at the fastest (macOS, 30 ms).
#[test]
fn with_tab_held_down_the_focus_stays_in_view_row_by_row_down_and_back_up() {
    let state = State {
        rows: 30,
        row_actions: false,
        ..State::default()
    };
    let mut harness = table_with_frames(NARROW, state, 1.0 / 60.0);
    harness.get_by_role_and_label(Role::Button, &stops(0)[0]).focus();
    harness.run();

    let down = (1..30).map(|row| (row, egui::Modifiers::NONE));
    let up = (0..29).rev().map(|row| (row, egui::Modifiers::SHIFT));
    for (row, modifiers) in down.chain(up) {
        harness.key_down_modifiers(modifiers, egui::Key::Tab);
        harness.run_steps(2);

        let (focused, rect) = focused(&harness);
        assert_eq!(focused, stops(row)[0]);
        let body = body(&harness);
        assert!(body.contains_rect(rect), "row {row}: {rect:?} outside {body:?}");
    }
}

#[test]
fn the_header_stays_in_place_and_clickable_while_the_rows_scroll_under_it() {
    let mut harness = long_table(30);
    let title = button(&harness, "Phone");

    scroll(&mut harness, 100.0);

    assert_eq!(button(&harness, "Phone"), title);
    // Scrolled by 100 of 48 points a row, row 2 begins 4 points above the header's lower edge.
    let row = button(&harness, "Name 2, 02").top();
    assert!((row - (title.bottom() - 4.0)).abs() < 0.5, "row 2 at {row}");
    let pos = title.center_bottom() - vec2(0.0, 1.0);
    pointer_button(&mut harness, pos, true);
    pointer_button(&mut harness, pos, false);
    let sort = Some(Sort {
        column: 'p',
        direction: Ascending,
    });
    assert_eq!(harness.state().outcomes, [Outcome { sort, action: None }]);
}

/// How far the rows are scrolled down.
fn scrolled(harness: &Harness<'static, State>) -> f32 {
    let first = cards(harness)[0].0.top();
    let drawn = *harness.state().asked.borrow().first().expect("a row drawn");
    body(harness).top() - (first - as_f32(drawn) * 48.0)
}

#[test]
fn each_table_keeps_its_scroll_position_while_another_page_or_table_is_shown() {
    let mut harness = long_table(100);
    scroll(&mut harness, 1000.0);
    assert_eq!(scrolled(&harness), 1000.0);

    harness.state_mut().away = true;
    harness.run();
    harness.state_mut().away = false;
    harness.state_mut().id = "bookings";
    harness.run();
    assert_eq!(scrolled(&harness), 0.0, "the other table");

    harness.state_mut().id = "people";
    harness.run();
    assert_eq!(scrolled(&harness), 1000.0);
}
