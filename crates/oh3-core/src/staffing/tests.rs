//! Tests of the number of people working and of the staffing conflicts between entries.

use jiff::Timestamp;
use jiff::civil::{Date, date};
use rstest::rstest;
use uuid::Uuid;

use super::*;
use crate::{
    CustomerId, EntryDetails, EntryLink, EntryTypeId, Quarter, StaffingRole, StudioId, TypeName, TypePattern, at,
};

const DAY: Date = date(2026, 6, 1);
const NEXT_DAY: Date = date(2026, 6, 2);

/// Berlin midnight of `day` plus the minutes of `hm` ("HH:MM", any minute): the wall time `hm` only on days without a
/// clock change.
fn wall(day: Date, hm: &str) -> Timestamp {
    let (hour, minute) = hm.split_once(':').unwrap();
    let minutes: i64 = hour.parse::<i64>().unwrap() * 60 + minute.parse::<i64>().unwrap();
    at(day, Quarter::new(0).unwrap())
        .checked_add(jiff::SignedDuration::from_mins(minutes))
        .unwrap()
}

fn id(n: u128) -> EntryId {
    EntryId(Uuid::from_u128(n))
}

/// Entry `n` from `start` to `end` on [`DAY`].
fn busy(n: u128, start: &str, end: &str) -> Busy {
    busy_across(n, (DAY, start), (DAY, end))
}

/// Entry `n` from `start` to `end`, each on its own day.
fn busy_across(n: u128, start: (Date, &str), end: (Date, &str)) -> Busy {
    Busy {
        id: id(n),
        time: TimeRange::new(wall(start.0, start.1), wall(end.0, end.1)).unwrap(),
        booking: None,
    }
}

fn ids(ns: &[u128]) -> Vec<EntryId> {
    ns.iter().map(|&n| id(n)).collect()
}

/// `n` people working and the break of 15 minutes the examples were written for.
fn people(n: u8) -> Planning {
    Planning {
        people: PeopleWorking::new(n).unwrap(),
        break_length: BreakLength(15),
    }
}

/// Running over others from `start` to `end` on [`DAY`], with `partners`.
fn overlap(start: &str, end: &str, partners: &[u128]) -> EntryConflicts {
    EntryConflicts {
        overlaps: vec![busy(0, start, end).time],
        overlap_partners: ids(partners),
        ..EntryConflicts::default()
    }
}

fn ends(partners: &[u128]) -> EntryConflicts {
    EntryConflicts {
        ends_too_close: ids(partners),
        ..EntryConflicts::default()
    }
}

fn starts(partners: &[u128]) -> EntryConflicts {
    EntryConflicts {
        starts_too_close: ids(partners),
        ..EntryConflicts::default()
    }
}

/// Every marked entry's number and conflicts, by number.
fn marked(conflicts: &Conflicts) -> Vec<(u128, EntryConflicts)> {
    conflicts
        .by_entry
        .iter()
        .map(|(entry, marks)| (entry.0.as_u128(), marks.clone()))
        .collect()
}

fn entry_type(n: u128, binds: bool) -> EntryType {
    EntryType {
        id: EntryTypeId(Uuid::from_u128(n)),
        name: TypeName::parse("Typ").unwrap(),
        pattern: TypePattern::Plain,
        staffing: if binds {
            StaffingRole::Binds
        } else {
            StaffingRole::NeedsFree
        },
    }
}

/// Entry `n` of type `kind` in studio `n`, from `start` to `end` on [`DAY`].
fn calendar_entry(n: u128, kind: Option<u128>, start: &str, end: &str) -> CalendarEntry {
    CalendarEntry {
        id: id(n),
        studio: StudioId(Uuid::from_u128(n)),
        kind: kind.map(|k| EntryTypeId(Uuid::from_u128(k))),
        time: busy(n, start, end).time,
        link: EntryLink::Standalone(None),
        details: EntryDetails::default(),
    }
}

#[rstest]
#[case::zero(0, None)]
#[case::one(1, Some(1))]
#[case::nine(9, Some(9))]
#[case::ten(10, None)]
#[case::most(255, None)]
fn people_working_are_one_to_nine(#[case] n: u8, #[case] expected: Option<u8>) {
    assert_eq!(PeopleWorking::new(n).map(PeopleWorking::get), expected);
}

