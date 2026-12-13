//! The main window.

use oh3_core::{Language, Navigation, Studio, StudioId};
use oh3_storage::StorageError;
use rust_i18n::t;

use crate::dialogs::Dialogs;
use crate::pages::PageContext;
use crate::settings::{self, Settings};
use crate::startup::Startup;
use crate::store::{Failure, Store, StoreCommand, StoreEvent};
use crate::widgets::banner;
use crate::{pages, sidebar, style};

/// The application: holds the storage worker's handle and the last studio list it confirmed, and draws the main window.
#[derive(Debug)]
pub(crate) struct OH3App {
    state: State,
    /// All studios in the user's order, as the storage worker last reported them.
    studios: Vec<Studio>,
    /// The last failure the storage worker reported, shown in the error banner until dismissed.
    last_error: Option<Failure>,
    /// The open sheet and confirmation dialog.
    dialogs: Dialogs,
    /// The open page and the expanded sidebar section.
    navigation: Navigation,
    /// The language and theme the user picked.
    settings: Settings,
    /// The OS language, resolved once at startup: what the language choice "System" means.
    os_language: Language,
}

/// Whether the database could be opened at startup.
#[derive(Debug)]
enum State {
    /// The storage worker owns the open database.
    Ready(Store),
    /// The database could not be opened; the window shows why.
    Failed(StorageError),
}

impl OH3App {
    /// With an open database, starts the storage worker; it calls `notify` after every event (the app passes
    /// `request_repaint`). `settings` are the stored display settings, already applied; `os_language` is what the
    /// language choice "System" means.
    pub(crate) fn new(
        startup: Startup,
        settings: Settings,
        os_language: Language,
        notify: impl Fn() + Send + 'static,
    ) -> Self {
        let state = match startup {
            Startup::Ready(db) => State::Ready(Store::start(db, notify)),
            Startup::Failed(err) => State::Failed(err),
        };
        Self::with_state(state, settings, os_language)
    }

    /// A ready app on `store`, without opening a database: view tests pass [`Store::fake`].
    #[cfg(test)]
    pub(crate) fn with_store(store: Store) -> Self {
        Self::with_state(State::Ready(store), Settings::default(), Language::German)
    }

    /// The display settings as the user last picked them.
    #[cfg(test)]
    pub(crate) fn settings(&self) -> Settings {
        self.settings
    }

    /// This app with other settings and OS language (view tests).
    #[cfg(test)]
    pub(crate) fn with_settings(mut self, settings: Settings, os_language: Language) -> Self {
        self.settings = settings;
        self.os_language = os_language;
        self
    }

    fn with_state(state: State, settings: Settings, os_language: Language) -> Self {
        Self {
            state,
            studios: Vec::new(),
            last_error: None,
            dialogs: Dialogs::default(),
            navigation: Navigation::default(),
            settings,
            os_language,
        }
    }

