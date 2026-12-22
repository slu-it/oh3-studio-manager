//! The grid: header row, time axis, shading, now line, the scroll to 09:00 and the zoom.

use super::*;
use crate::grid::TEXT_GAP;
use crate::style::off_hours_fill;
use crate::style::{CALENDAR_HEADER_HEIGHT, MIN_STUDIO_COLUMN, NOW_DOT, NOW_LINE_WIDTH};
use egui::{Stroke, pos2};
use oh3_ui::format;
use oh3_ui::style::{CALENDAR_DOT, DAY_EDGE};
use oh3_ui::test_support::{filled_circles, shapes};

/// The straight lines painted in the last frame with `stroke`: horizontal ones as (y, left, right), vertical ones as
/// (x, top, bottom).
fn lines<S>(harness: &Harness<'static, S>, stroke: Stroke) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
    let (mut across, mut down) = (Vec::new(), Vec::new());
    for shape in shapes(harness) {
        if let egui::Shape::LineSegment {
            points: [a, b],
            stroke: drawn,
        } = shape
            && drawn == stroke
        {
            if (a.y - b.y).abs() < 0.01 {
                across.push([a.y, a.x.min(b.x), a.x.max(b.x)]);
            } else if (a.x - b.x).abs() < 0.01 {
                down.push([a.x, a.y.min(b.y), a.y.max(b.y)]);
            }
        }
    }
    (across, down)
}

/// Whether `found` has a line at `at` (within half a point) spanning `from` to `to`.
fn has_line(found: &[[f32; 3]], at: f32, from: f32, to: f32) -> bool {
    found
        .iter()
        .any(|line| (line[0] - at).abs() < 0.5 && (line[1] - from).abs() < 0.5 && (line[2] - to).abs() < 0.5)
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
    // The header row is clipped right of the time axis: a cell scrolled sideways never paints over it.
    let (_, _, clip) = painted_one(&harness, WEEK[0]);
    assert!((clip.left() - cells[0].left()).abs() < 0.5, "{clip:?}, cells {cells:?}");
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
    let mut dot = filled_circles(&harness, oh3_ui::studio_colors::fill(StudioColor::Green, dark));
    // The filter chips have dots too, above the grid.
    dot.retain(|(center, _)| center.y >= chips_bottom(&harness));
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
    // Cells out of view keep their accessible node but paint nothing.
    assert_eq!(painted_in_grid(&harness, "S1").len(), 1);
    assert!(painted_in_grid(&harness, "S10").is_empty() && painted_in_grid(&harness, "S9").is_empty());
}

#[test]
fn the_time_axis_stays_at_the_left_while_the_columns_scroll_sideways() {
    let studios = (1..=10)
        .map(|n| coloured(n, &format!("S{n}"), StudioColor::Blue))
        .collect();
    let mut harness = Fixture::new().mode(CalendarMode::Day).studios(studios).harness("de");
    let first = rect_of(&harness, Role::Label, "S1");
    let (nine, _, _) = painted_one(&harness, "09:00");

    wheel_with(
        &mut harness,
        first.center() + vec2(0.0, 200.0),
        300.0,
        egui::Modifiers::SHIFT,
    );

    let moved = rect_of(&harness, Role::Label, "S2");
    assert!(moved.left() < first.right() - 100.0, "not scrolled sideways: {moved:?}");
    assert!((painted_one(&harness, "09:00").0.left() - nine.left()).abs() < 0.5);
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
    let red = oh3_ui::style::destructive(&harness.ctx.global_style().visuals);
    let y = y_of(monday, &harness.state().state, 11.5 * 60.0);

    let lines: Vec<[Pos2; 2]> = oh3_ui::test_support::shapes(&harness)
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

    let red = oh3_ui::style::destructive(&harness.ctx.global_style().visuals);
    assert_eq!(filled_circles(&harness, red), []);
}

