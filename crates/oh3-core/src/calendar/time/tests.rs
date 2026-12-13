//! Tests of Berlin wall-clock time: the zone, quarters, ranges, and the conversions between them.

use jiff::Timestamp;
use jiff::civil::{Date, date};
use rstest::rstest;

use super::*;

fn ts(second: i64) -> Timestamp {
    Timestamp::from_second(second).unwrap()
}

fn q(n: u8) -> Quarter {
    Quarter::new(n).unwrap()
}

// Timestamps below were measured with Python's zoneinfo (the OS tzdb) and the P0 jiff spike.
const SPRING_FORWARD_MIDNIGHT: i64 = 1_774_738_800; // 2026-03-29 00:00+01:00
const SPRING_FORWARD_NEXT_MIDNIGHT: i64 = 1_774_821_600; // 2026-03-30 00:00+02:00
const FALL_BACK_MIDNIGHT: i64 = 1_792_879_200; // 2026-10-25 00:00+02:00
const FALL_BACK_NEXT_MIDNIGHT: i64 = 1_792_969_200; // 2026-10-26 00:00+01:00

#[test]
fn berlin_is_the_bundled_berlin_zone() {
    assert_eq!(berlin().iana_name(), Some("Europe/Berlin"));
}

#[rstest]
#[case::midnight(0)]
#[case::last_start(95)]
#[case::end_of_day(96)]
fn quarters_0_to_96_exist(#[case] n: u8) {
    assert_eq!(Quarter::new(n).map(Quarter::index), Some(n));
}

#[rstest]
#[case::after_end_of_day(97)]
#[case::max(255)]
fn quarters_after_96_do_not_exist(#[case] n: u8) {
    assert_eq!(Quarter::new(n), None);
}

#[rstest]
#[case::midnight(0, 0, Some(0))]
#[case::quarter_past_nine(9, 15, Some(37))]
#[case::last_start(23, 45, Some(95))]
#[case::end_of_day(24, 0, Some(96))]
#[case::after_end_of_day(24, 15, None)]
#[case::off_grid_minute(9, 10, None)]
#[case::minute_60(9, 60, None)]
#[case::hour_25(25, 0, None)]
// 64 * 4 overflows a u8.
#[case::hour_64(64, 0, None)]
fn quarters_come_from_hour_and_minute_on_the_grid(#[case] hour: u8, #[case] minute: u8, #[case] n: Option<u8>) {
    assert_eq!(Quarter::from_hm(hour, minute).map(Quarter::index), n);
}

#[rstest]
#[case::midnight(0, 0, 0, 0)]
#[case::quarter_past_nine(37, 9, 15, 555)]
#[case::last_start(95, 23, 45, 1425)]
#[case::end_of_day(96, 24, 0, 1440)]
fn quarters_tell_their_hour_minute_and_minutes(
    #[case] n: u8,
    #[case] hour: u8,
    #[case] minute: u8,
    #[case] minutes: u16,
) {
    assert_eq!((q(n).hour(), q(n).minute(), q(n).minutes()), (hour, minute, minutes));
}

#[rstest]
#[case::midnight(0, "00:00")]
#[case::quarter_past_nine(37, "09:15")]
#[case::last_start(95, "23:45")]
#[case::end_of_day(96, "24:00")]
fn quarters_read_as_hh_mm(#[case] n: u8, #[case] text: &str) {
    assert_eq!(q(n).to_string(), text);
}

#[test]
fn starts_are_00_00_to_23_45() {
    let starts: Vec<u8> = Quarter::all_starts().map(Quarter::index).collect();

    assert_eq!(starts, (0..=95).collect::<Vec<u8>>());
}

#[test]
fn ends_are_00_15_to_24_00() {
    let ends: Vec<u8> = Quarter::all_ends().map(Quarter::index).collect();

    assert_eq!(ends, (1..=96).collect::<Vec<u8>>());
}

#[rstest]
#[case::end_after_start(10, 11, true)]
#[case::end_at_start(10, 10, false)]
#[case::end_before_start(10, 9, false)]
fn ranges_need_their_end_after_their_start(#[case] start: i64, #[case] end: i64, #[case] made: bool) {
    let range = TimeRange::new(ts(start), ts(end));

    assert_eq!(
        range.map(|r| (r.start(), r.end())),
        made.then_some((ts(start), ts(end)))
    );
}

fn range(start: i64, end: i64) -> TimeRange {
    TimeRange::new(ts(start), ts(end)).unwrap()
}

#[rstest]
#[case::overlapping((0, 10), (5, 15), true)]
#[case::inside((0, 10), (2, 3), true)]
#[case::identical((0, 10), (0, 10), true)]
#[case::same_start((0, 10), (0, 20), true)]
#[case::same_end((0, 10), (5, 10), true)]
#[case::touching_after((0, 10), (10, 20), false)]
#[case::touching_before((10, 20), (0, 10), false)]
#[case::apart((0, 10), (11, 20), false)]
fn ranges_overlap_when_they_share_an_instant(#[case] a: (i64, i64), #[case] b: (i64, i64), #[case] overlap: bool) {
    let (a, b) = (range(a.0, a.1), range(b.0, b.1));

    assert_eq!((a.overlaps(&b), b.overlaps(&a)), (overlap, overlap));
}

