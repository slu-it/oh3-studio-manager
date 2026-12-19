//! The entry type's pattern on a block: which shapes, in which colour, clipped where.

use super::booking_look::{calendar, in_booking};
use super::*;
use oh3_core::BookingStatus;
use oh3_ui::studio_colors::{contrast_mark, fill};
use oh3_ui::style::{BLOCK_CORNER, DOT_RADIUS, STRIPE_WIDTH, WIDE_STRIPE_WIDTH};
use oh3_ui::test_support::shapes;
use oh3_ui::type_patterns;
use rstest::rstest;

/// The block of the type "Blockiert" (2), whose pattern is `pattern`, in studio A (blue).
fn patterned(pattern: TypePattern) -> Harness<'static, Fixture> {
    let mut fixture = Fixture::new().entries(vec![entry(1, 1, TODAY, "10:00", "12:00", "Closed", Some(2))]);
    fixture.types[1].pattern = pattern;
    fixture.harness("de")
}

fn pattern_color(harness: &Harness<'static, Fixture>) -> Color32 {
    let dark = harness.ctx.global_style().visuals.dark_mode;
    let blue = fill(StudioColor::Blue, dark);
    type_patterns::color(blue, contrast_mark(blue))
}

/// A pattern's shape found in the painted output: a line's end points or a dot's centre, with the clip it is in.
#[derive(Debug)]
enum Found {
    Line { points: [Pos2; 2], width: f32, clip: Rect },
    Dot { center: Pos2, radius: f32, clip: Rect },
}

/// Every line segment and circle painted in `color`, in the order painted.
fn found(harness: &Harness<'static, Fixture>, color: Color32) -> Vec<Found> {
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, stroke } if stroke.color == color => Some(Found::Line {
                points: *points,
                width: stroke.width,
                clip: clipped.clip_rect,
            }),
            egui::Shape::Circle(circle) if circle.fill == color => Some(Found::Dot {
                center: circle.center,
                radius: circle.radius,
                clip: clipped.clip_rect,
            }),
            _ => None,
        })
        .collect()
}

#[rstest]
#[case::stripes(TypePattern::Stripes, STRIPE_WIDTH, 8.0, true)]
#[case::reverse_stripes(TypePattern::ReverseStripes, STRIPE_WIDTH, 8.0, false)]
#[case::wide_stripes(TypePattern::WideStripes, WIDE_STRIPE_WIDTH, 16.0, true)]
fn a_striped_type_paints_stripes_of_its_width_spacing_and_direction_clipped_inside_the_rounded_block(
    #[case] pattern: TypePattern,
    #[case] width: f32,
    #[case] spacing: f32,
    #[case] rising: bool,
) {
    let harness = patterned(pattern);
    let rect = rect_of(&harness, Role::Button, "Closed, 10:00–12:00, A, Blockiert");

    let found = found(&harness, pattern_color(&harness));

    assert!(found.len() > 3, "{found:?}");
    let inside = type_patterns::clip(rect, BLOCK_CORNER, pattern);
    // What a line keeps: x + y when rising, x − y when falling.
    let mut kept = Vec::new();
    for shape in found {
        let Found::Line {
            points: [from, to],
            width: found_width,
            clip,
        } = shape
        else {
            panic!("a dot: {shape:?}");
        };
        assert_eq!(found_width, width);
        assert!(inside.contains_rect(clip), "{clip:?} outside {inside:?}");
        // Rising: to the right is up; falling: to the right is down.
        assert!(to.x > from.x && (to.y < from.y) == rising, "{from:?} {to:?}");
        kept.push(if rising { from.x + from.y } else { from.x - from.y });
    }
    // Consecutive lines are `spacing` apart, measured across them.
    for pair in kept.windows(2) {
        let step = pair[1] - pair[0];
        assert!((step - spacing * std::f32::consts::SQRT_2).abs() < 1e-2, "{kept:?}");
    }
}

