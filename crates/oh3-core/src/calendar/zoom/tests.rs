//! Tests of the zoom levels.

use rstest::rstest;

use super::*;

fn span(hours: f32) -> HourSpan {
    HourSpan::from_stored(hours)
}

#[test]
fn the_default_span_is_14_hours() {
    assert_eq!(HourSpan::default().hours(), 14.0);
}

#[rstest]
#[case::inside(10.0, 10.0)]
#[case::the_minimum(3.0, 3.0)]
#[case::the_maximum(24.0, 24.0)]
#[case::below_the_minimum(1.0, 3.0)]
#[case::above_the_maximum(100.0, 24.0)]
#[case::negative(-5.0, 3.0)]
#[case::minus_infinity(f32::NEG_INFINITY, 3.0)]
#[case::infinity(f32::INFINITY, 24.0)]
#[case::not_a_number(f32::NAN, 14.0)]
fn stored_spans_are_clamped(#[case] stored: f32, #[case] hours: f32) {
    assert_eq!(HourSpan::from_stored(stored).hours(), hours);
}

#[rstest]
#[case::default(14.0, 11.2)]
#[case::to_the_minimum(3.5, 3.0)]
#[case::at_the_minimum(3.0, 3.0)]
fn zoom_in_shows_80_percent(#[case] hours: f32, #[case] zoomed: f32) {
    assert_eq!(span(hours).zoom_in().hours(), zoomed);
}

#[rstest]
#[case::default(14.0, 17.5)]
#[case::to_the_maximum(20.0, 24.0)]
#[case::at_the_maximum(24.0, 24.0)]
fn zoom_out_shows_125_percent(#[case] hours: f32, #[case] zoomed: f32) {
    assert_eq!(span(hours).zoom_out().hours(), zoomed);
}

#[rstest]
#[case::in_by_two(14.0, 2.0, 7.0)]
#[case::out_by_two(10.0, 0.5, 20.0)]
#[case::one_changes_nothing(14.0, 1.0, 14.0)]
#[case::in_to_the_minimum(14.0, 10.0, 3.0)]
#[case::out_to_the_maximum(14.0, 0.5, 24.0)]
#[case::not_a_number(10.0, f32::NAN, 10.0)]
#[case::infinity(10.0, f32::INFINITY, 10.0)]
#[case::minus_infinity(10.0, f32::NEG_INFINITY, 10.0)]
#[case::zero(10.0, 0.0, 10.0)]
#[case::negative(10.0, -2.0, 10.0)]
fn scaled_divides_the_hours_by_the_factor(#[case] hours: f32, #[case] factor: f32, #[case] scaled: f32) {
    assert_eq!(span(hours).scaled(factor).hours(), scaled);
}

#[rstest]
#[case::default(14.0, 700.0, 50.0)]
#[case::whole_day(24.0, 480.0, 20.0)]
fn an_hour_is_the_viewport_divided_by_the_span(#[case] hours: f32, #[case] viewport: f32, #[case] height: f32) {
    assert_eq!(span(hours).hour_height(viewport), height);
}

#[test]
fn the_default_month_shows_6_weeks() {
    assert_eq!(MonthWeeks::default().weeks(), 6);
}

#[rstest]
#[case::zero(0, 2)]
#[case::the_minimum(2, 2)]
#[case::inside(4, 4)]
#[case::the_maximum(6, 6)]
#[case::above_the_maximum(9, 6)]
#[case::max(255, 6)]
fn stored_weeks_are_clamped(#[case] stored: u8, #[case] weeks: u8) {
    assert_eq!(MonthWeeks::from_stored(stored).weeks(), weeks);
}

#[rstest]
#[case::from_six(6, 5)]
#[case::at_the_minimum(2, 2)]
fn zoom_in_shows_a_week_fewer(#[case] weeks: u8, #[case] zoomed: u8) {
    assert_eq!(MonthWeeks::from_stored(weeks).zoom_in().weeks(), zoomed);
}

#[rstest]
#[case::from_five(5, 6)]
#[case::at_the_maximum(6, 6)]
#[case::from_the_minimum(2, 3)]
fn zoom_out_shows_a_week_more(#[case] weeks: u8, #[case] zoomed: u8) {
    assert_eq!(MonthWeeks::from_stored(weeks).zoom_out().weeks(), zoomed);
}
