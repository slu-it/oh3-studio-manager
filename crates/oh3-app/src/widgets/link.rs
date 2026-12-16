//! A text that leads to another record: as tall as a touch target, underlined while hovered or focused.

use egui::accesskit::Role;
use egui::{Response, Sense, Stroke, TextStyle, TextWrapMode, Ui, WidgetInfo, WidgetText, pos2, vec2};

use crate::style::{MIN_TOUCH, keep_focus_in_view};

/// Width of the line under the text.
const UNDERLINE: f32 = 1.0;

/// Draws `text` as a link in the accent colour, cut with "…" where it does not fit the row.
pub(crate) fn show(ui: &mut Ui, text: &str) -> Response {
    let galley =
        WidgetText::from(text).into_galley(ui, Some(TextWrapMode::Truncate), ui.available_width(), TextStyle::Body);
    let size = vec2(galley.size().x.max(MIN_TOUCH), MIN_TOUCH);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Link, ui.is_enabled(), text));
    keep_focus_in_view(&response);
    if ui.is_rect_visible(rect) {
        let color = ui.visuals().hyperlink_color;
        let at = pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
        let under = egui::Rect::from_min_size(at, galley.size());
        ui.painter().galley(at, galley, color);
        if response.hovered() || response.has_focus() {
            let stroke = Stroke::new(UNDERLINE, color);
            ui.painter().hline(under.x_range(), under.bottom(), stroke);
        }
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::shapes;
    use egui::{Rect, Shape};
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    /// A link "Anna" under another widget, in a window of `width`.
    fn link(width: f32, text: &'static str) -> Harness<'static> {
        let mut harness = Harness::builder()
            .with_size(vec2(width, 200.0))
            .with_context_setup(crate::style::apply)
            .build_ui(move |ui| {
                ui.label("above");
                show(ui, text);
            });
        harness.run();
        harness
    }

    /// Where the text `text` is painted, and the lines in the accent colour.
    fn painted(harness: &Harness<'static>, text: &str) -> (Rect, Vec<Rect>) {
        let accent = harness.ctx.global_style().visuals.hyperlink_color;
        let (mut texts, mut lines) = (Vec::new(), Vec::new());
        for shape in shapes(harness) {
            match shape {
                Shape::Text(shape) if shape.galley.text() == text => {
                    texts.push(shape.galley.rect.translate(shape.pos.to_vec2()));
                }
                Shape::LineSegment { points, stroke } if stroke.color == accent => {
                    lines.push(Rect::from_two_pos(points[0], points[1]));
                }
                _ => {}
            }
        }
        assert_eq!(texts.len(), 1, "{texts:?}");
        (texts[0], lines)
    }

    #[test]
    fn the_text_is_in_the_middle_of_a_touch_target_and_starts_at_its_left() {
        let harness = link(400.0, "Al");

        let target = harness.get_by_role_and_label(Role::Link, "Al").rect();
        let (text, lines) = painted(&harness, "Al");
        assert_eq!(target.size(), vec2(MIN_TOUCH, MIN_TOUCH));
        assert!((text.center().y - target.center().y).abs() < 0.5, "{text:?} {target:?}");
        assert!((text.left() - target.left()).abs() < 0.5, "{text:?} {target:?}");
        assert_eq!(lines, [], "underlined");
    }

    #[rstest::rstest]
    #[case::hovered(false)]
    #[case::focused(true)]
    fn it_is_underlined_while_hovered_or_focused(#[case] focus: bool) {
        let mut harness = link(400.0, "Anna Weber");
        let target = harness.get_by_role_and_label(Role::Link, "Anna Weber").rect();

        if focus {
            harness.get_by_role_and_label(Role::Link, "Anna Weber").focus();
        } else {
            harness.hover_at(target.center());
        }
        harness.run();

        let (text, lines) = painted(&harness, "Anna Weber");
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!((lines[0].top() - text.bottom()).abs() < 1.0, "{lines:?} {text:?}");
        assert!((lines[0].width() - text.width()).abs() < 1.0, "{lines:?} {text:?}");
    }

    #[test]
    fn a_text_longer_than_the_row_is_cut_to_it() {
        let name = "Veranstaltungsgesellschaft für große Feste am See";
        let harness = link(200.0, name);

        let target = harness.get_by_role_and_label(Role::Link, name).rect();
        assert!(target.right() <= 192.0 && target.height() < 45.0, "{target:?}");
    }
}