#[test]
fn a_dotted_type_paints_dots_whole_with_their_centres_inside_the_clip() {
    let harness = patterned(TypePattern::Dots);
    let rect = rect_of(&harness, Role::Button, "Closed, 10:00–12:00, A, Blockiert");

    let found = found(&harness, pattern_color(&harness));

    assert!(found.len() > 3, "{found:?}");
    let centres = type_patterns::clip(rect, BLOCK_CORNER, TypePattern::Dots);
    // A dot is whole wherever its centre is; only the rounded corners limit it.
    let corners = type_patterns::clip(rect, BLOCK_CORNER, TypePattern::Plain);
    for shape in found {
        let Found::Dot { center, radius, clip } = shape else {
            panic!("a line: {shape:?}");
        };
        assert_eq!(radius, DOT_RADIUS);
        assert!(centres.contains(center), "{center:?} outside {centres:?}");
        assert!(corners.contains_rect(clip), "{clip:?} outside {corners:?}");
        assert!(
            clip.expand(1e-3)
                .contains_rect(Rect::from_center_size(center, vec2(2.0, 2.0) * radius))
        );
    }
}

#[test]
fn dots_lie_on_a_hex_grid_of_their_spacing() {
    let harness = patterned(TypePattern::Dots);
    let centres: Vec<Pos2> = found(&harness, pattern_color(&harness))
        .into_iter()
        .filter_map(|shape| {
            if let Found::Dot { center, .. } = shape {
                Some(center)
            } else {
                None
            }
        })
        .collect();

    let mut rows: Vec<f32> = Vec::new();
    for centre in &centres {
        if !rows.iter().any(|y| (y - centre.y).abs() < 1e-3) {
            rows.push(centre.y);
        }
    }
    rows.sort_by(f32::total_cmp);
    assert!(rows.len() > 2, "{rows:?}");
    // Rows 8·0.866 apart; within a row 8 apart; the next row's dots lie 4 to the right.
    for pair in rows.windows(2) {
        assert!((pair[1] - pair[0] - 8.0 * 0.866).abs() < 1e-2, "{rows:?}");
    }
    let mut first_x = Vec::new();
    for (n, y) in rows.iter().enumerate() {
        let mut xs: Vec<f32> = centres
            .iter()
            .filter(|at| (at.y - y).abs() < 1e-3)
            .map(|at| at.x)
            .collect();
        xs.sort_by(f32::total_cmp);
        assert!(xs.len() > 1, "{xs:?}");
        for pair in xs.windows(2) {
            assert!((pair[1] - pair[0] - 8.0).abs() < 1e-3, "{xs:?}");
        }
        first_x.push((n, xs[0]));
    }
    for pair in first_x.windows(2) {
        assert!(((pair[1].1 - pair[0].1).abs() - 4.0).abs() < 1e-3, "{first_x:?}");
    }
}

// A plain type, and an entry without a type, paint no pattern shape, though every type of the fixture is striped.
#[rstest]
#[case::a_plain_type(Some(2))]
#[case::no_type(None)]
fn a_plain_type_and_no_type_paint_no_pattern_shape(#[case] kind: Option<u128>) {
    let mut fixture = Fixture::new().entries(vec![entry(1, 1, TODAY, "10:00", "12:00", "Closed", kind)]);
    for entry_type in &mut fixture.types {
        entry_type.pattern = TypePattern::Stripes;
    }
    if kind.is_some() {
        fixture.types[1].pattern = TypePattern::Plain;
    }
    let harness = fixture.harness("de");

    assert_eq!(found(&harness, pattern_color(&harness)).len(), 0);
}

#[test]
fn an_entry_of_a_requested_booking_paints_its_outline_after_its_dots() {
    let mut fixture = calendar(
        CalendarMode::Week,
        BookingStatus::Requested,
        vec![in_booking(1, "10:00", "13:00", Some(2))],
    );
    fixture.types[1].pattern = TypePattern::Dots;
    let harness = fixture.harness("de");
    let visuals = harness.ctx.global_style().visuals.clone();
    let full = fill(StudioColor::Blue, visuals.dark_mode);
    let pale = visuals.panel_fill.lerp_to_gamma(full, 0.45);
    let color = type_patterns::color(pale, visuals.strong_text_color());

    let shapes = shapes(&harness);
    let last_dot = shapes
        .iter()
        .rposition(|shape| matches!(shape, egui::Shape::Circle(circle) if circle.fill == color));
    let outline = shapes
        .iter()
        .position(|shape| matches!(shape, egui::Shape::Rect(rect) if rect.stroke.color == full));

    assert!(last_dot.is_some(), "no dots");
    assert!(last_dot < outline, "the dots cover the outline");
}
