//! Tests of the split of busy spans into Berlin days with wall-clock minutes, the clock changes included.

use super::*;

/// The spring-forward day of 2027: 02:00 (+01:00) becomes 03:00 (+02:00).
const SPRING: Date = date(2027, 3, 28);
/// The fall-back day of 2027: 03:00 (+02:00) becomes 02:00 (+01:00), so 02:00–03:00 happens twice.
const FALL: Date = date(2027, 10, 31);

/// The span between two RFC 3339 instants with their offsets.
fn span(from: &str, until: &str) -> TimeRange {
    TimeRange::new(from.parse().unwrap(), until.parse().unwrap()).unwrap()
}

#[rstest]
#[case::over_the_spring_gap_the_wall_times_stay(
    span("2027-03-28T01:30:00+01:00", "2027-03-28T03:30:00+02:00"),
    (90, 210),
)]
#[case::to_the_spring_gap_the_wall_time_of_the_end_stays(
    span("2027-03-28T01:30:00+01:00", "2027-03-28T03:00:00+02:00"),
    (90, 180),
)]
#[case::from_the_spring_gap(span("2027-03-28T03:00:00+02:00", "2027-03-28T03:30:00+02:00"), (180, 210))]
fn a_span_on_the_spring_forward_day_keeps_its_wall_times(#[case] busy_span: TimeRange, #[case] minutes: (u16, u16)) {
    assert_eq!(
        busy_days(&[busy_span], SPRING, SPRING),
        BTreeMap::from([(SPRING, vec![busy(minutes.0, minutes.1)])])
    );
}

#[rstest]
#[case::over_the_change_from_the_first_reading_into_an_earlier_wall_time_of_the_second(
    span("2027-10-31T02:30:00+02:00", "2027-10-31T02:15:00+01:00"),
    (120, 180),
)]
#[case::over_the_change_from_before_the_repeated_hour(
    span("2027-10-31T01:30:00+02:00", "2027-10-31T02:30:00+01:00"),
    (90, 180),
)]
#[case::over_the_change_into_after_the_repeated_hour(
    span("2027-10-31T02:30:00+02:00", "2027-10-31T03:30:00+01:00"),
    (120, 210),
)]
#[case::up_to_the_change(span("2027-10-31T01:30:00+02:00", "2027-10-31T02:00:00+01:00"), (90, 180))]
#[case::from_the_change(span("2027-10-31T02:00:00+01:00", "2027-10-31T02:30:00+01:00"), (120, 150))]
#[case::within_the_first_reading(span("2027-10-31T02:10:00+02:00", "2027-10-31T02:40:00+02:00"), (130, 160))]
#[case::within_the_second_reading(span("2027-10-31T02:10:00+01:00", "2027-10-31T02:40:00+01:00"), (130, 160))]
#[case::from_within_the_repeated_hour_up_to_the_change(
    span("2027-10-31T02:30:00+02:00", "2027-10-31T02:00:00+01:00"),
    (150, 180),
)]
fn a_span_over_the_repeated_hour_is_written_as_the_hull_of_its_wall_times(
    #[case] busy_span: TimeRange,
    #[case] minutes: (u16, u16),
) {
    assert_eq!(
        busy_days(&[busy_span], FALL, FALL),
        BTreeMap::from([(FALL, vec![busy(minutes.0, minutes.1)])])
    );
}

#[rstest]
#[case::over_several_whole_days(
    vec![span("2026-06-01T12:00:00+02:00", "2026-06-04T06:00:00+02:00")],
    (DAY, date(2026, 6, 4)),
    vec![
        (DAY, vec![busy(720, 1440)]),
        (NEXT_DAY, vec![busy(0, 1440)]),
        (date(2026, 6, 3), vec![busy(0, 1440)]),
        (date(2026, 6, 4), vec![busy(0, 360)]),
    ],
)]
#[case::cut_to_the_days_asked_for(
    vec![span("2026-06-01T12:00:00+02:00", "2026-06-04T06:00:00+02:00")],
    (NEXT_DAY, NEXT_DAY),
    vec![(NEXT_DAY, vec![busy(0, 1440)])],
)]
#[case::a_day_without_anything_busy_is_left_out(
    vec![on(DAY, "10:00", "11:00"), on(date(2026, 6, 3), "10:00", "11:00")],
    (DAY, date(2026, 6, 3)),
    vec![(DAY, vec![busy(600, 660)]), (date(2026, 6, 3), vec![busy(600, 660)])],
)]
#[case::several_spans_of_a_day_stay_apart(
    vec![on(DAY, "10:00", "11:00"), on(DAY, "11:30", "12:00")],
    (DAY, DAY),
    vec![(DAY, vec![busy(600, 660), busy(690, 720)])],
)]
#[case::to_midnight_of_the_fall_back_day_is_24_00(
    vec![span("2027-10-31T22:00:00+01:00", "2027-11-01T02:00:00+01:00")],
    (FALL, date(2027, 11, 1)),
    vec![(FALL, vec![busy(1320, 1440)]), (date(2027, 11, 1), vec![busy(0, 120)])],
)]
#[case::the_repeated_hour_makes_touching_parts_join(
    vec![
        span("2027-10-31T01:00:00+02:00", "2027-10-31T02:30:00+02:00"),
        span("2027-10-31T02:30:00+01:00", "2027-10-31T03:00:00+01:00"),
    ],
    (FALL, FALL),
    vec![(FALL, vec![busy(60, 180)])],
)]
#[case::the_repeated_hour_makes_overlapping_parts_join(
    vec![
        span("2027-10-31T01:00:00+02:00", "2027-10-31T02:30:00+02:00"),
        span("2027-10-31T02:10:00+01:00", "2027-10-31T02:40:00+01:00"),
    ],
    (FALL, FALL),
    vec![(FALL, vec![busy(60, 160)])],
)]
#[case::the_repeated_hour_puts_a_later_span_first(
    vec![
        span("2027-10-31T02:40:00+02:00", "2027-10-31T02:50:00+02:00"),
        span("2027-10-31T02:10:00+01:00", "2027-10-31T02:20:00+01:00"),
    ],
    (FALL, FALL),
    vec![(FALL, vec![busy(130, 140), busy(160, 170)])],
)]
#[case::a_part_minute_counts_as_busy(
    vec![span("2026-06-01T10:00:30+02:00", "2026-06-01T10:00:45+02:00")],
    (DAY, DAY),
    vec![(DAY, vec![busy(600, 601)])],
)]
#[case::the_repeated_hour_puts_a_later_span_inside_an_earlier_one(
    vec![
        span("2027-10-31T01:00:00+02:00", "2027-10-31T02:50:00+02:00"),
        span("2027-10-31T02:10:00+01:00", "2027-10-31T02:20:00+01:00"),
    ],
    (FALL, FALL),
    vec![(FALL, vec![busy(60, 170)])],
)]
fn busy_days_are_the_spans_in_wall_minutes_per_day(
    #[case] spans: Vec<TimeRange>,
    #[case] days: (Date, Date),
    #[case] expected: Vec<(Date, Vec<DayBusy>)>,
) {
    assert_eq!(busy_days(&spans, days.0, days.1), expected.into_iter().collect());
}
