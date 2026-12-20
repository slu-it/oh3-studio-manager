//! What view tests read of the app and how they build one: not part of the app itself.

use super::*;

impl OH3App {
    /// A ready app on `store`, without opening a database: view tests pass [`Store::fake`].
    pub(crate) fn with_store(store: Store) -> Self {
        Self::with_state(
            State::Ready(store),
            (BackupParts::inert(), WebsiteParts::inert()),
            Settings::default(),
            BackupSettings::default(),
            Language::German,
            Timestamp::now,
        )
    }

    /// The open page and where a booking's page leads back to.
    pub(crate) fn navigation(&self) -> &Navigation {
        &self.navigation
    }

    /// The display settings as the user last picked them.
    pub(crate) fn settings(&self) -> Settings {
        self.settings
    }

    /// This app with other settings and OS language (view tests); the calendar starts again from them.
    pub(crate) fn with_settings(mut self, settings: Settings, os_language: Language) -> Self {
        self.settings = settings;
        self.os_language = os_language;
        self.calendars = calendar_wiring::Calendars::new(settings, self.clock);
        self
    }

    /// All entry types in the user's order, as last confirmed by the storage worker.
    pub(crate) fn entry_types(&self) -> &[EntryType] {
        &self.entry_types
    }

    /// The planning settings, as last confirmed by the storage worker or set by the user since.
    pub(crate) fn planning(&self) -> Option<Planning> {
        self.planning
    }

    /// The entries of the current watch, as last confirmed by the storage worker.
    pub(crate) fn entries(&self) -> &[CalendarEntry] {
        &self.entries
    }

    /// The Bookings page's state.
    pub(crate) fn bookings_state(&self) -> &BookingsState {
        &self.bookings_state
    }

    /// The Customers page's state.
    pub(crate) fn customers_state(&self) -> &CustomersState {
        &self.customers_state
    }

    /// The last entry count the storage worker reported.
    pub(crate) fn entry_count(&self) -> Option<(CountOf, u64)> {
        self.entry_count
    }
}
