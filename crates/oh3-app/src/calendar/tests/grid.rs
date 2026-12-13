//! The grid: header row, time axis, shading, now line, the scroll to 09:00 and the zoom.

use super::*;
use crate::style::{MIN_STUDIO_COLUMN, NOW_DOT, NOW_LINE_WIDTH, off_hours_fill};
use crate::test_support::filled_circles;

/// The screen y of `minutes` since midnight in the last frame: below the header row, less the scroll offset.
pub(in crate::calendar) fn y_of<S>(harness: &Harness<'static, S>, header: Rect, state: &State, minutes: f32) -> f32 {
    let _ = harness;
    header.bottom() + minutes / 60.0 * state.hour_height() - state.offset()
}

const WEEK: [&str; 7] = [
    "Mo 14.12.",
    "Di 15.12.",
    "Mi 16.12.",
    "Do 17.12.",
    "Fr 18.12.",
    "Sa 19.12.",
    "So 20.12.",
];

#[test]
fn the_week_has_a_header_per_day_side_by_side_of_equal_width() {
    let harness = Fixture::new().harness("de");

    let cells: Vec<Rect> = WEEK.map(|label| rect_of(&harness, Role::Label, label)).into();

    for pair in cells.windows(2) {
        assert!((pair[0].right() - pair[1].left()).abs() < 0.5, "{cells:?}");
        assert!((pair[0].width() - pair[1].width()).abs() < 0.5, "{cells:?}");
    }
    assert!(cells[0].left() > crate::style::TIME_AXIS_WIDTH, "{cells:?}");
}

#[test]
fn todays_header_is_in_the_accent_colour() {
    let harness = Fixture::new().harness("de");
    let accent = harness.ctx.global_style().visuals.hyperlink_color;

    assert_eq!(painted_one(&harness, "Mo 14.12.").1, accent);
    assert_ne!(painted_one(&harness, "Di 15.12.").1, accent);
}

#[test]
fn the_combined_day_has_a_header_per_studio_in_order_with_its_dot() {
    let harness = Fixture::new()
        .mode(CalendarMode::Day)
        .studios(vec![
            coloured(1, "A", StudioColor::Blue),
            coloured(2, "B", StudioColor::Orange),
            coloured(3, "C", StudioColor::Green),
        ])
        .harness("de");

    let cells: Vec<Rect> = ["A", "B", "C"]
        .map(|label| rect_of(&harness, Role::Label, label))
        .into();

    assert!(
        cells[0].right() <= cells[1].left() + 0.5 && cells[1].right() <= cells[2].left() + 0.5,
        "{cells:?}"
    );
    let dark = harness.ctx.global_style().visuals.dark_mode;
    let dot = filled_circles(&harness, crate::studio_colors::fill(StudioColor::Green, dark));
    assert_eq!(dot.len(), 1, "{dot:?}");
    assert!(cells[2].contains(dot[0].0), "{dot:?} not in {:?}", cells[2]);
    assert!(harness.query_by_label("Mo 14.12.").is_none(), "no day headers");
}

#[test]
fn many_studios_keep_their_minimum_width_and_scroll_sideways() {
    let studios = (1..=10)
        .map(|n| coloured(n, &format!("S{n}"), StudioColor::Blue))
        .collect();
    let harness = Fixture::new().mode(CalendarMode::Day).studios(studios).harness("de");

    let first = rect_of(&harness, Role::Label, "S1");
    let last = rect_of(&harness, Role::Label, "S10");

    assert!((first.width() - MIN_STUDIO_COLUMN).abs() < 0.5, "{first:?}");
    assert!(last.right() > SIZE.x, "{last:?} fits");
}

#[test]
fn the_grid_opens_with_nine_at_the_top_of_the_body() {
    let harness = Fixture::new().harness("de");
    let state = &harness.state().state;

    assert!(state.hour_height() > 20.0, "{}", state.hour_height());
    assert!(
        (state.offset() - 9.0 * state.hour_height()).abs() < 0.5,
        "{}",
        state.offset()
    );
}

#[rstest::rstest]
#[case::next("Weiter")]
#[case::previous("Zurück")]
#[case::mode("Tag")]
fn a_change_of_date_or_mode_scrolls_back_to_nine_but_a_repaint_does_not(#[case] button: &str) {
    let mut harness = Fixture::new().harness("de");
    let monday = rect_of(&harness, Role::Label, "Mo 14.12.");
    wheel(&mut harness, monday.center() + vec2(0.0, 200.0), -600.0);
    let scrolled = harness.state().state.offset();
    let nine = 9.0 * harness.state().state.hour_height();
    assert!(scrolled < nine - 50.0, "{scrolled}");
    harness.run();
    assert_eq!(harness.state().state.offset(), scrolled, "a repaint moved it");

    click(&mut harness, button);

    assert!(
        (harness.state().state.offset() - nine).abs() < 0.5,
        "{}",
        harness.state().state.offset()
    );
}

