//! Entries that need somebody free (ADR 0023): which entries the rule looks at by the planning role of their type, and
//! where a watched entry is warned because everybody working is bound by others.

use super::*;

const BINDS: u128 = 1;
const FREE: u128 = 2;
const UNKNOWN: u128 = 3;
const MARKER: u128 = 4;

/// The types [`BINDS`], [`FREE`] and [`MARKER`] with their roles; none has the id [`UNKNOWN`].
fn types() -> [EntryType; 3] {
    [
        entry_type(BINDS, StaffingRole::Binds),
        entry_type(FREE, StaffingRole::NeedsFree),
        entry_type(MARKER, StaffingRole::Marker),
    ]
}

/// Which list of [`Staffed`] an entry is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum List {
    Bound,
    Watched,
    Neither,
}

#[rstest]
#[case::binding(Some(BINDS), List::Bound)]
#[case::needing_somebody_free(Some(FREE), List::Watched)]
#[case::marking(Some(MARKER), List::Neither)]
#[case::unknown_type(Some(UNKNOWN), List::Watched)]
#[case::no_type(None, List::Watched)]
fn an_entry_is_bound_watched_or_neither_by_the_role_of_its_type(#[case] kind: Option<u128>, #[case] list: List) {
    let entries = [
        calendar_entry(6, Some(FREE), "09:00", "10:00"),
        calendar_entry(7, kind, "10:00", "11:00"),
        calendar_entry(8, Some(BINDS), "10:00", "11:00"),
    ];

    let busy = |n: u128| Busy {
        id: id(n),
        time: entries[usize::try_from(n - 6).unwrap()].time,
        booking: None,
    };
    let mut expected = Staffed {
        bound: vec![busy(8)],
        watched: vec![busy(6)],
    };
    match list {
        List::Bound => expected.bound.insert(0, busy(7)),
        List::Watched => expected.watched.push(busy(7)),
        List::Neither => {}
    }
    assert_eq!(staffed_entries(&entries, &types()), expected);
}

#[rstest]
#[case::standalone(EntryLink::Standalone(Some(CustomerId(Uuid::from_u128(4)))), None)]
#[case::of_a_booking(
    EntryLink::Booking(BookingId(Uuid::from_u128(5))),
    Some(BookingId(Uuid::from_u128(5)))
)]
fn a_staffed_entry_has_the_booking_of_its_link(#[case] link: EntryLink, #[case] booking: Option<BookingId>) {
    let entries = [
        CalendarEntry {
            link,
            ..calendar_entry(7, Some(BINDS), "10:00", "11:00")
        },
        CalendarEntry {
            link,
            ..calendar_entry(8, Some(FREE), "10:00", "11:00")
        },
    ];

    let staffed = staffed_entries(&entries, &types());

    let bookings = |list: &[Busy]| -> Vec<Option<BookingId>> { list.iter().map(|entry| entry.booking).collect() };
    assert_eq!(
        (bookings(&staffed.bound), bookings(&staffed.watched)),
        (vec![booking], vec![booking])
    );
}

#[test]
fn entries_that_keep_nobody_busy_never_mark_a_bound_one() {
    let entries = [
        calendar_entry(1, Some(BINDS), "10:00", "12:00"),
        calendar_entry(2, Some(FREE), "11:00", "13:00"),
        calendar_entry(3, Some(UNKNOWN), "11:00", "13:00"),
        calendar_entry(4, None, "11:00", "13:00"),
        calendar_entry(5, Some(MARKER), "11:00", "13:00"),
    ];

    assert_eq!(
        conflicts(&staffed_entries(&entries, &types()), people(1)).of(id(1)),
        None
    );
}

/// `people` working and a break of `minutes`.
fn planning(people: u8, minutes: u8) -> Planning {
    Planning {
        people: PeopleWorking::new(people).unwrap(),
        break_length: BreakLength(minutes),
        ..Planning::default()
    }
}

const X: u128 = 100;
const Y: u128 = 101;
const Z: u128 = 102;

/// `entry` as part of booking `booking`.
fn of(booking: u128, entry: Busy) -> Busy {
    Busy {
        booking: Some(BookingId(Uuid::from_u128(booking))),
        ..entry
    }
}

/// Warned from `start` to `end` on [`DAY`] that nobody is free, with the bound entries `partners`.
fn warned(start: &str, end: &str, partners: &[u128]) -> EntryConflicts {
    EntryConflicts {
        no_one_free: vec![busy(0, start, end).time],
        no_one_free_partners: ids(partners),
        ..EntryConflicts::default()
    }
}

/// The marks of `bound` and `watched` with `planning`.
fn marks(bound: Vec<Busy>, watched: Vec<Busy>, planning: Planning) -> Vec<(u128, EntryConflicts)> {
    marked(&conflicts(&Staffed { bound, watched }, planning))
}

