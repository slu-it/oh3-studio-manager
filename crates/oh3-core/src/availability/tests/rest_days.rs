//! Tests of the rest days' part of the website's days (ADR 0028, "The JSON" and "Worked cases").

use jiff::civil::Weekday;

use super::*;
use crate::{DayBusy, RestDays, close_rest_days, item_days};

/// [`DAY`], 2026-06-01, is a Monday.
const MONDAY: Date = DAY;
const TUESDAY: Date = NEXT_DAY;
const SUNDAY: Date = date(2026, 5, 31);
const SATURDAY: Date = date(2026, 5, 30);
/// The days the clock changes in 2027, both Sundays.
const SPRING: Date = date(2027, 3, 28);
const FALL: Date = date(2027, 10, 31);

fn set(days: &[Weekday]) -> RestDays {
    days.iter().fold(RestDays::NONE, |rest, &day| rest.with(day, true))
}

fn busy(from: u16, until: u16) -> DayBusy {
    DayBusy { from, until }
}

const FULL: DayBusy = DayBusy { from: 0, until: 1440 };

/// The days of studio 1's items for `entries` from `first` to `last` with one person and a 30 minute break, the rest
/// days `rest` closed.
fn closed(entries: &[CalendarEntry], rest: RestDays, first: Date, last: Date) -> BTreeMap<Date, Vec<DayBusy>> {
    let rows = availability(entries, &HashMap::new(), &types(), &[studio(1)], people(1), first, last);
    let mut days = item_days(&rows[0].1, first, last);
    close_rest_days(&mut days, rest, first, last);
    days
}

/// The bound entry 23:00 to 23:45 on `day`.
fn late(day: Date) -> CalendarEntry {
    entry(1, 1, Some(BINDS), on(day, "23:00", "23:45"))
}

#[test]
fn a_bound_entry_on_sunday_evening_keeps_its_break_and_monday_is_only_the_full_day() {
    let days = closed(&[late(SUNDAY)], set(&[Weekday::Monday]), SUNDAY, MONDAY);

    // The entry's own item and the "nobody free" one, as on any other day.
    assert_eq!(
        days,
        BTreeMap::from([(SUNDAY, vec![busy(1350, 1440); 2]), (MONDAY, vec![FULL])])
    );
}

#[test]
fn a_bound_entry_on_monday_evening_leaves_tuesdays_break() {
    let days = closed(&[late(MONDAY)], set(&[Weekday::Monday]), MONDAY, TUESDAY);

    assert_eq!(
        days,
        BTreeMap::from([(MONDAY, vec![FULL]), (TUESDAY, vec![busy(0, 15); 2])])
    );
}

#[rstest]
#[case::today_is_a_rest_day(set(&[Weekday::Monday]), MONDAY, TUESDAY, &[MONDAY])]
#[case::the_last_day(set(&[Weekday::Tuesday]), MONDAY, TUESDAY, &[TUESDAY])]
#[case::sunday_and_monday_are_two_days(set(&[Weekday::Sunday, Weekday::Monday]), SATURDAY, TUESDAY, &[SUNDAY, MONDAY])]
#[case::none(RestDays::NONE, SATURDAY, TUESDAY, &[])]
#[case::all_seven(set(&Weekday::Monday.cycle_forward().take(7).collect::<Vec<_>>()), SATURDAY, TUESDAY, &[SATURDAY, SUNDAY, MONDAY, TUESDAY])]
#[case::the_spring_change(set(&[Weekday::Sunday]), SPRING, SPRING, &[SPRING])]
#[case::the_fall_change(set(&[Weekday::Sunday]), FALL, FALL, &[FALL])]
#[case::a_range_that_ends_before_it_starts(set(&[Weekday::Monday]), MONDAY, SUNDAY, &[])]
fn the_rest_days_of_the_range_get_one_full_part(
    #[case] rest: RestDays,
    #[case] first: Date,
    #[case] last: Date,
    #[case] expected: &[Date],
) {
    let mut days = BTreeMap::new();

    close_rest_days(&mut days, rest, first, last);

    let expected: BTreeMap<Date, Vec<DayBusy>> = expected.iter().map(|&day| (day, vec![FULL])).collect();
    assert_eq!(days, expected);
}

#[test]
fn the_other_days_keep_what_they_held() {
    let mut days = BTreeMap::from([
        (SUNDAY, vec![busy(60, 120)]),
        (MONDAY, vec![busy(60, 120), busy(600, 660)]),
    ]);

    close_rest_days(&mut days, set(&[Weekday::Monday]), SUNDAY, TUESDAY);

    assert_eq!(
        days,
        BTreeMap::from([(SUNDAY, vec![busy(60, 120)]), (MONDAY, vec![FULL])])
    );
}
