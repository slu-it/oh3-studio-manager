//! A studio's detail page.

use egui::accesskit::Role;
use egui::{Button, RichText, WidgetInfo};
use egui_phosphor::regular::{PENCIL_SIMPLE, TRASH};
use oh3_core::Studio;
use rust_i18n::t;

use crate::dialogs::Dialogs;
use crate::style::MIN_TOUCH;

pub(crate) fn show(ui: &mut egui::Ui, studio: &Studio, dialogs: &mut Dialogs) {
    super::header(ui, studio.name.as_str(), |ui| {
        // Right to left: the first button added is the rightmost.
        let error = crate::style::destructive(ui.visuals());
        if action(ui, TRASH, &t!("action.delete"), Some(error)) {
            dialogs.ask_delete(studio);
        }
        if action(ui, PENCIL_SIMPLE, &t!("action.edit"), None) {
            dialogs.open_edit(studio);
        }
    });
}

/// A header button with an icon before its text (in `color` when given); returns whether it was clicked. The accessible
/// name is the text alone.
fn action(ui: &mut egui::Ui, icon: &str, text: &str, color: Option<egui::Color32>) -> bool {
    let mut label = RichText::new(format!("{icon} {text}"));
    if let Some(color) = color {
        label = label.color(color);
    }
    let response = ui.add(Button::new(label).min_size(egui::vec2(0.0, MIN_TOUCH)));
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), text));
    response.clicked()
}
