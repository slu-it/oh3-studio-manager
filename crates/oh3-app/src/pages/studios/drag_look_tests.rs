//! View tests of how a drag looks: the insertion line, the dimmed dragged row and the cursor.

use super::drag_tests::{Target, centre, move_to, press, press_and_move, three};
use super::tests::{content_text, filled, theme};
use crate::app::{OH3App, content_button};
use crate::style::{HIGHLIGHT_INSET, SIDEBAR_WIDTH};
use crate::test_support::shapes;
use egui::Rect;
use egui_kittest::Harness;
use rstest::rstest;

// The insertion line.

/// Every horizontal line painted in `colour` in the content area: its y, left and right end and width.
fn lines_in(harness: &Harness<'static, OH3App>, colour: egui::Color32) -> Vec<(f32, f32, f32, f32)> {
    let lines = shapes(harness).into_iter().filter_map(|shape| match shape {
        egui::Shape::LineSegment { points, stroke }
            if stroke.color == colour && (points[0].y - points[1].y).abs() < 0.01 =>
        {
            let (left, right) = (points[0].x.min(points[1].x), points[0].x.max(points[1].x));
            Some((points[0].y, left, right, stroke.width))
        }
        _ => None,
    });
    lines.filter(|line| line.1 >= SIDEBAR_WIDTH).collect()
}

/// The insertion lines: horizontal, in the accent colour.
pub(super) fn insertion_lines(harness: &Harness<'static, OH3App>) -> Vec<(f32, f32, f32, f32)> {
    lines_in(harness, harness.ctx.global_style().visuals.hyperlink_color)
}

#[rstest]
#[case::dark(egui::Theme::Dark)]
#[case::light(egui::Theme::Light)]
fn while_dragging_a_2_point_accent_line_across_the_card_shows_the_drop_place(#[case] which: egui::Theme) {
    let (mut harness, _worker) = three();
    theme(&mut harness, which);
    let grip = centre(&harness, "C verschieben");
    let (a, b) = (
        content_button(&harness, "A").rect(),
        content_button(&harness, "B").rect(),
    );
    let (left, right) = (a.left(), content_button(&harness, "Studio hinzufügen").rect().right());
    assert_eq!(insertion_lines(&harness), [], "before the drag");

    let to = Target::UpperHalf("A").pos(&harness, grip.x);
    press_and_move(&mut harness, grip, to);
    assert_eq!(insertion_lines(&harness), [(a.top(), left, right, 2.0)], "above A");

    let to = Target::LowerHalf("A").pos(&harness, grip.x);
    move_to(&mut harness, to);
    assert_eq!(
        insertion_lines(&harness),
        [(b.top(), left, right, 2.0)],
        "between A and B"
    );
}

#[rstest]
#[case::own_upper_half(Target::UpperHalf("B"))]
#[case::own_lower_half(Target::LowerHalf("B"))]
fn there_is_no_line_over_the_dragged_rows_own_place(#[case] target: Target) {
    let (mut harness, _worker) = three();
    let grip = centre(&harness, "B verschieben");
    let to = target.pos(&harness, grip.x);

    press_and_move(&mut harness, grip, to);

    assert_eq!(insertion_lines(&harness), []);
}

#[rstest]
#[case::over_the_add_rows_lower_half(Target::LowerHalf("Studio hinzufügen"))]
#[case::below_the_card(Target::BelowTheCard)]
fn below_the_last_studio_the_line_is_at_the_add_rows_top(#[case] target: Target) {
    let (mut harness, _worker) = three();
    let grip = centre(&harness, "A verschieben");
    let left = content_button(&harness, "A").rect().left();
    let add = content_button(&harness, "Studio hinzufügen").rect();
    let to = target.pos(&harness, grip.x);

    press_and_move(&mut harness, grip, to);

    assert_eq!(insertion_lines(&harness), [(add.top(), left, add.right(), 2.0)]);
}

#[test]
fn the_line_is_gone_from_the_drop_frame_on() {
    let (mut harness, _worker) = three();
    let grip = centre(&harness, "C verschieben");
    let to = Target::UpperHalf("A").pos(&harness, grip.x);
    press_and_move(&mut harness, grip, to);

    harness.event(egui::Event::PointerButton {
        pos: to,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.step(); // only the frame with the release

    assert_eq!(insertion_lines(&harness), []);
}

// The lifted look: the dragged row stays in place, dimmed.

/// Whether the row of the studio `name` is filled as the dragged row: with the hover highlight's colour, inset.
pub(super) fn is_dimmed(harness: &Harness<'static, OH3App>, name: &str) -> bool {
    let fill = harness.ctx.global_style().visuals.widgets.hovered.weak_bg_fill;
    let grip = content_button(harness, &format!("{name} verschieben")).rect();
    let name = content_button(harness, name).rect();
    let row = Rect::from_min_max(name.min, grip.max).shrink2(HIGHLIGHT_INSET);
    filled(harness, fill).iter().any(|(rect, _)| *rect == row)
}

#[rstest]
#[case::dark(egui::Theme::Dark)]
#[case::light(egui::Theme::Light)]
fn the_dragged_row_is_filled_and_its_name_dimmed(#[case] which: egui::Theme) {
    let (mut harness, _worker) = three();
    let visuals = theme(&mut harness, which);
    let fill = visuals.widgets.hovered.weak_bg_fill;
    let grip = content_button(&harness, "C verschieben").rect();
    let name = content_button(&harness, "C").rect();
    let row = Rect::from_min_max(name.min, grip.max).shrink2(HIGHLIGHT_INSET);
    let to = Target::UpperHalf("A").pos(&harness, grip.center().x);
    let normal = content_text(&harness, "C").color;
    assert_ne!(normal, visuals.weak_text_color());

    press_and_move(&mut harness, grip.center(), to);

    let filled: Vec<_> = filled(&harness, fill).into_iter().map(|(rect, _)| rect).collect();
    assert_eq!(filled, [row]);
    assert_eq!(content_text(&harness, "C").color, visuals.weak_text_color());
    assert_eq!(content_text(&harness, "A").color, normal, "another row");
    press(&mut harness, to, false);
    assert_eq!(content_text(&harness, "C").color, normal, "after the drop");
}

fn cursor(harness: &Harness<'static, OH3App>) -> egui::CursorIcon {
    harness.output().platform_output.cursor_icon
}

#[test]
fn the_cursor_is_an_open_hand_over_the_grip_and_a_closed_one_while_dragging() {
    let (mut harness, _worker) = three();
    let grip = centre(&harness, "C verschieben");
    harness.hover_at(centre(&harness, "C"));
    harness.run();
    assert_eq!(cursor(&harness), egui::CursorIcon::Default, "over the name");

    harness.hover_at(grip);
    harness.run();
    assert_eq!(cursor(&harness), egui::CursorIcon::Grab, "over the grip");

    let to = Target::UpperHalf("A").pos(&harness, grip.x);
    press_and_move(&mut harness, grip, to);
    assert_eq!(cursor(&harness), egui::CursorIcon::Grabbing, "while dragging");

    press(&mut harness, to, false);
    assert_eq!(
        cursor(&harness),
        egui::CursorIcon::Grab,
        "after the drop, over the first row's grip, now C's"
    );
}
