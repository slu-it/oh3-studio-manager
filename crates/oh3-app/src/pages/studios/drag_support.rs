//! Helpers the drag tests share: the three-studio page, pointer movements, drop targets, and queries on the lines and
//! highlights a drag paints.

use super::tests::{filled_in_content, page_with};
use crate::app::OH3App;
use crate::store::FakeWorker;
use crate::style::{HIGHLIGHT_INSET, SIDEBAR_WIDTH};
use crate::test_support::{content_button, shapes, studio};
use egui::{Pos2, Rect};
use egui_kittest::Harness;

/// The German page with studios A (1), B (2) and C (3) in that order.
pub(super) fn three() -> (Harness<'static, OH3App>, FakeWorker) {
    page_with("de", vec![studio(1, "A"), studio(2, "B"), studio(3, "C")])
}

pub(super) fn pointer_button(harness: &mut Harness<'static, OH3App>, pos: Pos2, pressed: bool) {
    harness.event(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
}

/// Moves the pointer to `pos` in a few steps, as a real pointer would.
pub(super) fn move_to(harness: &mut Harness<'static, OH3App>, pos: Pos2) {
    let start = harness.ctx.input(|i| i.pointer.latest_pos()).unwrap_or(pos);
    for step in 1..=4u8 {
        harness.hover_at(start.lerp(pos, f32::from(step) / 4.0));
        harness.run();
    }
}

/// Presses the primary button at `from` and moves to `to` without releasing.
pub(super) fn press_and_move(harness: &mut Harness<'static, OH3App>, from: Pos2, to: Pos2) {
    harness.hover_at(from);
    harness.run();
    pointer_button(harness, from, true);
    move_to(harness, to);
}

/// Drags from `from` to `to` and releases there.
pub(super) fn drag(harness: &mut Harness<'static, OH3App>, from: Pos2, to: Pos2) {
    press_and_move(harness, from, to);
    pointer_button(harness, to, false);
}

/// The centre of the content button labelled `label`.
pub(super) fn centre(harness: &Harness<'static, OH3App>, label: &str) -> Pos2 {
    content_button(harness, label).rect().center()
}

/// Where a case drops: a point given by the rows' rects.
#[derive(Debug, Clone, Copy)]
pub(super) enum Target {
    /// The upper half of the row labelled so.
    UpperHalf(&'static str),
    /// The lower half of the row labelled so.
    LowerHalf(&'static str),
    /// Above the card, over the page title.
    AboveTheCard,
    /// Below the card, near the window's bottom.
    BelowTheCard,
}

impl Target {
    pub(super) fn pos(self, harness: &Harness<'static, OH3App>, x: f32) -> Pos2 {
        let y = match self {
            Self::UpperHalf(label) => content_button(harness, label).rect().top() + 5.0,
            Self::LowerHalf(label) => content_button(harness, label).rect().bottom() - 5.0,
            Self::AboveTheCard => 30.0,
            Self::BelowTheCard => harness.ctx.content_rect().bottom() - 10.0,
        };
        egui::pos2(x, y)
    }
}

/// The insertion lines: horizontal, in the accent colour.
pub(super) fn insertion_lines(harness: &Harness<'static, OH3App>) -> Vec<(f32, f32, f32, f32)> {
    lines_in(harness, harness.ctx.global_style().visuals.hyperlink_color)
}

/// Every horizontal line painted in `colour` in the content area: its y, left and right end and width.
pub(super) fn lines_in(harness: &Harness<'static, OH3App>, colour: egui::Color32) -> Vec<(f32, f32, f32, f32)> {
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

/// Whether the row of the studio `name` is filled as the dragged row: with the hover highlight's colour, inset.
pub(super) fn is_dimmed(harness: &Harness<'static, OH3App>, name: &str) -> bool {
    let fill = harness.ctx.global_style().visuals.widgets.hovered.weak_bg_fill;
    let grip = content_button(harness, &format!("{name} verschieben")).rect();
    let name = content_button(harness, name).rect();
    let row = Rect::from_min_max(name.min, grip.max).shrink2(HIGHLIGHT_INSET);
    filled_in_content(harness, fill).iter().any(|(rect, _)| *rect == row)
}
