//! Reordering the Studios page's rows by dragging a row's grip.

use egui::accesskit::Role;
use egui::{Id, Rect, Response, Sense, WidgetInfo};
use egui_phosphor::regular::DOTS_SIX_VERTICAL;
use rust_i18n::t;

use crate::style::BODY;

/// The drag grip of the studio `name` over `rect`: six dots in the weak text colour. It senses only drags, so a press
/// starts the drag at once, and it is no Tab stop (there is no keyboard reorder).
pub(super) fn grip(ui: &egui::Ui, id: Id, rect: Rect, name: &str) -> Response {
    let response = ui.interact(rect, id, Sense::DRAG);
    let label = t!("studio.move_label", name = name);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &label));
    if ui.is_rect_visible(rect) {
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            DOTS_SIX_VERTICAL,
            egui::FontId::proportional(BODY),
            ui.style().interact(&response).text_color(),
        );
    }
    response
}
