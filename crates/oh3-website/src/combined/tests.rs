use std::collections::BTreeMap;

use jiff::civil::{Date, date};
use oh3_core::{DayBusy, StudioId};
use rstest::rstest;
use uuid::Uuid;

use super::*;

const DAY: Date = date(2026, 12, 21);

/// A studio's calendar with the given parts on `DAY` (hours and minutes as minutes: `h(10)` is 10:00).
fn studio(n: u128, parts: &[(u16, u16)]) -> StudioCalendar {
    let days = if parts.is_empty() {
        BTreeMap::new()
    } else {
        let parts = parts.iter().map(|&(from, until)| DayBusy { from, until }).collect();
        BTreeMap::from([(DAY, parts)])
    };
    StudioCalendar {
        studio: StudioId(Uuid::from_u128(n)),
        name: format!("S{n}"),
        color: String::new(),
        text: String::new(),
        days,
    }
}

const fn h(hour: u16) -> u16 {
    hour * 60
}

fn piece(from: u16, until: u16, studios: &[usize]) -> Piece {
    Piece {
        from,
        until,
        studios: studios.to_vec(),
    }
}

type Parts = Vec<(u16, u16)>;

#[rstest]
#[case::overlap_in_the_middle(
    vec![vec![(h(10), h(12))], vec![(h(11), h(13))]],
    vec![piece(h(10), h(11), &[0]), piece(h(11), h(12), &[0, 1]), piece(h(12), h(13), &[1])]
)]
#[case::two_ending_together(
    vec![vec![(h(10), h(12))], vec![(h(11), h(12))]],
    vec![piece(h(10), h(11), &[0]), piece(h(11), h(12), &[0, 1])]
)]
#[case::one_splitting(
    vec![vec![(h(10), h(12))], vec![(h(10), h(11))]],
    vec![piece(h(10), h(11), &[0, 1]), piece(h(11), h(12), &[0])]
)]
#[case::touching_another_studio(
    vec![vec![(h(10), h(12))], vec![(h(12), h(13))]],
    vec![piece(h(10), h(12), &[0]), piece(h(12), h(13), &[1])]
)]
#[case::joining(
    vec![vec![(h(10), h(12))], vec![(h(10), h(12))]],
    vec![piece(h(10), h(12), &[0, 1])]
)]
#[case::one_inside_the_other(
    vec![vec![(h(9), h(14))], vec![(h(10), h(11))]],
    vec![piece(h(9), h(10), &[0]), piece(h(10), h(11), &[0, 1]), piece(h(11), h(14), &[0])]
)]
#[case::the_second_starts_first(
    vec![vec![(h(11), h(13))], vec![(h(10), h(12))]],
    vec![piece(h(10), h(11), &[1]), piece(h(11), h(12), &[0, 1]), piece(h(12), h(13), &[0])]
)]
#[case::apart(
    vec![vec![(h(10), h(11))], vec![(h(13), h(14))]],
    vec![piece(h(10), h(11), &[0]), piece(h(13), h(14), &[1])]
)]
#[case::touching_parts_of_one_studio_are_one_piece(
    vec![vec![(h(10), h(11)), (h(11), h(12))]],
    vec![piece(h(10), h(12), &[0])]
)]
#[case::one_studio_busy_twice_with_a_gap(
    vec![vec![(h(10), h(11)), (h(13), h(14))]],
    vec![piece(h(10), h(11), &[0]), piece(h(13), h(14), &[0])]
)]
#[case::a_studio_with_no_days(
    vec![vec![(h(10), h(11))], vec![]],
    vec![piece(h(10), h(11), &[0])]
)]
#[case::three_studios_all_busy(
    vec![vec![(h(10), h(12))], vec![(h(10), h(12))], vec![(h(10), h(12))]],
    vec![piece(h(10), h(12), &[0, 1, 2])]
)]
#[case::three_studios_staggered(
    vec![vec![(h(10), h(12))], vec![(h(11), h(13))], vec![(h(9), h(10))]],
    vec![
        piece(h(9), h(10), &[2]),
        piece(h(10), h(11), &[0]),
        piece(h(11), h(12), &[0, 1]),
        piece(h(12), h(13), &[1]),
    ]
)]
#[case::pieces_are_sorted_by_time(
    vec![vec![(h(14), h(15)), (h(8), h(9))], vec![(h(10), h(11))]],
    vec![piece(h(8), h(9), &[0]), piece(h(10), h(11), &[1]), piece(h(14), h(15), &[0])]
)]
#[case::the_whole_day_and_midnight(
    vec![vec![(0, 1440)], vec![(1380, 1440)]],
    vec![piece(0, 1380, &[0]), piece(1380, 1440, &[0, 1])]
)]
fn a_day_is_cut_where_the_set_of_busy_studios_changes(#[case] studios: Vec<Parts>, #[case] expected: Vec<Piece>) {
    let calendars: Vec<StudioCalendar> = studios
        .iter()
        .enumerate()
        .map(|(index, parts)| studio(index as u128 + 1, parts))
        .collect();
    assert_eq!(combined(&calendars), BTreeMap::from([(DAY, expected)]));
}

#[test]
fn no_studios_give_no_days() {
    assert_eq!(combined(&[]), BTreeMap::new());
}

#[test]
fn studios_without_busy_time_give_no_days() {
    assert_eq!(combined(&[studio(1, &[]), studio(2, &[])]), BTreeMap::new());
}

#[test]
fn a_day_only_one_studio_has_keeps_its_index() {
    let mut second = studio(2, &[]);
    second.days.insert(
        date(2026, 12, 22),
        vec![DayBusy {
            from: h(9),
            until: h(10),
        }],
    );
    let days = combined(&[studio(1, &[(h(8), h(9))]), second]);
    assert_eq!(
        days,
        BTreeMap::from([
            (DAY, vec![piece(h(8), h(9), &[0])]),
            (date(2026, 12, 22), vec![piece(h(9), h(10), &[1])]),
        ])
    );
}

#[test]
fn days_are_cut_independently_and_a_day_with_an_empty_list_is_left_out() {
    let mut first = studio(1, &[(h(10), h(11))]);
    first.days.insert(date(2026, 12, 22), vec![]);
    let days = combined(&[first, studio(2, &[(h(10), h(11))])]);
    assert_eq!(days, BTreeMap::from([(DAY, vec![piece(h(10), h(11), &[0, 1])])]));
}

#[test]
fn a_studios_own_days_name_studio_zero_in_every_part() {
    let days = BTreeMap::from([(
        DAY,
        vec![DayBusy { from: 60, until: 120 }, DayBusy { from: 600, until: 660 }],
    )]);
    assert_eq!(
        own_pieces(&days),
        BTreeMap::from([(DAY, vec![piece(60, 120, &[0]), piece(600, 660, &[0])])])
    );
}
