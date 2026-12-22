//! Tests of the month view's geometry and ordering.

use super::*;
use crate::style::{MONTH_CELL_PADDING, MONTH_CHIP_GAP, MONTH_CHIP_HEIGHT, MONTH_NUMBER_ROW};
use crate::test_support::{TODAY, entry};
use egui::{pos2, vec2};
use jiff::civil::date;
use oh3_ui::test_support::studio;
use rstest::rstest;

/// The cell height that fits exactly `chips` chip lines.
fn height_for(chips: u16) -> f32 {
    let lines = f32::from(chips);
    MONTH_NUMBER_ROW + MONTH_CELL_PADDING + lines * MONTH_CHIP_HEIGHT + (lines - 1.0).max(0.0) * MONTH_CHIP_GAP
}

#[rstest]
#[case::all_six(6, 100.0)]
#[case::three(3, 200.0)]
#[case::two(2, 300.0)]
fn the_weeks_on_screen_share_the_body_height(#[case] weeks: u8, #[case] expected: f32) {
    assert_eq!(row_height(600.0, MonthWeeks::from_stored(weeks)), expected);
}

#[test]
fn the_content_is_six_rows_tall() {
    assert_eq!(content_height(100.0), 600.0);
}

#[rstest]
#[case::first(0, pos2(0.0, 0.0))]
#[case::second_row_second_day(8, pos2(100.0, 100.0))]
#[case::last(41, pos2(600.0, 500.0))]
fn cells_tile_seven_columns_by_six_rows(#[case] index: usize, #[case] min: egui::Pos2) {
    assert_eq!(
        cell_rect(index, 700.0, 100.0),
        Rect::from_min_size(min, vec2(100.0, 100.0))
    );
}

#[rstest]
#[case::none_fit(height_for(1) - 0.5, 0)]
#[case::one(height_for(1), 1)]
#[case::two_with_a_gap(height_for(2), 2)]
#[case::almost_three(height_for(3) - 0.5, 2)]
#[case::three(height_for(3), 3)]
#[case::only_the_number(MONTH_NUMBER_ROW, 0)]
#[case::flat(0.0, 0)]
fn the_chips_that_fit_are_counted_below_the_day_number(#[case] height: f32, #[case] expected: usize) {
    assert_eq!(capacity(height), expected);
}

#[rstest]
#[case::none(0, 3, 0, 0)]
#[case::fewer_than_fit(2, 3, 2, 0)]
#[case::exactly_fit(3, 3, 3, 0)]
#[case::one_too_many(4, 3, 2, 2)]
#[case::many_too_many(9, 3, 2, 7)]
#[case::room_for_one_line(2, 1, 0, 2)]
#[case::no_room(2, 0, 0, 2)]
fn chips_that_do_not_fit_make_room_for_the_more_line(
    #[case] total: usize,
    #[case] capacity: u16,
    #[case] shown: usize,
    #[case] more: usize,
) {
    assert_eq!(fit(total, height_for(capacity)), Fit { shown, more });
}

#[rstest]
#[case::the_month_itself(date(2026, 12, 1), false)]
#[case::its_last_day(date(2026, 12, 31), false)]
#[case::the_month_before(date(2026, 11, 30), true)]
#[case::the_month_after(date(2027, 1, 1), true)]
#[case::the_same_month_in_another_year(date(2025, 12, 15), true)]
fn days_of_other_months_are_told_apart(#[case] day: Date, #[case] other: bool) {
    assert_eq!(is_other_month(day, (2026, 12)), other);
}

