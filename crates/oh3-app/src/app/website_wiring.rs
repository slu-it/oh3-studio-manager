//! The app's side of the website thread: what it reports, the reads it asks of the store and the status the tab shows
//! (ADR 0026, "When it generates").

use jiff::civil::Date;
use oh3_ui::store::{Failure, PublicCalendarData, StoreCommand};
use oh3_ui::website::{EXIT_BUDGET, Website, WebsiteEvent};

use super::website_status::WebsiteStatus;
use super::{OH3App, State};
use crate::pages::website::WebsiteTabState;

/// What an app is started with for the website: the thread's handle (none without a database), what it last reported and
/// the Website tab's state.
#[derive(Debug)]
pub(super) struct WebsiteParts {
    pub(super) thread: Option<Website>,
    pub(super) status: WebsiteStatus,
    pub(super) tab: WebsiteTabState,
    /// The date of a `Due` the store could not be asked for yet: the app has no store while a restore runs.
    pub(super) due: Option<Date>,
}

impl WebsiteParts {
    /// The website thread writing into `folder`, and a tab for that folder.
    pub(super) fn started(folder: std::path::PathBuf, notify: impl Fn() + Send + 'static) -> Self {
        Self {
            thread: Some(Website::start(folder.clone(), notify)),
            status: WebsiteStatus::default(),
            tab: WebsiteTabState::real(folder),
            due: None,
        }
    }

    /// No thread, and a tab on no folder: the app that could not open its database.
    pub(super) fn without_database() -> Self {
        Self {
            thread: None,
            status: WebsiteStatus::default(),
            tab: WebsiteTabState::real(std::path::PathBuf::new()),
            due: None,
        }
    }

    /// No thread and an inert tab: for app tests that do not look at the website.
    #[cfg(test)]
    pub(super) fn inert() -> Self {
        Self {
            thread: None,
            status: WebsiteStatus::default(),
            tab: WebsiteTabState::new(std::path::PathBuf::new(), std::sync::Arc::new(|_| {})),
            due: None,
        }
    }
}

impl OH3App {
    /// Takes in what the website thread reported since the last frame, and asks the store for the data of a `Due` as soon
    /// as there is one to ask.
    pub(super) fn apply_website_events(&mut self) {
        if let Some(website) = &self.website.thread {
            let events = website.try_events();
            let gone = website.gone();
            // A thread that could not be spawned says why and ends in the same frame: only a failure that made the
            // banner explains it.
            let mut explained = false;
            for event in events {
                if let WebsiteEvent::Due(today) = event {
                    self.website.due = Some(today);
                } else if let Some(failure) = self.website.status.apply(event) {
                    tracing::warn!(?failure, "website calendars failed");
                    self.last_error = Some(failure);
                    explained = true;
                }
            }
            if gone && let Some(failure) = self.website.status.thread_gone(explained) {
                tracing::warn!(?failure, "website thread gone");
                self.last_error = Some(failure);
            }
        }
        if self.website.tab.take_generate_now()
            && let Some(website) = &self.website.thread
        {
            website.generate_now();
        }
        self.send_due();
    }

    /// Sends the read a `Due` asked for once there is a store: while a restore runs the one due is kept.
    fn send_due(&mut self) {
        if let Some(today) = self.website.due
            && matches!(self.state, State::Ready(_))
        {
            self.website.due = None;
            // Not queued (the worker is gone): the thread asks again when its answer timeout is over.
            self.send(StoreCommand::PublicCalendar { today });
        }
    }

    /// The calendar data changed: the website thread starts its quiet time again.
    pub(super) fn website_changed(&self) {
        if let Some(website) = &self.website.thread {
            website.changed();
        }
    }

    /// The end of the website thread (ADR 0027, "At exit"): what is left is made and uploaded within
    /// [`EXIT_BUDGET`], with the data read from the store, which still runs; nothing left ends it at once. Called from
    /// `Drop` only, before the backups end the store: `notify` runs on the thread meanwhile.
    pub(super) fn finish_website(&mut self) {
        let Some(website) = self.website.thread.take() else {
            return;
        };
        let store = match &self.state {
            State::Ready(store) => Some(store),
            // A restore runs (the backup thread holds the store) or there is none: no data, only a failed upload goes.
            State::Restoring | State::Failed(_) => None,
        };
        let exit = website.finish(EXIT_BUDGET, |today, deadline| {
            let store = store?;
            if !store.send(StoreCommand::PublicCalendar { today }) {
                return None;
            }
            store.wait_public_calendar(deadline)
        });
        tracing::info!(?exit, "website thread at exit");
    }

    /// The store's answer to the read a `Due` asked for goes to the website thread.
    pub(super) fn website_answered(&self, result: Result<PublicCalendarData, Failure>) {
        if let Some(website) = &self.website.thread {
            website.answer(result);
        }
    }
}

#[cfg(test)]
impl OH3App {
    /// A ready app on `store` with the website thread `website`: tests pass [`Website::fake`].
    pub(crate) fn with_website(store: oh3_ui::store::Store, website: Website) -> Self {
        let mut app = Self::with_store(store);
        app.website.thread = Some(website);
        app
    }
}
