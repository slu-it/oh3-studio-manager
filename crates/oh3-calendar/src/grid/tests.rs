//! Tests of the grid's geometry.

use super::*;
use rstest::rstest;

/// A viewport whose body is 700 pt plus the day's two edges tall and whose columns share 700 pt: with the default 14
/// hours, an hour is 50 pt.
const VIEWPORT: Vec2 = vec2(TIME_AXIS_WIDTH + 700.0, CALENDAR_HEADER_HEIGHT + 700.0 + 2.0 * DAY_EDGE);
/// The body of [`VIEWPORT`].
const BODY: f32 = 700.0 + 2.0 * DAY_EDGE;
/// The top of 00:00's line: the header row and the edge.
const MIDNIGHT: f32 = CALENDAR_HEADER_HEIGHT + DAY_EDGE;

fn geometry(columns: usize, min_column: f32) -> Geometry {
    Geometry::new(VIEWPORT, columns, min_column, HourSpan::default())
}

#[test]
fn columns_share_the_width_beside_the_time_axis_equally() {
    let grid = geometry(7, 0.0);

    assert_eq!(grid.column_width, 100.0);
    assert_eq!(grid.columns, 7);
    assert_eq!(grid.width, VIEWPORT.x);
    assert_eq!(
        grid.column_rect(2),
        Rect::from_min_max(
            pos2(TIME_AXIS_WIDTH + 200.0, CALENDAR_HEADER_HEIGHT),
            pos2(
                TIME_AXIS_WIDTH + 300.0,
                CALENDAR_HEADER_HEIGHT + 1200.0 + 2.0 * DAY_EDGE
            )
        )
    );
}

#[rstest]
#[case::fit_wider_than_the_minimum(3, 700.0 / 3.0, VIEWPORT.x)]
#[case::too_many_keep_the_minimum_and_widen_the_content(10, 120.0, TIME_AXIS_WIDTH + 1200.0)]
fn studio_columns_are_at_least_their_minimum_wide(
    #[case] columns: usize,
    #[case] column_width: f32,
    #[case] width: f32,
) {
    let grid = geometry(columns, 120.0);

    assert_eq!(grid.column_width, column_width);
    assert_eq!(grid.width, width);
}

#[test]
fn without_columns_the_content_is_as_wide_as_the_viewport() {
    let grid = geometry(0, 120.0);

    assert_eq!((grid.columns, grid.column_width, grid.width), (0, 0.0, VIEWPORT.x));
}

#[test]
fn the_span_fills_the_body_and_the_content_is_a_whole_day_tall() {
    let grid = geometry(7, 0.0);

    assert_eq!(grid.hour_height, 50.0);
    assert_eq!(
        grid.content_size(),
        vec2(VIEWPORT.x, CALENDAR_HEADER_HEIGHT + 2.0 * DAY_EDGE + 24.0 * 50.0)
    );
}

#[rstest]
#[case::left_edge(TIME_AXIS_WIDTH, Some(0))]
#[case::inside_the_first(TIME_AXIS_WIDTH + 99.9, Some(0))]
#[case::second(TIME_AXIS_WIDTH + 100.0, Some(1))]
#[case::last(TIME_AXIS_WIDTH + 699.9, Some(6))]
#[case::on_the_time_axis(TIME_AXIS_WIDTH - 0.1, None)]
#[case::past_the_last(TIME_AXIS_WIDTH + 700.0, None)]
fn the_column_at_an_x(#[case] x: f32, #[case] expected: Option<usize>) {
    assert_eq!(geometry(7, 0.0).column_at(x), expected);
}

#[rstest]
#[case::inside(7, TIME_AXIS_WIDTH + 250.0, Some(2))]
#[case::left_of_the_first(7, -50.0, Some(0))]
#[case::right_of_the_last(7, TIME_AXIS_WIDTH + 900.0, Some(6))]
#[case::without_columns(0, TIME_AXIS_WIDTH + 50.0, None)]
fn the_nearest_column_to_an_x(#[case] columns: usize, #[case] x: f32, #[case] expected: Option<usize>) {
    assert_eq!(geometry(columns, 0.0).nearest_column(x), expected);
}