    /// All studios in the user's order, as last confirmed by the storage worker.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the pages read the list through PageContext; only tests use this"
        )
    )]
    pub(crate) fn studios(&self) -> &[Studio] {
        &self.studios
    }

    /// Hands `command` to the storage worker. Without a database there is none: the command is logged and dropped.
    pub(crate) fn send(&self, command: StoreCommand) {
        match &self.state {
            State::Ready(store) => store.send(command),
            State::Failed(_) => tracing::warn!(?command, "no database; command dropped"),
        }
    }

    /// Draws the main window: the sidebar and the open page, or only the startup error.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui) {
        self.apply_store_events();
        match &self.state {
            State::Ready(_) => {
                egui::Panel::left("sidebar")
                    .resizable(false)
                    .exact_size(style::SIDEBAR_WIDTH)
                    .frame(
                        egui::Frame::side_top_panel(ui.style())
                            .inner_margin(egui::Margin::symmetric(0, 8))
                            .fill(style::sidebar_fill(ui.visuals())),
                    )
                    .show(ui, |ui| {
                        sidebar::show(ui, &mut self.navigation, &self.studios, &mut self.dialogs);
                    });
                let before = self.settings;
                let reordered = egui::CentralPanel::default()
                    .frame(egui::Frame::central_panel(ui.style()).inner_margin(style::CONTENT_MARGIN))
                    .show(ui, |ui| {
                        if let Some(failure) = &self.last_error
                            && banner::show(ui, failure)
                        {
                            self.last_error = None;
                        }
                        let mut cx = PageContext {
                            studios: &self.studios,
                            navigation: &mut self.navigation,
                            settings: &mut self.settings,
                            dialogs: &mut self.dialogs,
                            reordered: None,
                        };
                        pages::show(ui, &mut cx);
                        cx.reordered
                    })
                    .inner;
                if let Some(order) = reordered {
                    self.reorder(order);
                }
                self.apply_settings_change(ui.ctx(), before);
                self.show_dialogs(ui.ctx());
            }
            State::Failed(err) => {
                egui::CentralPanel::default().show(ui, |ui| show_startup_error(ui, err));
            }
        }
    }

    /// Shows the studios in `order` at once and asks the worker to store it; `order` is a permutation of the current
    /// studio ids (the Studios page builds it from this list). The worker's next list replaces this optimistic one (the
    /// old order, after a failure). The sidebar, drawn before the page, follows in the next frame: the release event of
    /// the drop makes egui request one (`PointerState::wants_repaint`; the drop tests wait only for requested frames).
    fn reorder(&mut self, order: Vec<StudioId>) {
        self.studios
            .sort_by_key(|studio| order.iter().position(|id| *id == studio.id));
        self.send(StoreCommand::Reorder(order));
    }

    /// Draws the open sheet or dialog over the window and sends what the user confirmed.
    fn show_dialogs(&mut self, ctx: &egui::Context) {
        let mut commands = Vec::new();
        self.dialogs.show(ctx, |command| commands.push(command));
        for command in commands {
            self.send(command);
        }
    }

    /// Applies what the page changed in the settings since `before`; the labels follow with the next frame.
    fn apply_settings_change(&self, ctx: &egui::Context, before: Settings) {
        if self.settings.language != before.language {
            settings::apply_language(ctx, self.settings.language, self.os_language);
            ctx.request_repaint();
        }
        if self.settings.theme != before.theme {
            settings::apply_theme(ctx, self.settings.theme);
        }
    }

    /// Takes in what the storage worker reported since the last frame.
    fn apply_store_events(&mut self) {
        let State::Ready(store) = &self.state else {
            return;
        };
        for event in store.try_events() {
            match event {
                StoreEvent::Studios(studios) => {
                    self.navigation.studios_changed(&studios);
                    self.studios = studios;
                }
                StoreEvent::Failed(failure) => {
                    tracing::warn!(?failure, "storage failed");
                    self.last_error = Some(failure);
                }
            }
        }
    }
}

impl eframe::App for OH3App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.settings.save(storage);
    }

    /// egui's memory (theme preference, scroll offsets, areas) would be a second store for the theme (ADR 0010).
    fn persist_egui_memory(&self) -> bool {
        false
    }
}

/// The buttons labelled `label` in the sidebar, the left `style::SIDEBAR_WIDTH` points of the window. The content area
/// can hold buttons of the same names (the Studios page lists the studios and has an add row), so a query over the whole
/// window cannot tell them apart.
#[cfg(test)]
pub(crate) fn sidebar_buttons<'h>(
    harness: &'h egui_kittest::Harness<'static, OH3App>,
    label: &'h str,
) -> Vec<egui_kittest::Node<'h>> {
    use egui_kittest::kittest::Queryable as _;
    harness
        .query_all_by_role_and_label(egui::accesskit::Role::Button, label)
        .filter(|node| node.rect().center().x < style::SIDEBAR_WIDTH)
        .collect()
}

/// The buttons labelled `label` in the content area, right of the sidebar.
#[cfg(test)]
pub(crate) fn content_buttons<'h>(
    harness: &'h egui_kittest::Harness<'static, OH3App>,
    label: &'h str,
) -> Vec<egui_kittest::Node<'h>> {
    use egui_kittest::kittest::Queryable as _;
    harness
        .query_all_by_role_and_label(egui::accesskit::Role::Button, label)
        .filter(|node| node.rect().center().x >= style::SIDEBAR_WIDTH)
        .collect()
}

