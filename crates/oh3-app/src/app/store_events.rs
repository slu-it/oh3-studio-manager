//! The app's side of the storage worker's answers.

use super::{OH3App, State};
use crate::store::{Failure, FailureKind, SaveId, StoreCommand, StoreEvent};
use oh3_core::BookingId;

impl OH3App {
    /// Takes in what the storage worker reported since the last frame.
    pub(super) fn apply_store_events(&mut self) {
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
                // The sheet that sent the save shows its failure itself, so it is not the banner's.
                StoreEvent::BookingSaved(save, result) => self.booking_saved(save, result),
                StoreEvent::Failed(failure) => {
                    tracing::warn!(?failure, "storage failed");
                    self.last_error = Some(failure);
                }
            }
        }
    }

    /// Sends what a sheet or dialog confirmed. A save of an edit shows its values in the calendar at once, keeping the
    /// booking it replaced; a command that cannot be queued fails the save it carries.
    pub(super) fn send_from_dialogs(&mut self, command: StoreCommand) {
        let save = match &command {
            StoreCommand::SaveBooking { save, .. } => Some(*save),
            _ => None,
        };
        if let StoreCommand::UpdateBooking(id, update)
        | StoreCommand::SaveBooking {
            editing: Some(id),
            booking: update,
            ..
        } = &command
        {
            if let Some(save) = save {
                self.keep_unsaved(save, *id);
            }
            self.show_update(*id, update);
        }
        if !self.send(command)
            && let Some(save) = save
        {
            self.booking_saved(save, Err(gone()));
        }
    }

    /// Remembers the booking `id` as it is, for the save `save` that is about to replace it in the list.
    fn keep_unsaved(&mut self, save: SaveId, id: BookingId) {
        let old = self.bookings.iter().find(|booking| booking.id == id).cloned();
        self.unsaved = old.map(|old| (save, old));
    }

    /// The worker's answer (or, when it is gone, ours) to the save `save`: the sheet closes or shows the failure. A
    /// refused edit is taken out of the calendar again, where no list may follow to do it (the worker is gone, or
    /// reading the list failed): the old booking comes back if it is still in the list.
    pub(super) fn booking_saved(&mut self, save: SaveId, result: Result<(), Failure>) {
        let old = self
            .unsaved
            .take_if(|(pending, _)| *pending == save)
            .map(|(_, old)| old);
        if let Err(failure) = &result {
            tracing::warn!(?failure, "booking not saved");
            if let Some(old) = old
                && let Some(shown) = self.bookings.iter_mut().find(|booking| booking.id == old.id)
            {
                *shown = old;
                self.bookings.sort_by_key(|booking| (booking.time.start(), booking.id));
            }
        }
        self.dialogs.booking_saved(save, result);
    }

    /// Fails the pending save when its worker has ended. Called after the frame's events: an answer that came just
    /// before the worker ended has closed the sheet already.
    pub(super) fn fail_save_of_a_gone_worker(&mut self) {
        let gone_worker = match &self.state {
            State::Ready(store) => store.worker_gone(),
            State::Failed(_) => true,
        };
        if let Some(save) = self.dialogs.pending_save()
            && gone_worker
        {
            self.booking_saved(save, Err(gone()));
        }
    }
}

/// The failure of a save whose worker is not running.
fn gone() -> Failure {
    Failure::new(FailureKind::Save, "the storage worker is not running")
}
