//! The main window.

use jiff::Timestamp;
use oh3_core::{Booking, BookingType, BookingTypeId, Language, Navigation, Studio, StudioId};
use oh3_storage::StorageError;
use rust_i18n::t;

use crate::calendar;
use crate::dialogs::{Dialogs, Known};
use crate::pages::PageContext;
use crate::settings::{self, Settings};
use crate::startup::Startup;
use crate::store::{CountOf, Failure, Store, StoreCommand, StoreEvent, Watch};
use crate::widgets::banner;
use crate::{pages, sidebar, style};

/// The application: holds the storage worker's handle and the studios, booking types and bookings it last confirmed,
/// and draws the main window.
#[derive(Debug)]
pub(crate) struct OH3App {
    state: State,
    /// All studios in the user's order, as the storage worker last reported them.
    studios: Vec<Studio>,
    /// All booking types in the user's order, as the storage worker last reported them.
    booking_types: Vec<BookingType>,
    /// The bookings of the current watch, as the storage worker last reported them; empty until it has answered.
    bookings: Vec<Booking>,
    /// The time ranges the views asked for.
    watch: Watch,
    /// The last booking count the worker reported, and what it counted.
    booking_count: Option<(CountOf, u64)>,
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
    /// The calendar's mode, date and zoom, shared by the Overview and the studio pages.
    calendar: calendar::State,
    /// The only clock the calendar reads ("now" and "today"); tests fix it.
    clock: fn() -> Timestamp,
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

    /// This app with other settings and OS language (view tests); the calendar starts again from them.
    #[cfg(test)]
    pub(crate) fn with_settings(mut self, settings: Settings, os_language: Language) -> Self {
        self.settings = settings;
        self.os_language = os_language;
        self.calendar = calendar_wiring::state(settings, self.clock);
        self
    }

    fn with_state(state: State, settings: Settings, os_language: Language) -> Self {
        let clock: fn() -> Timestamp = Timestamp::now;
        Self {
            state,
            studios: Vec::new(),
            booking_types: Vec::new(),
            bookings: Vec::new(),
            watch: Watch::default(),
            booking_count: None,
            last_error: None,
            dialogs: Dialogs::default(),
            navigation: Navigation::default(),
            settings,
            os_language,
            calendar: calendar_wiring::state(settings, clock),
            clock,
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

    /// All booking types in the user's order, as last confirmed by the storage worker.
    #[cfg(test)]
    pub(crate) fn booking_types(&self) -> &[BookingType] {
        &self.booking_types
    }

    /// The bookings of the current watch, as last confirmed by the storage worker.
    #[cfg(test)]
    pub(crate) fn bookings(&self) -> &[Booking] {
        &self.bookings
    }

    /// The last booking count the storage worker reported.
    #[cfg(test)]
    pub(crate) fn booking_count(&self) -> Option<(CountOf, u64)> {
        self.booking_count
    }

    /// Asks for the bookings in `watch`. A different watch than the current one is sent to the worker; a new calendar
    /// range clears the bookings (none is confirmed for it yet), while another sheet day alone keeps them until the
    /// answer arrives (the calendar behind the sheet stays as it was). The same watch does nothing, so views call
    /// this every frame.
    pub(crate) fn watch(&mut self, watch: Watch) {
        if watch != self.watch {
            if watch.calendar != self.watch.calendar {
                self.bookings.clear();
            }
            self.watch = watch;
            self.send(StoreCommand::Watch(watch));
        }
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
        let now = (self.clock)();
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
                let (reordered, reordered_types, shown) = egui::CentralPanel::default()
                    .frame(egui::Frame::central_panel(ui.style()).inner_margin(style::CONTENT_MARGIN))
                    .show(ui, |ui| {
                        if let Some(failure) = &self.last_error
                            && banner::show(ui, failure)
                        {
                            self.last_error = None;
                        }
                        let mut cx = PageContext {
                            studios: &self.studios,
                            booking_types: &self.booking_types,
                            bookings: &self.bookings,
                            navigation: &mut self.navigation,
                            settings: &mut self.settings,
                            dialogs: &mut self.dialogs,
                            reordered: None,
                            reordered_types: None,
                            calendar: &mut self.calendar,
                            now,
                            calendar_output: None,
                        };
                        pages::show(ui, &mut cx);
                        (cx.reordered, cx.reordered_types, cx.calendar_output)
                    })
                    .inner;
                if let Some(order) = reordered {
                    self.reorder(order);
                }
                if let Some(order) = reordered_types {
                    self.reorder_types(order);
                }
                self.calendar_shown(shown);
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

    /// Shows the booking types in `order` at once and asks the worker to store it; `order` is a permutation of the
    /// current booking type ids (the types tab builds it from this list). The worker's next list replaces this
    /// optimistic one (the old order, after a failure).
    fn reorder_types(&mut self, order: Vec<BookingTypeId>) {
        self.booking_types
            .sort_by_key(|kind| order.iter().position(|id| *id == kind.id));
        self.send(StoreCommand::ReorderTypes(order));
    }

    /// Draws the open sheet or dialog over the window and sends what the user confirmed.
    fn show_dialogs(&mut self, ctx: &egui::Context) {
        if self.dialogs.counting() {
            self.booking_count = None;
        }
        let mut commands = Vec::new();
        let known = Known {
            studios: &self.studios,
            booking_types: &self.booking_types,
            bookings: &self.bookings,
            today: oh3_core::local((self.clock)()).0,
        };
        self.dialogs.show(ctx, self.booking_count, &known, |command| {
            commands.push(command);
        });
        for command in commands {
            if let StoreCommand::UpdateBooking(id, update) = &command {
                self.show_update(*id, update);
            }
            self.send(command);
        }
        self.watch_sheet_day();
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
                StoreEvent::BookingTypes(types) => self.booking_types = types,
                // An answer to an earlier watch (the user navigated on) is stale.
                StoreEvent::Bookings(watch, bookings) => {
                    if watch == self.watch {
                        self.bookings = bookings;
                    }
                }
                StoreEvent::BookingCount(of, count) => self.booking_count = Some((of, count)),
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

    /// The display settings and how the calendar was left: its mode and zoom.
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.settings_to_save().save(storage);
    }

    /// egui's memory (theme preference, scroll offsets, areas) would be a second store for the theme (ADR 0010).
    fn persist_egui_memory(&self) -> bool {
        false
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

mod calendar_wiring;

#[cfg(test)]
mod booking_tests;
#[cfg(test)]
mod studio_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::FailureKind;
    use crate::test_support::{id, studio, test_harness};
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

        app.send(StoreCommand::Delete(id(3)));

        assert_eq!(worker.commands(), [StoreCommand::Delete(id(3))]);
    }

    #[test]
    fn a_ready_app_shows_the_studios_the_worker_loaded() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in(tmp.path()).unwrap();
        let stored = db
            .add_studio(&oh3_core::StudioName::parse("A").unwrap(), oh3_core::StudioColor::Blue)
            .unwrap();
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
