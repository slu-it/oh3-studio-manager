//! Tests of which columns a table shows and where.

use super::*;
use rstest::rstest;

fn column(key: char, width: Width, rank: u8) -> Column<char> {
    Column {
        key,
        title: key.to_string(),
        width,
        rank,
        sortable: true,
        centered: false,
    }
}

fn fixed(key: char, width: f32, rank: u8) -> Column<char> {
    column(key, Width::Fixed(width), rank)
}

fn share(key: char, weight: f32, min: f32, rank: u8) -> Column<char> {
    column(key, Width::Share { weight, min }, rank)
}

/// The columns shown in a row with `room` for them (its edges left out), as key, left and right.
fn laid_out(room: f32, columns: &[Column<char>], actions: bool) -> Vec<(char, f32, f32)> {
    layout(room + 2.0 * 8.0, columns, actions)
        .into_iter()
        .map(|(key, x)| (key, x.min, x.max))
        .collect()
}

#[test]
fn fixed_columns_get_their_width_side_by_side_from_8_points_on() {
    let columns = [fixed('a', 100.0, 0), fixed('b', 50.0, 1)];

    assert_eq!(
        laid_out(400.0, &columns, false),
        [('a', 8.0, 108.0), ('b', 108.0, 158.0)]
    );
}

#[test]
fn shares_split_what_the_fixed_columns_leave_by_weight() {
    let columns = [
        share('a', 2.0, 150.0, 0),
        fixed('b', 100.0, 0),
        share('c', 1.0, 50.0, 0),
    ];

    assert_eq!(
        laid_out(400.0, &columns, false),
        [('a', 8.0, 208.0), ('b', 208.0, 308.0), ('c', 308.0, 408.0)]
    );
}

// 'b' would get 55 of the 220 points. Its minimum leaves 120 to the others, so 'a' (80) falls below its own in turn.
#[test]
fn a_share_below_its_minimum_gets_the_minimum_and_the_others_split_the_rest() {
    let columns = [
        share('a', 2.0, 90.0, 0),
        share('b', 1.0, 100.0, 0),
        share('c', 1.0, 10.0, 0),
    ];

    assert_eq!(
        laid_out(220.0, &columns, false),
        [('a', 8.0, 98.0), ('b', 98.0, 198.0), ('c', 198.0, 228.0)]
    );
}

/// Columns of 100 points each, by rank.
fn ranked(ranks: [u8; 4]) -> Vec<Column<char>> {
    let keys = ['a', 'b', 'c', 'd'];
    keys.into_iter()
        .zip(ranks)
        .map(|(key, rank)| fixed(key, 100.0, rank))
        .collect()
}

/// The keys of the columns shown in `room` points.
fn shown(room: f32, columns: &[Column<char>]) -> String {
    laid_out(room, columns, false)
        .into_iter()
        .map(|(key, _, _)| key)
        .collect()
}

#[rstest]
#[case::all_fit_exactly(400.0, "abcd")]
#[case::the_highest_rank_goes_first(399.0, "acd")]
#[case::then_the_next(299.0, "ad")]
#[case::until_they_fit(199.0, "a")]
fn columns_that_do_not_fit_are_dropped_from_the_highest_rank_on(#[case] room: f32, #[case] keys: &str) {
    assert_eq!(shown(room, &ranked([0, 3, 2, 1])), keys);
}

#[test]
fn of_two_columns_of_the_same_rank_the_later_is_dropped() {
    assert_eq!(shown(300.0, &ranked([0, 2, 2, 1])), "abd");
}

#[test]
fn a_column_of_rank_0_is_never_dropped() {
    assert_eq!(shown(150.0, &ranked([0, 1, 0, 1])), "ac");
}

#[test]
fn columns_of_rank_0_that_do_not_fit_share_what_there_is() {
    let columns = [share('a', 1.0, 300.0, 0), fixed('b', 100.0, 0), fixed('c', 50.0, 1)];

    assert_eq!(
        laid_out(200.0, &columns, false),
        [('a', 8.0, 158.0), ('b', 158.0, 208.0)]
    );
}

#[test]
fn with_row_actions_the_columns_end_before_the_pencil() {
    let columns = [share('a', 1.0, 50.0, 0), fixed('b', 100.0, 1)];

    // 88 points for the two icon buttons.
    assert_eq!(
        laid_out(300.0, &columns, true),
        [('a', 8.0, 120.0), ('b', 120.0, 220.0)]
    );
    assert_eq!(laid_out(237.0, &columns, true), [('a', 8.0, 157.0)]);
}

#[test]
fn a_row_too_narrow_for_its_icons_gives_its_columns_no_width() {
    assert_eq!(
        layout(50.0, &[fixed('a', 100.0, 0)], true),
        [('a', Rangef::new(8.0, 8.0))]
    );
}
