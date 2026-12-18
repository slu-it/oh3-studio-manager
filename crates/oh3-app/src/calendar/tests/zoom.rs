//! Zoom by pinch and Ctrl/Cmd+scroll over the calendar's body.

use super::*;
use rstest::rstest;

/// The y on the screen of the axis label "HH:00" of `hour`, painted at its hour line.
fn axis_y(harness: &Harness<'static, Fixture>, hour: u8) -> f32 {
    painted_one(harness, &format!("{hour:02}:00")).0.center().y
}

/// A point of the body (below the header row, right of the time axis) at `fraction` of its height.
fn body_point(harness: &Harness<'static, Fixture>, fraction: f32) -> Pos2 {
    let header = rect_of(harness, Role::Label, "Mo 14.12.");
    let (top, bottom) = (header.bottom(), SIZE.y);
    pos2(header.center().x, top + (bottom - top) * fraction)
}

/// The hour under `y`, from the axis labels of `hour` and the next hour.
fn hour_under(harness: &Harness<'static, Fixture>, hour: u8, y: f32) -> f32 {
    let (this, next) = (axis_y(harness, hour), axis_y(harness, hour + 1));
    f32::from(hour) + (y - this) / (next - this)
}

fn pinch(harness: &mut Harness<'static, Fixture>, at: Pos2, factor: f32) {
    harness.hover_at(at);
    harness.run();
    harness.event(egui::Event::Zoom(factor));
    harness.run();
}

// Zooming out from 9:00–23:00 to 17.5 hours can only keep an hour in the lower part of the body: the day ends at
// 24:00. The label hours are the two near the pointer in both zoom levels.
#[rstest]
#[case::in_(1.25, 11.2, 0.25, 12)]
#[case::out(0.8, 17.5, 0.85, 20)]
fn a_pinch_over_the_body_zooms_the_hours_and_keeps_the_hour_under_the_pointer(
    #[case] factor: f32,
    #[case] hours: f32,
    #[case] fraction: f32,
    #[case] label: u8,
) {
    let mut harness = Fixture::new().harness("de");
    let at = body_point(&harness, fraction);
    let under = hour_under(&harness, label, at.y);

    pinch(&mut harness, at, factor);

    assert!((harness.state().state.span().hours() - hours).abs() < 1e-3);
    let after = hour_under(&harness, label, at.y);
    assert!(
        (after - under).abs() < 1.0 / 50.0,
        "hour under the pointer moved: {under} → {after}"
    );
}

#[test]
fn the_hour_under_the_pointer_stays_in_place_in_every_frame_of_a_gesture() {
    let mut harness = Fixture::new().harness("de");
    let at = body_point(&harness, 0.25);
    let under = hour_under(&harness, 12, at.y);
    harness.hover_at(at);
    harness.run();

    for frame in 0..3 {
        harness.event(egui::Event::Zoom(1.05));
        harness.step();

        let now = hour_under(&harness, 12, at.y);
        assert!((now - under).abs() < 1.0 / 50.0, "frame {frame}: {under} → {now}");
    }
    assert!(harness.state().state.span().hours() < 13.0);
}

#[rstest]
#[case::zoom_in(-50.0, 0.25, 12)]
#[case::zoom_out(50.0, 0.85, 20)]
fn command_scroll_zooms_and_does_not_scroll_the_grid(#[case] points: f32, #[case] fraction: f32, #[case] label: u8) {
    let mut harness = Fixture::new().harness("de");
    let at = body_point(&harness, fraction);
    let under = hour_under(&harness, label, at.y);

    wheel_with(&mut harness, at, points, egui::Modifiers::COMMAND);

    let span = harness.state().state.span().hours();
    assert!((span - 14.0).abs() > 0.5, "{span}");
    let after = hour_under(&harness, 12, at.y);
    assert!(
        (after - under).abs() < 1.0 / 50.0,
        "the grid scrolled as well: {under} → {after}"
    );
}

// At the shortest span (3 hours) there is no anchor to put the hour back, so a scroll that went with the zoom would
// show.
#[test]
fn command_scroll_at_the_zoom_limit_does_not_scroll_the_grid() {
    let (hours, points) = (3.0, -300.0);
    let mut harness = Fixture::new().span(hours).harness("de");
    let at = body_point(&harness, 0.25);
    let before = rect_of(&harness, Role::Label, "Mo 14.12.").top();
    let label = painted_one(&harness, "09:00").0.center().y;

    wheel_with(&mut harness, at, points, egui::Modifiers::COMMAND);

    assert!((harness.state().state.span().hours() - hours).abs() < 1e-3);
    assert_eq!(rect_of(&harness, Role::Label, "Mo 14.12.").top(), before);
    assert_eq!(painted_one(&harness, "09:00").0.center().y, label, "the grid scrolled");
}