#[rstest]
#[case::before(9, false)]
#[case::start(10, true)]
#[case::inside(15, true)]
#[case::last_second(19, true)]
#[case::end(20, false)]
fn ranges_contain_their_start_but_not_their_end(#[case] second: i64, #[case] contained: bool) {
    assert_eq!(range(10, 20).contains(ts(second)), contained);
}

#[rstest]
#[case::summer_day(date(2026, 6, 1), 1_780_264_800, 1_780_351_200)]
#[case::spring_forward_23_hours(date(2026, 3, 29), SPRING_FORWARD_MIDNIGHT, SPRING_FORWARD_NEXT_MIDNIGHT)]
#[case::fall_back_25_hours(date(2026, 10, 25), FALL_BACK_MIDNIGHT, FALL_BACK_NEXT_MIDNIGHT)]
fn a_day_runs_from_berlin_midnight_to_berlin_midnight(#[case] day: Date, #[case] start: i64, #[case] end: i64) {
    assert_eq!(day_range(day), range(start, end));
}

#[rstest]
#[case::summer_morning(date(2026, 6, 1), 40, 1_780_300_800)]
#[case::midnight(date(2026, 3, 29), 0, SPRING_FORWARD_MIDNIGHT)]
// 02:30 does not exist on the spring-forward day: the later reading, 03:30+02:00.
#[case::gap_is_later(date(2026, 3, 29), 10, 1_774_747_800)]
// 02:30 happens twice on the fall-back day: the earlier one, 02:30+02:00.
#[case::fold_is_earlier(date(2026, 10, 25), 10, 1_792_888_200)]
#[case::end_of_spring_forward_day(date(2026, 3, 29), 96, SPRING_FORWARD_NEXT_MIDNIGHT)]
#[case::end_of_fall_back_day(date(2026, 10, 25), 96, FALL_BACK_NEXT_MIDNIGHT)]
fn quarters_are_berlin_wall_clock_times(#[case] day: Date, #[case] n: u8, #[case] second: i64) {
    assert_eq!(at(day, q(n)), ts(second));
}

#[rstest]
#[case::summer_morning(1_780_300_800, date(2026, 6, 1), 600)]
#[case::seconds_are_dropped(1_780_300_800 + 59, date(2026, 6, 1), 600)]
#[case::after_the_gap(1_774_747_800, date(2026, 3, 29), 210)]
#[case::next_midnight(SPRING_FORWARD_NEXT_MIDNIGHT, date(2026, 3, 30), 0)]
// Both 02:30 of the fall-back day show the same wall clock.
#[case::first_02_30(1_792_888_200, date(2026, 10, 25), 150)]
#[case::second_02_30(1_792_888_200 + 3600, date(2026, 10, 25), 150)]
fn instants_read_as_berlin_date_and_minutes(#[case] second: i64, #[case] day: Date, #[case] minutes: u16) {
    assert_eq!(local(ts(second)), (day, minutes));
}

#[rstest]
#[case::midnight(0.0, 0)]
#[case::just_under_half(7.4, 0)]
#[case::half_rounds_up(7.5, 1)]
#[case::past_a_quarter(22.4, 1)]
#[case::just_before_the_end(1432.0, 95)]
#[case::end_of_day(1440.0, 96)]
#[case::after_the_end(2000.0, 96)]
#[case::infinity(f32::INFINITY, 96)]
#[case::negative(-30.0, 0)]
#[case::not_a_number(f32::NAN, 0)]
fn snap_rounds_to_the_nearest_quarter(#[case] minutes: f32, #[case] n: u8) {
    assert_eq!(snap(minutes), q(n));
}

#[rstest]
#[case::midnight(0.0, 0)]
#[case::just_before_a_quarter(14.9, 0)]
#[case::on_a_quarter(15.0, 1)]
#[case::last_minute(1439.0, 95)]
#[case::end_of_day(1440.0, 96)]
#[case::after_the_end(5000.0, 96)]
#[case::negative(-1.0, 0)]
#[case::not_a_number(f32::NAN, 0)]
fn floor_quarter_rounds_down(#[case] minutes: f32, #[case] n: u8) {
    assert_eq!(floor_quarter(minutes), q(n));
}

// jiff's instants end shortly before the civil dates do: Berlin midnight of the first two and the last day has no
// instant. Those ends saturate, so the outermost days are empty ranges and nothing panics.
#[rstest]
#[case::first_day(date(-9999, 1, 1), Timestamp::MIN, Timestamp::MIN)]
#[case::second_day(date(-9999, 1, 2), Timestamp::MIN, "-009999-01-02T23:06:32Z".parse().unwrap())]
#[case::second_last_day(date(9999, 12, 30), "9999-12-29T23:00:00Z".parse().unwrap(), Timestamp::MAX)]
#[case::last_day(date(9999, 12, 31), Timestamp::MAX, Timestamp::MAX)]
fn days_at_the_ends_of_time_saturate(#[case] day: Date, #[case] start: Timestamp, #[case] end: Timestamp) {
    let range = day_range(day);

    assert_eq!((range.start(), range.end()), (start, end));
}