#[rstest]
#[case::midnight(0.0, MIDNIGHT)]
#[case::ten(600.0, MIDNIGHT + 500.0)]
#[case::quarter_past(615.0, MIDNIGHT + 512.5)]
#[case::end_of_day(1440.0, MIDNIGHT + 1200.0)]
fn minutes_go_down_by_the_hour_height_below_the_header_and_the_edge(#[case] minutes: f32, #[case] y: f32) {
    let grid = geometry(7, 0.0);

    assert_eq!(grid.y_at(minutes), y);
    assert_eq!(grid.minutes_at(y), minutes);
}

#[test]
fn a_block_of_no_length_is_drawn_a_minute_long() {
    let grid = geometry(7, 0.0);

    let rect = grid.block_rect(grid.column_rect(1), 600, 600, 0, 1);

    assert_eq!(rect, grid.block_rect(grid.column_rect(1), 600, 601, 0, 1));
}

#[rstest]
#[case::alone(0, 1, TIME_AXIS_WIDTH + 100.0, TIME_AXIS_WIDTH + 200.0)]
#[case::left_of_two(0, 2, TIME_AXIS_WIDTH + 100.0, TIME_AXIS_WIDTH + 150.0)]
#[case::right_of_two(1, 2, TIME_AXIS_WIDTH + 150.0, TIME_AXIS_WIDTH + 200.0)]
fn a_block_takes_its_lanes_share_of_the_column_inset_on_every_side(
    #[case] lane: usize,
    #[case] lanes: usize,
    #[case] left: f32,
    #[case] right: f32,
) {
    let grid = geometry(7, 0.0);

    let rect = grid.block_rect(grid.column_rect(1), 600, 720, lane, lanes);

    let lane_rect = Rect::from_min_max(pos2(left, MIDNIGHT + 500.0), pos2(right, MIDNIGHT + 600.0));
    assert_eq!(rect, lane_rect.shrink(BLOCK_INSET));
}

#[test]
fn the_shade_covers_the_top_edge_to_ten_and_ten_pm_to_the_bottom_edge() {
    let grid = geometry(7, 0.0);

    assert_eq!(
        grid.shade_bands(),
        [
            (CALENDAR_HEADER_HEIGHT, MIDNIGHT + 500.0),
            (MIDNIGHT + 1100.0, MIDNIGHT + 1200.0 + DAY_EDGE),
        ]
    );
}

#[rstest]
#[case::beside_exactly(&[42.0], 40.0, LabelPlace::Beside)]
#[case::a_point_short_beside(&[43.0], 40.0, LabelPlace::Under)]
#[case::one_date_of_the_row_too_wide(&[30.0, 43.0, 30.0], 40.0, LabelPlace::Under)]
#[case::every_date_with_room(&[30.0, 42.0], 40.0, LabelPlace::Beside)]
#[case::under_exactly(&[50.0], 88.0, LabelPlace::Under)]
#[case::a_point_short_under(&[50.0], 89.0, LabelPlace::Nowhere)]
fn a_rows_rest_day_labels_go_beside_the_dates_else_under_them_else_nowhere(
    #[case] dates: &[f32],
    #[case] label: f32,
    #[case] place: LabelPlace,
) {
    assert_eq!(label_place(dates.iter().copied(), label, 100.0), place);
}

#[test]
fn a_rest_days_column_is_shaded_whole_and_once() {
    let grid = geometry(7, 0.0);

    assert_eq!(grid.shaded(2, true), [grid.column_rect(2)]);
}

#[test]
fn another_days_column_is_shaded_in_its_two_bands() {
    let grid = geometry(7, 0.0);
    let column = grid.column_rect(2);

    assert_eq!(
        grid.shaded(2, false),
        grid.shade_bands()
            .map(|(top, bottom)| Rect::from_x_y_ranges(column.x_range(), top..=bottom))
    );
}

#[rstest]
#[case::room(CALENDAR_HEADER_HEIGHT + 700.0, 700.0)]
#[case::shorter_than_the_header(CALENDAR_HEADER_HEIGHT - 10.0, 0.0)]
fn the_body_is_the_viewport_less_the_header(#[case] viewport: f32, #[case] expected: f32) {
    assert_eq!(body_height(viewport), expected);
}

