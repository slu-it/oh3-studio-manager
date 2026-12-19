//! Tests of the staffing marks' tape: the rounded block's corners, the text's inset and the stripes.

use super::tests::{DAY, bar, block, conflicts, span, y_at};
use super::*;
use egui::vec2;
use oh3_core::day_range;
use oh3_ui::staffing_colors::ConflictKind::Overlap;
use rstest::rstest;

fn in_rounded(block: Rect, point: Pos2) -> bool {
    let inner = block.shrink(BLOCK_CORNER);
    let nearest = pos2(
        point.x.clamp(inner.left(), inner.right()),
        point.y.clamp(inner.top(), inner.bottom()),
    );
    block.expand(0.001).contains(point) && point.distance(nearest) <= BLOCK_CORNER + 0.001
}

fn bounds(points: &[Pos2]) -> Rect {
    Rect::from_points(points)
}

#[test]
fn a_bar_along_the_top_is_cut_to_the_rounded_corners() {
    let block = block(600, 720);
    let top = Rect::from_min_max(block.min, pos2(block.right(), block.top() + BAR));

    let points = clipped(block, top);

    assert!(points.iter().all(|point| in_rounded(block, *point)), "{points:?}");
    assert_eq!(bounds(&points), top);
    // The corner itself is cut away.
    assert!(!points.contains(&block.min), "{points:?}");
}

#[test]
fn a_bar_away_from_the_corners_keeps_its_four_corners() {
    let block = block(600, 720);
    let side = Rect::from_min_max(pos2(100.0, 630.0), pos2(104.0, 660.0));

    let mut points = clipped(block, side);
    points.sort_by(|a, b| (a.x, a.y).partial_cmp(&(b.x, b.y)).unwrap());

    assert_eq!(
        points,
        [
            pos2(100.0, 630.0),
            pos2(100.0, 660.0),
            pos2(104.0, 630.0),
            pos2(104.0, 660.0)
        ]
    );
}

const fn inset(left: f32, top: f32, right: f32, bottom: f32) -> Inset {
    Inset {
        left,
        top,
        right,
        bottom,
    }
}

#[rstest]
#[case::the_top_bar_moves_the_text_down(true, false, false, inset(0.0, 6.0, 0.0, 0.0))]
#[case::the_bottom_bar_ends_the_text_sooner(false, true, false, inset(0.0, 0.0, 0.0, 6.0))]
#[case::side_bars_narrow_it_on_both_sides(false, false, true, inset(6.0, 0.0, 6.0, 0.0))]
#[case::all_three_together(true, true, true, inset(6.0, 6.0, 6.0, 6.0))]
fn the_text_keeps_a_bar_thickness_from_each_edge_that_carries_a_bar(
    #[case] top: bool,
    #[case] bottom: bool,
    #[case] overlap: bool,
    #[case] expected: Inset,
) {
    let time = span((DAY, "10:00"), (DAY, "12:00"));
    let overlaps = if overlap {
        vec![span((DAY, "10:30"), (DAY, "11:00"))]
    } else {
        vec![]
    };

    let marked = marked(
        &conflicts(top, bottom, overlaps),
        (&time, &day_range(DAY)),
        block(600, 720),
        y_at,
        false,
    );

    assert_eq!(marked.map(|marked| marked.inset), Some(expected));
}

#[test]
fn a_chips_stripe_is_4_wide_and_its_text_keeps_that_from_the_left_edge() {
    let chip = Rect::from_min_max(pos2(10.0, 20.0), pos2(110.0, 36.0));
    let marks = PartMarks {
        overlaps: vec![(0, 60)],
        ..PartMarks::default()
    };

    let stripe = stripe(chip, &marks, false).unwrap();

    assert_eq!(stripe.bars, [bar(Overlap, [10.0, 20.0, 14.0, 36.0])]);
    assert_eq!(stripe.inset, inset(4.0, 0.0, 0.0, 0.0));
}

#[test]
fn an_inset_moves_each_edge_of_a_rect_in() {
    let rect = Rect::from_min_max(pos2(10.0, 20.0), pos2(110.0, 120.0));

    assert_eq!(
        inset(1.0, 2.0, 3.0, 4.0).apply(rect),
        Rect::from_min_max(pos2(11.0, 22.0), pos2(107.0, 116.0))
    );
}

