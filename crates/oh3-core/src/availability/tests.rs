//! Tests of the public availability rule (ADR 0026): the examples of "The rule" and of the amendment "entries, lanes
//! and colours" as items, the range and the cut.

use std::collections::BTreeMap;

use jiff::civil::{Date, date};
use jiff::{SignedDuration, Timestamp};
use rstest::rstest;
use uuid::Uuid;

use super::*;
use crate::{
    BreakLength, EntryDetails, EntryId, EntryLink, EntryTypeId, PeopleWorking, Quarter, StaffingRole, TypeName,
    TypePattern, at,
};

mod days;
mod rest_days;
mod studio_entries;

const DAY: Date = date(2026, 6, 1);
const NEXT_DAY: Date = date(2026, 6, 2);

/// The type of the entries that bind a person.
const BINDS: u128 = 1;
/// The type of the entries that need somebody free.
const NEEDS_FREE: u128 = 2;
/// The type of the entries that only mark time.
const MARKER: u128 = 3;
/// A type not in [`types()`].
const UNKNOWN: u128 = 9;

/// Berlin midnight of `day` plus the minutes of `hm` ("HH:MM", any minute, "24:00" too): the wall time `hm` only on
/// days without a clock change.
fn wall(day: Date, hm: &str) -> Timestamp {
    let (hour, minute) = hm.split_once(':').unwrap();
    let minutes: i64 = hour.parse::<i64>().unwrap() * 60 + minute.parse::<i64>().unwrap();
    at(day, Quarter::new(0).unwrap())
        .checked_add(SignedDuration::from_mins(minutes))
        .unwrap()
}

/// `from` to `until` on `day`.
fn on(day: Date, from: &str, until: &str) -> TimeRange {
    TimeRange::new(wall(day, from), wall(day, until)).unwrap()
}

fn studio(n: u128) -> StudioId {
    StudioId(Uuid::from_u128(n))
}

fn booking(n: u128) -> BookingId {
    BookingId(Uuid::from_u128(n))
}

fn entry_type(n: u128, staffing: StaffingRole) -> EntryType {
    EntryType {
        id: EntryTypeId(Uuid::from_u128(n)),
        name: TypeName::parse("Typ").unwrap(),
        pattern: TypePattern::Plain,
        staffing,
    }
}

/// One type of each planning role: [`BINDS`], [`NEEDS_FREE`] and [`MARKER`].
fn types() -> Vec<EntryType> {
    vec![
        entry_type(BINDS, StaffingRole::Binds),
        entry_type(NEEDS_FREE, StaffingRole::NeedsFree),
        entry_type(MARKER, StaffingRole::Marker),
    ]
}

/// Standalone entry `n` of type `kind` in studio `place` over `time`.
fn entry(n: u128, place: u128, kind: Option<u128>, time: TimeRange) -> CalendarEntry {
    CalendarEntry {
        id: EntryId(Uuid::from_u128(n)),
        studio: studio(place),
        kind: kind.map(|k| EntryTypeId(Uuid::from_u128(k))),
        time,
        link: EntryLink::Standalone(None),
        details: EntryDetails::default(),
    }
}

/// Standalone bound entry `n` in studio `place`, from `start` to `end` on [`DAY`].
fn bound(n: u128, place: u128, start: &str, end: &str) -> CalendarEntry {
    entry(n, place, Some(BINDS), on(DAY, start, end))
}

/// `entry` as part of booking `n`.
fn of_booking(entry: CalendarEntry, n: u128) -> CalendarEntry {
    CalendarEntry {
        link: EntryLink::Booking(booking(n)),
        ..entry
    }
}

/// `n` people working and the break of 30 minutes the ADR's examples were written for.
fn people(n: u8) -> Planning {
    Planning {
        people: PeopleWorking::new(n).unwrap(),
        break_length: BreakLength::new(30).unwrap(),
        ..Planning::default()
    }
}

/// Studios 1 to 4: the examples use 1 to 3, the fourth never has entries and shows the blocks of every studio alone.
fn four_studios() -> Vec<StudioId> {
    (1..=4).map(studio).collect()
}

/// The items of [`DAY`] in `studios`, `entries` and their bookings' `statuses`, with `n` people working.
fn items_on_day(
    entries: &[CalendarEntry],
    statuses: &HashMap<BookingId, BookingStatus>,
    studios: &[StudioId],
    n: u8,
) -> Vec<(StudioId, Vec<TimeRange>)> {
    availability(entries, statuses, &types(), studios, people(n), DAY, DAY)
}

