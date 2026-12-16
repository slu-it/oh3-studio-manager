//! A search field for a table: full width, a magnifier at its left, a hint while empty and a button that clears it.

use egui::accesskit::Role;
use egui::{Id, Margin, Response, Sense, TextEdit, Ui, WidgetInfo, pos2, vec2};
use egui_phosphor::regular::{MAGNIFYING_GLASS, X};

use crate::style::{BODY, MIN_TOUCH, keep_focus_in_view};

/// Space left of the text for the magnifier.
const ICON_SLOT: i8 = 40;
/// Space right of the text while the clear button shows: as wide as a touch target.
const CLEAR_SLOT: i8 = 44;
/// Space right of the text while there is no clear button.
const PLAIN_END: i8 = 12;

/// Draws the field with the id `id` over `text`; `hint` shows while it is empty, `clear` names the button that clears
/// it, which shows while there is text. Escape clears the text and keeps the focus; in an empty field it leaves the
/// field. Returns the text field's response (`changed()` after typing or clearing).
pub(crate) fn show(ui: &mut Ui, id: Id, hint: &str, clear: &str, text: &mut String) -> Response {
    let end = if text.is_empty() { PLAIN_END } else { CLEAR_SLOT };
    let edit = TextEdit::singleline(text)
        .id(id)
        .hint_text(hint)
        .desired_width(f32::INFINITY)
        .min_size(vec2(0.0, MIN_TOUCH))
        // The theme's style puts the text at the top of a field taller than its row.
        .align(egui::Align2::LEFT_CENTER)
        .margin(Margin {
            left: ICON_SLOT,
            right: end,
            top: 8,
            bottom: 8,
        });
    let mut field = ui.add(edit);
    keep_focus_in_view(&field);
    // Escape ends the focus before the frame's widgets run, so the field has "lost" it, with the key still readable.
    let escaped = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape));
    if escaped && !text.is_empty() {
        text.clear();
        field.mark_changed();
        field.request_focus();
    }
    if ui.is_rect_visible(field.rect) {
        let color = ui.visuals().weak_text_color();
        let center = pos2(field.rect.left() + f32::from(ICON_SLOT) / 2.0, field.rect.center().y);
        ui.painter().text(
            center,
            egui::Align2::CENTER_CENTER,
            MAGNIFYING_GLASS,
            egui::FontId::proportional(BODY),
            color,
        );
    }
    if !text.is_empty() && clear_button(ui, id, &field, clear) {
        text.clear();
        field.mark_changed();
        field.request_focus();
    }
    field
}

/// The id of the button that clears the field with the id `field`.
pub(crate) fn clear_id(field: Id) -> Id {
    field.with("clear")
}

/// The ✕ at the right end of `field`, named `label`; returns whether it was clicked.
fn clear_button(ui: &Ui, id: Id, field: &Response, label: &str) -> bool {
    let rect = egui::Rect::from_min_size(
        pos2(field.rect.right() - MIN_TOUCH, field.rect.top()),
        vec2(MIN_TOUCH, field.rect.height()),
    );
    let response = ui.interact(rect, clear_id(id), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    keep_focus_in_view(&response);
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            X,
            egui::FontId::proportional(BODY),
            if response.hovered() || response.has_focus() {
                visuals.text_color()
            } else {
                ui.visuals().weak_text_color()
            },
        );
    }
    response.clicked()
}

#[cfg(test)]
mod tests;