/// `points` as whole thousandths of a point, sorted: polygons are the same when their corners are, wherever they start.
fn corners(points: &[Pos2]) -> Vec<(i32, i32)> {
    // Coordinates of a few hundred points: thousandths fit an i32 whole.
    #[allow(clippy::cast_possible_truncation)]
    let thousandths = |value: f32| (value * 1000.0).round() as i32;
    let mut corners: Vec<(i32, i32)> = points
        .iter()
        .map(|point| (thousandths(point.x), thousandths(point.y)))
        .collect();
    corners.sort_unstable();
    corners
}

fn expected(points: &[[f32; 2]]) -> Vec<(i32, i32)> {
    corners(&points.iter().map(|[x, y]| pos2(*x, *y)).collect::<Vec<_>>())
}

/// A block 160 × 100 at (100, 101): its stripes run along x + y = 201 + 8 n, 4 pt wide.
fn wide_block() -> Rect {
    Rect::from_min_max(pos2(100.0, 101.0), pos2(260.0, 201.0))
}

#[test]
fn the_stripes_of_a_top_bar_are_4_wide_8_apart_and_rise_to_the_right() {
    // 60 × 6, from x 126: the stripe from 225 to 229 starts in the bar's top left corner, the next is whole.
    let bar = Rect::from_min_max(pos2(126.0, 101.0), pos2(186.0, 107.0));

    let stripes = tape_stripes(bar, wide_block());

    assert_eq!(
        stripes.iter().take(2).map(|stripe| corners(stripe)).collect::<Vec<_>>(),
        [
            expected(&[[126.0, 101.0], [128.0, 101.0], [126.0, 103.0]]),
            expected(&[[132.0, 101.0], [136.0, 101.0], [130.0, 107.0], [126.0, 107.0]]),
        ]
    );
    // From x + y = 227 to 293: stripes of 225, 233, ..., 289.
    assert_eq!(stripes.len(), 9);
}

#[test]
fn the_stripes_of_a_side_bar_are_4_wide_8_apart_along_it_and_rise_to_the_right() {
    // 6 × 60, from y 127.
    let bar = Rect::from_min_max(pos2(100.0, 127.0), pos2(106.0, 187.0));

    let stripes = tape_stripes(bar, wide_block());

    assert_eq!(
        stripes.iter().take(2).map(|stripe| corners(stripe)).collect::<Vec<_>>(),
        [
            expected(&[[100.0, 127.0], [102.0, 127.0], [100.0, 129.0]]),
            expected(&[[100.0, 133.0], [100.0, 137.0], [106.0, 131.0], [106.0, 127.0]]),
        ]
    );
}

#[test]
fn a_stripe_across_the_blocks_rounded_corner_is_cut_to_it() {
    let block = wide_block();
    let top = Rect::from_min_max(block.min, pos2(block.left() + 60.0, block.top() + BAR));

    let stripes = tape_stripes(top, block);

    // The first stripe holds the corner point, the others lie clear of it.
    let first = stripes.first().expect("a stripe at the corner");
    assert!(first.iter().all(|point| in_rounded(block, *point)), "{first:?}");
    assert!(!first.contains(&block.min), "{first:?}");
    assert!(first.len() > 3, "the arc is part of it: {first:?}");
    for stripe in &stripes {
        assert!(stripe.iter().all(|point| in_rounded(block, *point)), "{stripe:?}");
    }
}

#[test]
fn a_bar_outside_the_block_has_no_stripes() {
    let bar = Rect::from_min_max(pos2(300.0, 101.0), pos2(360.0, 107.0));

    assert_eq!(tape_stripes(bar, wide_block()), Vec::<Vec<Pos2>>::new());
}

#[rstest]
#[case::sideways(vec2(13.5, 0.0))]
#[case::to_the_origin_where_the_anchor_is_0(vec2(-100.0, -101.0))]
#[case::above_it_where_the_anchor_is_negative(vec2(-100.0, -401.0))]
fn the_stripes_keep_their_place_on_a_block_that_moves(#[case] by: egui::Vec2) {
    let bar = Rect::from_min_max(pos2(126.0, 101.0), pos2(186.0, 107.0));

    let before = tape_stripes(bar, wide_block());
    let after = tape_stripes(bar.translate(by), wide_block().translate(by));

    let moved: Vec<_> = before
        .iter()
        .map(|stripe| corners(&stripe.iter().map(|point| *point + by).collect::<Vec<_>>()))
        .collect();
    assert_eq!(after.iter().map(|stripe| corners(stripe)).collect::<Vec<_>>(), moved);
    assert_eq!(moved.len(), 9);
}