#[test]
fn chips_are_ordered_by_start_then_sidebar_place_then_id() {
    // Sidebar order: 2, 1, 3.
    let studios = [studio(2, "B"), studio(1, "A"), studio(3, "C")];
    let late = entry(1, 2, TODAY, "14:00", "15:00", "late", None);
    let same_studio_b = entry(5, 2, TODAY, "10:00", "11:00", "same B, higher id", None);
    let studio_b = entry(4, 2, TODAY, "10:00", "11:00", "B", None);
    let studio_a = entry(9, 1, TODAY, "10:00", "11:00", "A", None);
    let early_c = entry(8, 3, TODAY, "09:00", "10:00", "C", None);
    let mut chips: Vec<Touching<'_>> = [&late, &studio_a, &same_studio_b, &early_c, &studio_b]
        .into_iter()
        .map(|entry| (entry, 0, 0))
        .collect();
    for (chip, start) in chips.iter_mut().zip([840, 600, 600, 540, 600]) {
        chip.1 = start;
    }

    sort_chips(&mut chips, &studios);

    let titles: Vec<_> = chips.iter().map(|(entry, ..)| entry.id).collect();
    assert_eq!(
        titles,
        [early_c.id, studio_b.id, same_studio_b.id, studio_a.id, late.id]
    );
}

fn cell(height: f32) -> Rect {
    Rect::from_min_size(pos2(40.0, 70.0), vec2(120.0, height))
}

#[rstest]
#[case::shorter_than_the_number_row(22.0, 22.0)]
#[case::as_tall_as_the_number_row_and_a_bit(30.0, MONTH_NUMBER_ROW)]
fn the_plus_n_line_of_a_cell_without_a_chip_line_is_right_of_the_number_in_its_row(
    #[case] height: f32,
    #[case] row: f32,
) {
    let cell = cell(height);
    assert_eq!(capacity(height), 0);

    let (rect, align) = more_line(cell, 0);

    assert_eq!(align, Align2::RIGHT_CENTER);
    let left = cell.left() + MONTH_CELL_PADDING + MONTH_NUMBER_CIRCLE;
    assert_eq!(
        (rect.left(), rect.top(), rect.right(), rect.height()),
        (left, cell.top(), cell.right() - MONTH_CELL_PADDING, row)
    );
}

#[rstest]
#[case::one_line_with_no_chip_shown(55.0, 0)]
#[case::after_one_chip(80.0, 1)]
#[case::after_three_chips(height_for(4), 3)]
fn the_plus_n_line_of_a_cell_with_chip_lines_follows_the_last_chip_left_aligned(
    #[case] height: f32,
    #[case] shown: usize,
) {
    let cell = cell(height);
    assert!(capacity(height) > 0);

    let (rect, align) = more_line(cell, shown);

    assert_eq!(align, Align2::LEFT_CENTER);
    assert_eq!(rect, line_rect(cell, shown));
}

#[rstest]
#[case::narrower(39.0, 40.0, true)]
#[case::exactly(40.0, 40.0, true)]
#[case::wider(40.5, 40.0, false)]
fn a_text_fits_up_to_exactly_its_room(#[case] width: f32, #[case] room: f32, #[case] expected: bool) {
    assert_eq!(fits(width, room), expected);
}

/// The room right of the day number in a cell 100 wide: from the circle's right to the padding.
const NUMBER_ROOM: f32 = 100.0 - 2.0 * MONTH_CELL_PADDING - crate::style::MONTH_NUMBER_CIRCLE;

#[rstest]
#[case::room_to_spare(NUMBER_ROOM - 10.0, true)]
#[case::exactly(NUMBER_ROOM, true)]
#[case::a_point_too_wide(NUMBER_ROOM + 1.0, false)]
fn the_label_goes_right_of_the_number_on_its_middle_line_only_where_it_fits(#[case] width: f32, #[case] fits: bool) {
    let cell = Rect::from_min_size(pos2(300.0, 200.0), vec2(100.0, 90.0));

    let anchor = label_anchor(cell, width);

    let middle = MONTH_CELL_PADDING + crate::style::MONTH_NUMBER_CIRCLE / 2.0;
    assert_eq!(anchor, fits.then_some(pos2(400.0 - MONTH_CELL_PADDING, 200.0 + middle)));
}
