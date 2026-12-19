//! The info icon by a field's label: the text on hover, and as a popup under the icon on a click, a tap, or Space or Enter
//! while the icon has the keyboard focus (`docs/ui-conventions.md`).

use egui::accesskit::Role;
use egui::{
    Id, Popup, PopupCloseBehavior, Rect, Response, RichText, Sense, TextStyle, Ui, WidgetInfo, WidgetText, vec2,
};
use egui_phosphor::regular::INFO;

use oh3_ui::style::{MIN_TOUCH, keep_focus_in_view};

/// The widest the popup's text gets before it wraps.
const POPUP_WIDTH: f32 = 280.0;
/// Space left and right of the glyph inside the highlight and the focus ring.
const MARK_GAP: f32 = 3.0;
/// Corner radius of the highlight and the focus ring.
const MARK_CORNER: f32 = 4.0;

/// The icon with `text` as its information and `name` as its accessible name, drawn right of `label`, the label just
/// drawn in `ui`. The icon is not part of the layout: it takes no room, so the label's row stays as tall as it is. Its
/// hit area is as tall as the label's row and at least [`MIN_TOUCH`] wide, centred on the glyph. `id` is the icon's own.
pub(super) fn show(ui: &mut Ui, id: Id, label: Rect, (name, text): (&str, &str)) -> Response {
    let glyph = WidgetText::from(RichText::new(INFO).color(ui.visuals().weak_text_color())).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        TextStyle::Body,
    );
    // Half a spacing between the label and the ring around the glyph, as between two widgets.
    let left = label.right() + ui.spacing().item_spacing.x / 2.0 + MARK_GAP;
    let glyph_rect = Rect::from_min_size(egui::pos2(left, label.center().y - glyph.size().y / 2.0), glyph.size());
    let width = glyph.size().x.max(MIN_TOUCH);
    let area = Rect::from_center_size(glyph_rect.center(), vec2(width, label.height()));
    let response = ui.interact(area, id, Sense::click());
    // The glyph is small and faint: a hover or the keyboard focus lights it up, and the focus also rings it (the focus ring
    // as the calendar's chips have). Only sideways: the glyph is as tall as the label row, which the ring (drawn inside
    // the mark) must not leave.
    let mark = glyph_rect.expand2(vec2(MARK_GAP, 0.0));
    if response.hovered() || response.has_focus() {
        let fill = ui.visuals().widgets.hovered.weak_bg_fill;
        ui.painter().rect_filled(mark, MARK_CORNER, fill);
    }
    if response.has_focus() {
        let stroke = ui.visuals().selection.stroke;
        ui.painter()
            .rect_stroke(mark, MARK_CORNER, stroke, egui::StrokeKind::Inside);
    }
    ui.painter()
        .galley(glyph_rect.min, glyph, ui.visuals().weak_text_color());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    // What a screen reader says besides the name: the popup is not there until it is opened.
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_description(text.to_owned()));
    keep_focus_in_view(&response);
    let response = response.on_hover_text(text);
    // A popup that stays open when Tab moves the focus on would make the sheet's Enter quiet (`popup_open`). One opened by a
    // click never had the focus, so only a lost focus closes it.
    if response.lost_focus() {
        Popup::close_id(ui.ctx(), Popup::default_response_id(&response));
    }
    Popup::from_toggle_button_response(&response)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_max_width(POPUP_WIDTH);
            ui.label(text);
        });
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Shape;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use oh3_ui::test_support::shapes;

    const NAME: &str = "Hinweis";

    /// A label with the icon right of it.
    fn icon() -> Harness<'static> {
        let mut harness = Harness::builder()
            .with_size(vec2(400.0, 200.0))
            .with_context_setup(oh3_ui::style::apply)
            .build_ui(|ui| {
                let label = ui.label("Titel");
                show(ui, Id::unique("icon"), label.rect, (NAME, "Optional."));
            });
        harness.run();
        harness
    }

    /// What the rects painted with the stroke `stroke` cover, the stroke included, and the rects filled with `fill`.
    fn marks(harness: &Harness<'static>, stroke: egui::Stroke, fill: egui::Color32) -> (Vec<Rect>, Vec<Rect>) {
        let (mut stroked, mut filled) = (Vec::new(), Vec::new());
        for shape in shapes(harness) {
            if let Shape::Rect(shape) = shape {
                if shape.stroke == stroke {
                    stroked.push(shape.visual_bounding_rect());
                }
                if shape.fill == fill {
                    filled.push(shape.rect);
                }
            }
        }
        (stroked, filled)
    }

    /// Where the icon's glyph is painted.
    fn glyph(harness: &Harness<'static>) -> Rect {
        let glyphs: Vec<Rect> = shapes(harness)
            .into_iter()
            .filter_map(|shape| match shape {
                Shape::Text(text) if text.galley.text() == INFO => Some(text.galley.rect.translate(text.pos.to_vec2())),
                _ => None,
            })
            .collect();
        assert_eq!(glyphs.len(), 1, "{glyphs:?}");
        glyphs[0]
    }

    #[test]
    fn the_focus_puts_the_selection_stroke_around_the_glyph_and_the_hover_a_highlight_behind_it() {
        let mut harness = icon();
        let visuals = harness.ctx.global_style().visuals.clone();
        let (stroke, fill) = (visuals.selection.stroke, visuals.widgets.hovered.weak_bg_fill);
        assert_eq!(marks(&harness, stroke, fill), (vec![], vec![]), "marked at rest");

        harness.get_by_role_and_label(Role::Button, NAME).focus();
        harness.run();
        let (stroked, filled) = marks(&harness, stroke, fill);
        let target = harness.get_by_role_and_label(Role::Button, NAME).rect();
        assert_eq!(stroked.len(), 1, "focus ring: {stroked:?}");
        assert!(
            target.contains_rect(stroked[0]),
            "ring {stroked:?} outside the hit area {target:?}"
        );
        let label = harness.get_by_role_and_label(Role::Label, "Titel").rect();
        let gap = stroked[0].left() - label.right();
        let spacing = harness.ctx.global_style().spacing.item_spacing.x;
        assert!(
            gap >= spacing / 2.0 - 0.01,
            "ring {stroked:?} {gap} pt from the label {label:?}"
        );
        let glyph = glyph(&harness);
        assert!(
            stroked[0].contains_rect(glyph),
            "ring {stroked:?} not around the glyph {glyph:?}"
        );
        assert_eq!(filled, stroked, "highlight while focused");

        let mut harness = icon();
        let target = harness.get_by_role_and_label(Role::Button, NAME).rect();
        harness.hover_at(target.center());
        harness.run();
        let (stroked, filled) = marks(&harness, stroke, fill);
        assert_eq!(
            (stroked.len(), filled.len()),
            (0, 1),
            "hovered: ring {stroked:?}, highlight {filled:?}"
        );
    }
}
