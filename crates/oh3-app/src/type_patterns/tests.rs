//! Tests of the patterns' geometry, colour and names.

use super::*;
use egui::{Rect, pos2};
use rstest::rstest;

/// Whether `point` lies in `rect` with corners rounded by `radius`: within `radius` of the rect shrunk by it.
fn in_rounded(rect: Rect, radius: f32, point: Pos2) -> bool {
    let core = rect.shrink(radius);
    let nearest = point.clamp(core.min, core.max);
    point.distance(nearest) <= radius + 1e-4
}

#[rstest]
#[case::small_block(Rect::from_min_max(pos2(10.0, 20.0), pos2(110.0, 60.0)))]
#[case::short_block(Rect::from_min_max(pos2(0.0, 0.0), pos2(30.0, 12.0)))]
fn the_clip_keeps_its_corners_inside_the_rounded_block(
    #[case] rect: Rect,
    #[values(
        TypePattern::Plain,
        TypePattern::Stripes,
        TypePattern::ReverseStripes,
        TypePattern::Dots,
        TypePattern::WideStripes
    )]
    pattern: TypePattern,
) {
    let radius = 4.0;

    let clip = clip(rect, radius, pattern);

    for corner in [
        clip.left_top(),
        clip.right_top(),
        clip.left_bottom(),
        clip.right_bottom(),
    ] {
        assert!(
            in_rounded(rect, radius, corner),
            "{corner:?} of {clip:?} outside {rect:?}"
        );
    }
}

// The corners' r·(1 − 1/√2), plus half the line's width or the dot's radius, in from every side.
#[rstest]
#[case::plain(TypePattern::Plain, 0.0)]
#[case::stripes(TypePattern::Stripes, 1.5)]
#[case::reverse_stripes(TypePattern::ReverseStripes, 1.5)]
#[case::wide_stripes(TypePattern::WideStripes, 3.5)]
#[case::dots(TypePattern::Dots, 1.75)]
fn the_clip_is_inset_by_the_corners_and_half_the_line_or_the_dots_radius(
    #[case] pattern: TypePattern,
    #[case] extra: f32,
) {
    let rect = Rect::from_min_max(pos2(10.0, 20.0), pos2(110.0, 60.0));
    let inset = 4.0 * (1.0 - std::f32::consts::FRAC_1_SQRT_2) + extra;

    let clip = clip(rect, 4.0, pattern);

    assert!((clip.left() - rect.left() - inset).abs() < 1e-4, "{clip:?}");
    assert!((clip.top() - rect.top() - inset).abs() < 1e-4, "{clip:?}");
    assert!((rect.right() - clip.right() - inset).abs() < 1e-4, "{clip:?}");
    assert!((rect.bottom() - clip.bottom() - inset).abs() < 1e-4, "{clip:?}");
}

#[test]
fn stripes_rise_at_45_degrees_spacing_apart_and_cover_the_block() {
    let rect = Rect::from_min_max(pos2(10.0, 20.0), pos2(110.0, 60.0));
    let step = 8.0 * std::f32::consts::SQRT_2;

    let lines = lines(rect, 8.0, true);

    assert!(lines.len() > 1, "{lines:?}");
    // A line rising at 45° keeps x + y; consecutive lines differ in it by the spacing times √2.
    let sums: Vec<f32> = lines.iter().map(|[start, _]| start.x + start.y).collect();
    for [start, end] in &lines {
        assert!((end.x - start.x - rect.height()).abs() < 1e-3, "{start:?} {end:?}");
        assert!((start.y - end.y - rect.height()).abs() < 1e-3, "{start:?} {end:?}");
    }
    for pair in sums.windows(2) {
        assert!((pair[1] - pair[0] - step).abs() < 1e-3, "{sums:?}");
    }
    // The first line goes through the top left corner, the last within a step past the bottom right one.
    assert!((sums[0] - (rect.left() + rect.top())).abs() < 1e-3, "{sums:?}");
    let last = sums[sums.len() - 1];
    let corner = rect.right() + rect.bottom();
    assert!(last >= corner - step && last < corner + step, "{sums:?}");
}

