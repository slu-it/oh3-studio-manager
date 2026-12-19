//! Entries of one booking that follow each other need no break between them (ADR 0018, same booking).

use super::*;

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

#[rstest]
#[case::one_after_the_other(vec![of(X, busy(1, "10:00", "12:00")), of(X, busy(2, "12:00", "13:00"))], 1, vec![])]
#[case::one_after_the_other_in_another_order(
    vec![of(X, busy(2, "12:00", "13:00")), of(X, busy(1, "10:00", "12:00"))],
    1,
    vec![],
)]
#[case::after_a_gap_shorter_than_the_break(
    vec![of(X, busy(1, "10:00", "12:00")), of(X, busy(2, "12:10", "13:00"))],
    1,
    vec![],
)]
#[case::of_another_booking(
    vec![of(X, busy(1, "10:00", "12:00")), of(Y, busy(2, "12:00", "13:00"))],
    1,
    vec![(1, ends(&[2])), (2, starts(&[1]))],
)]
#[case::another_bookings_entry_starting_after_the_cut(
    vec![of(X, busy(1, "10:00", "12:00")), of(X, busy(2, "12:00", "13:00")), of(Z, busy(3, "12:05", "13:00"))],
    1,
    vec![(2, overlap("12:05", "13:00", &[3])), (3, overlap("12:05", "13:00", &[2]))],
)]
#[case::another_bookings_entry_starting_after_the_cut_in_another_order(
    vec![of(Z, busy(3, "12:05", "13:00")), of(X, busy(2, "12:00", "13:00")), of(X, busy(1, "10:00", "12:00"))],
    1,
    vec![(2, overlap("12:05", "13:00", &[3])), (3, overlap("12:05", "13:00", &[2]))],
)]
#[case::another_bookings_entry_starting_before_the_cut(
    vec![of(X, busy(1, "10:00", "12:00")), of(X, busy(2, "12:10", "13:00")), of(Z, busy(3, "12:05", "12:30"))],
    1,
    vec![
        (1, ends(&[3])),
        (2, overlap("12:10", "12:30", &[3])),
        (3, EntryConflicts { starts_too_close: ids(&[1]), ..overlap("12:10", "12:30", &[2]) }),
    ],
)]
#[case::another_bookings_entry_starting_before_the_cut_in_another_order(
    vec![of(Z, busy(3, "12:05", "12:30")), of(X, busy(1, "10:00", "12:00")), of(X, busy(2, "12:10", "13:00"))],
    1,
    vec![
        (1, ends(&[3])),
        (2, overlap("12:10", "12:30", &[3])),
        (3, EntryConflicts { starts_too_close: ids(&[1]), ..overlap("12:10", "12:30", &[2]) }),
    ],
)]
#[case::two_of_the_booking_starting_together(
    vec![of(X, busy(1, "10:00", "12:00")), of(X, busy(2, "12:00", "13:00")), of(X, busy(3, "12:00", "13:00"))],
    1,
    vec![(2, overlap("12:00", "13:00", &[3])), (3, overlap("12:00", "13:00", &[2]))],
)]
#[case::an_overlap_within_the_booking(
    vec![of(X, busy(1, "10:00", "12:00")), of(X, busy(2, "11:00", "13:00"))],
    1,
    vec![(1, overlap("11:00", "12:00", &[2])), (2, overlap("11:00", "12:00", &[1]))],
)]
#[case::an_overlap_within_the_booking_keeps_the_break(
    vec![of(X, busy(1, "10:00", "12:00")), of(X, busy(2, "11:00", "13:00")), of(Y, busy(3, "12:05", "13:00"))],
    1,
    vec![
        (1, EntryConflicts { ends_too_close: ids(&[3]), ..overlap("11:00", "12:00", &[2]) }),
        (
            2,
            EntryConflicts {
                overlaps: vec![busy(0, "11:00", "12:00").time, busy(0, "12:05", "13:00").time],
                overlap_partners: ids(&[1, 3]),
                ..EntryConflicts::default()
            },
        ),
        (3, EntryConflicts { starts_too_close: ids(&[1]), ..overlap("12:05", "13:00", &[2]) }),
    ],
)]
#[case::another_booking_after_the_last_of_the_chain(
    vec![of(X, busy(1, "10:00", "12:00")), of(X, busy(2, "12:00", "13:00")), of(Y, busy(3, "13:05", "14:00"))],
    1,
    vec![(2, ends(&[3])), (3, starts(&[2]))],
)]
#[case::after_the_break(vec![of(X, busy(1, "10:00", "12:00")), of(X, busy(2, "12:15", "13:00"))], 1, vec![])]
#[case::after_the_break_while_another_bookings_break_runs(
    vec![of(X, busy(1, "10:00", "12:00")), of(X, busy(2, "12:15", "13:00")), of(Y, busy(3, "10:30", "12:10"))],
    1,
    vec![
        (1, overlap("10:30", "12:00", &[3])),
        (2, starts(&[3])),
        (3, EntryConflicts { ends_too_close: ids(&[2]), ..overlap("10:30", "12:00", &[1]) }),
    ],
)]
#[case::standalone_entries(
    vec![busy(1, "10:00", "12:00"), busy(2, "12:00", "13:00")],
    1,
    vec![(1, ends(&[2])), (2, starts(&[1]))],
)]
#[case::two_changeovers_one_of_them_within_a_booking(
    vec![
        of(X, busy(1, "10:00", "12:00")),
        of(X, busy(2, "12:00", "13:00")),
        of(Y, busy(3, "10:00", "12:00")),
        of(Z, busy(4, "12:00", "13:00")),
    ],
    2,
    vec![(3, ends(&[4])), (4, starts(&[3]))],
)]
#[case::two_changeovers_one_of_them_within_a_booking_in_another_order(
    vec![
        of(Z, busy(4, "12:00", "13:00")),
        of(Y, busy(3, "10:00", "12:00")),
        of(X, busy(2, "12:00", "13:00")),
        of(X, busy(1, "10:00", "12:00")),
    ],
    2,
    vec![(3, ends(&[4])), (4, starts(&[3]))],
)]
#[case::across_midnight(
    vec![
        of(X, busy_across(1, (DAY, "23:00"), (DAY, "23:55"))),
        of(X, busy_across(2, (NEXT_DAY, "00:05"), (NEXT_DAY, "01:00"))),
    ],
    1,
    vec![],
)]
#[case::of_two_starts_at_once_the_lower_id_takes_the_break(
    vec![
        of(X, busy(1, "10:00", "12:00")),
        of(X, busy(3, "12:00", "13:00")),
        of(X, busy(2, "12:00", "13:00")),
        of(Y, busy(4, "10:00", "12:00")),
    ],
    2,
    vec![(3, starts(&[4])), (4, ends(&[3]))],
)]
#[case::a_second_start_of_the_booking_after_the_cut(
    vec![
        of(X, busy(1, "10:00", "12:00")),
        of(X, busy(2, "12:05", "13:00")),
        of(X, busy(3, "12:10", "13:00")),
        of(Y, busy(4, "10:00", "12:00")),
    ],
    2,
    vec![(3, starts(&[4])), (4, ends(&[3]))],
)]
#[case::one_start_takes_one_of_two_breaks(
    vec![
        of(X, busy(1, "10:00", "12:00")),
        of(X, busy(2, "10:00", "12:00")),
        of(X, busy(3, "12:00", "13:00")),
        of(Y, busy(4, "12:05", "13:00")),
    ],
    2,
    vec![(2, ends(&[4])), (4, starts(&[2]))],
)]
#[case::one_start_takes_one_of_two_breaks_in_another_order(
    vec![
        of(Y, busy(4, "12:05", "13:00")),
        of(X, busy(3, "12:00", "13:00")),
        of(X, busy(2, "10:00", "12:00")),
        of(X, busy(1, "10:00", "12:00")),
    ],
    2,
    vec![(2, ends(&[4])), (4, starts(&[2]))],
)]
#[case::of_two_breaks_ending_together_the_earlier_start_is_taken(
    vec![
        of(X, busy(1, "10:00", "12:00")),
        of(X, busy(2, "09:00", "12:00")),
        of(X, busy(3, "12:00", "13:00")),
        of(Y, busy(4, "12:05", "13:00")),
    ],
    2,
    vec![(1, ends(&[4])), (4, starts(&[1]))],
)]
#[case::the_start_takes_the_break_that_ended_last(
    vec![
        of(X, busy(1, "10:00", "11:58")),
        of(X, busy(2, "10:00", "12:00")),
        of(X, busy(3, "12:05", "13:00")),
        of(Y, busy(4, "12:07", "13:00")),
    ],
    2,
    vec![(1, ends(&[4])), (4, starts(&[1]))],
)]
#[case::the_start_takes_the_break_that_ended_last_the_other_way(
    vec![
        of(X, busy(1, "10:00", "12:00")),
        of(X, busy(2, "10:00", "11:58")),
        of(X, busy(3, "12:05", "13:00")),
        of(Y, busy(4, "12:07", "13:00")),
    ],
    2,
    vec![(2, ends(&[4])), (4, starts(&[2]))],
)]
fn the_entries_of_one_booking_follow_each_other_without_a_break(
    #[case] entries: Vec<Busy>,
    #[case] working: u8,
    #[case] expected: Vec<(u128, EntryConflicts)>,
) {
    assert_eq!(marked(&conflicts(&bound(&entries), people(working))), expected);
}

#[rstest]
#[case::right_after_its_bookings_entry(of(X, busy(9, "12:00", "13:00")), &[of(X, busy(1, "10:00", "12:00"))], EntryConflicts::default())]
#[case::standalone_right_after_a_bookings_entry(busy(9, "12:00", "13:00"), &[of(X, busy(1, "10:00", "12:00"))], starts(&[1]))]
#[case::edited_into_its_bookings_break(
    of(X, busy(2, "12:05", "13:00")),
    &[of(X, busy(1, "10:00", "12:00")), of(X, busy(2, "12:00", "13:00"))],
    EntryConflicts::default(),
)]
fn a_draft_follows_its_bookings_entry_without_a_break(
    #[case] draft: Busy,
    #[case] stored: &[Busy],
    #[case] expected: EntryConflicts,
) {
    assert_eq!(
        draft_conflicts(draft, Counted::Bound, &bound(stored), people(1)),
        expected
    );
}