#[rstest]
#[case::nine(9.0, 50.0, 450.0)]
#[case::clamped_to_the_end(23.0, 50.0, 500.0 + 2.0 * DAY_EDGE)]
#[case::clamped_to_the_start(-1.0, 50.0, 0.0)]
// 24 hours fill the body: only the two edges are left to scroll.
#[case::whole_day(9.0, 700.0 / 24.0, 2.0 * DAY_EDGE)]
fn the_top_hour_offset_stays_in_the_scroll_range(#[case] hour: f32, #[case] hour_height: f32, #[case] expected: f32) {
    assert!((offset_for_top(hour, hour_height, 700.0) - expected).abs() < 1e-3);
}

#[rstest]
// The edge above 00:00 lies between the offset and the hours.
#[case::half_the_body_below(450.0 + DAY_EDGE, 50.0, 16.0)]
// Before the first frame has measured the body there are no hours to centre: the default top hour.
#[case::no_hour_height_yet(450.0, 0.0, 9.0)]
fn the_centre_hour_is_half_the_body_below_the_offset(#[case] offset: f32, #[case] hour_height: f32, #[case] hour: f32) {
    assert_eq!(centre_hour(offset, hour_height, 700.0), hour);
}

#[rstest]
#[case::free(12.0, 130.0 + DAY_EDGE)]
#[case::clamped_to_the_start(2.0, 0.0)]
#[case::clamped_to_the_end(22.0, 24.0 * 40.0 - 700.0 + 2.0 * DAY_EDGE)]
fn the_centre_hour_offset_stays_in_the_scroll_range(#[case] hour: f32, #[case] expected: f32) {
    assert_eq!(offset_for_centre(hour, 40.0, 700.0), expected);
}

#[rstest]
#[case::free(6.0, 100.0, 140.0 + DAY_EDGE)]
#[case::at_the_top_edge(6.0, 0.0, 240.0 + DAY_EDGE)]
#[case::clamped_to_the_start(2.0, 100.0, 0.0)]
#[case::clamped_to_the_end(22.0, 100.0, 24.0 * 40.0 - 700.0 + 2.0 * DAY_EDGE)]
fn the_anchor_offset_puts_the_hour_where_the_pointer_is_and_stays_in_the_scroll_range(
    #[case] hour: f32,
    #[case] from_top: f32,
    #[case] expected: f32,
) {
    assert_eq!(offset_for_anchor(hour, from_top, 40.0, 700.0), expected);
}

#[test]
fn zooming_in_keeps_the_hour_in_the_middle_of_the_body() {
    let (body, before) = (BODY, 50.0);
    let after = HourSpan::default().zoom_in().hour_height(body - 2.0 * DAY_EDGE);
    let middle = centre_hour(450.0, before, body);

    let offset = offset_for_centre(middle, after, body);

    assert!((centre_hour(offset, after, body) - 16.0).abs() < 1e-3, "{offset}");
}

#[rstest]
#[case::first_frame_has_no_last_height(0.0, 20.0, false)]
#[case::unchanged(20.0, 20.0, false)]
#[case::rounding(20.0, 20.005, false)]
#[case::exactly_the_tolerance(0.01, 0.02, false)]
#[case::taller(20.0, 20.5, true)]
#[case::shorter(20.5, 20.0, true)]
fn a_change_of_a_height_is_one_the_first_frame_does_not_have(
    #[case] last: f32,
    #[case] now: f32,
    #[case] changed: bool,
) {
    assert_eq!(height_changed(last, now), changed);
}

#[rstest]
#[case::short(300.0)]
#[case::default(700.0)]
#[case::tall(1100.0)]
fn the_default_span_puts_nine_and_eleven_pm_an_edge_inside_the_body(#[case] body: f32) {
    let viewport = vec2(TIME_AXIS_WIDTH + 700.0, CALENDAR_HEADER_HEIGHT + body);
    let grid = Geometry::new(viewport, 7, 0.0, HourSpan::default());
    let offset = offset_for_top(9.0, grid.hour_height, body);

    let nine = grid.y_at(9.0 * 60.0) - offset;
    let eleven_pm = grid.y_at(23.0 * 60.0) - offset;

    assert!((nine - (CALENDAR_HEADER_HEIGHT + DAY_EDGE)).abs() < 1e-3, "{nine}");
    assert!(
        (eleven_pm - (CALENDAR_HEADER_HEIGHT + body - DAY_EDGE)).abs() < 1e-3,
        "{eleven_pm}"
    );
}

