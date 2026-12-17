//! What the user changes on a booking's page without a sheet: an entry put into the booking, another status.

use oh3_core::{BookingId, BookingStatus, EntryId, NewBooking};

use super::OH3App;
use super::store_events::gone;
use crate::pages::BookingChange;
use crate::store::{Failure, SaveId, StoreCommand};

/// A status picked on a booking's page whose save the worker has not answered: it shows already.
#[derive(Debug)]
pub(super) struct StatusSave {
    pub(super) save: SaveId,
    booking: BookingId,
    /// The status the booking has again if the save fails.
    before: BookingStatus,
    picked: BookingStatus,
}

impl OH3App {
    /// Does `change` and sends it.
    pub(super) fn change_booking(&mut self, change: BookingChange) {
        match change {
            BookingChange::Link(entry, booking) => self.link_entry(entry, booking),
            BookingChange::Status(booking, status) => self.change_status(booking, status),
        }
    }

    /// Puts `entry` into `booking`. The page follows with the worker's next lists; a failure shows in the banner.
    fn link_entry(&mut self, entry: EntryId, booking: BookingId) {
        if !self.send(StoreCommand::LinkEntry(entry, booking, self.today())) {
            self.last_error = Some(gone());
        }
    }

    /// Saves `booking` with the status `picked` and nothing else changed, and shows it at once.
    fn change_status(&mut self, booking: BookingId, picked: BookingStatus) {
        let Some(summary) = self.directory.booking(booking) else {
            return;
        };
        let stored = &summary.booking;
        let before = stored.status;
        let new = NewBooking {
            customer: stored.customer,
            day: stored.day,
            status: picked,
            details: stored.details.clone(),
        };
        let save = self.dialogs.next_save();
        self.status_saves.push(StatusSave {
            save,
            booking,
            before,
            picked,
        });
        self.directory.set_status(booking, picked);
        // Without a worker the next frame takes it back (`apply_store_events`).
        self.send(StoreCommand::SaveBooking {
            save,
            editing: Some(booking),
            booking: Box::new(new),
            today: self.today(),
        });
    }

    /// Takes in the answer to `save`, with the `failure` if there was one, if it is one of a status picked; returns whether
    /// it is. A failure shows in the banner, and the booking has the status again that it had before, unless another one
    /// was picked since.
    pub(super) fn status_saved(&mut self, save: SaveId, failure: Option<Failure>) -> bool {
        let Some(at) = self.status_saves.iter().position(|waiting| waiting.save == save) else {
            return false;
        };
        let answered = self.status_saves.remove(at);
        if let Some(failure) = failure {
            tracing::warn!(?failure, "status not saved");
            self.last_error = Some(failure);
            let mut later = self.status_saves.iter_mut();
            match later.find(|waiting| waiting.booking == answered.booking) {
                Some(next) => next.before = answered.before,
                None => self.directory.set_status(answered.booking, answered.before),
            }
        }
        true
    }

    /// Shows the status picked last on each booking whose save waits: a list that has just come was read before it.
    pub(super) fn show_picked_statuses(&mut self) {
        for waiting in &self.status_saves {
            self.directory.set_status(waiting.booking, waiting.picked);
        }
    }
}