// One person, a break of 30 minutes: a watched entry is warned wherever the person is bound, running or in the break
// after, and the bound entries are not marked for it.
#[rstest]
#[case::running_and_in_the_break(
    vec![busy(1, "10:00", "11:00")],
    vec![busy(2, "10:30", "12:00")],
    vec![(2, warned("10:30", "11:30", &[1]))],
)]
#[case::two_parts_partners_by_start(
    vec![busy(3, "12:00", "12:30"), busy(1, "10:00", "10:30")],
    vec![busy(2, "10:15", "12:15")],
    vec![(2, EntryConflicts {
        no_one_free: vec![busy(0, "10:15", "11:00").time, busy(0, "12:00", "12:15").time],
        no_one_free_partners: ids(&[1, 3]),
        ..EntryConflicts::default()
    })],
)]
#[case::two_watched(
    vec![busy(1, "10:00", "11:00")],
    vec![busy(2, "09:00", "10:15"), busy(3, "11:20", "12:00")],
    vec![(2, warned("10:00", "10:15", &[1])), (3, warned("11:20", "11:30", &[1]))],
)]
#[case::apart(vec![busy(1, "10:00", "11:00")], vec![busy(2, "11:30", "12:00")], vec![])]
fn a_watched_entry_is_warned_where_everybody_working_is_bound(
    #[case] bound: Vec<Busy>,
    #[case] watched: Vec<Busy>,
    #[case] expected: Vec<(u128, EntryConflicts)>,
) {
    assert_eq!(marks(bound, watched, planning(1, 30)), expected);
}

// One person, P 10:00 to 11:00 of booking X: the person is with X's customer, so an entry of X needs nobody else.
#[rstest]
#[case::standalone(None, vec![(2, warned("10:30", "11:30", &[1]))])]
#[case::of_another_booking(Some(Y), vec![(2, warned("10:30", "11:30", &[1]))])]
#[case::of_the_bound_ones_booking(Some(X), vec![])]
fn a_watched_entry_of_a_bound_ones_booking_is_not_warned_for_it(
    #[case] booking: Option<u128>,
    #[case] expected: Vec<(u128, EntryConflicts)>,
) {
    let watched = Busy {
        booking: booking.map(|n| BookingId(Uuid::from_u128(n))),
        ..busy(2, "10:30", "12:00")
    };

    assert_eq!(
        marks(vec![of(X, busy(1, "10:00", "11:00"))], vec![watched], planning(1, 30)),
        expected
    );
}

// W 10:15 to 10:45 of booking X; the bound entries keep someone busy until 11:30 (a break of 30 minutes).
#[rstest]
#[case::one_of_two_bound(vec![busy(1, "10:00", "11:00")], 2, vec![])]
#[case::two_of_two_bound(
    vec![of(Y, busy(1, "10:00", "11:00")), of(Z, busy(2, "10:00", "11:00"))],
    2,
    vec![(3, warned("10:15", "10:45", &[1, 2]))],
)]
#[case::three_of_two_bound(
    vec![busy(1, "10:00", "11:00"), busy(2, "10:00", "11:00"), busy(4, "10:30", "11:00")],
    2,
    vec![
        (1, overlap("10:30", "11:00", &[2, 4])),
        (2, overlap("10:30", "11:00", &[1, 4])),
        (3, warned("10:15", "10:45", &[1, 2, 4])),
        (4, overlap("10:30", "11:00", &[1, 2])),
    ],
)]
#[case::two_of_two_bound_one_with_its_booking(
    vec![of(X, busy(1, "10:00", "11:00")), of(Z, busy(2, "10:00", "11:00"))],
    2,
    vec![],
)]
fn a_watched_entry_is_warned_where_at_least_as_many_are_bound_as_people_work(
    #[case] bound: Vec<Busy>,
    #[case] working: u8,
    #[case] expected: Vec<(u128, EntryConflicts)>,
) {
    let watched = of(X, busy(3, "10:15", "10:45"));

    assert_eq!(marks(bound, vec![watched], planning(working, 30)), expected);
}

// One person, P 10:00 to 11:00, a break of 30 minutes: P keeps the person until 11:30.
#[rstest]
#[case::five_minutes_before_the_break_ends("11:25", vec![(2, warned("11:25", "11:30", &[1]))])]
#[case::when_the_break_ends("11:30", vec![])]
fn a_watched_entry_starting_in_a_bound_ones_break_is_warned_until_it_ends(
    #[case] start: &str,
    #[case] expected: Vec<(u128, EntryConflicts)>,
) {
    assert_eq!(
        marks(
            vec![busy(1, "10:00", "11:00")],
            vec![busy(2, start, "12:00")],
            planning(1, 30)
        ),
        expected
    );
}

// Two people, a break of 30 minutes: P1 10:00 to 11:00, P2 from 11:10, W 11:15 to 11:20 of booking Z. P2 of P1's booking
// takes P1's break at 11:10, so one person is busy then; P2 of another booking leaves it, so both are busy until 11:30.
#[rstest]
#[case::the_same_booking_takes_the_break(X, vec![])]
#[case::another_booking_leaves_it(Y, vec![(3, warned("11:15", "11:20", &[1, 2]))])]
fn a_hand_over_within_a_booking_frees_nobody_else(#[case] second: u128, #[case] expected: Vec<(u128, EntryConflicts)>) {
    let bound = vec![of(X, busy(1, "10:00", "11:00")), of(second, busy(2, "11:10", "12:00"))];

    assert_eq!(
        marks(bound, vec![of(Z, busy(3, "11:15", "11:20"))], planning(2, 30)),
        expected
    );
}