#[rstest]
#[case::fewer_than_the_fewest(PeopleWorking::MIN.fewer(), None)]
#[case::more_than_the_most(PeopleWorking::MAX.more(), None)]
#[case::fewer_than_two(PeopleWorking(2).fewer(), Some(1))]
#[case::more_than_eight(PeopleWorking(8).more(), Some(9))]
fn people_working_step_by_one_within_one_to_nine(#[case] stepped: Option<PeopleWorking>, #[case] expected: Option<u8>) {
    assert_eq!(stepped.map(PeopleWorking::get), expected);
}

#[test]
fn one_person_works_by_default() {
    assert_eq!(PeopleWorking::default().get(), 1);
}

const FLAGGED: u128 = 1;
const UNFLAGGED: u128 = 2;
const UNKNOWN: u128 = 3;

#[rstest]
#[case::flagged(Some(FLAGGED), true)]
#[case::unflagged(Some(UNFLAGGED), false)]
#[case::unknown_type(Some(UNKNOWN), false)]
#[case::no_type(None, false)]
fn only_entries_of_a_type_that_needs_a_person_keep_one_busy(#[case] kind: Option<u128>, #[case] kept: bool) {
    let types = [entry_type(FLAGGED, true), entry_type(UNFLAGGED, false)];
    let entries = [
        calendar_entry(7, kind, "10:00", "11:00"),
        calendar_entry(8, Some(FLAGGED), "10:00", "11:00"),
    ];

    let expected: Vec<Busy> = entries
        .iter()
        .filter(|entry| kept || entry.id == id(8))
        .map(|entry| Busy {
            id: entry.id,
            time: entry.time,
            booking: None,
        })
        .collect();
    assert_eq!(busy_entries(&entries, &types), expected);
}

#[rstest]
#[case::standalone(EntryLink::Standalone(Some(CustomerId(Uuid::from_u128(4)))), None)]
#[case::of_a_booking(
    EntryLink::Booking(BookingId(Uuid::from_u128(5))),
    Some(BookingId(Uuid::from_u128(5)))
)]
fn an_entry_that_keeps_one_busy_has_the_booking_of_its_link(
    #[case] link: EntryLink,
    #[case] booking: Option<BookingId>,
) {
    let types = [entry_type(FLAGGED, true)];
    let entries = [CalendarEntry {
        link,
        ..calendar_entry(7, Some(FLAGGED), "10:00", "11:00")
    }];

    let found: Vec<Option<BookingId>> = busy_entries(&entries, &types)
        .iter()
        .map(|entry| entry.booking)
        .collect();
    assert_eq!(found, [booking]);
}

