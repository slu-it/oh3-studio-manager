//! The app's side of the storage worker's answers.

use super::{OH3App, State};
use crate::store::{Failure, FailureKind, SaveId, SavedId, StoreCommand, StoreEvent};
use oh3_core::EntryId;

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
                StoreEvent::EntryTypes(types) => self.entry_types = types,
                // An answer to an earlier watch (the user navigated on) is stale.
                StoreEvent::Entries(watch, entries) => {
                    if watch == self.watch {
                        self.entries = entries;
                    }
                }
                StoreEvent::EntryCount(of, count) => self.entry_count = Some((of, count)),
                // The sheet that sent the save shows its failure itself, so it is not the banner's.
                StoreEvent::Saved(save, result) => self.saved(save, result),
                // The app's state for these follows.
                StoreEvent::Customers(_)
                | StoreEvent::Bookings(_)
                | StoreEvent::BookingEntries(..)
                | StoreEvent::CustomerUpcoming(..) => {}
                StoreEvent::Failed(failure) => {
                    tracing::warn!(?failure, "storage failed");
                    self.last_error = Some(failure);
                }
            }
        }
    }

    /// Sends what a sheet or dialog confirmed. A save of an edit shows its values in the calendar at once, keeping the
    /// entry it replaced; a command that cannot be queued fails the save it carries.
    pub(super) fn send_from_dialogs(&mut self, command: StoreCommand) {
        let save = match &command {
            StoreCommand::SaveEntry { save, .. } => Some(*save),
            _ => None,
        };
        if let StoreCommand::UpdateEntry(id, update)
        | StoreCommand::SaveEntry {
            editing: Some(id),
            entry: update,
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
            self.saved(save, Err(gone()));
        }
    }

    /// Remembers the entry `id` as it is, for the save `save` that is about to replace it in the list.
    fn keep_unsaved(&mut self, save: SaveId, id: EntryId) {
        let old = self.entries.iter().find(|entry| entry.id == id).cloned();
        self.unsaved = old.map(|old| (save, old));
    }

    /// The worker's answer (or, when it is gone, ours) to the save `save`: the sheet closes or shows the failure. A
    /// refused edit is taken out of the calendar again, where no list may follow to do it (the worker is gone, or
    /// reading the list failed): the old entry comes back if it is still in the list.
    pub(super) fn saved(&mut self, save: SaveId, result: Result<SavedId, Failure>) {
        let old = self
            .unsaved
            .take_if(|(pending, _)| *pending == save)
            .map(|(_, old)| old);
        if let Err(failure) = &result {
            tracing::warn!(?failure, "not saved");
            if let Some(old) = old
                && let Some(shown) = self.entries.iter_mut().find(|entry| entry.id == old.id)
            {
                *shown = old;
                self.entries.sort_by_key(|entry| (entry.time.start(), entry.id));
            }
        }
        self.dialogs.saved(save, result);
    }

    /// Fails every pending save when the worker has ended. Called after the frame's events: an answer that came just
    /// before the worker ended has closed its sheet already.
    pub(super) fn fail_saves_of_a_gone_worker(&mut self) {
        let gone_worker = match &self.state {
            State::Ready(store) => store.worker_gone(),
            State::Failed(_) => true,
        };
        if !gone_worker {
            return;
        }
        let pending: Vec<SaveId> = self.dialogs.pending_saves().collect();
        for save in pending {
            self.saved(save, Err(gone()));
        }
    }
}

/// The failure of a save whose worker is not running.
fn gone() -> Failure {
    Failure::new(FailureKind::Save, "the storage worker is not running")
}
