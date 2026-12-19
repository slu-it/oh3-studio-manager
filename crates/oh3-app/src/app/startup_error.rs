//! What the window shows when the database could not be opened.

use oh3_storage::StorageError;
use rust_i18n::t;

/// Draws `err` in the middle of the window's upper part, with the technical text where the app has no words of its own.
pub(super) fn show(ui: &mut egui::Ui, err: &StorageError) {
    /// Widest the message text gets, so long lines stay readable in a big window.
    const MAX_TEXT_WIDTH: f32 = 640.0;
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() / 4.0);
        ui.heading(t!("startup.db_error.title"));
        ui.add_space(12.0);
        let size = egui::vec2(ui.available_width().min(MAX_TEXT_WIDTH), ui.available_height());
        ui.allocate_ui(size, |ui| {
            ui.vertical_centered(|ui| match err {
                StorageError::SchemaTooNew { path, .. } => {
                    ui.label(t!("startup.db_error.too_new", path = path.display()));
                }
                StorageError::PreUpdateBackup { .. } => {
                    ui.label(t!("startup.db_error.pre_update"));
                    ui.add_space(6.0);
                    ui.monospace(err.to_string());
                }
                other => {
                    ui.label(t!("startup.db_error.generic"));
                    ui.add_space(6.0);
                    ui.monospace(other.to_string());
                }
            });
        });
    });
}