#[rstest]
#[case::changeover(
    vec![busy(1, "10:00", "12:00"), busy(2, "12:00", "13:00")],
    1,
    vec![(1, ends(&[2])), (2, starts(&[1]))],
)]
#[case::start_in_the_last_minute_of_the_break(
    vec![busy(1, "10:00", "12:00"), busy(2, "12:14", "13:00")],
    1,
    vec![(1, ends(&[2])), (2, starts(&[1]))],
)]
#[case::start_after_the_break(vec![busy(1, "10:00", "12:00"), busy(2, "12:15", "13:00")], 1, vec![])]
#[case::an_overlap_with_no_start_in_the_break(
    vec![busy(1, "10:00", "12:00"), busy(2, "11:00", "13:00")],
    1,
    vec![
        (1, overlap("11:00", "12:00", &[2])),
        (2, overlap("11:00", "12:00", &[1])),
    ],
)]
#[case::chain_with_two_people(
    vec![busy(1, "10:00", "12:00"), busy(2, "12:00", "14:00"), busy(3, "14:00", "16:00")],
    2,
    vec![],
)]
#[case::two_changeovers_at_once(
    vec![busy(1, "10:00", "12:00"), busy(2, "12:00", "14:00"), busy(3, "10:00", "12:00"), busy(4, "12:00", "14:00")],
    2,
    vec![(1, ends(&[2, 4])), (2, starts(&[1, 3])), (3, ends(&[2, 4])), (4, starts(&[1, 3]))],
)]
#[case::two_changeovers_in_another_order(
    vec![busy(4, "12:00", "14:00"), busy(3, "10:00", "12:00"), busy(2, "12:00", "14:00"), busy(1, "10:00", "12:00")],
    2,
    vec![(1, ends(&[2, 4])), (2, starts(&[1, 3])), (3, ends(&[2, 4])), (4, starts(&[1, 3]))],
)]
#[case::one_running_through_a_changeover(
    vec![busy(1, "10:00", "12:00"), busy(3, "11:00", "13:00"), busy(2, "12:05", "14:00")],
    2,
    vec![(1, ends(&[2])), (2, starts(&[1]))],
)]
#[case::three_way_overlap_with_two_people(
    vec![busy(1, "10:00", "12:00"), busy(2, "11:00", "13:00"), busy(3, "11:30", "12:30")],
    2,
    vec![
        (1, overlap("11:30", "12:00", &[2, 3])),
        (2, overlap("11:30", "12:00", &[1, 3])),
        (3, overlap("11:30", "12:00", &[1, 2])),
    ],
)]
#[case::three_way_overlap_with_three_people(
    vec![busy(1, "10:00", "12:00"), busy(2, "11:00", "13:00"), busy(3, "11:30", "12:30")],
    3,
    vec![],
)]
#[case::two_overlaps_in_one_long_entry(
    vec![busy(1, "10:00", "16:00"), busy(2, "11:00", "12:00"), busy(3, "14:00", "15:00")],
    1,
    vec![
        (
            1,
            EntryConflicts {
                overlaps: vec![busy(0, "11:00", "12:00").time, busy(0, "14:00", "15:00").time],
                overlap_partners: ids(&[2, 3]),
                ..EntryConflicts::default()
            },
        ),
        (2, overlap("11:00", "12:00", &[1])),
        (3, overlap("14:00", "15:00", &[1])),
    ],
)]
#[case::two_overlaps_in_another_order(
    vec![busy(3, "14:00", "15:00"), busy(2, "11:00", "12:00"), busy(1, "10:00", "16:00")],
    1,
    vec![
        (
            1,
            EntryConflicts {
                overlaps: vec![busy(0, "11:00", "12:00").time, busy(0, "14:00", "15:00").time],
                overlap_partners: ids(&[2, 3]),
                ..EntryConflicts::default()
            },
        ),
        (2, overlap("11:00", "12:00", &[1])),
        (3, overlap("14:00", "15:00", &[1])),
    ],
)]
#[case::partners_starting_inside_an_overlap(
    vec![busy(4, "15:00", "16:00"), busy(3, "11:30", "12:30"), busy(2, "11:00", "12:00"), busy(1, "10:00", "13:00")],
    1,
    vec![
        (1, overlap("11:00", "12:30", &[2, 3])),
        (2, overlap("11:00", "12:00", &[1, 3])),
        (3, overlap("11:30", "12:30", &[1, 2])),
    ],
)]
#[case::an_overlap_from_the_end_of_another(
    vec![busy(1, "10:00", "12:00"), busy(2, "12:00", "13:00"), busy(3, "12:00", "13:00")],
    1,
    vec![
        (1, ends(&[2, 3])),
        (2, EntryConflicts { starts_too_close: ids(&[1]), ..overlap("12:00", "13:00", &[3]) }),
        (3, EntryConflicts { starts_too_close: ids(&[1]), ..overlap("12:00", "13:00", &[2]) }),
    ],
)]
#[case::a_start_where_an_overlap_ends(
    vec![busy(1, "10:00", "12:00"), busy(2, "11:00", "12:00"), busy(3, "12:00", "13:00")],
    1,
    vec![
        (1, EntryConflicts { ends_too_close: ids(&[3]), ..overlap("11:00", "12:00", &[2]) }),
        (2, EntryConflicts { ends_too_close: ids(&[3]), ..overlap("11:00", "12:00", &[1]) }),
        (3, starts(&[1, 2])),
    ],
)]
#[case::two_starts_in_one_break(
    vec![busy(1, "10:00", "12:00"), busy(2, "12:05", "13:00"), busy(3, "12:10", "13:00")],
    1,
    vec![
        (1, ends(&[2, 3])),
        (2, EntryConflicts { starts_too_close: ids(&[1]), ..overlap("12:10", "13:00", &[3]) }),
        (3, EntryConflicts { starts_too_close: ids(&[1]), ..overlap("12:10", "13:00", &[2]) }),
    ],
)]
#[case::one_running_through_a_late_changeover(
    vec![busy(1, "10:00", "12:00"), busy(2, "09:00", "14:00"), busy(3, "12:05", "13:00")],
    2,
    vec![(1, ends(&[3])), (3, starts(&[1]))],
)]
#[case::a_start_where_a_break_ends(
    vec![busy(1, "10:00", "12:00"), busy(2, "12:05", "13:00"), busy(3, "12:15", "13:00")],
    1,
    vec![
        (1, ends(&[2])),
        (2, EntryConflicts { starts_too_close: ids(&[1]), ..overlap("12:15", "13:00", &[3]) }),
        (3, overlap("12:15", "13:00", &[2])),
    ],
)]
#[case::a_start_where_an_overlap_span_ends(
    vec![busy(1, "10:00", "13:00"), busy(2, "11:00", "12:00"), busy(3, "11:00", "12:00"), busy(4, "12:00", "13:00")],
    2,
    vec![
        (1, overlap("11:00", "12:00", &[2, 3])),
        (2, EntryConflicts { ends_too_close: ids(&[4]), ..overlap("11:00", "12:00", &[1, 3]) }),
        (3, EntryConflicts { ends_too_close: ids(&[4]), ..overlap("11:00", "12:00", &[1, 2]) }),
        (4, starts(&[2, 3])),
    ],
)]
#[case::across_midnight(
    vec![
        busy_across(1, (DAY, "23:00"), (DAY, "23:55")),
        busy_across(2, (NEXT_DAY, "00:05"), (NEXT_DAY, "01:00")),
    ],
    1,
    vec![(1, ends(&[2])), (2, starts(&[1]))],
)]
fn more_entries_busy_than_people_working_are_marked(
    #[case] entries: Vec<Busy>,
    #[case] working: u8,
    #[case] expected: Vec<(u128, EntryConflicts)>,
) {
    assert_eq!(marked(&conflicts(&entries, people(working))), expected);
}