#[test]
fn the_scroll_range_ends_where_the_bottom_edge_meets_the_body_s_bottom() {
    assert_eq!(max_offset(50.0, 700.0), 24.0 * 50.0 + 2.0 * DAY_EDGE - 700.0);
}

#[rstest]
#[case::midnight(0.0)]
#[case::quarter_past_ten(615.0)]
#[case::end_of_day(1440.0)]
fn minutes_at_inverts_y_at_over_the_edge(#[case] minutes: f32) {
    let grid = geometry(7, 0.0);

    assert!((grid.minutes_at(grid.y_at(minutes)) - minutes).abs() < 1e-3);
}

#[test]
fn a_y_in_an_edge_is_before_midnight_or_after_the_end_of_the_day() {
    let grid = geometry(7, 0.0);

    assert!((grid.minutes_at(MIDNIGHT) - 0.0).abs() < 1e-3);
    assert!(grid.minutes_at(CALENDAR_HEADER_HEIGHT + 1.0) < 0.0);
    assert!(grid.minutes_at(grid.content_size().y - 1.0) > 1440.0);
}

#[rstest]
#[case::quarter_past_ten(0, 615.0, 0, 41)]
#[case::just_before_it(0, 614.9, 0, 40)]
#[case::second_column(1, 600.0, 1, 40)]
#[case::edge_above_midnight(0, -3.0, 0, 0)]
#[case::last_quarter(0, 1439.0, 0, 95)]
#[case::edge_below_the_end_of_the_day(0, 1445.0, 0, 95)]
fn a_click_on_the_body_is_the_quarter_at_or_before_it_in_its_column(
    #[case] column: usize,
    #[case] minutes: f32,
    #[case] expected_column: usize,
    #[case] quarter: u8,
) {
    let grid = geometry(7, 0.0);
    let pos = pos2(grid.column_rect(column).center().x, grid.y_at(minutes));

    assert_eq!(
        grid.slot_at(pos),
        Some((expected_column, Quarter::new(quarter).unwrap()))
    );
}

#[rstest]
#[case::header_row(pos2(TIME_AXIS_WIDTH + 10.0, CALENDAR_HEADER_HEIGHT - 1.0))]
#[case::time_axis(pos2(TIME_AXIS_WIDTH - 1.0, MIDNIGHT + 100.0))]
#[case::right_of_the_columns(pos2(TIME_AXIS_WIDTH + 700.0, MIDNIGHT + 100.0))]
fn a_click_outside_the_columns_or_in_the_header_is_no_slot(#[case] pos: Pos2) {
    assert_eq!(geometry(7, 0.0).slot_at(pos), None);
}

#[test]
fn the_first_pixel_below_the_header_row_is_the_first_slot_of_the_day() {
    let grid = geometry(7, 0.0);
    let pos = pos2(grid.column_rect(0).center().x, CALENDAR_HEADER_HEIGHT);

    assert_eq!(grid.slot_at(pos), Some((0, Quarter::new(0).unwrap())));
}

#[rstest]
#[case::room_for_the_span(14.0 * MIN_HOUR_HEIGHT + 14.0, MIN_HOUR_HEIGHT + 1.0)]
#[case::just_enough(14.0 * MIN_HOUR_HEIGHT, MIN_HOUR_HEIGHT)]
#[case::too_low_for_the_span(100.0, MIN_HOUR_HEIGHT)]
#[case::no_body_at_all(-50.0, MIN_HOUR_HEIGHT)]
fn an_hour_is_never_lower_than_its_label_needs(#[case] hours: f32, #[case] hour_height: f32) {
    let viewport = vec2(VIEWPORT.x, CALENDAR_HEADER_HEIGHT + 2.0 * DAY_EDGE + hours);

    let grid = Geometry::new(viewport, 7, 0.0, HourSpan::default());

    assert!((grid.hour_height - hour_height).abs() < 1e-3, "{}", grid.hour_height);
}
