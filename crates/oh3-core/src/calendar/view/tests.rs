//! Tests of the calendar's modes, navigation and visible days.

use jiff::Timestamp;
use jiff::civil::{Date, date};
use rstest::rstest;

use super::*;

#[rstest]
#[case::day(CalendarMode::Day, "day")]
#[case::week(CalendarMode::Week, "week")]
#[case::month(CalendarMode::Month, "month")]
fn modes_are_stored_by_key(#[case] mode: CalendarMode, #[case] key: &str) {
    assert_eq!((mode.key(), CalendarMode::from_key(key)), (key, Some(mode)));
}

#[rstest]
#[case::capitalised("Week")]
#[case::empty("")]
#[case::unknown("year")]
fn other_texts_are_no_mode_key(#[case] key: &str) {
    assert_eq!(CalendarMode::from_key(key), None);
}

#[test]
fn the_default_mode_is_week() {
    assert_eq!(CalendarMode::default(), CalendarMode::Week);
}

#[test]
fn a_new_view_shows_today() {
    let view = CalendarView::new(CalendarMode::Month, date(2026, 12, 13));

    assert_eq!(
        view,
        CalendarView {
            mode: CalendarMode::Month,
            anchor: date(2026, 12, 13)
        }
    );
}

#[rstest]
#[case::day(CalendarMode::Day, date(2026, 12, 31), date(2027, 1, 1), date(2026, 12, 30))]
#[case::day_to_leap_day(CalendarMode::Day, date(2028, 2, 28), date(2028, 2, 29), date(2028, 2, 27))]
#[case::week(CalendarMode::Week, date(2026, 12, 30), date(2027, 1, 6), date(2026, 12, 23))]
#[case::month(CalendarMode::Month, date(2026, 12, 15), date(2027, 1, 15), date(2026, 11, 15))]
// The anchor's day is clamped to the shorter month.
#[case::month_from_the_31st(CalendarMode::Month, date(2026, 1, 31), date(2026, 2, 28), date(2025, 12, 31))]
#[case::month_into_a_leap_february(CalendarMode::Month, date(2028, 1, 31), date(2028, 2, 29), date(2027, 12, 31))]
#[case::month_back_into_february(CalendarMode::Month, date(2026, 3, 31), date(2026, 4, 30), date(2026, 2, 28))]
fn next_and_prev_move_by_the_mode(
    #[case] mode: CalendarMode,
    #[case] anchor: Date,
    #[case] next: Date,
    #[case] prev: Date,
) {
    let (mut forward, mut back) = (CalendarView::new(mode, anchor), CalendarView::new(mode, anchor));

    forward.next();
    back.prev();

    assert_eq!((forward.anchor, back.anchor), (next, prev));
}

#[rstest]
#[case::day_after_the_last(CalendarMode::Day, Date::MAX, true)]
#[case::day_before_the_first(CalendarMode::Day, Date::MIN, false)]
#[case::week_after_the_last(CalendarMode::Week, date(9999, 12, 28), true)]
#[case::month_after_the_last(CalendarMode::Month, date(9999, 12, 15), true)]
#[case::month_before_the_first(CalendarMode::Month, date(-9999, 1, 15), false)]
fn moving_past_the_ends_of_time_stays(#[case] mode: CalendarMode, #[case] anchor: Date, #[case] forward: bool) {
    let mut view = CalendarView::new(mode, anchor);

    if forward {
        view.next();
    } else {
        view.prev();
    }

    assert_eq!(view.anchor, anchor);
}

#[test]
fn go_to_shows_the_date_in_the_same_mode() {
    let mut view = CalendarView::new(CalendarMode::Day, date(2026, 12, 13));

    view.go_to(date(2027, 3, 1));

    assert_eq!(
        view,
        CalendarView {
            mode: CalendarMode::Day,
            anchor: date(2027, 3, 1)
        }
    );
}

#[test]
fn today_shows_today_in_the_same_mode() {
    let mut view = CalendarView::new(CalendarMode::Month, date(2027, 3, 1));

    view.today(date(2026, 12, 13));

    assert_eq!(
        view,
        CalendarView {
            mode: CalendarMode::Month,
            anchor: date(2026, 12, 13)
        }
    );
}