#[test]
fn entries_that_keep_nobody_busy_never_conflict() {
    let types = [entry_type(FLAGGED, true), entry_type(UNFLAGGED, false)];
    let entries = [
        calendar_entry(1, Some(FLAGGED), "10:00", "12:00"),
        calendar_entry(2, Some(UNFLAGGED), "11:00", "13:00"),
        calendar_entry(3, Some(UNKNOWN), "11:00", "13:00"),
        calendar_entry(4, None, "11:00", "13:00"),
    ];

    assert!(conflicts(&busy_entries(&entries, &types), people(1)).is_empty());
}

#[test]
fn the_conflicts_of_an_entry_are_found_by_its_id() {
    let found = conflicts(
        &[
            busy(1, "10:00", "12:00"),
            busy(2, "12:00", "13:00"),
            busy(3, "15:00", "16:00"),
        ],
        people(1),
    );

    assert_eq!(
        (found.is_empty(), found.of(id(1)), found.of(id(3))),
        (false, Some(&ends(&[2])), None)
    );
}

#[rstest]
#[case::nothing(EntryConflicts::default(), true)]
#[case::overlap_span(EntryConflicts { overlaps: vec![busy(0, "10:00", "11:00").time], ..EntryConflicts::default() }, false)]
#[case::overlap_partner(EntryConflicts { overlap_partners: ids(&[1]), ..EntryConflicts::default() }, false)]
#[case::ends_too_close(ends(&[1]), false)]
#[case::starts_too_close(starts(&[1]), false)]
fn an_entry_has_no_conflict_exactly_when_it_has_no_mark(#[case] marks: EntryConflicts, #[case] empty: bool) {
    assert_eq!(marks.is_empty(), empty);
}

/// Entry `n` of the long pattern: every two hours from [`DAY`] on, an hour long, except that every tenth runs until 10
/// minutes before the next and every hundredth (from the fifth on) 30 minutes into the next.
fn patterned(n: u128) -> Busy {
    let start = wall(DAY, "00:00")
        .checked_add(jiff::SignedDuration::from_hours(2 * i64::try_from(n).unwrap()))
        .unwrap();
    let minutes = match (n % 10, n % 100) {
        (0, _) => 110,
        (_, 5) => 150,
        _ => 60,
    };
    let end = start.checked_add(jiff::SignedDuration::from_mins(minutes)).unwrap();
    Busy {
        id: id(n),
        time: TimeRange::new(start, end).unwrap(),
        booking: None,
    }
}

#[test]
fn ten_thousand_entries_are_marked_where_the_pattern_conflicts() {
    let entries: Vec<Busy> = (0..10_000).map(patterned).collect();

    let mut expected = Vec::new();
    for n in 0..10_000 {
        let next_start = patterned(n + 1).time.start();
        let marks = match (n % 10, n % 100) {
            (0, _) => ends(&[n + 1]),
            (1, _) => starts(&[n - 1]),
            (_, 5) => EntryConflicts {
                overlaps: vec![TimeRange::new(next_start, patterned(n).time.end()).unwrap()],
                overlap_partners: ids(&[n + 1]),
                ..EntryConflicts::default()
            },
            (_, 6) => EntryConflicts {
                overlaps: vec![TimeRange::new(patterned(n).time.start(), patterned(n - 1).time.end()).unwrap()],
                overlap_partners: ids(&[n - 1]),
                ..EntryConflicts::default()
            },
            _ => continue,
        };
        expected.push((n, marks));
    }
    assert_eq!(marked(&conflicts(&entries, people(1))), expected);
}