/// Studio `n` (counting from 1) with its items on [`DAY`], each a pair of wall times.
fn rows(items: &[&[(&str, &str)]]) -> Vec<(StudioId, Vec<TimeRange>)> {
    (1..)
        .zip(items)
        .map(|(n, items)| {
            (
                studio(n),
                items.iter().map(|&(from, until)| on(DAY, from, until)).collect(),
            )
        })
        .collect()
}

/// Entry `n` of a type that needs somebody free (bound to nobody) in studio `place`, from `start` to `end` on [`DAY`].
fn unbound(n: u128, place: u128, start: &str, end: &str) -> CalendarEntry {
    entry(n, place, Some(NEEDS_FREE), on(DAY, start, end))
}

#[rstest]
#[case::one_person_bound_gives_its_span_in_its_studio_and_a_nobody_free_item_in_every_studio(
    vec![bound(1, 1, "10:00", "12:00")],
    1,
    [
        &[("09:30", "12:30"), ("09:30", "12:30")][..],
        &[("09:30", "12:30")],
        &[("09:30", "12:30")],
        &[("09:30", "12:30")],
    ],
)]
#[case::two_people_whose_spans_only_touch_give_no_nobody_free_item(
    vec![bound(1, 1, "10:00", "12:00"), bound(2, 2, "13:00", "14:00")],
    2,
    [&[("09:30", "12:30")][..], &[("12:30", "14:30")], &[], &[]],
)]
#[case::two_people_whose_spans_overlap_give_a_nobody_free_item_there(
    vec![bound(1, 1, "10:00", "12:00"), bound(2, 2, "12:45", "14:00")],
    2,
    [
        &[("09:30", "12:30"), ("12:15", "12:30")][..],
        &[("12:15", "12:30"), ("12:15", "14:30")],
        &[("12:15", "12:30")],
        &[("12:15", "12:30")],
    ],
)]
#[case::two_people_bound_by_two_entries_ending_together_are_nobody_free_over_both(
    vec![bound(1, 1, "10:00", "12:00"), bound(2, 2, "10:00", "12:00")],
    2,
    [
        &[("09:30", "12:30"), ("09:30", "12:30")][..],
        &[("09:30", "12:30"), ("09:30", "12:30")],
        &[("09:30", "12:30")],
        &[("09:30", "12:30")],
    ],
)]
#[case::three_people_and_one_entry_into_two_are_nobody_free_where_all_three_spans_meet(
    vec![bound(1, 1, "10:00", "12:00"), bound(2, 2, "12:00", "13:00"), bound(3, 3, "12:00", "13:00")],
    3,
    [
        &[("09:30", "12:30"), ("11:30", "12:30")][..],
        &[("11:30", "12:30"), ("11:30", "13:30")],
        &[("11:30", "12:30"), ("11:30", "13:30")],
        &[("11:30", "12:30")],
    ],
)]
#[case::two_people_and_one_entry_into_two_are_nobody_free_where_two_spans_meet(
    vec![bound(1, 1, "10:00", "12:00"), bound(2, 2, "12:00", "13:00"), bound(3, 3, "12:00", "13:00")],
    2,
    [
        &[("09:30", "12:30"), ("11:30", "13:30")][..],
        &[("11:30", "13:30"), ("11:30", "13:30")],
        &[("11:30", "13:30"), ("11:30", "13:30")],
        &[("11:30", "13:30")],
    ],
)]
#[case::an_entry_that_needs_somebody_free_is_an_item_of_its_own_studio_over_its_own_time(
    vec![unbound(1, 1, "10:00", "12:00")],
    1,
    [&[("10:00", "12:00")][..], &[], &[], &[]],
)]
#[case::a_marker_entry_is_an_item_of_its_own_studio_over_its_own_time(
    vec![entry(1, 1, Some(MARKER), on(DAY, "10:00", "12:00"))],
    1,
    [&[("10:00", "12:00")][..], &[], &[], &[]],
)]
#[case::an_entry_without_a_type_is_an_item_of_its_own_studio_over_its_own_time(
    vec![entry(1, 1, None, on(DAY, "10:00", "12:00"))],
    1,
    [&[("10:00", "12:00")][..], &[], &[], &[]],
)]
#[case::an_entry_of_an_unknown_type_is_an_item_of_its_own_studio_over_its_own_time(
    vec![entry(1, 1, Some(UNKNOWN), on(DAY, "10:00", "12:00"))],
    1,
    [&[("10:00", "12:00")][..], &[], &[], &[]],
)]
#[case::an_entry_a_person_span_and_a_nobody_free_item_that_touch_stay_apart(
    vec![
        unbound(1, 1, "08:00", "09:30"),
        bound(2, 1, "10:00", "12:00"),
        bound(3, 2, "13:00", "13:30"),
        bound(4, 3, "13:00", "13:30"),
    ],
    2,
    [
        &[("08:00", "09:30"), ("09:30", "12:30"), ("12:30", "14:00")][..],
        &[("12:30", "14:00"), ("12:30", "14:00")],
        &[("12:30", "14:00"), ("12:30", "14:00")],
        &[("12:30", "14:00")],
    ],
)]
#[case::one_person_handed_over_within_a_booking_is_nobody_free_from_the_first_break_to_the_last(
    vec![of_booking(bound(1, 1, "10:00", "12:00"), 7), of_booking(bound(2, 2, "12:10", "13:00"), 7)],
    1,
    [
        &[("09:30", "12:10"), ("09:30", "13:30")][..],
        &[("09:30", "13:30"), ("12:10", "13:30")],
        &[("09:30", "13:30")],
        &[("09:30", "13:30")],
    ],
)]
#[case::two_people_and_a_hand_over_within_a_booking_need_no_break_before_the_second_entry(
    vec![of_booking(bound(1, 1, "10:00", "12:00"), 7), of_booking(bound(2, 2, "12:10", "13:00"), 7)],
    2,
    [&[("09:30", "12:10")][..], &[("12:10", "13:30")], &[], &[]],
)]
#[case::two_people_and_the_same_entries_of_two_bookings_need_both_breaks(
    vec![of_booking(bound(1, 1, "10:00", "12:00"), 7), of_booking(bound(2, 2, "12:10", "13:00"), 8)],
    2,
    [
        &[("09:30", "12:30"), ("11:40", "12:30")][..],
        &[("11:40", "12:30"), ("11:40", "13:30")],
        &[("11:40", "12:30")],
        &[("11:40", "12:30")],
    ],
)]
#[case::two_rentals_that_touch_stay_two_items(
    vec![unbound(1, 1, "10:00", "12:00"), unbound(2, 1, "12:00", "14:00")],
    1,
    [&[("10:00", "12:00"), ("12:00", "14:00")][..], &[], &[], &[]],
)]
#[case::two_entries_that_overlap_in_one_studio_stay_two_items(
    vec![unbound(1, 1, "10:00", "12:00"), unbound(2, 1, "11:00", "13:00")],
    1,
    [&[("10:00", "12:00"), ("11:00", "13:00")][..], &[], &[], &[]],
)]
#[case::items_are_sorted_by_start_then_end(
    vec![unbound(1, 1, "11:00", "12:00"), unbound(2, 1, "10:00", "13:00"), unbound(3, 1, "10:00", "12:00")],
    1,
    [&[("10:00", "12:00"), ("10:00", "13:00"), ("11:00", "12:00")][..], &[], &[], &[]],
)]
fn items_follow_the_rule(#[case] entries: Vec<CalendarEntry>, #[case] n: u8, #[case] expected: [&[(&str, &str)]; 4]) {
    assert_eq!(
        items_on_day(&entries, &HashMap::new(), &four_studios(), n),
        rows(&expected)
    );
}