#[test]
fn reverse_stripes_fall_at_45_degrees_spacing_apart_and_cover_the_block() {
    let rect = Rect::from_min_max(pos2(10.0, 20.0), pos2(110.0, 60.0));
    let step = 8.0 * std::f32::consts::SQRT_2;

    let lines = lines(rect, 8.0, false);

    assert!(lines.len() > 1, "{lines:?}");
    // A line falling at 45° keeps x − y, and runs from the rect's top to its bottom, as far right as down.
    let keeps: Vec<f32> = lines.iter().map(|[start, _]| start.x - start.y).collect();
    for [start, end] in &lines {
        assert!((start.y - rect.top()).abs() < 1e-3, "{start:?} {end:?}");
        assert!((end.y - rect.bottom()).abs() < 1e-3, "{start:?} {end:?}");
        assert!((end.x - start.x - rect.height()).abs() < 1e-3, "{start:?} {end:?}");
    }
    for pair in keeps.windows(2) {
        assert!((pair[1] - pair[0] - step).abs() < 1e-3, "{keeps:?}");
    }
    // The first line goes through the bottom left corner, the last within a step past the top right one.
    assert!((keeps[0] - (rect.left() - rect.bottom())).abs() < 1e-3, "{keeps:?}");
    let last = keeps[keeps.len() - 1];
    let corner = rect.right() - rect.top();
    assert!(last >= corner - step && last < corner + step, "{keeps:?}");
}

#[test]
fn no_stripe_lies_a_whole_step_past_the_bottom_right_corner() {
    // A rect whose corner sums are whole steps apart, added up the way the stripes are: the line one step past the
    // bottom right corner would touch nothing.
    let step = 8.0 * std::f32::consts::SQRT_2;
    let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(step + step, step));

    assert_eq!(lines(rect, 8.0, true).len(), 4);
}

#[test]
fn no_reverse_stripe_lies_a_whole_step_past_the_top_right_corner() {
    // As above, for the differences x − y that falling lines keep: from the bottom left corner's (−step) to the top
    // right corner's (2 steps), four lines, not a fifth that would touch nothing.
    let step = 8.0 * std::f32::consts::SQRT_2;
    let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(step + step, step));

    assert_eq!(lines(rect, 8.0, false).len(), 4);
}

const ROW: f32 = 8.0 * 0.866_025_4;

#[test]
fn dots_start_at_the_top_left_and_lie_on_a_hex_grid() {
    let rect = Rect::from_min_max(pos2(10.0, 20.0), pos2(40.0, 40.0));

    let dots = dots(rect, 8.0);

    let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
    assert_eq!(dots[0], rect.min);
    // The first row: 8 apart.
    let first: Vec<f32> = dots.iter().filter(|at| near(at.y, 20.0)).map(|at| at.x).collect();
    assert_eq!(first, [10.0, 18.0, 26.0, 34.0]);
    // The second row: 8·0.866 below, moved right by 4.
    let second: Vec<f32> = dots.iter().filter(|at| near(at.y, 20.0 + ROW)).map(|at| at.x).collect();
    assert_eq!(second, [14.0, 22.0, 30.0, 38.0]);
    // The third row is under the first.
    let third: Vec<f32> = dots
        .iter()
        .filter(|at| near(at.y, 20.0 + 2.0 * ROW))
        .map(|at| at.x)
        .collect();
    assert_eq!(third, first);
}

#[test]
fn dots_have_their_centre_within_the_rect_and_there_are_as_many_as_fit() {
    // 20 high: rows at 0, 6.93 and 13.86 (the fourth, at 20.78, is out); 20 wide: 0, 8, 16 and, offset, 4, 12, 20.
    let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(20.0, 20.0));

    let dots = dots(rect, 8.0);

    assert!(dots.iter().all(|at| rect.contains(*at)), "{dots:?}");
    assert_eq!(dots.len(), 3 + 3 + 3);
}

