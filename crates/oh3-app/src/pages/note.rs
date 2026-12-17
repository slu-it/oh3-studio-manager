//! The note of a record's page: as tall as its lines but at most a number of them, then it scrolls.

use egui::{Id, ScrollArea, TextStyle, Ui, UiBuilder};

/// Draws `note`, as tall as its lines but at most `lines`; nothing for an empty one. How far it is scrolled is kept under
/// `id`: make it from the record, so that the note of another one starts at its top.
pub(super) fn show(ui: &mut Ui, id: Id, note: &str, lines: f32) {
    if note.is_empty() {
        return;
    }
    let height = lines * ui.text_style_height(&TextStyle::Body);
    ui.scope_builder(UiBuilder::new().scope_id(id), |ui| {
        // A bar of its own room that shows whenever there is more: the floating one shows only under the pointer.
        ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        ScrollArea::vertical()
            .max_height(height)
            .min_scrolled_height(height)
            .auto_shrink([false, true])
            .show(ui, |ui| ui.label(note));
    });
}