#[rstest::rstest]
#[case::zoom_in("Vergrößern", HourSpan::default().zoom_in(), 16.0)]
// 17.5 hours around 16:00 would reach past midnight: the end of the day stays at the bottom.
#[case::zoom_out_to_the_end("Verkleinern", HourSpan::default().zoom_out(), 24.0 - 17.5 / 2.0)]
fn the_zoom_changes_the_hour_height_and_keeps_the_middle_hour(
    #[case] button: &str,
    #[case] span: HourSpan,
    #[case] middle: f32,
) {
    let mut harness = Fixture::new().harness("de");
    let body = 14.0 * harness.state().state.hour_height();

    click(&mut harness, button);

    let state = &harness.state().state;
    assert_eq!(state.span(), span);
    assert!(
        (state.hour_height() - body / span.hours()).abs() < 0.01,
        "{}",
        state.hour_height()
    );
    let after = (state.offset() + body / 2.0) / state.hour_height();
    assert!((after - middle).abs() < 0.01, "{after}, was {middle}");
}

#[test]
fn the_now_line_crosses_todays_column_at_the_minute_with_a_dot_at_its_left() {
    let harness = Fixture::new().harness("de");
    let monday = rect_of(&harness, Role::Label, "Mo 14.12.");
    let red = crate::style::destructive(&harness.ctx.global_style().visuals);
    let y = y_of(&harness, monday, &harness.state().state, 11.5 * 60.0);

    let lines: Vec<[Pos2; 2]> = crate::test_support::shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::LineSegment { points, stroke } if stroke.color == red && stroke.width == NOW_LINE_WIDTH => {
                Some(points)
            }
            _ => None,
        })
        .collect();

    assert_eq!(lines.len(), 1, "{lines:?}");
    let [from, to] = lines[0];
    assert!(
        (from.y - y).abs() < 0.5 && (to.y - y).abs() < 0.5,
        "{lines:?}, minute at {y}"
    );
    assert!(
        (from.x - monday.left()).abs() < 0.5 && (to.x - monday.right()).abs() < 0.5,
        "{lines:?} {monday:?}"
    );
    let dots = filled_circles(&harness, red);
    assert_eq!(dots.len(), 1, "{dots:?}");
    assert!(dots[0].0.distance(from) < 0.5 && dots[0].1 == NOW_DOT, "{dots:?}");
}

#[test]
fn another_week_has_no_now_line() {
    let mut harness = Fixture::new().harness("de");

    click(&mut harness, "Weiter");

    let red = crate::style::destructive(&harness.ctx.global_style().visuals);
    assert_eq!(filled_circles(&harness, red), []);
}

#[test]
fn the_hours_outside_the_core_hours_are_shaded() {
    let harness = Fixture::new().harness("de");
    let monday = rect_of(&harness, Role::Label, "Mo 14.12.");
    let sunday = rect_of(&harness, Role::Label, "So 20.12.");
    let state = &harness.state().state;
    let shade = off_hours_fill(&harness.ctx.global_style().visuals);

    let bands = crate::test_support::filled_rects(&harness, shade);

    let y = |hour: f32| y_of(&harness, monday, state, hour * 60.0);
    assert_eq!(bands.len(), 2, "{bands:?}");
    for (band, (top, bottom)) in bands.iter().zip([(y(0.0), y(10.0)), (y(22.0), y(24.0))]) {
        assert!(
            (band.top() - top).abs() < 0.5 && (band.bottom() - bottom).abs() < 0.5,
            "{band:?}"
        );
        assert!(
            (band.left() - monday.left()).abs() < 0.5 && (band.right() - sunday.right()).abs() < 0.5,
            "{band:?}"
        );
    }
}

#[test]
fn the_time_axis_labels_every_hour_at_its_line() {
    let harness = Fixture::new().harness("de");
    let monday = rect_of(&harness, Role::Label, "Mo 14.12.");
    let state = &harness.state().state;

    for hour in 0..24u8 {
        let (rect, _, _) = painted_one(&harness, &format::hour_label(hour));
        assert!(rect.right() <= monday.left(), "{hour}: {rect:?}");
        if hour > 0 {
            let y = y_of(&harness, monday, state, f32::from(hour) * 60.0);
            assert!((rect.center().y - y).abs() < 0.5, "{hour}: {rect:?}, line at {y}");
        }
    }
}

#[test]
fn the_header_row_stays_on_top_while_the_body_scrolls() {
    let mut harness = Fixture::new().harness("de");
    let before = rect_of(&harness, Role::Label, "Mo 14.12.");
    let (nine, _, _) = painted_one(&harness, "09:00");

    wheel(&mut harness, before.center() + vec2(0.0, 200.0), 600.0);

    assert_eq!(rect_of(&harness, Role::Label, "Mo 14.12."), before);
    let (moved, _, _) = painted_one(&harness, "10:00");
    assert!(
        moved.center().y < nine.center().y + 0.5 * harness.state().state.hour_height(),
        "{moved:?}"
    );
    assert!(
        (moved.left() - nine.left()).abs() < 0.5,
        "the axis moved sideways: {moved:?}"
    );
}