#[test]
fn a_rect_smaller_than_a_step_still_gets_its_first_dot() {
    let rect = Rect::from_min_max(pos2(5.0, 5.0), pos2(6.0, 6.0));

    assert_eq!(dots(rect, 8.0), [pos2(5.0, 5.0)]);
}

// The dots of the visible part are those of the whole grid that lie in it: the grid does not move with the part.
const SMALL: Rect = Rect::from_min_max(pos2(10.0, 20.0), pos2(110.0, 60.0));
// Its top left is near the origin, so a `/` in place of the `-` in the offset to the visible part would give a larger
// first row here and skip dots (far from the origin it would only start earlier, which no result shows).
const BIG: Rect = Rect::from_min_max(pos2(0.5, 0.5), pos2(300.0, 300.0));

#[rstest]
#[case::inside(SMALL, Rect::from_min_max(pos2(30.0, 22.0), pos2(60.0, 44.0)))]
#[case::on_a_dots_edge(SMALL, Rect::from_min_max(pos2(26.0, 27.0), pos2(42.0, 40.0)))]
#[case::left_of_the_rect(SMALL, Rect::from_min_max(pos2(-50.0, 10.0), pos2(20.0, 30.0)))]
#[case::above_and_after_it(SMALL, Rect::from_min_max(pos2(80.0, -40.0), pos2(300.0, 25.0)))]
#[case::all_of_it(SMALL, Rect::from_min_max(pos2(-100.0, -100.0), pos2(300.0, 300.0)))]
#[case::none_of_it(SMALL, Rect::from_min_max(pos2(200.0, 200.0), pos2(300.0, 300.0)))]
#[case::nothing_visible(SMALL, Rect::NOTHING)]
#[case::far_in_a_big_one(BIG, Rect::from_min_max(pos2(100.0, 100.0), pos2(150.0, 150.0)))]
fn the_dots_of_the_visible_part_are_those_of_the_whole_grid_in_it(#[case] rect: Rect, #[case] visible: Rect) {
    let part = dots_within(rect, 8.0, visible);

    let expected: Vec<Pos2> = dots(rect, 8.0).into_iter().filter(|at| visible.contains(*at)).collect();
    assert_eq!(part, expected);
}

#[rstest]
#[case::light(Color32::BLACK, Color32::from_rgb(102, 162, 222))]
#[case::dark(Color32::WHITE, Color32::from_rgb(0, 60, 120))]
// 40 % of the way per channel, rounded, away from the mark: toward black under white text, toward white under black.
fn the_colour_moves_away_from_the_mark(#[case] mark: Color32, #[case] expected: Color32) {
    assert_eq!(color(Color32::from_rgb(0, 100, 200), mark), expected);
}

#[rstest]
#[case::german("de", ["Ohne", "Streifen", "Gegenstreifen", "Punkte", "Breite Streifen"])]
#[case::english("en", ["None", "Stripes", "Reverse stripes", "Dots", "Wide stripes"])]
fn every_pattern_has_its_name_in_the_language(#[case] locale: &str, #[case] expected: [&str; 5]) {
    // nextest runs every test in its own process, so setting the global locale here cannot leak into other tests.
    rust_i18n::set_locale(locale);

    assert_eq!(TypePattern::ALL.map(name), expected);
}

/// The shapes `paint` puts on a 60 × 30 rect for `pattern`.
fn painted(pattern: TypePattern) -> Vec<egui::Shape> {
    painted_in(pattern, Rect::EVERYTHING)
}

/// The same, with the painter's clip rect `visible`.
fn painted_in(pattern: TypePattern, visible: Rect) -> Vec<egui::Shape> {
    let mut harness = egui_kittest::Harness::new_ui(move |ui| {
        let rect = Rect::from_min_size(pos2(10.0, 10.0), egui::vec2(60.0, 30.0));
        paint(&ui.painter().with_clip_rect(visible), rect, 4.0, pattern, Color32::RED);
    });
    harness.run();
    harness
        .output()
        .shapes
        .iter()
        .map(|clipped| clipped.shape.clone())
        .collect()
}