#[test]
fn set_mode_keeps_the_anchor() {
    let mut view = CalendarView::new(CalendarMode::Week, date(2026, 12, 13));

    view.set_mode(CalendarMode::Day);

    assert_eq!(
        view,
        CalendarView {
            mode: CalendarMode::Day,
            anchor: date(2026, 12, 13)
        }
    );
}

#[rstest]
#[case::day(CalendarMode::Day, date(2026, 12, 13), date(2026, 12, 13), 1)]
#[case::week_from_sunday(CalendarMode::Week, date(2026, 12, 13), date(2026, 12, 7), 7)]
#[case::week_from_monday(CalendarMode::Week, date(2026, 12, 7), date(2026, 12, 7), 7)]
#[case::week_over_new_year(CalendarMode::Week, date(2027, 1, 1), date(2026, 12, 28), 7)]
#[case::month_december_2026(CalendarMode::Month, date(2026, 12, 13), date(2026, 11, 30), 42)]
#[case::month_february_2027_starts_on_monday(CalendarMode::Month, date(2027, 2, 20), date(2027, 2, 1), 42)]
#[case::month_leap_february(CalendarMode::Month, date(2028, 2, 29), date(2028, 1, 31), 42)]
// 9999-12-31 is a Friday and the last date: the week stops there.
#[case::last_week_of_time(CalendarMode::Week, date(9999, 12, 31), date(9999, 12, 27), 5)]
fn the_days_on_screen_follow_each_other_from_the_first(
    #[case] mode: CalendarMode,
    #[case] anchor: Date,
    #[case] first: Date,
    #[case] count: usize,
) {
    let expected: Vec<Date> = first.series(jiff::Span::new().days(1)).take(count).collect();

    assert_eq!(CalendarView::new(mode, anchor).days(), expected);
}

fn ts(second: i64) -> Timestamp {
    Timestamp::from_second(second).unwrap()
}

// Seconds measured with Python's zoneinfo.
#[rstest]
#[case::spring_forward_day(CalendarMode::Day, date(2026, 3, 29), 1_774_738_800, 1_774_821_600)]
#[case::spring_forward_week(CalendarMode::Week, date(2026, 3, 29), 1_774_220_400, 1_774_821_600)]
#[case::december_2026(CalendarMode::Month, date(2026, 12, 13), 1_795_993_200, 1_799_622_000)]
fn the_range_runs_from_the_first_days_midnight_to_the_midnight_after_the_last(
    #[case] mode: CalendarMode,
    #[case] anchor: Date,
    #[case] start: i64,
    #[case] end: i64,
) {
    let range = CalendarView::new(mode, anchor).range();

    assert_eq!((range.start(), range.end()), (ts(start), ts(end)));
}

#[rstest]
#[case::week(CalendarMode::Week, date(2027, 1, 1), (2027, 1))]
#[case::month_shows_other_month_days(CalendarMode::Month, date(2026, 12, 13), (2026, 12))]
fn month_is_the_anchors_month(#[case] mode: CalendarMode, #[case] anchor: Date, #[case] month: (i16, i8)) {
    assert_eq!(CalendarView::new(mode, anchor).month(), month);
}

// Measured with jiff in the P0 spike: the last days of 2026 and the first of 2027 are in 2026's week 53.
#[rstest]
#[case::end_of_2020(date(2020, 12, 31), (2020, 53))]
#[case::sunday_in_2021_still_2020(date(2021, 1, 3), (2020, 53))]
#[case::monday_starts_2021(date(2021, 1, 4), (2021, 1))]
#[case::end_of_2026(date(2026, 12, 31), (2026, 53))]
#[case::new_year_2027_still_2026(date(2027, 1, 1), (2026, 53))]
#[case::mid_december(date(2026, 12, 13), (2026, 50))]
#[case::leap_day(date(2028, 2, 29), (2028, 9))]
fn iso_weeks_start_on_monday_and_belong_to_their_thursdays_year(#[case] day: Date, #[case] week: (i16, i8)) {
    assert_eq!(iso_week(day), week);
}