/// An entry of booking 7 with `status` (none: the booking is not in the statuses) in studio 1 and a standalone one in
/// studio 2, both bound 10–12, two people working.
#[rstest]
#[case::a_requested_booking_gives_no_item_anywhere(Some(BookingStatus::Requested), false)]
#[case::a_cancelled_booking_gives_no_item_anywhere(Some(BookingStatus::Cancelled), false)]
#[case::a_confirmed_booking_gives_items(Some(BookingStatus::Confirmed), true)]
#[case::a_booking_being_edited_gives_items(Some(BookingStatus::Editing), true)]
#[case::a_done_booking_gives_items(Some(BookingStatus::Done), true)]
#[case::a_booking_without_a_status_gives_items(None, true)]
fn only_a_requested_or_cancelled_booking_s_entries_are_left_out(
    #[case] status: Option<BookingStatus>,
    #[case] counts: bool,
) {
    let entries = [
        of_booking(bound(1, 1, "10:00", "12:00"), 7),
        bound(2, 2, "10:00", "12:00"),
    ];
    let statuses: HashMap<BookingId, BookingStatus> = status.map(|status| (booking(7), status)).into_iter().collect();
    let both: &[(&str, &str)] = &[("09:30", "12:30"), ("09:30", "12:30")];
    let expected: [&[(&str, &str)]; 3] = if counts {
        [both, both, &[("09:30", "12:30")]]
    } else {
        [&[], &[("09:30", "12:30")], &[]]
    };

    let found = items_on_day(&entries, &statuses, &[studio(1), studio(2), studio(3)], 2);

    assert_eq!(found, rows(&expected));
}

