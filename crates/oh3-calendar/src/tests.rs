//! View tests of the calendar on a fixed clock: Monday 14 December 2026, 11:30 in Berlin. This file holds the shared
//! fixture and the toolbar's tests; the grid, the blocks and the app's wiring have their own files.

mod block_notes;
mod blocks;
mod booking_day;
mod booking_look;
mod drag;
mod drag_booking;
mod drag_cancel;
mod drag_entry;
mod drag_press;
mod drag_staffing;
mod drag_touch;
mod filter;
mod go_to;
mod grid;
mod keys;
mod mode;
mod month;
mod month_staffing;
mod month_use;
mod nobody_free;
mod patterns;
mod resize;
mod rest_days;
mod slots;
mod staffing;
mod staffing_text;
mod toolbar_row;
mod zoom;

use crate::test_support::*;

use super::*;
use egui::accesskit::Role;
use egui::{Color32, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use jiff::civil::date;
use oh3_core::{CalendarView, HourSpan, MonthWeeks, Quarter, StudioColor, TypePattern, at};
use oh3_ui::test_support::{coloured, id};

#[rstest::rstest]
#[case::previous(&["Zurück"], "KW 50 · 7.–13. Dez. 2026", date(2026, 12, 7))]
#[case::next_twice(&["Weiter", "Weiter"], "KW 53 · 28. Dez. – 3. Jan. 2027", date(2026, 12, 28))]
#[case::back_to_today(&["Weiter", "Heute"], "KW 51 · 14.–20. Dez. 2026", TODAY)]
fn the_arrows_and_today_move_the_week_and_its_range(
    #[case] clicks: &[&str],
    #[case] label: &str,
    #[case] monday: Date,
) {
    let mut harness = Fixture::new().harness("de");

    for button in clicks {
        click(&mut harness, button);
    }

    harness.get_by_label(label);
    let expected = CalendarView::new(CalendarMode::Week, monday).range();
    assert_eq!(harness.state().output.unwrap().range, expected);
}

#[test]
fn the_mode_control_switches_between_day_and_week() {
    let mut harness = Fixture::new().scope(Scope::Studio(id(1))).harness("en");

    click(&mut harness, "Day");

    harness.get_by_label("Monday 14 December 2026");
    assert_eq!(harness.state().state.mode(), CalendarMode::Day);
    assert_eq!(harness.state().output.unwrap().range, oh3_core::day_range(TODAY));
    assert!(harness.query_by_label("Tue 15 Dec").is_none(), "one day only");
    harness.get_by_role_and_label(Role::Label, "Mon 14 Dec");

    click(&mut harness, "Week");

    harness.get_by_label("Week 51 · 14–20 Dec 2026");
    assert_eq!(harness.state().state.mode(), CalendarMode::Week);
}

#[test]
fn new_entry_reports_its_action() {
    let mut harness = Fixture::new().harness("de");

    click(&mut harness, "Neuer Eintrag");

    assert_eq!(harness.state().actions, [CalendarAction::NewEntry]);
}

#[test]
fn without_studios_the_body_says_to_add_one_and_new_entry_is_disabled() {
    let harness = Fixture::new().studios(Vec::new()).harness("de");

    let hint = harness.get_by_label("Lege zuerst ein Studio an").rect();
    let new = harness.get_by_role_and_label(Role::Button, "Neuer Eintrag");

    assert!(new.accesskit_node().is_disabled());
    let monday = rect_of(&harness, Role::Label, "Mo 14.12.");
    assert!(hint.top() >= monday.bottom(), "{hint:?} not in the body");
    assert!(
        (hint.center().x - f32::midpoint(crate::style::TIME_AXIS_WIDTH, SIZE.x)).abs() < 10.0,
        "{hint:?}"
    );
}

#[test]
fn without_studios_new_entry_reports_nothing() {
    let mut harness = Fixture::new().studios(Vec::new()).harness("de");

    click(&mut harness, "Neuer Eintrag");

    assert_eq!(harness.state().actions, []);
}

#[test]
fn with_studios_there_is_no_hint() {
    let harness = Fixture::new().harness("de");

    assert!(harness.query_by_label("Lege zuerst ein Studio an").is_none());
    assert!(
        !harness
            .get_by_role_and_label(Role::Button, "Neuer Eintrag")
            .accesskit_node()
            .is_disabled()
    );
}

#[rstest::rstest]
#[case::exact_minute("2026-12-14T10:30:00Z", 60_000)]
#[case::past_seconds("2026-12-14T10:30:15.5Z", 44_500)]
#[case::last_second("2026-12-14T10:30:59Z", 1_000)]
fn the_next_repaint_is_at_the_next_full_minute(#[case] now: &str, #[case] millis: u64) {
    assert_eq!(until_next_minute(now.parse().unwrap()), Duration::from_millis(millis));
}

#[rstest::rstest]
#[case::day(CalendarMode::Day)]
#[case::week(CalendarMode::Week)]
#[case::month(CalendarMode::Month)]
fn the_calendar_asks_for_a_repaint_at_the_next_full_minute(#[case] mode: CalendarMode) {
    let mut fixture = Fixture::new().mode(mode);
    fixture.now = "2026-12-14T10:30:15Z".parse().unwrap();

    let harness = fixture.harness("de");

    let delay = harness.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay;
    assert_eq!(delay, Duration::from_secs(45));
}
