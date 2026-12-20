//! The main window.

use jiff::Timestamp;
use oh3_core::{CalendarEntry, CustomerId, EntryType, Language, Navigation, Planning, Studio};
use oh3_storage::Upcoming;

use self::backup_status::BackupStatus;
use self::backup_wiring::BackupParts;
use self::startup_error::StartupError;
use self::todo_lists::TodoLists;
use self::upload_wiring::{LoadPassword, SavePassword, UploadParts, load_from_keychain, save_to_keychain};
use self::website_wiring::WebsiteParts;
use crate::pages;
use crate::pages::PageContext;
use crate::pages::backup::BackupTabState;
use crate::pages::bookings::BookingsState;
use crate::pages::customer_detail::CustomerPageState;
use crate::pages::customers::CustomersState;
use crate::startup::Startup;
use oh3_sheets::{Dialogs, Known};
use oh3_ui::backup::Backups;
use oh3_ui::directory::Directory;
use oh3_ui::settings::{self, BackupSettings, Settings, UploadSettings};
use oh3_ui::store::{CountOf, Failure, SaveId, Store, StoreCommand, Watch};
use oh3_ui::widgets::banner;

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
    /// The planning settings (people working, break), as the storage worker last reported them; `None` until it has
    /// (ADR 0018). A step on the Configuration page sets them at once, before the worker answers.
    planning: Option<Planning>,
    /// All customers and bookings, as the storage worker last reported them, found by id.
    directory: Directory,
    /// The ids of the bookings in `directory` that the Overview's to-do panel lists.
    todo: TodoLists,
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
    /// The backup thread's handle (ADR 0024); `None` when the database could not be opened, and in view tests.
    backups: Option<Backups>,
    /// What the backup thread last reported.
    backup_status: BackupStatus,
    /// The backup folder and interval as the user last picked them.
    backup_settings: BackupSettings,
    /// What the Backup tab keeps (dialog, file manager, last notice).
    backup_tab: BackupTabState,
    /// The website thread, what it last reported and the Website tab's state (ADR 0026).
    website: WebsiteParts,
    /// The upload's settings and the password in memory (ADR 0027).
    upload: UploadParts,
    /// What a view test makes a page do: called with the page's context after the page is drawn.
    #[cfg(test)]
    page_hook: Option<fn(&mut PageContext<'_>)>,
}

/// Whether the database could be opened at startup.
#[derive(Debug)]
enum State {
    /// The storage worker owns the open database.
    Ready(Store),
    /// The backup thread holds the store for a restore; the window shows a layer and nothing else.
    Restoring,
    /// There is no database to show: it could not be opened, or a restore ended without one.
    Failed(StartupError),
}

impl OH3App {
    /// With an open database, starts the storage worker, the backup thread and the website thread for the same data
    /// folder; all call `notify` after every event (the app passes `request_repaint`). `settings` are the stored display
    /// settings, already applied; `backup_settings` the stored backup folder and interval; the upload settings are read
    /// from `storage` here, and with the upload on, the password is loaded on a thread of its own (ADR 0027).
    /// `os_language` is what the language choice "System" means.
    pub(crate) fn new(
        startup: Startup,
        settings: Settings,
        backup_settings: BackupSettings,
        storage: Option<&dyn eframe::Storage>,
        os_language: Language,
        notify: impl Fn() + Clone + Send + 'static,
    ) -> Self {
        Self::new_with(
            startup,
            (settings, backup_settings, storage),
            os_language,
            notify,
            (load_from_keychain, save_to_keychain),
        )
    }

    /// [`OH3App::new`] with the password load and save as parameters: tests never reach the keychain.
    fn new_with(
        startup: Startup,
        (settings, backup_settings, storage): (Settings, BackupSettings, Option<&dyn eframe::Storage>),
        os_language: Language,
        notify: impl Fn() + Clone + Send + 'static,
        (load, save): (LoadPassword, fn(std::path::PathBuf) -> SavePassword),
    ) -> Self {
        let (state, parts, data_dir) = match startup {
            Startup::Ready(db) => {
                let data_dir = db
                    .path()
                    .parent()
                    .map_or_else(Default::default, std::path::Path::to_path_buf);
                let parts = BackupParts::started(data_dir.clone(), &backup_settings, notify.clone());
                let website = WebsiteParts::started(data_dir.join(oh3_website::FOLDER_NAME), notify.clone());
                (
                    State::Ready(Store::start(db, notify.clone())),
                    (parts, website),
                    Some(data_dir),
                )
            }
            Startup::Failed(err) => (
                State::Failed(StartupError::Storage(err)),
                (BackupParts::without_database(), WebsiteParts::without_database()),
                None,
            ),
        };
        let mut app = Self::with_state(state, parts, settings, backup_settings, os_language, Timestamp::now);
        app.upload.settings = UploadSettings::load(storage);
        if let Some(data_dir) = data_dir {
            app.start_password_store(data_dir, (load, save), notify);
        }
        app
    }

