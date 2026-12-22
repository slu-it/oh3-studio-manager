//! The break after an entry: its length is the studio's setting (ADR 0018, configurable break).

use super::*;

#[rstest]
#[case::nothing(0, None)]
#[case::four(4, None)]
#[case::the_shortest(5, Some(5))]
#[case::seven(7, None)]
#[case::half_an_hour(30, Some(30))]
#[case::an_hour(60, Some(60))]
#[case::sixty_one(61, None)]
#[case::sixty_five(65, None)]
#[case::most(255, None)]
fn a_break_lasts_five_to_sixty_minutes_in_steps_of_five(#[case] minutes: u8, #[case] expected: Option<u8>) {
    assert_eq!(BreakLength::new(minutes).map(BreakLength::minutes), expected);
}

#[rstest]
#[case::shorter_than_the_shortest(BreakLength::MIN.shorter(), None)]
#[case::longer_than_the_longest(BreakLength::MAX.longer(), None)]
#[case::shorter_than_ten(BreakLength(10).shorter(), Some(5))]
#[case::longer_than_thirty(BreakLength(30).longer(), Some(35))]
#[case::shorter_than_thirty(BreakLength(30).shorter(), Some(25))]
#[case::longer_than_fifty_five(BreakLength(55).longer(), Some(60))]
fn a_break_steps_by_five_minutes_within_five_to_sixty(
    #[case] stepped: Option<BreakLength>,
    #[case] expected: Option<u8>,
) {
    assert_eq!(stepped.map(BreakLength::minutes), expected);
}

#[test]
fn a_break_lasts_half_an_hour_by_default() {
    assert_eq!(BreakLength::default().minutes(), 30);
}

#[rstest]
#[case::the_shortest(BreakLength::MIN, 5)]
#[case::the_default(BreakLength::default(), 30)]
#[case::the_longest(BreakLength::MAX, 60)]
fn a_break_lasts_its_minutes(#[case] length: BreakLength, #[case] minutes: i64) {
    assert_eq!(length.duration(), jiff::SignedDuration::from_mins(minutes));
}

/// One person working and a break of `minutes`.
fn one_person_with_a_break_of(minutes: u8) -> Planning {
    Planning {
        people: PeopleWorking::MIN,
        break_length: BreakLength(minutes),
        ..Planning::default()
    }
}

// One person; A 10:00 to 11:00, B from `start`: B starts in A's break exactly while it lasts.
#[rstest]
#[case::after_a_short_break(15, "11:20", vec![])]
#[case::within_half_an_hour(30, "11:20", vec![(1, ends(&[2])), (2, starts(&[1]))])]
#[case::right_at_the_end_of_half_an_hour(30, "11:30", vec![])]
#[case::within_an_hour(60, "11:55", vec![(1, ends(&[2])), (2, starts(&[1]))])]
#[case::right_at_the_end_of_an_hour(60, "12:00", vec![])]
fn an_entry_starting_within_the_break_set_after_another_starts_too_close(
    #[case] minutes: u8,
    #[case] start: &str,
    #[case] expected: Vec<(u128, EntryConflicts)>,
) {
    let entries = [busy(1, "10:00", "11:00"), busy(2, start, "12:30")];

    assert_eq!(
        marked(&conflicts(&bound(&entries), one_person_with_a_break_of(minutes))),
        expected
    );
}

/// `entry` as part of booking `booking`.
fn of(booking: u128, entry: Busy) -> Busy {
    Busy {
        booking: Some(BookingId(Uuid::from_u128(booking))),
        ..entry
    }
}

// One person; A 10:00 to 11:00 and B from 11:40 of one booking, C 11:30 to 11:35 of another. With 45 minutes B takes
// A's break, so C starts in it and B needs nobody else; with 30 A's break is over by 11:30, and B starts in C's.
#[rstest]
#[case::taken_by_the_same_booking(45, vec![(1, ends(&[3])), (3, starts(&[1]))])]
#[case::over_before_the_same_booking_starts(30, vec![(2, starts(&[3])), (3, ends(&[2]))])]
fn an_entry_of_the_same_booking_takes_the_break_only_while_it_lasts(
    #[case] minutes: u8,
    #[case] expected: Vec<(u128, EntryConflicts)>,
) {
    let entries = [
        of(100, busy(1, "10:00", "11:00")),
        of(100, busy(2, "11:40", "12:30")),
        of(101, busy(3, "11:30", "11:35")),
    ];

    assert_eq!(
        marked(&conflicts(&bound(&entries), one_person_with_a_break_of(minutes))),
        expected
    );
}

#[test]
fn a_draft_starts_too_close_within_the_break_set() {
    let stored = [busy(1, "10:00", "11:00")];

    assert_eq!(
        draft_conflicts(
            busy(2, "11:20", "12:30"),
            Counted::Bound,
            &bound(&stored),
            one_person_with_a_break_of(30)
        ),
        starts(&[1])
    );
}