/// Entry `n` of the dense pattern: starts every 25 minutes (n * 25 + (n * n) % 40 minutes after midnight of [`DAY`]) and
/// runs 20 to 100 minutes, so that overlaps, short breaks and both at once come in every mix. Every fourth stands alone;
/// the others belong to bookings of up to three entries in a row (n / 3), so that some of them follow each other.
fn dense(n: u128) -> Busy {
    let from = i64::try_from(n * 25 + (n * n) % 40).unwrap();
    let length = 20 + i64::try_from((n * 7) % 5).unwrap() * 20;
    let start = wall(DAY, "00:00")
        .checked_add(jiff::SignedDuration::from_mins(from))
        .unwrap();
    let end = start.checked_add(jiff::SignedDuration::from_mins(length)).unwrap();
    Busy {
        id: id(n),
        time: TimeRange::new(start, end).unwrap(),
        booking: (n % 4 != 3).then(|| BookingId(Uuid::from_u128(n / 3))),
    }
}

#[rstest]
#[case::one_person(1)]
#[case::two_people(2)]
#[case::three_people(3)]
fn an_entry_never_has_one_partner_in_two_of_the_groups(#[case] working: u8) {
    let entries: Vec<Busy> = (0..300).map(dense).collect();
    let found = conflicts(&entries, people(working));
    // One start takes one break: as many starts go straight on as breaks are cut.
    let hand_overs = hand_overs(&entries, people(working).break_length.duration());
    let cut = hand_overs.cuts.iter().flatten().count();
    let continuing = hand_overs.continues.iter().filter(|&&continues| continues).count();
    assert_eq!((cut > 5, continuing), (true, cut));
    let mixed = found
        .by_entry
        .values()
        .filter(|marks| {
            let groups = [&marks.overlap_partners, &marks.starts_too_close, &marks.ends_too_close];
            groups.iter().filter(|group| !group.is_empty()).count() > 1
        })
        .count();
    assert!(mixed > 5, "the pattern mixes groups on {mixed} entries only");

    for (entry, marks) in &found.by_entry {
        let groups = [&marks.overlap_partners, &marks.starts_too_close, &marks.ends_too_close];
        for (a, group) in groups.iter().enumerate() {
            for other in &groups[a + 1..] {
                let shared: Vec<_> = group.iter().filter(|partner| other.contains(partner)).collect();
                assert_eq!(shared, Vec::<&EntryId>::new(), "{entry:?} {marks:?}");
            }
        }
    }
}

/// Entry `n` from `start` to `end` minutes before the last instant jiff has.
fn before_the_last_instant(n: u128, start: i64, end: i64) -> Busy {
    let before = |minutes| {
        Timestamp::MAX
            .checked_sub(jiff::SignedDuration::from_mins(minutes))
            .unwrap()
    };
    Busy {
        id: id(n),
        time: TimeRange::new(before(start), before(end)).unwrap(),
        booking: None,
    }
}

#[test]
fn a_break_past_the_last_instant_lasts_until_it() {
    let entries = [before_the_last_instant(1, 120, 10), before_the_last_instant(2, 5, 0)];

    assert_eq!(
        marked(&conflicts(&entries, people(1))),
        [(1, ends(&[2])), (2, starts(&[1]))]
    );
}

#[rstest]
#[case::edited_over_its_stored_time(
    busy(1, "10:30", "12:30"),
    EntryConflicts { ends_too_close: ids(&[3]), ..overlap("11:00", "12:00", &[2]) },
)]
#[case::new_over_stored_ones(
    busy(9, "11:00", "12:30"),
    EntryConflicts { ends_too_close: ids(&[3]), ..overlap("11:00", "12:00", &[1, 2]) },
)]
#[case::new_apart_from_stored_conflicts(busy(9, "15:00", "16:00"), EntryConflicts::default())]
fn a_draft_conflicts_with_the_stored_entries_but_its_own(#[case] draft: Busy, #[case] expected: EntryConflicts) {
    let stored = [
        busy(1, "10:00", "12:00"),
        busy(2, "11:00", "12:00"),
        busy(3, "12:40", "13:00"),
    ];

    assert_eq!(draft_conflicts(draft, &stored, people(1)), expected);
}

mod break_tests;
mod same_booking;
