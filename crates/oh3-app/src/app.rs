//! The main window.

use oh3_storage::StorageError;
use rust_i18n::t;

use crate::startup::Startup;

/// The application: owns the startup outcome and draws the main window.
#[derive(Debug)]
pub(crate) struct OH3App {
    startup: Startup,
}

impl OH3App {
    pub(crate) fn new(startup: Startup) -> Self {
        Self { startup }
    }

    /// Draws the main window's content. Empty while there are no features; shows the startup error if any.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().show(ui, |ui| match &self.startup {
            Startup::Ready(_) => {}
            Startup::Failed(err) => show_startup_error(ui, err),
        });
    }
}

impl eframe::App for OH3App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

fn show_startup_error(ui: &mut egui::Ui, err: &StorageError) {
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
                other => {
                    ui.label(t!("startup.db_error.generic"));
                    ui.add_space(6.0);
                    ui.monospace(other.to_string());
                }
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use oh3_storage::{Database, StorageError};
    use std::path::PathBuf;

    // nextest runs every test in its own process, so setting the global locale here cannot leak into other tests.
    fn harness(startup: Startup, locale: &str) -> Harness<'static, OH3App> {
        rust_i18n::set_locale(locale);
        let mut harness = Harness::new_ui_state(|ui, app: &mut OH3App| app.show(ui), OH3App::new(startup));
        harness.run();
        harness
    }

    fn too_new() -> StorageError {
        StorageError::SchemaTooNew {
            path: PathBuf::from("/data/db.sqlite3"),
            found: 7,
            known: 1,
        }
    }

    #[test]
    fn error_heading_sits_a_quarter_down_the_window() {
        rust_i18n::set_locale("de");
        let mut harness = Harness::builder().with_size(egui::vec2(800.0, 600.0)).build_ui_state(
            |ui, app: &mut OH3App| app.show(ui),
            OH3App::new(Startup::Failed(too_new())),
        );
        harness.run();

        let top = harness
            .get_by_label("Die Datenbank kann nicht geöffnet werden")
            .rect()
            .top();

        // A quarter of the panel's height below its top margin: visible, and not glued to the top edge.
        assert!((130.0..=170.0).contains(&top), "heading top at {top}");
    }

    #[test]
    fn ready_window_shows_no_error() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in(tmp.path()).unwrap();

        let harness = harness(Startup::Ready(db), "de");

        assert!(
            harness
                .query_by_label("Die Datenbank kann nicht geöffnet werden")
                .is_none()
        );
    }

    #[test]
    fn newer_database_shows_the_update_hint_in_german() {
        let harness = harness(Startup::Failed(too_new()), "de");

        harness.get_by_label("Die Datenbank kann nicht geöffnet werden");
        harness.get_by_label_contains("Die Datenbank /data/db.sqlite3 stammt von einer neueren Version");
    }

    #[test]
    fn newer_database_shows_the_update_hint_in_english() {
        let harness = harness(Startup::Failed(too_new()), "en");

        harness.get_by_label("The database cannot be opened");
        harness.get_by_label_contains("The database /data/db.sqlite3 was written by a newer version");
    }

    #[test]
    fn other_errors_show_the_generic_text_and_the_technical_detail() {
        let err = StorageError::NoDataDir;
        let detail = err.to_string();

        let harness = harness(Startup::Failed(err), "de");

        harness.get_by_label_contains("Beim Öffnen der Datenbank ist ein Fehler aufgetreten");
        harness.get_by_label(&detail);
    }
}