/// How many of `shapes` are lines or circles in `Color32::RED`.
fn red(shapes: &[egui::Shape]) -> usize {
    let own = |shape: &&egui::Shape| match shape {
        egui::Shape::LineSegment { stroke, .. } => stroke.color == Color32::RED,
        egui::Shape::Circle(circle) => circle.fill == Color32::RED,
        _ => false,
    };
    shapes.iter().filter(own).count()
}

#[test]
fn plain_paints_no_shape_of_its_colour() {
    assert_eq!(red(&painted(TypePattern::Plain)), 0);
}

// A block scrolled mostly out of view gets only the dots of its visible part, whole ones where they reach into it.
#[test]
fn dots_are_painted_only_where_the_painters_clip_shows_them() {
    let visible = Rect::from_min_max(pos2(30.0, 15.0), pos2(50.0, 25.0));
    let rect = Rect::from_min_size(pos2(10.0, 10.0), egui::vec2(60.0, 30.0));
    let reach = visible.expand(1.75);
    let expected: Vec<Pos2> = dots(clip(rect, 4.0, TypePattern::Dots), 8.0)
        .into_iter()
        .filter(|at| reach.contains(*at))
        .collect();

    let centres: Vec<Pos2> = painted_in(TypePattern::Dots, visible)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Circle(circle) if circle.fill == Color32::RED => Some(circle.center),
            _ => None,
        })
        .collect();

    assert_eq!(centres, expected);
    assert_ne!(centres, []);
}

/// The shapes `swatch` puts on a 36 × 24 rect.
fn swatch_shapes(pattern: TypePattern, dark: bool) -> Vec<egui::Shape> {
    let mut harness = egui_kittest::Harness::new_ui(move |ui| {
        let rect = Rect::from_min_size(pos2(10.0, 10.0), egui::vec2(36.0, 24.0));
        swatch(&ui.painter().with_clip_rect(Rect::EVERYTHING), rect, 4.0, pattern, dark);
    });
    harness.run();
    harness
        .output()
        .shapes
        .iter()
        .map(|clipped| clipped.shape.clone())
        .collect()
}

#[rstest]
fn a_swatch_is_a_rounded_rect_of_the_same_grey_in_both_themes(#[values(true, false)] dark: bool) {
    let grey = Color32::from_rgb(0x8E, 0x8E, 0x93);

    let fills: Vec<(Rect, f32)> = swatch_shapes(TypePattern::Plain, dark)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Rect(rect) if rect.fill == grey => Some((rect.rect, f32::from(rect.corner_radius.nw))),
            _ => None,
        })
        .collect();

    let rect = Rect::from_min_size(pos2(10.0, 10.0), egui::vec2(36.0, 24.0));
    assert_eq!(fills, [(rect, 4.0)]);
}

#[rstest]
fn a_swatch_paints_its_pattern_in_the_greys_pattern_colour(
    #[values(
        TypePattern::Stripes,
        TypePattern::ReverseStripes,
        TypePattern::Dots,
        TypePattern::WideStripes
    )]
    pattern: TypePattern,
) {
    let grey = Color32::from_rgb(0x8E, 0x8E, 0x93);
    let mark = crate::studio_colors::contrast_mark(grey);
    let expected = color(grey, mark);

    let shapes = swatch_shapes(pattern, false);

    let own = |shape: &&egui::Shape| match shape {
        egui::Shape::LineSegment { stroke, .. } => stroke.color == expected,
        egui::Shape::Circle(circle) => circle.fill == expected,
        _ => false,
    };
    assert_ne!(shapes.iter().filter(own).count(), 0, "{shapes:?}");
}

