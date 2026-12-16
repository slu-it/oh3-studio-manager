//! Tests of overlap lanes and of clipping a booking to one day.

use jiff::Timestamp;
use jiff::civil::{Date, date};
use rstest::rstest;

use super::*;

#[rstest]
#[case::none(&[], &[])]
#[case::single(&[(1, 60, 120)], &[(1, 0, 1)])]
#[case::two_overlapping(&[(1, 60, 120), (2, 90, 150)], &[(1, 0, 2), (2, 1, 2)])]
#[case::touching_share_a_lane(&[(1, 60, 120), (2, 120, 180)], &[(1, 0, 1), (2, 0, 1)])]
// A overlaps B, B overlaps C, A and C do not: one cluster of two lanes, C reuses A's lane.
#[case::chain(&[(1, 60, 120), (2, 100, 200), (3, 150, 250)], &[(1, 0, 2), (2, 1, 2), (3, 0, 2)])]
#[case::three_way(&[(1, 60, 180), (2, 90, 200), (3, 100, 150)], &[(1, 0, 3), (2, 1, 3), (3, 2, 3)])]
#[case::identical_in_input_order(&[(1, 60, 120), (2, 60, 120)], &[(1, 0, 2), (2, 1, 2)])]
#[case::earlier_start_goes_left(&[(1, 90, 120), (2, 60, 200)], &[(1, 1, 2), (2, 0, 2)])]
#[case::longer_goes_left_on_the_same_start(&[(1, 60, 90), (2, 60, 200)], &[(1, 1, 2), (2, 0, 2)])]
#[case::clusters_count_their_own_lanes(
    &[(1, 60, 120), (2, 90, 150), (3, 200, 260)],
    &[(1, 0, 2), (2, 1, 2), (3, 0, 1)]
)]
#[case::after_a_wide_cluster(
    &[(1, 60, 120), (2, 60, 120), (3, 60, 120), (4, 130, 140)],
    &[(1, 0, 3), (2, 1, 3), (3, 2, 3), (4, 0, 1)]
)]
// A zero-length item counts as one minute.
#[case::zero_length_overlaps_its_minute(&[(1, 60, 60), (2, 60, 120)], &[(1, 1, 2), (2, 0, 2)])]
#[case::two_zero_length_at_one_minute(&[(1, 60, 60), (2, 60, 60)], &[(1, 0, 2), (2, 1, 2)])]
#[case::zero_length_touching(&[(1, 60, 60), (2, 61, 120)], &[(1, 0, 1), (2, 0, 1)])]
fn overlapping_items_get_side_by_side_lanes(#[case] items: &[(u8, u16, u16)], #[case] expected: &[(u8, usize, usize)]) {
    let placed: Vec<(u8, usize, usize)> = lanes(items).iter().map(|p| (p.key, p.lane, p.lanes)).collect();

    assert_eq!(placed, expected);
}

fn range(start: i64, end: i64) -> TimeRange {
    TimeRange::new(
        Timestamp::from_second(start).unwrap(),
        Timestamp::from_second(end).unwrap(),
    )
    .unwrap()
}

// Seconds measured with Python's zoneinfo.
const JUNE_1: i64 = 1_780_264_800; // 2026-06-01 00:00+02:00
const JUNE_2: i64 = 1_780_351_200; // 2026-06-02 00:00+02:00
const MARCH_29: i64 = 1_774_738_800; // 2026-03-29 00:00+01:00, spring forward
const OCTOBER_25: i64 = 1_792_879_200; // 2026-10-25 00:00+02:00, fall back
const OCTOBER_26: i64 = 1_792_969_200; // 2026-10-26 00:00+01:00
const H: i64 = 3600;

#[rstest]
#[case::inside(range(JUNE_1 + 10 * H, JUNE_1 + 12 * H), date(2026, 6, 1), Some((600, 720)))]
#[case::the_day_before(range(JUNE_1 - 3 * H, JUNE_1 - 2 * H), date(2026, 6, 1), None)]
#[case::the_day_after(range(JUNE_2 + H, JUNE_2 + 2 * H), date(2026, 6, 1), None)]
#[case::ending_at_the_days_start(range(JUNE_1 - 2 * H, JUNE_1), date(2026, 6, 1), None)]
#[case::starting_at_the_days_end(range(JUNE_2, JUNE_2 + H), date(2026, 6, 1), None)]
#[case::ending_at_midnight(range(JUNE_1 + 22 * H, JUNE_2), date(2026, 6, 1), Some((1320, 1440)))]
#[case::from_the_day_before(range(JUNE_1 - 2 * H, JUNE_1 + 2 * H), date(2026, 6, 1), Some((0, 120)))]
#[case::into_the_day_after(range(JUNE_1 + 23 * H, JUNE_2 + H), date(2026, 6, 1), Some((1380, 1440)))]
#[case::over_the_whole_day(range(JUNE_1 - H, JUNE_2 + H), date(2026, 6, 1), Some((0, 1440)))]
#[case::starting_on_the_minute(range(JUNE_1 + 10 * H + 59, JUNE_1 + 11 * H), date(2026, 6, 1), Some((600, 660)))]
// 01:00 to 04:00 on the wall clock is two hours of real time.
#[case::over_the_spring_gap(range(MARCH_29 + H, MARCH_29 + 3 * H), date(2026, 3, 29), Some((60, 240)))]
// The second 02:15 to 02:45 draws where the wall clock shows it.
#[case::in_the_repeated_hour(
    range(OCTOBER_25 + 3 * H + 15 * 60, OCTOBER_25 + 3 * H + 45 * 60),
    date(2026, 10, 25),
    Some((135, 165))
)]
// 02:45+02:00 to 02:15+01:00 is half an hour of real time but ends earlier on the wall clock: zero length at its start.
#[case::ending_earlier_on_the_wall_clock(
    range(OCTOBER_25 + 2 * H + 45 * 60, OCTOBER_25 + 3 * H + 15 * 60),
    date(2026, 10, 25),
    Some((165, 165))
)]
#[case::the_whole_fall_back_day(range(OCTOBER_25, OCTOBER_26), date(2026, 10, 25), Some((0, 1440)))]
fn bookings_clip_to_the_wall_clock_minutes_of_a_day(
    #[case] time: TimeRange,
    #[case] day: Date,
    #[case] minutes: Option<(u16, u16)>,
) {
    assert_eq!(clip_to_day(&time, day), minutes);
    assert_eq!(clip_to_range(&time, &day_range(day)), minutes);
}