#[test]
fn the_hours_outside_the_core_hours_are_shaded() {
    let harness = Fixture::new().harness("de");
    let monday = rect_of(&harness, Role::Label, "Mo 14.12.");
    let sunday = rect_of(&harness, Role::Label, "So 20.12.");
    let state = &harness.state().state;
    let shade = off_hours_fill(&harness.ctx.global_style().visuals);

    let bands = oh3_ui::test_support::filled_rects(&harness, shade);

    let y = |hour: f32| y_of(monday, state, hour * 60.0);
    // Two per column, the night's first: together the columns are covered from Monday's left to Sunday's right.
    assert_eq!(bands.len(), 14, "{bands:?}");
    let bounds = [(y(0.0) - DAY_EDGE, y(10.0)), (y(22.0), y(24.0) + DAY_EDGE)];
    for (index, band) in bands.iter().enumerate() {
        let (top, bottom) = bounds[index % 2];
        let left = monday.left() + monday.width() * f32::from(u8::try_from(index / 2).unwrap());
        assert!(
            (band.top() - top).abs() < 0.5 && (band.bottom() - bottom).abs() < 0.5,
            "{band:?}"
        );
        assert!(
            (band.left() - left).abs() < 0.5 && (band.width() - monday.width()).abs() < 0.5,
            "{band:?}"
        );
    }
    assert!((bands[13].right() - sunday.right()).abs() < 0.5, "{:?}", bands[13]);
}

#[test]
fn the_body_has_a_line_every_hour_a_fainter_one_every_half_hour_and_one_between_columns() {
    let harness = Fixture::new().harness("de");
    let monday = rect_of(&harness, Role::Label, "Mo 14.12.");
    let sunday = rect_of(&harness, Role::Label, "So 20.12.");
    let state = &harness.state().state;
    let stroke = harness.ctx.global_style().visuals.widgets.noninteractive.bg_stroke;
    let faint = Stroke::new(stroke.width, stroke.color.gamma_multiply(0.5));
    let (hours, columns) = lines(&harness, stroke);
    let (half_hours, _) = lines(&harness, faint);
    let y = |minutes: f32| y_of(monday, state, minutes);

    for hour in 0..=24u16 {
        let at = y(f32::from(hour) * 60.0);
        assert!(
            has_line(&hours, at, monday.left(), sunday.right()),
            "{hour}:00 at {at}: {hours:?}"
        );
    }
    assert_eq!(half_hours.len(), 24, "{half_hours:?}");
    for hour in 0..24u16 {
        let at = y(f32::from(hour) * 60.0 + 30.0);
        assert!(
            has_line(&half_hours, at, monday.left(), sunday.right()),
            "{hour}:30 at {at}: {half_hours:?}"
        );
    }
    for index in 0..=7u8 {
        let at = monday.left() + f32::from(index) * monday.width();
        assert!(
            has_line(&columns, at, y(0.0) - DAY_EDGE, y(24.0 * 60.0) + DAY_EDGE),
            "column edge {index} at {at}: {columns:?}"
        );
    }
}

#[test]
fn a_header_cell_is_the_row_high_with_its_dot_and_name_centred_in_it_and_the_name_cut_at_its_right() {
    let long = "Studio mit einem sehr langen Namen, länger als jede Spalte";
    let harness = Fixture::new()
        .mode(CalendarMode::Day)
        .studios(vec![
            coloured(1, long, StudioColor::Blue),
            coloured(2, "B", StudioColor::Orange),
        ])
        .harness("de");
    let cell = rect_of(&harness, Role::Label, long);
    let dark = harness.ctx.global_style().visuals.dark_mode;
    let mut dot = filled_circles(&harness, oh3_ui::studio_colors::fill(StudioColor::Blue, dark));
    // The filter chips have dots and names too, above the grid.
    dot.retain(|(center, _)| center.y >= chips_bottom(&harness));
    let in_grid = painted_in_grid(&harness, long);
    assert_eq!(in_grid.len(), 1, "{in_grid:?}");
    let (name, _, _) = in_grid[0];

    assert!((cell.height() - CALENDAR_HEADER_HEIGHT).abs() < 0.5, "{cell:?}");
    assert_eq!(dot.len(), 1, "{dot:?}");
    let centre = pos2(cell.left() + TEXT_GAP + CALENDAR_DOT / 2.0, cell.center().y);
    assert!((dot[0].0 - centre).length() < 0.5, "{dot:?}, cell {cell:?}");
    assert!(
        (name.left() - (cell.left() + TEXT_GAP + CALENDAR_DOT + TEXT_GAP)).abs() < 0.5,
        "{name:?}"
    );
    assert!(
        (name.center().y - cell.center().y).abs() < 0.5,
        "{name:?}, cell {cell:?}"
    );
    // Cut at the cell's right less the gap, filling the width up to the last glyph and the ellipsis.
    assert!(name.right() <= cell.right() - TEXT_GAP + 0.5, "{name:?}, cell {cell:?}");
    assert!(name.right() > cell.right() - TEXT_GAP - 12.0, "{name:?}, cell {cell:?}");
}