#[test]
fn person_spans_that_only_touch_never_meet() {
    let spans = [
        (wall(DAY, "09:30"), wall(DAY, "12:30")),
        (wall(DAY, "12:30"), wall(DAY, "14:30")),
    ];

    assert_eq!(nobody_free(&spans, 2), Vec::new());
}

#[test]
fn every_listed_studio_gets_a_row_in_the_order_given_and_an_unlisted_one_still_binds_a_person() {
    let entries = [bound(1, 1, "10:00", "12:00"), bound(2, 5, "11:00", "12:00")];

    let found = items_on_day(&entries, &HashMap::new(), &[studio(3), studio(1), studio(2)], 2);

    assert_eq!(
        found,
        vec![
            (studio(3), vec![on(DAY, "10:30", "12:30")]),
            (studio(1), vec![on(DAY, "09:30", "12:30"), on(DAY, "10:30", "12:30")]),
            (studio(2), vec![on(DAY, "10:30", "12:30")]),
        ]
    );
}

#[rstest]
#[case::a_break_from_the_day_before_reaches_into_the_first_day(
    vec![entry(1, 1, Some(BINDS), on(date(2026, 5, 31), "23:50", "23:55"))],
    vec![on(DAY, "00:00", "00:25")],
)]
#[case::a_break_before_an_entry_after_the_last_day_reaches_into_it(
    vec![entry(1, 1, Some(BINDS), on(NEXT_DAY, "00:20", "01:00"))],
    vec![on(DAY, "23:50", "24:00")],
)]
#[case::items_entirely_before_or_after_the_days_are_dropped(
    vec![
        entry(1, 1, Some(NEEDS_FREE), on(date(2026, 5, 31), "10:00", "11:00")),
        entry(2, 1, Some(NEEDS_FREE), on(NEXT_DAY, "10:00", "11:00")),
    ],
    vec![],
)]
#[case::items_cut_at_the_first_midnight_are_sorted_by_their_ends_after_the_cut(
    vec![
        entry(1, 1, Some(NEEDS_FREE), on(date(2026, 5, 31), "23:00", "25:00")),
        entry(2, 1, Some(NEEDS_FREE), on(date(2026, 5, 31), "23:30", "24:30")),
    ],
    vec![on(DAY, "00:00", "00:30"), on(DAY, "00:00", "01:00")],
)]
fn items_are_cut_to_the_days(#[case] entries: Vec<CalendarEntry>, #[case] expected: Vec<TimeRange>) {
    let found = items_on_day(&entries, &HashMap::new(), &[studio(1)], 2);

    assert_eq!(found, vec![(studio(1), expected)]);
}

/// The items of studio 1 from [`DAY`] through [`NEXT_DAY`] with `entries` and two people working, split into days.
fn days_of_studio_one(entries: &[CalendarEntry]) -> BTreeMap<Date, Vec<DayBusy>> {
    let found = availability(
        entries,
        &HashMap::new(),
        &types(),
        &[studio(1)],
        people(2),
        DAY,
        NEXT_DAY,
    );
    item_days(&found[0].1, DAY, NEXT_DAY)
}

fn busy(from: u16, until: u16) -> DayBusy {
    DayBusy { from, until }
}

#[rstest]
#[case::a_late_entry_runs_its_break_into_the_next_day(
    bound(1, 1, "23:00", "23:45"),
    vec![(DAY, vec![busy(1350, 1440)]), (NEXT_DAY, vec![busy(0, 15)])],
)]
#[case::an_early_entry_takes_its_break_before_from_the_day_before(
    entry(1, 1, Some(BINDS), on(NEXT_DAY, "00:10", "01:00")),
    vec![(DAY, vec![busy(1420, 1440)]), (NEXT_DAY, vec![busy(0, 90)])],
)]
fn items_are_split_at_midnight(#[case] entry: CalendarEntry, #[case] expected: Vec<(Date, Vec<DayBusy>)>) {
    assert_eq!(days_of_studio_one(&[entry]), expected.into_iter().collect());
}

