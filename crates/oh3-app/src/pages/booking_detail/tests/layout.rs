//! The page as a whole: how high the day view is, what scrolls, and that the focus is always in view.

use super::*;
use oh3_ui::test_support::focused_name;

/// A window of the least size.
const SMALL: egui::Vec2 = vec2(800.0, 500.0);

fn day() -> Vec<CalendarEntry> {
    vec![
        own(entry(1, 1, "10:00", "12:00", "Shooting", None)),
        own(entry(2, 2, "20:00", "22:00", "Feier", None)),
        entry(3, 2, "01:00", "02:00", "Nacht", None),
    ]
}

/// The bottom of the zoom's row, where the day grid begins but for the space between them.
fn grid_top(harness: &Harness<'static, OH3App>) -> f32 {
    rect(harness, "A").top()
}

#[test]
fn in_the_default_window_the_day_view_fills_the_rest_and_the_page_does_not_scroll() {
    let booking = with_note(hochzeit(), "Zeile 1\nZeile 2\nZeile 3");
    let (mut harness, _worker) = showing(booking, day(), day()[..2].to_vec());
    let top = grid_top(&harness);
    assert!(BOTTOM - top >= 300.0, "the grid is {} high", BOTTOM - top);

    let title = rect(&harness, "Hochzeit");
    wheel(&mut harness, title.center(), 300.0);

    assert_eq!(rect(&harness, "Hochzeit"), title, "the page scrolled");
    // The last hour's line is at the end of the window: nothing of the day is below it.
    let at = egui::pos2(SIZE.x / 2.0, BOTTOM - 50.0);
    wheel(&mut harness, at, 3000.0);
    let calendar = harness.state().booking_calendar();
    let end = top + 44.0 + 8.0 + 24.0 * calendar.hour_height() - calendar.offset();
    assert!((end + 8.0 - BOTTOM).abs() < 1.0, "{end}");
}

#[test]
fn in_the_smallest_window_the_page_scrolls_to_a_grid_of_300_points() {
    let (mut harness, worker) = page_at("de", SMALL, with_note(hochzeit(), "Zeile 1\nZeile 2\nZeile 3"));
    answer(&mut harness, &worker, day(), day()[..2].to_vec());

    let title = rect(&harness, "Hochzeit").center();
    wheel(&mut harness, title, 2000.0);

    let end = SMALL.y - 20.0 - 8.0;
    assert!((end - grid_top(&harness) - 300.0).abs() < 1.0, "{}", grid_top(&harness));
    // Over the grid the wheel scrolls the day, and the page goes back once the day is at its start.
    let before = harness.state().booking_calendar().offset();
    let grid = egui::pos2(SMALL.x - 100.0, end - 100.0);
    wheel(&mut harness, grid, -30.0);
    assert!(harness.state().booking_calendar().offset() < before);
    assert!((end - grid_top(&harness) - 300.0).abs() < 1.0, "the page scrolled too");
}

/// What Tab reaches on the page of [`day`], in this order. Delete comes before Edit, as on a studio's page.
const STOPS: [&str; 16] = [
    "Zurück zu Buchungen",
    "Löschen",
    "Bearbeiten",
    "Bestätigt",
    "Bezahlt",
    "Anna Weber",
    "10:00–12:00 A",
    "20:00–22:00 B",
    "Neuer Eintrag",
    "Eintrag zuordnen",
    "Im Kalender zeigen",
    "Verkleinern",
    "Vergrößern",
    "Shooting, 10:00–12:00, A, Buchung bestätigt",
    "Nacht, 01:00–02:00, B",
    "Feier, 20:00–22:00, B, Buchung bestätigt",
];

/// Panics unless what has the focus is in view: in the window less the margins, the page's and the harness's; a block, in
/// the grid below its header row.
fn assert_focus_in_view(harness: &Harness<'static, OH3App>) {
    let name = focused_name(harness).unwrap_or_default();
    let mut view = Rect::from_min_max(egui::pos2(312.0, 28.0), egui::pos2(SMALL.x - 32.0, SMALL.y - 28.0));
    if name.matches(", ").count() >= 2 {
        view.min.y = view.min.y.max(grid_top(harness) + 44.0);
    }
    // The method path clippy suggests is not general enough over the node's lifetime and does not compile.
    #[allow(clippy::redundant_closure_for_method_calls)]
    let shown = harness.get_by(|node| node.is_focused()).rect();
    let visible = shown.intersect(view.expand(1.0));
    assert!(
        visible.height() >= shown.height().min(44.0) - 1.0 && visible.width() >= 44.0,
        "{name}: {shown:?} not in {view:?}"
    );
}

#[test]
fn what_tab_and_shift_tab_reach_is_in_view_also_where_the_page_scrolls() {
    let (mut harness, worker) = page_at("de", SMALL, with_note(hochzeit(), "Zeile 1\nZeile 2\nZeile 3"));
    answer(&mut harness, &worker, day(), day()[..2].to_vec());
    harness.get_by_role_and_label(Role::Button, STOPS[0]).focus();
    harness.run();

    for (modifiers, stops) in [
        (egui::Modifiers::NONE, STOPS.to_vec()),
        (egui::Modifiers::SHIFT, STOPS.iter().rev().copied().collect()),
    ] {
        for stop in &stops[1..] {
            harness.key_press_modifiers(modifiers, egui::Key::Tab);
            // The page and the grid move to it over some frames.
            harness.run_steps(40);
            assert_eq!(focused_name(&harness).as_deref(), Some(*stop));
            assert_focus_in_view(&harness);
        }
    }
}

/// On a long page a screen reader moves the focus past all that lies between.
#[rstest]
#[case::the_way_back_from_the_end("Zurück zu Buchungen", 3000.0)]
#[case::new_entry_from_the_top("Neuer Eintrag", 0.0)]
fn a_button_out_of_view_comes_into_it_with_the_focus(#[case] name: &str, #[case] scrolled: f32) {
    let many: Vec<CalendarEntry> = (1..=40).map(|n| own(entry(n, 1, "10:00", "12:00", "", None))).collect();
    let (mut harness, worker) = page_at("de", SMALL, hochzeit());
    answer(&mut harness, &worker, vec![], many);
    let title = rect(&harness, "Hochzeit").center();
    wheel(&mut harness, title, scrolled);
    let before = button(&harness, name);
    assert!(
        before.bottom() < 28.0 || before.top() > SMALL.y,
        "setup: in view, {before:?}"
    );

    harness.get_by_role_and_label(Role::Button, name).focus();
    harness.run_steps(40);

    assert_focus_in_view(&harness);
}