#[test]
fn the_time_axis_labels_every_hour_at_its_line() {
    // The whole day in view.
    let harness = Fixture::new().span(24.0).harness("de");
    let monday = rect_of(&harness, Role::Label, "Mo 14.12.");
    let state = &harness.state().state;

    for hour in 0..24u8 {
        let (rect, _, clip) = painted_one(&harness, &format::hour_label(hour));
        assert!(
            (rect.right() - (monday.left() - TEXT_GAP)).abs() < 0.5,
            "{hour}: {rect:?}"
        );
        // Below the header row, left of the columns: a label scrolled up disappears under the header.
        assert!(
            (clip.top() - monday.bottom()).abs() < 0.5 && (clip.right() - monday.left()).abs() < 0.5,
            "{clip:?}"
        );
        let y = y_of(monday, state, f32::from(hour) * 60.0);
        assert!((rect.center().y - y).abs() < 0.5, "{hour}: {rect:?}, line at {y}");
    }
}

#[test]
fn the_time_axis_paints_only_the_labels_in_view() {
    // Opened at 09:00 with 6 hours in view: 09:00 at the top of the body, 15:00 at its bottom.
    let harness = Fixture::new().span(6.0).harness("de");

    for hour in (0..=8u8).chain(16..=23) {
        assert!(
            painted(&harness, &format::hour_label(hour)).is_empty(),
            "{hour}:00 painted"
        );
    }
    for hour in 9..=15u8 {
        painted_one(&harness, &format::hour_label(hour));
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

#[test]
fn the_first_frame_already_scrolls_to_nine() {
    // The builder runs the first frame (two passes: installing the icon font repeats it, so the deferral of a target
    // after a change of the hour height, which a first frame is not, is tested on its own: `grid` tests).
    let harness = Fixture::new().harness_after_first_frame("de", SIZE);

    let state = &harness.state().state;
    assert!(
        (state.offset() - 9.0 * state.hour_height()).abs() < 0.5,
        "{}",
        state.offset()
    );
}

/// The axis label "HH:00" of `hour` and the clip rect it is painted under.
fn axis_label(harness: &Harness<'static, Fixture>, hour: u8) -> (Rect, Rect) {
    let (rect, _, clip) = painted_one(harness, &format!("{hour:02}:00"));
    (rect, clip)
}

// The scrolled-to-the-bottom case was green before the edge existed (the last label, 23:00, is an hour above the end
// of the day); only the default zoom proves the edge, and the top case proves 00:00 is centred on its line.
#[rstest::rstest]
#[case::at_the_default_zoom(0.0, &[9, 23])]
#[case::scrolled_to_the_top(-5000.0, &[0, 1])]
#[case::scrolled_to_the_bottom(5000.0, &[22, 23])]
fn the_axis_labels_at_the_edges_of_the_body_show_whole(#[case] scroll: f32, #[case] hours: &[u8]) {
    let mut harness = Fixture::new().harness("de");
    if scroll != 0.0 {
        let monday = rect_of(&harness, Role::Label, "Mo 14.12.");
        wheel(&mut harness, monday.center() + vec2(0.0, 200.0), scroll);
    }

    let header = rect_of(&harness, Role::Label, "Mo 14.12.");
    for &hour in hours {
        let (label, clip) = axis_label(&harness, hour);
        let line = y_of(header, &harness.state().state, f32::from(hour) * 60.0);
        assert!(
            (label.center().y - line).abs() < 0.5,
            "{hour}:00 not on its line {line}: {label:?}"
        );
        assert!(
            clip.contains_rect(label.shrink(0.01)),
            "{hour}:00 is cut: label {label:?}, clip {clip:?}"
        );
    }
}
