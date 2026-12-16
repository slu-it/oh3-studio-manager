//! What the pages that list records in a table share (`docs/ui-conventions.md`, "Tables"): the "new" button of the
//! header and the keys of the page.

use egui::accesskit::Role;
use egui::{Id, Ui};
use egui_phosphor::regular::PLUS;

use crate::dialogs::Dialogs;
use crate::style::MIN_TOUCH;

/// The "new" button with a plus and `text`, which can be clicked while `enabled`; returns whether it was. Its accessible
/// name is the text alone.
pub(super) fn new_button(ui: &mut Ui, enabled: bool, text: &str) -> bool {
    let button = egui::Button::new(format!("{PLUS} {text}"))
        .wrap_mode(egui::TextWrapMode::Extend)
        .min_size(egui::vec2(MIN_TOUCH, MIN_TOUCH));
    let response = ui.add_enabled(enabled, button);
    response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, response.enabled(), text));
    response.clicked()
}

/// The page's keys, while no sheet, dialog or popup is open (the keyboard belongs to what is): Cmd/Ctrl+F focuses the
/// search field `search`; returns whether Cmd/Ctrl+N asked for a new record.
pub(super) fn keys(ui: &Ui, dialogs: &Dialogs, search: Id) -> bool {
    if dialogs.is_open() || egui::Popup::is_any_open(ui.ctx()) {
        return false;
    }
    if ui.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
        ui.memory_mut(|memory| memory.request_focus(search));
    }
    ui.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::N))
}