// One person, P 10:00 to 11:00. The draft 2 stands in for the stored entry 2, bound or watched, wherever that is.
#[rstest]
#[case::stored_watched_elsewhere(vec![busy(1, "10:00", "11:00")], vec![busy(2, "13:00", "14:00")])]
#[case::stored_bound_at_the_same_time(vec![busy(1, "10:00", "11:00"), busy(2, "10:30", "12:00")], vec![])]
fn a_watched_draft_is_warned_in_place_of_its_stored_self(#[case] bound: Vec<Busy>, #[case] watched: Vec<Busy>) {
    let found = draft_conflicts(
        busy(2, "10:30", "12:00"),
        Counted::Watched,
        &Staffed { bound, watched },
        planning(1, 30),
    );

    assert_eq!(found, warned("10:30", "11:30", &[1]));
}

#[test]
fn a_bound_draft_is_never_warned_that_nobody_is_free() {
    let stored = Staffed {
        bound: vec![busy(1, "10:00", "11:00")],
        watched: vec![busy(2, "10:30", "12:00")],
    };

    let found = draft_conflicts(busy(2, "10:30", "12:00"), Counted::Bound, &stored, planning(1, 30));

    assert_eq!(found, overlap("10:30", "11:00", &[1]));
}

// One person, a break of 30 minutes; W of booking X. Where a bound entry of X keeps the person busy, W is with its
// customer: the warning leaves that time out, and a bound entry busy on both sides of it is one partner.
#[rstest]
#[case::a_hole_in_the_middle(
    vec![of(Y, busy(1, "10:00", "12:00")), of(X, busy(2, "11:00", "11:10"))],
    busy(9, "10:30", "12:15"),
    vec![
        (1, overlap("11:00", "11:10", &[2])),
        (2, overlap("11:00", "11:10", &[1])),
        (9, EntryConflicts {
            no_one_free: vec![busy(0, "10:30", "11:00").time, busy(0, "11:40", "12:15").time],
            no_one_free_partners: ids(&[1]),
            ..EntryConflicts::default()
        }),
    ],
)]
#[case::a_hole_at_the_start(
    vec![of(X, busy(2, "10:00", "10:30")), of(Y, busy(1, "11:00", "11:30"))],
    busy(9, "10:00", "11:45"),
    vec![(9, warned("11:00", "11:45", &[1]))],
)]
fn a_watched_entry_is_warned_around_its_bookings_bound_ones(
    #[case] bound: Vec<Busy>,
    #[case] watched: Busy,
    #[case] expected: Vec<(u128, EntryConflicts)>,
) {
    assert_eq!(marks(bound, vec![of(X, watched)], planning(1, 30)), expected);
}

/// From `start` to `end` on [`DAY`] as a span of the rule.
fn span(start: &str, end: &str) -> (Timestamp, Timestamp) {
    (wall(DAY, start), wall(DAY, end))
}

#[rstest]
#[case::apart(vec![span("13:00", "14:00"), span("10:00", "11:00")], vec![span("10:00", "11:00"), span("13:00", "14:00")])]
#[case::touching(vec![span("11:00", "12:00"), span("10:00", "11:00")], vec![span("10:00", "12:00")])]
#[case::one_within_another(
    vec![span("10:00", "11:30"), span("10:30", "11:15"), span("13:00", "14:30")],
    vec![span("10:00", "11:30"), span("13:00", "14:30")],
)]
#[case::overlapping(vec![span("10:00", "11:00"), span("10:30", "11:15")], vec![span("10:00", "11:15")])]
fn the_busy_spans_of_a_booking_are_merged_where_they_overlap_or_touch(
    #[case] spans: Vec<(Timestamp, Timestamp)>,
    #[case] expected: Vec<(Timestamp, Timestamp)>,
) {
    assert_eq!(super::super::no_one_free::merged(spans), expected);
}

// The time 10:00 to 12:00 without the holes.
#[rstest]
#[case::no_hole(vec![], vec![span("10:00", "12:00")])]
#[case::at_the_start(vec![span("09:00", "10:30")], vec![span("10:30", "12:00")])]
#[case::in_the_middle(vec![span("10:30", "11:00")], vec![span("10:00", "10:30"), span("11:00", "12:00")])]
#[case::at_the_end(vec![span("11:30", "12:30")], vec![span("10:00", "11:30")])]
#[case::two(
    vec![span("10:00", "10:30"), span("11:00", "11:15")],
    vec![span("10:30", "11:00"), span("11:15", "12:00")],
)]
#[case::all_of_it(vec![span("09:00", "13:00")], vec![])]
fn a_time_without_holes_is_the_parts_between_them(
    #[case] holes: Vec<(Timestamp, Timestamp)>,
    #[case] expected: Vec<(Timestamp, Timestamp)>,
) {
    let (from, until) = span("10:00", "12:00");

    assert_eq!(super::super::no_one_free::without(from, until, &holes), expected);
}
