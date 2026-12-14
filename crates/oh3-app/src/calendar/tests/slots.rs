//! A click on an empty quarter hour of the Day or Week grid reports where: the column's day and studio, the quarter.

use super::grid::y_of;
use super::*;

/// Clicks `minutes` after midnight in the column headed `header` and returns what the calendar reported.
fn click_slot(harness: &mut Harness<'static, Fixture>, header: &str, minutes: f32) -> Vec<CalendarAction> {
    let column = rect_of(harness, Role::Label, header);
    let y = y_of(column, &harness.state().state, minutes);
    click_at(harness, pos2(column.center().x, y));
    std::mem::take(&mut harness.state_mut().actions)
}

fn new_at(studio: Option<u128>, date: Date, start: &str) -> CalendarAction {
    let (hour, minute) = start.split_once(':').unwrap();
    CalendarAction::NewAt {
        studio: studio.map(id),
        date,
        start: Quarter::from_hm(hour.parse().unwrap(), minute.parse().unwrap()).unwrap(),
    }
}

#[test]
fn a_click_in_the_combined_week_reports_the_day_the_floored_quarter_and_no_studio() {
    let mut harness = Fixture::new().harness("de");

    let actions = click_slot(&mut harness, "Di 15.12.", 10.0 * 60.0 + 29.0);

    assert_eq!(actions, [new_at(None, date(2026, 12, 15), "10:15")]);
}

#[test]
fn a_click_on_a_studios_week_reports_that_studio() {
    let mut harness = Fixture::new().scope(Scope::Studio(id(2))).harness("de");

    let actions = click_slot(&mut harness, "Mi 16.12.", 13.0 * 60.0 + 5.0);

    assert_eq!(actions, [new_at(Some(2), date(2026, 12, 16), "13:00")]);
}

#[test]
fn a_click_in_a_studios_column_of_the_combined_day_reports_that_studio() {
    let mut harness = Fixture::new().mode(CalendarMode::Day).harness("de");

    let first = click_slot(&mut harness, "A", 9.0 * 60.0 + 59.0);
    let second = click_slot(&mut harness, "B", 9.0 * 60.0 + 59.0);

    assert_eq!(first, [new_at(Some(1), TODAY, "09:45")]);
    assert_eq!(second, [new_at(Some(2), TODAY, "09:45")]);
}

#[test]
fn a_click_on_a_block_opens_the_booking_and_starts_no_new_one() {
    let mut harness = Fixture::new()
        .bookings(vec![booking(7, 1, TODAY, "10:00", "12:00", "Shooting", None)])
        .harness("de");

    let actions = click_slot(&mut harness, "Mo 14.12.", 11.0 * 60.0);

    assert_eq!(
        actions,
        [CalendarAction::OpenBooking(BookingId(uuid::Uuid::from_u128(7)))]
    );
}

#[test]
fn a_click_beside_a_block_in_the_same_column_starts_a_new_booking() {
    let mut harness = Fixture::new()
        .bookings(vec![booking(7, 1, TODAY, "10:00", "12:00", "Shooting", None)])
        .harness("de");

    let actions = click_slot(&mut harness, "Mo 14.12.", 12.0 * 60.0 + 20.0);

    assert_eq!(actions, [new_at(None, TODAY, "12:15")]);
}

#[test]
fn a_click_on_the_header_row_or_the_time_axis_starts_nothing() {
    let mut harness = Fixture::new().harness("de");
    let header = rect_of(&harness, Role::Label, "Di 15.12.");
    let axis = rect_of(&harness, Role::Label, "Mo 14.12.").left() - 10.0;

    click_at(&mut harness, header.center());
    click_at(&mut harness, pos2(axis, header.bottom() + 200.0));

    assert_eq!(harness.state().actions, []);
}

#[test]
fn a_click_in_the_month_view_starts_no_slot() {
    let mut harness = Fixture::new().mode(CalendarMode::Month).harness("de");

    click_at(&mut harness, pos2(500.0, 400.0));

    assert!(
        harness
            .state()
            .actions
            .iter()
            .all(|action| !matches!(action, CalendarAction::NewAt { .. })),
        "{:?}",
        harness.state().actions
    );
}

#[test]
fn a_click_on_a_slot_without_studios_reports_nothing() {
    let mut fixture = Fixture::new();
    fixture.studios.clear();
    let mut harness = fixture.harness("de");

    let actions = click_slot(&mut harness, "Di 15.12.", 10.0 * 60.0);

    assert_eq!(actions, []);
}