/// Entry `n` of the long pattern: bound, in studio 1 to 3 by turns, from `n` × 2 hours after midnight of [`DAY`] for an
/// hour; with a break of 30 minutes the person spans of neighbours touch. Every seventh (n % 7 == 3) belongs to a
/// requested booking of its own and drops out.
fn patterned(n: u128) -> CalendarEntry {
    let start = wall(DAY, "00:00")
        .checked_add(SignedDuration::from_hours(i64::try_from(n * 2).unwrap()))
        .unwrap();
    let time = TimeRange::new(start, start.checked_add(SignedDuration::from_hours(1)).unwrap()).unwrap();
    let entry = entry(n, n % 3 + 1, Some(BINDS), time);
    if n % 7 == 3 { of_booking(entry, n) } else { entry }
}

#[test]
fn ten_thousand_entries_give_each_studio_its_spans_and_the_nobody_free_runs_around_the_dropped_ones() {
    let entries: Vec<CalendarEntry> = (0..10_000).map(patterned).collect();
    let statuses: HashMap<BookingId, BookingStatus> = (0..10_000)
        .filter(|n| n % 7 == 3)
        .map(|n| (booking(n), BookingStatus::Requested))
        .collect();
    let last = DAY.checked_add(jiff::Span::new().days(900)).unwrap();
    let rest = SignedDuration::from_mins(30);

    // One person: each kept entry is an item of its studio from its start minus the break (cut at midnight of DAY) to
    // its end plus the break; nobody is free over each run of kept neighbours, whose spans touch: from a's span start
    // to b's span end, an item in every studio.
    let mut own: HashMap<StudioId, Vec<TimeRange>> = HashMap::new();
    let mut runs: Vec<TimeRange> = Vec::new();
    for n in (0..10_000).filter(|n| n % 7 != 3) {
        let kept = patterned(n);
        let from = kept.time.start().checked_sub(rest).unwrap().max(wall(DAY, "00:00"));
        let until = kept.time.end().checked_add(rest).unwrap();
        own.entry(kept.studio)
            .or_default()
            .push(TimeRange::new(from, until).unwrap());
        match runs.last_mut() {
            Some(run) if run.end() == from => *run = TimeRange::new(run.start(), until).unwrap(),
            _ => runs.push(TimeRange::new(from, until).unwrap()),
        }
    }
    let expected: Vec<(StudioId, Vec<TimeRange>)> = (1..=3)
        .map(|n| {
            let mut items = own.remove(&studio(n)).unwrap();
            items.extend_from_slice(&runs);
            items.sort_by_key(|item| (item.start(), item.end()));
            (studio(n), items)
        })
        .collect();

    let found = availability(
        &entries,
        &statuses,
        &types(),
        &[studio(1), studio(2), studio(3)],
        people(1),
        DAY,
        last,
    );

    assert_eq!(runs.len(), 1 + 9_999 / 7);
    assert_eq!(found, expected);
}

#[rstest]
#[case::an_ordinary_day(date(2026, 12, 20), date(2027, 12, 20))]
#[case::the_last_day_of_a_year(date(2026, 12, 31), date(2027, 12, 31))]
#[case::a_leap_day_goes_to_the_last_day_of_february(date(2028, 2, 29), date(2029, 2, 28))]
fn the_public_days_run_twelve_months(#[case] today: Date, #[case] last: Date) {
    assert_eq!(public_days(today), (today, last));
}

#[rstest]
#[case::two_days(DAY, NEXT_DAY, wall(date(2026, 5, 31), "23:00"), wall(date(2026, 6, 3), "01:00"))]
#[case::a_last_day_before_the_first_counts_as_the_first(
    NEXT_DAY,
    DAY,
    wall(DAY, "23:00"),
    wall(date(2026, 6, 3), "01:00")
)]
fn the_read_range_is_an_hour_wider_on_each_side(
    #[case] first: Date,
    #[case] last: Date,
    #[case] start: Timestamp,
    #[case] end: Timestamp,
) {
    assert_eq!(
        availability_read_range(first, last),
        TimeRange::new(start, end).unwrap()
    );
}
