//! What the window shows when the app cannot go on: the database could not be opened at startup, or a restore left it
//! without one.

use std::path::PathBuf;

use oh3_storage::StorageError;
use rust_i18n::t;

/// Why the app has no database to show.
#[derive(Debug)]
pub(super) enum StartupError {
    /// The database could not be opened at startup.
    Storage(StorageError),
    /// A restore failed and the old data did not open again: it is at `old_data`, `detail` is the technical text.
    RestoreLost { detail: String, old_data: PathBuf },
    /// The backup thread ended while it held the store for a restore.
    RestoreCutOff,
}

/// Draws `err` in the middle of the window's upper part, with the technical text where the app has no words of its own.
pub(super) fn show(ui: &mut egui::Ui, err: &StartupError) {
    /// Widest the message text gets, so long lines stay readable in a big window.
    const MAX_TEXT_WIDTH: f32 = 640.0;
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() / 4.0);
        ui.heading(match err {
            StartupError::Storage(_) => t!("startup.db_error.title"),
            StartupError::RestoreLost { .. } | StartupError::RestoreCutOff => t!("startup.restore.title"),
        });
        ui.add_space(12.0);
        let size = egui::vec2(ui.available_width().min(MAX_TEXT_WIDTH), ui.available_height());
        ui.allocate_ui(size, |ui| {
            ui.vertical_centered(|ui| match err {
                StartupError::Storage(err) => storage_error(ui, err),
                StartupError::RestoreLost { detail, old_data } => {
                    ui.label(t!("startup.restore.lost", path = old_data.display()));
                    ui.add_space(6.0);
                    ui.monospace(detail);
                }
                StartupError::RestoreCutOff => {
                    ui.label(t!("startup.restore.cut_off"));
                }
            });
        });
    });
}

fn storage_error(ui: &mut egui::Ui, err: &StorageError) {
    match err {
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
    }
}