#[test]
fn a_pinch_over_the_toolbar_changes_nothing() {
    let mut harness = Fixture::new().harness("de");
    let toolbar = rect_of(&harness, Role::Button, "Heute").center();

    pinch(&mut harness, toolbar, 1.25);

    assert_eq!(harness.state().state.span(), HourSpan::default());
}

#[test]
fn command_scroll_over_the_toolbar_changes_nothing() {
    let mut harness = Fixture::new().harness("de");
    let toolbar = rect_of(&harness, Role::Button, "Heute").center();

    wheel_with(&mut harness, toolbar, -300.0, egui::Modifiers::COMMAND);

    assert_eq!(harness.state().state.span(), HourSpan::default());
}

#[test]
fn a_pinch_does_not_change_the_range_the_calendar_reports() {
    let mut harness = Fixture::new().harness("de");
    let range = harness.state().output.unwrap().range;
    let at = body_point(&harness, 0.5);

    pinch(&mut harness, at, 1.25);

    assert_eq!(harness.state().output.unwrap().range, range);
}

#[test]
fn a_pinch_on_the_studio_columns_of_the_day_view_zooms_too() {
    let mut harness = Fixture::new().mode(CalendarMode::Day).harness("de");
    let at = pos2(500.0, 400.0);

    pinch(&mut harness, at, 1.25);

    assert!((harness.state().state.span().hours() - 11.2).abs() < 1e-3);
}

#[test]
fn a_pinch_over_the_month_steps_by_a_week_at_a_time_from_a_quarter_more() {
    let mut harness = Fixture::new().mode(CalendarMode::Month).harness("de");
    let at = pos2(500.0, 400.0);

    pinch(&mut harness, at, 1.2);
    assert_eq!(harness.state().state.weeks().weeks(), 6, "not yet");
    pinch(&mut harness, at, 1.25);
    assert_eq!(harness.state().state.weeks().weeks(), 5);
    pinch(&mut harness, at, 0.8);
    assert_eq!(harness.state().state.weeks().weeks(), 6);
    assert_eq!(harness.state().state.span(), HourSpan::default());
}

#[test]
fn small_pinches_of_one_gesture_add_up_in_the_month() {
    let mut harness = Fixture::new().mode(CalendarMode::Month).harness("de");
    harness.hover_at(pos2(500.0, 400.0));
    harness.run();
    let mut weeks = Vec::new();

    // 1.1, 1.21, 1.331: the third frame passes 1.25.
    for _ in 0..3 {
        harness.event(egui::Event::Zoom(1.1));
        harness.step();
        weeks.push(harness.state().state.weeks().weeks());
    }

    assert_eq!(weeks, [6, 6, 5]);
}

#[test]
fn pinches_with_a_pause_between_them_are_separate_gestures_in_the_month() {
    let mut harness = Fixture::new().mode(CalendarMode::Month).harness("de");
    let at = pos2(500.0, 400.0);

    for _ in 0..3 {
        pinch(&mut harness, at, 1.1);
    }

    assert_eq!(harness.state().state.weeks(), MonthWeeks::default());
}

#[test]
fn command_scroll_over_the_month_zooms_the_weeks_and_does_not_scroll() {
    let mut harness = Fixture::new().mode(CalendarMode::Month).weeks(3).harness("de");
    let first = rect_of(&harness, Role::Button, "Montag, 30. November 2026, keine Einträge");

    wheel_with(&mut harness, pos2(500.0, 400.0), 300.0, egui::Modifiers::COMMAND);

    assert!(harness.state().state.weeks().weeks() > 3);
    let after = rect_of(&harness, Role::Button, "Montag, 30. November 2026, keine Einträge");
    assert_eq!(after.top(), first.top(), "the month did not scroll");
}

// At two weeks the zoom has no step left to take, so a scroll that went with it would show in a cell that is not at the
// top.
#[test]
fn command_scroll_at_two_weeks_does_not_scroll_the_month() {
    let mut harness = Fixture::new().mode(CalendarMode::Month).weeks(2).harness("de");
    let at = pos2(500.0, 400.0);
    let cell = "Montag, 14. Dezember 2026, keine Einträge";
    let unscrolled = rect_of(&harness, Role::Button, cell).top();
    wheel(&mut harness, at, 100.0);
    let scrolled = rect_of(&harness, Role::Button, cell).top();
    assert!(scrolled < unscrolled - 50.0, "{unscrolled} {scrolled}");

    wheel_with(&mut harness, at, -300.0, egui::Modifiers::COMMAND);

    assert_eq!(harness.state().state.weeks().weeks(), 2);
    assert_eq!(
        rect_of(&harness, Role::Button, cell).top(),
        scrolled,
        "the month scrolled"
    );
}

#[test]
fn a_pinch_over_the_month_toolbar_changes_nothing() {
    let mut harness = Fixture::new().mode(CalendarMode::Month).harness("de");
    let toolbar = rect_of(&harness, Role::Button, "Heute").center();

    pinch(&mut harness, toolbar, 1.5);

    assert_eq!(harness.state().state.weeks(), MonthWeeks::default());
}
