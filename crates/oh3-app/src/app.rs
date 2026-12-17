//! The main window.

use jiff::Timestamp;
use oh3_core::{CalendarEntry, CustomerId, EntryType, EntryTypeId, Language, Navigation, Studio, StudioId};
use oh3_storage::{StorageError, Upcoming};

use self::directory::Directory;
use crate::dialogs::{Dialogs, Known};
use crate::pages::PageContext;
use crate::pages::bookings::BookingsState;
use crate::pages::customer_detail::CustomerPageState;
use crate::pages::customers::CustomersState;
use crate::settings::{self, Settings};
use crate::startup::Startup;
use crate::store::{CountOf, Failure, SaveId, Store, StoreCommand, Watch};
use crate::widgets::banner;
use crate::{pages, sidebar, style};

/// How often the window looks again while a save or a check waits, to notice a worker that ended without a word.
const ANSWER_POLL: std::time::Duration = std::time::Duration::from_secs(1);

/// The application: holds the storage worker's handle and what it last confirmed (studios, entry types, customers,
/// bookings and the watched entries), and draws the main window.
#[derive(Debug)]
pub(crate) struct OH3App {
    state: State,
    /// All studios in the user's order, as the storage worker last reported them.
    studios: Vec<Studio>,
    /// All entry types in the user's order, as the storage worker last reported them.
    entry_types: Vec<EntryType>,
    /// All customers and bookings, as the storage worker last reported them, found by id.
    directory: Directory,
    /// The entries in the time ranges of the current watch, as the storage worker last reported them; empty until it has
    /// answered. Whose entry it is, its link says, never the list that holds it: an edit that changes the link stays in
    /// the lists the entry was in until the worker answers.
    entries: Vec<CalendarEntry>,
    /// Whether `entries` are the worker's answer for the calendar's range of the current watch.
    entries_known: bool,
    /// The entries of the watched booking, whatever its status; empty until the worker has answered. Apart from
    /// `entries`, which the calendars draw: a cancelled booking's entries are only here. Whoever draws the watched
    /// booking's entries takes them from both lists by their link (`booking_entries::entries_linked_to`).
    booking_entries: Vec<CalendarEntry>,
    /// The entries of the watched customer (their own and their live bookings') with that customer, whose page is open;
    /// `None` until the worker has answered and when no customer is watched. Apart from `entries`, which holds the watched
    /// ranges only.
    customer_entries: Option<(CustomerId, Vec<CalendarEntry>)>,
    /// The time ranges, the booking and the customer the views asked for.
    watch: Watch,
    /// The entry the sheet's pending edit replaced in the lists, for putting it back if the save fails.
    unsaved: Option<(SaveId, CalendarEntry)>,
    /// The statuses and paid flags picked on bookings' pages whose saves wait, in the order they were sent.
    quick_saves: Vec<booking_changes::QuickSave>,
    /// The last entry count the worker reported, and what it counted.
    entry_count: Option<(CountOf, u64)>,
    /// What the customer last checked still has from today on, for the delete dialog.
    customer_upcoming: Option<(CustomerId, Upcoming)>,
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
    /// The Bookings page's period, filter, search text, order and rows, kept while another page is shown.
    bookings_state: BookingsState,
    /// The Customers page's search text, order and rows, kept while another page is shown.
    customers_state: CustomersState,
    /// What a customer's page keeps during a visit.
    customer_page: CustomerPageState,
    /// The Overview's calendar and the studio pages' (one for all), sharing only the date, and the bookings' pages'.
    calendars: calendar_wiring::Calendars,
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
        self.calendars = calendar_wiring::Calendars::new(settings, self.clock);
        self
    }

    fn with_state(state: State, settings: Settings, os_language: Language) -> Self {
        let clock: fn() -> Timestamp = Timestamp::now;
        Self {
            state,
            studios: Vec::new(),
            entry_types: Vec::new(),
            directory: Directory::default(),
            entries: Vec::new(),
            entries_known: false,
            booking_entries: Vec::new(),
            customer_entries: None,
            watch: Watch::default(),
            unsaved: None,
            quick_saves: Vec::new(),
            entry_count: None,
            customer_upcoming: None,
            last_error: None,
            dialogs: Dialogs::default(),
            navigation: Navigation::default(),
            bookings_state: BookingsState::default(),
            customers_state: CustomersState::default(),
            customer_page: CustomerPageState::default(),
            settings,
            os_language,
            calendars: calendar_wiring::Calendars::new(settings, clock),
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

    /// All entry types in the user's order, as last confirmed by the storage worker.
    #[cfg(test)]
    pub(crate) fn entry_types(&self) -> &[EntryType] {
        &self.entry_types
    }

    /// The entries of the current watch, as last confirmed by the storage worker.
    #[cfg(test)]
    pub(crate) fn entries(&self) -> &[CalendarEntry] {
        &self.entries
    }

    /// The Bookings page's state.
    #[cfg(test)]
    pub(crate) fn bookings_state(&self) -> &BookingsState {
        &self.bookings_state
    }

    /// The Customers page's state.
    #[cfg(test)]
    pub(crate) fn customers_state(&self) -> &CustomersState {
        &self.customers_state
    }

    /// The last entry count the storage worker reported.
    #[cfg(test)]
    pub(crate) fn entry_count(&self) -> Option<(CountOf, u64)> {
        self.entry_count
    }

    /// Asks for the entries in `watch`. A different watch than the current one is sent to the worker; a new calendar
    /// range clears the entries (none is confirmed for it yet), while another sheet day alone keeps them until the
    /// answer arrives (the calendar behind the sheet stays as it was). Another booking clears only the booking's
    /// entries, another customer only the customer's. The same watch does nothing, so views call this every frame.
    pub(crate) fn watch(&mut self, watch: Watch) {
        if watch != self.watch {
            if watch.calendar != self.watch.calendar {
                self.entries.clear();
                self.entries_known = false;
            }
            if watch.booking != self.watch.booking {
                self.booking_entries.clear();
            }
            if watch.customer != self.watch.customer {
                self.customer_entries = None;
            }
            self.watch = watch;
            self.send(StoreCommand::Watch(watch));
        }
    }

    /// Hands `command` to the storage worker and returns whether it was queued. A change that cannot be queued, as
    /// the worker has ended, shows in the banner, unless it is a save: what waits for that says so itself (the sheet,
    /// or the status or paid flag picked on a booking's page). Without a database there is no worker: the command is
    /// logged and dropped.
    pub(crate) fn send(&mut self, command: StoreCommand) -> bool {
        let tell = command.changes() && command.save().is_none();
        let queued = match &self.state {
            State::Ready(store) => store.send(command),
            State::Failed(_) => {
                tracing::warn!(?command, "no database; command dropped");
                false
            }
        };
        if !queued && tell {
            self.last_error = Some(store_events::gone());
        }
        queued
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
                let (reordered, reordered_types, booking_change, shown) = egui::CentralPanel::default()
                    .frame(egui::Frame::central_panel(ui.style()).inner_margin(style::CONTENT_MARGIN))
                    .show(ui, |ui| {
                        if let Some(failure) = &self.last_error {
                            // A scope counts for one id, as the line below does without a banner: the page's widgets keep
                            // theirs, and the focus, when the banner comes or goes.
                            if ui.scope(|ui| banner::show(ui, failure, &self.directory)).inner {
                                self.last_error = None;
                            }
                        } else {
                            ui.skip_ahead_auto_ids(1);
                        }
                        let mut cx = PageContext {
                            studios: &self.studios,
                            entry_types: &self.entry_types,
                            entries: &self.entries,
                            entries_known: self.entries_known,
                            booking_entries: &self.booking_entries,
                            customer_entries: self
                                .customer_entries
                                .as_ref()
                                .map(|(customer, entries)| (*customer, entries.as_slice())),
                            directory: &self.directory,
                            navigation: &mut self.navigation,
                            settings: &mut self.settings,
                            dialogs: &mut self.dialogs,
                            reordered: None,
                            reordered_types: None,
                            booking_change: None,
                            bookings: &mut self.bookings_state,
                            customers: &mut self.customers_state,
                            customer_page: &mut self.customer_page,
                            calendars: &mut self.calendars,
                            now,
                            calendar_output: None,
                        };
                        pages::show(ui, &mut cx);
                        (cx.reordered, cx.reordered_types, cx.booking_change, cx.calendar_output)
                    })
                    .inner;
                if let Some(order) = reordered {
                    self.reorder(order);
                }
                if let Some(order) = reordered_types {
                    self.reorder_types(order);
                }
                if let Some(change) = booking_change {
                    self.change_booking(change);
                }
                self.calendar_shown(shown);
                self.apply_settings_change(ui.ctx(), before);
                self.show_dialogs(ui.ctx());
            }
            State::Failed(err) => {
                egui::CentralPanel::default().show(ui, |ui| startup_error::show(ui, err));
            }
        }
    }

    /// Shows the studios in `order` at once and asks the worker to store it; `order` is a permutation of the current
    /// studio ids (the Studios page builds it from this list). The worker's next list replaces this optimistic one (the
    /// old order, after a failure); without a worker the old order comes back at once. The sidebar, drawn before the page, follows in the next frame: the release event of
    /// the drop makes egui request one (`PointerState::wants_repaint`; the drop tests wait only for requested frames).
    fn reorder(&mut self, order: Vec<StudioId>) {
        let before = self.studios.clone();
        self.studios
            .sort_by_key(|studio| order.iter().position(|id| *id == studio.id));
        if !self.send(StoreCommand::Reorder(order)) {
            self.studios = before;
        }
    }

    /// Shows the entry types in `order` at once and asks the worker to store it; `order` is a permutation of the
    /// current entry type ids (the types tab builds it from this list). The worker's next list replaces this
    /// optimistic one (the old order, after a failure); without a worker the old order comes back at once.
    fn reorder_types(&mut self, order: Vec<EntryTypeId>) {
        let before = self.entry_types.clone();
        self.entry_types
            .sort_by_key(|kind| order.iter().position(|id| *id == kind.id));
        if !self.send(StoreCommand::ReorderTypes(order)) {
            self.entry_types = before;
        }
    }

    /// Draws the open sheet or dialog over the window and sends what the user confirmed.
    fn show_dialogs(&mut self, ctx: &egui::Context) {
        self.fail_what_waits_for_a_gone_worker();
        if self.dialogs.asking() {
            self.entry_count = None;
            self.customer_upcoming = None;
        }
        let mut commands = Vec::new();
        let now = (self.clock)();
        let known = Known {
            studios: &self.studios,
            entry_types: &self.entry_types,
            entries: &self.entries,
            directory: &self.directory,
            customer_upcoming: self.customer_upcoming,
            today: oh3_core::local(now).0,
            now,
        };
        self.dialogs.show(ctx, self.entry_count, &known, |command| {
            commands.push(command);
        });
        for command in commands {
            self.send_from_dialogs(command);
        }
        self.open_booking();
        let saving = self.dialogs.pending_saves().next().is_some() || !self.quick_saves.is_empty();
        if saving || self.dialogs.waits_for_check(self.customer_upcoming) {
            // A worker that panics calls no `notify`, so nothing would wake the window to see it is gone.
            ctx.request_repaint_after(ANSWER_POLL);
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
}

impl eframe::App for OH3App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }

    /// The display settings and how the calendars were left: their mode and zoom.
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.settings_to_save().save(storage);
    }

    /// egui's memory (theme preference, scroll offsets, areas) would be a second store for the theme (ADR 0010).
    fn persist_egui_memory(&self) -> bool {
        false
    }
}

mod booking_changes;
pub(crate) mod booking_entries;
pub(crate) mod calendar_wiring;
pub(crate) mod directory;
mod startup_error;
mod store_events;

#[cfg(test)]
mod booking_tests;
#[cfg(test)]
mod customer_page_tests;
#[cfg(test)]
mod customer_tests;
#[cfg(test)]
mod entry_tests;
#[cfg(test)]
mod gone_worker_tests;
#[cfg(test)]
mod studio_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{FailureKind, StoreEvent};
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
        let mut app = OH3App::with_store(store);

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
