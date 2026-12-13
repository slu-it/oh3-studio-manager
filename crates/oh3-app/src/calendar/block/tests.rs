//! Tests of a block's text, name and stripes.

use super::*;
use oh3_core::RawDetails;
use rstest::rstest;

fn details(title: &str, customer: &str) -> BookingDetails {
    BookingDetails::parse(&RawDetails {
        title: title.to_owned(),
        customer_name: customer.to_owned(),
        ..RawDetails::default()
    })
    .unwrap()
}

#[rstest]
#[case::title_first("Shooting", "Anna", Some("Shooting"))]
#[case::else_the_customer("", "Anna", Some("Anna"))]
#[case::else_nothing("", "", None)]
fn the_main_text_is_the_title_else_the_customer(
    #[case] title: &str,
    #[case] customer: &str,
    #[case] expected: Option<&str>,
) {
    assert_eq!(main_text(&details(title, customer)), expected);
}

#[rstest]
#[case::typed("de", Some("Shooting"), Some("Event"), "Shooting, 10:00–12:00, Studio A, Event")]
#[case::untyped("de", Some("Anna"), None, "Anna, 10:00–12:00, Studio A")]
#[case::german_without_text("de", None, None, "Termin, 10:00–12:00, Studio A")]
#[case::english_without_text("en", None, Some("Event"), "Booking, 10:00–12:00, Studio A, Event")]
fn the_accessible_name_lists_text_time_studio_and_type(
    #[case] locale: &str,
    #[case] main: Option<&str>,
    #[case] kind: Option<&str>,
    #[case] expected: &str,
) {
    // nextest runs every test in its own process, so setting the global locale here cannot leak into other tests.
    rust_i18n::set_locale(locale);

    assert_eq!(accessible_label(main, "10:00–12:00", "Studio A", kind), expected);
}

/// Whether `point` lies in `rect` with corners rounded by `radius`: within `radius` of the rect shrunk by it.
fn in_rounded(rect: Rect, radius: f32, point: Pos2) -> bool {
    let core = rect.shrink(radius);
    let nearest = point.clamp(core.min, core.max);
    point.distance(nearest) <= radius
}

#[rstest]
#[case::small_block(Rect::from_min_max(pos2(10.0, 20.0), pos2(110.0, 60.0)))]
#[case::short_block(Rect::from_min_max(pos2(0.0, 0.0), pos2(30.0, 12.0)))]
fn the_stripes_clip_keeps_its_corners_inside_the_rounded_block(#[case] rect: Rect) {
    let (radius, width) = (4.0, 3.0);

    let clip = stripe_clip(rect, radius, width);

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
    // As large as that allows: r·(1 − 1/√2) + width/2 in from every side.
    let inset = radius * (1.0 - std::f32::consts::FRAC_1_SQRT_2) + width / 2.0;
    assert!((clip.left() - rect.left() - inset).abs() < 1e-4, "{clip:?}");
    assert!((rect.bottom() - clip.bottom() - inset).abs() < 1e-4, "{clip:?}");
}

#[test]
fn stripes_rise_at_45_degrees_spacing_apart_and_cover_the_block() {
    let rect = Rect::from_min_max(pos2(10.0, 20.0), pos2(110.0, 60.0));
    let step = 8.0 * std::f32::consts::SQRT_2;

    let lines = stripes(rect, 8.0);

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

// 40 % of the way per channel, rounded, away from the mark: toward black under white text, toward white under black.
#[rstest]
#[case::under_white_text(Color32::WHITE, Color32::from_rgb(0, 60, 120))]
#[case::under_black_text(Color32::BLACK, Color32::from_rgb(102, 162, 222))]
fn the_stripe_colour_moves_away_from_the_mark(#[case] mark: Color32, #[case] expected: Color32) {
    assert_eq!(stripe_color(Color32::from_rgb(0, 100, 200), mark), expected);
}

// Text crosses the stripes, so it has to reach WCAG AA's 4.5:1 on them as on the fill.
#[test]
fn the_text_on_every_studio_colours_stripes_reaches_the_contrast_for_small_text() {
    for dark in [false, true] {
        for color in oh3_core::StudioColor::ALL {
            let fill = crate::studio_colors::fill(color, dark);
            let mark = contrast_mark(fill);
            let ratio = crate::studio_colors::contrast_ratio(mark, stripe_color(fill, mark));
            assert!(ratio >= 4.5, "{ratio:.2} on {color:?}'s stripes, dark: {dark}");
        }
    }
}

#[test]
fn no_stripe_lies_a_whole_step_past_the_bottom_right_corner() {
    // A rect whose corner sums are whole steps apart, added up the way the stripes are: the line one step past the
    // bottom right corner would touch nothing.
    let step = 8.0 * std::f32::consts::SQRT_2;
    let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(step + step, step));

    assert_eq!(stripes(rect, 8.0).len(), 4);
}