#[test]
fn a_plain_swatch_paints_no_pattern() {
    let grey = Color32::from_rgb(0x8E, 0x8E, 0x93);
    let expected = color(grey, crate::studio_colors::contrast_mark(grey));

    let shapes = swatch_shapes(TypePattern::Plain, false);

    let own = |shape: &&egui::Shape| match shape {
        egui::Shape::LineSegment { stroke, .. } => stroke.color == expected,
        egui::Shape::Circle(circle) => circle.fill == expected,
        _ => false,
    };
    assert_eq!(shapes.iter().filter(own).count(), 0, "{shapes:?}");
}

// A swatch is too small for a grid that starts at its corner: wide stripes would leave only corner fragments. One line
// passes through its centre instead, so the band of every line pattern shows whole in the middle.
#[rstest]
#[case::stripes(TypePattern::Stripes, true)]
#[case::reverse_stripes(TypePattern::ReverseStripes, false)]
#[case::wide_stripes(TypePattern::WideStripes, true)]
fn a_swatch_has_a_line_through_its_centre(#[case] pattern: TypePattern, #[case] rising: bool) {
    let grey = Color32::from_rgb(0x8E, 0x8E, 0x93);
    let expected = color(grey, crate::studio_colors::contrast_mark(grey));
    // The rect of `swatch_shapes`.
    let centre = Rect::from_min_size(pos2(10.0, 10.0), egui::vec2(36.0, 24.0)).center();
    let key = |point: Pos2| if rising { point.x + point.y } else { point.x - point.y };

    let shapes = swatch_shapes(pattern, false);

    let through = shapes.iter().any(|shape| {
        matches!(shape, egui::Shape::LineSegment { points, stroke }
            if stroke.color == expected && (key(points[0]) - key(centre)).abs() < 0.01)
    });
    assert!(through, "no line through {centre:?}: {shapes:?}");
}

// With a point to pass through, the lines still start at the last one at or before the starting corner: none is
// missing at the start and none lies a whole step before it, wherever the point is.
#[rstest]
fn lines_through_a_point_start_within_a_step_before_the_corner(
    #[values(pos2(28.0, 22.0), pos2(100.0, 100.0), pos2(-40.0, 5.0))] through: Pos2,
    #[values(true, false)] rising: bool,
) {
    let rect = Rect::from_min_size(pos2(10.0, 10.0), egui::vec2(36.0, 24.0));
    let step = 8.0 * std::f32::consts::SQRT_2;
    let key = |point: Pos2| if rising { point.x + point.y } else { point.x - point.y };
    let corner = if rising { rect.left_top() } else { rect.left_bottom() };

    let lines = lines_through(rect, 8.0, rising, Some(through));

    let first = key(lines[0][0]);
    assert!(
        first <= key(corner) + 0.01 && first > key(corner) - step,
        "first {first}, corner {}",
        key(corner)
    );
    assert!(
        lines
            .iter()
            .any(|line| ((key(line[0]) - key(through)) / step).fract().abs() < 0.01
                || ((key(line[0]) - key(through)) / step).fract().abs() > 0.99),
        "no line on the grid through {through:?}"
    );
}

// On a block the lines start at the clip's corner (top left rising, bottom left falling), as they always did; only a
// swatch centres them.
#[rstest]
#[case::stripes(TypePattern::Stripes, true)]
#[case::reverse_stripes(TypePattern::ReverseStripes, false)]
#[case::wide_stripes(TypePattern::WideStripes, true)]
fn a_blocks_lines_start_at_the_clips_corner(#[case] pattern: TypePattern, #[case] rising: bool) {
    // The rect of `painted`.
    let clip = clip(
        Rect::from_min_size(pos2(10.0, 10.0), egui::vec2(60.0, 30.0)),
        4.0,
        pattern,
    );
    let corner = if rising { clip.left_top() } else { clip.left_bottom() };
    let key = |point: Pos2| if rising { point.x + point.y } else { point.x - point.y };

    let shapes = painted(pattern);

    let at_corner = shapes.iter().any(|shape| {
        matches!(shape, egui::Shape::LineSegment { points, stroke }
            if stroke.color == Color32::RED && (key(points[0]) - key(corner)).abs() < 0.01)
    });
    assert!(at_corner, "no line through {corner:?}: {shapes:?}");
}