    fn with_state(
        state: State,
        (BackupParts { backups, tab }, website): (BackupParts, WebsiteParts),
        settings: Settings,
        backup_settings: BackupSettings,
        os_language: Language,
        clock: fn() -> Timestamp,
    ) -> Self {
        Self {
            state,
            studios: Vec::new(),
            entry_types: Vec::new(),
            planning: None,
            directory: Directory::default(),
            todo: TodoLists::default(),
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
            backups,
            backup_status: BackupStatus::default(),
            backup_settings,
            backup_tab: tab,
            website,
            upload: UploadParts::default(),
            #[cfg(test)]
            page_hook: None,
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
            // The store is with the backup thread: nothing can be queued, and no banner would be seen for it.
            State::Restoring => {
                tracing::warn!(?command, "restoring; command dropped");
                return false;
            }
        };
        if !queued && tell {
            self.last_error = Some(store_events::gone());
        }
        queued
    }

    /// Draws the main window: the sidebar, the open page and on the Overview the to-do panel, or only the startup
    /// error.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui) {
        self.apply_store_events();
        self.apply_backup_events();
        self.apply_password_load();
        self.apply_upload_answers();
        self.apply_website_events();
        self.todo.update(&self.directory);
        let now = (self.clock)();
        match &self.state {
            State::Ready(_) => {
                self.show_sides(ui, now);
                let before = self.settings;
                let (
                    reordered,
                    reordered_types,
                    set_people_working,
                    set_break_length,
                    booking_change,
                    shown,
                    backup_request,
                    upload_request,
                ) = egui::CentralPanel::default()
                    .frame(egui::Frame::central_panel(ui.style()).inner_margin(crate::style::CONTENT_MARGIN))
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
                            planning: self.planning,
                            set_people_working: None,
                            set_break_length: None,
                            backup_status: &self.backup_status,
                            backup_settings: &self.backup_settings,
                            backup_tab: &mut self.backup_tab,
                            set_backup_settings: None,
                            backup_now: false,
                            website_status: &self.website.status,
                            website_tab: &mut self.website.tab,
                            upload: upload_actions::upload_view(&self.upload, &self.website.status),
                            upload_request: None,
                            booking_change: None,
                            bookings: &mut self.bookings_state,
                            customers: &mut self.customers_state,
                            customer_page: &mut self.customer_page,
                            calendars: &mut self.calendars,
                            now,
                            calendar_output: None,
                        };
                        pages::show(ui, &mut cx);
                        #[cfg(test)]
                        if let Some(hook) = self.page_hook {
                            hook(&mut cx);
                        }
                        (
                            cx.reordered,
                            cx.reordered_types,
                            cx.set_people_working,
                            cx.set_break_length,
                            cx.booking_change,
                            cx.calendar_output,
                            (cx.set_backup_settings, cx.backup_now),
                            cx.upload_request,
                        )
                    })
                    .inner;
                self.apply_orders(reordered, reordered_types);
                self.set_planning(set_people_working, set_break_length);
                if let Some(change) = booking_change {
                    self.change_booking(change);
                }
                self.calendar_shown(shown);
                self.apply_backup_request(backup_request);
                self.apply_page_upload_request(upload_request, ui.ctx());
                self.apply_settings_change(ui.ctx(), before);
                self.show_dialogs(ui.ctx());
                self.apply_restore_requests(ui.ctx());
            }
            State::Restoring => Self::show_restoring(ui),
            State::Failed(err) => {
                egui::CentralPanel::default().show(ui, |ui| startup_error::show(ui, err));
            }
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
            planning: self.planning,
            now,
        };
        self.dialogs.show(ctx, self.entry_count, &known, |command| {
            commands.push(command);
        });
        for command in commands {
            self.send_from_dialogs(command);
        }
        if self.open_booking() {
            ctx.request_repaint();
        }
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

/// Ends the website thread while the store still answers (its data may be due at exit), then the backups after the
/// writes: the store goes first there (see `OH3App::finish_website` and `OH3App::finish_backups`).
impl Drop for OH3App {
    fn drop(&mut self) {
        self.finish_website();
        self.finish_backups();
    }
}

impl eframe::App for OH3App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }

    /// The display settings and how the calendars were left: their mode and zoom.
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.settings_to_save().save(storage);
        self.backup_settings.save(storage);
        self.upload.settings.save(storage);
    }

    /// egui's memory (theme preference, scroll offsets, areas) would be a second store for the theme (ADR 0010).
    fn persist_egui_memory(&self) -> bool {
        false
    }
}

pub(crate) mod backup_status;
mod backup_wiring;
mod booking_changes;
pub(crate) mod booking_entries;
pub(crate) mod calendar_wiring;
mod page_requests;
mod restore_wiring;
mod startup_error;
mod store_events;
pub(crate) mod todo_lists;
mod upload_actions;
mod upload_wiring;
pub(crate) mod website_status;
mod website_wiring;

#[cfg(test)]
mod backup_exit_tests;
#[cfg(test)]
mod backup_tests;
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
mod restore_done_tests;
#[cfg(test)]
mod restore_saves_tests;
#[cfg(test)]
mod restore_tests;
#[cfg(test)]
mod studio_tests;
#[cfg(test)]
mod test_access;
#[cfg(test)]
mod upload_actions_tests;
#[cfg(test)]
mod upload_tests;

#[cfg(test)]
mod website_tests;
#[cfg(test)]
mod window_tests;