/// The one button labelled `label` in the sidebar.
#[cfg(test)]
pub(crate) fn sidebar_button<'h>(
    harness: &'h egui_kittest::Harness<'static, OH3App>,
    label: &'h str,
) -> egui_kittest::Node<'h> {
    let mut found = sidebar_buttons(harness, label);
    assert_eq!(found.len(), 1, "sidebar buttons labelled {label}");
    found.remove(0)
}

/// The one button labelled `label` in the content area.
#[cfg(test)]
pub(crate) fn content_button<'h>(
    harness: &'h egui_kittest::Harness<'static, OH3App>,
    label: &'h str,
) -> egui_kittest::Node<'h> {
    let mut found = content_buttons(harness, label);
    assert_eq!(found.len(), 1, "content buttons labelled {label}");
    found.remove(0)
}

/// A view-test harness on `app` (800 × 600 points), styled the way `main` styles the window.
#[cfg(test)]
pub(crate) fn test_harness(app: OH3App) -> egui_kittest::Harness<'static, OH3App> {
    egui_kittest::Harness::builder()
        .with_context_setup(style::apply)
        .build_ui_state(|ui, app: &mut OH3App| app.show(ui), app)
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
mod studio_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::FailureKind;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use oh3_storage::{Database, StorageError};
    use std::path::PathBuf;
    use std::time::Duration;

    // nextest runs every test in its own process, so setting the global locale here cannot leak into other tests.
    fn harness(startup: Startup, locale: &str) -> Harness<'static, OH3App> {
        rust_i18n::set_locale(locale);
        let mut harness = test_harness(OH3App::new(startup, Settings::default(), Language::German, || {}));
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
        let mut harness = test_harness(OH3App::new(
            Startup::Failed(too_new()),
            Settings::default(),
            Language::German,
            || {},
        ));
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
        assert!(harness.query_by_label("Übersicht").is_none(), "no sidebar");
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

    fn studio(id: i64, name: &str) -> Studio {
        Studio {
            id: oh3_core::StudioId(id),
            name: oh3_core::StudioName::parse(name).unwrap(),
        }
    }

    #[test]
    fn a_list_from_the_store_replaces_the_shown_studios() {
        let (store, worker) = Store::fake();
        let mut harness = test_harness(OH3App::with_store(store));
        worker.emit(StoreEvent::Studios(vec![studio(1, "A"), studio(2, "B")]));
        harness.run();

        worker.emit(StoreEvent::Studios(vec![studio(2, "B")]));
        harness.run();

        assert_eq!(harness.state().studios(), [studio(2, "B")]);
    }

    #[test]
    fn a_failure_from_the_store_is_kept_as_the_last_error() {
        let (store, worker) = Store::fake();
        let mut harness = test_harness(OH3App::with_store(store));

        let failure = Failure::new(FailureKind::Save, "disk full");
        worker.emit(StoreEvent::Failed(failure.clone()));
        harness.run();

        assert_eq!(harness.state().last_error, Some(failure));
    }

    #[test]
    fn send_hands_the_command_to_the_store() {
        let (store, worker) = Store::fake();
        let app = OH3App::with_store(store);

        app.send(StoreCommand::Delete(oh3_core::StudioId(3)));

        assert_eq!(worker.commands(), [StoreCommand::Delete(oh3_core::StudioId(3))]);
    }

    #[test]
    fn a_ready_app_shows_the_studios_the_worker_loaded() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in(tmp.path()).unwrap();
        let stored = db.add_studio(&oh3_core::StudioName::parse("A").unwrap()).unwrap();
        let (repaint, repaints) = std::sync::mpsc::channel();
        let app = OH3App::new(Startup::Ready(db), Settings::default(), Language::German, move || {
            repaint.send(()).unwrap();
        });
        let mut harness = test_harness(app);

        assert_eq!(
            repaints.recv_timeout(Duration::from_secs(10)),
            Ok(()),
            "repaint requested"
        );
        harness.run();

        assert_eq!(harness.state().studios(), [stored]);
    }
}
