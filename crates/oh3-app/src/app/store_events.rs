//! The app's side of the storage worker's answers.

use super::{OH3App, State};
use oh3_core::EntryId;
use oh3_ui::store::{Failure, FailureKind, SaveId, SavedId, StoreCommand, StoreEvent};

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
                    self.website_changed();
                }
                StoreEvent::EntryTypes(types) => {
                    self.entry_types = types;
                    self.website_changed();
                }
                StoreEvent::Planning(planning) => {
                    self.planning = Some(planning);
                    self.website_changed();
                }
                // An answer for earlier ranges (the user navigated on) is stale. One for these ranges counts even if the
                // booking changed since: the worker sends no second one for that.
                StoreEvent::Entries(watch, entries) => {
                    if watch.same_ranges(&self.watch) {
                        self.entries = entries;
                        self.entries_known = true;
                    }
                }
                StoreEvent::EntryCount(of, count) => self.entry_count = Some((of, count)),
                // The sheet that sent the save shows its failure itself, so it is not the banner's; a status or paid
                // picked on a booking's page has no sheet.
                StoreEvent::Saved(save, result) => {
                    if !self.quick_saved(save, result.as_ref().err().cloned()) {
                        self.saved(save, result);
                    }
                }
                StoreEvent::Customers(customers) => {
                    self.navigation.customers_changed(&customers);
                    self.directory.set_customers(customers);
                }
                StoreEvent::Bookings(bookings) => {
                    self.navigation.bookings_changed(&bookings);
                    self.directory.set_bookings(bookings);
                    self.show_picked();
                    self.website_changed();
                }
                // Another booking's page was open when these were read.
                StoreEvent::BookingEntries(booking, entries) => {
                    if self.watch.booking == Some(booking) {
                        self.booking_entries = entries;
                    }
                }
                // Another customer's page was open when these were read.
                StoreEvent::CustomerEntries(customer, entries) => {
                    if self.watch.customer == Some(customer) {
                        self.customer_entries = Some((customer, entries));
                    }
                }
                StoreEvent::CustomerUpcoming(id, upcoming) => self.customer_upcoming = Some((id, upcoming)),
                StoreEvent::PublicCalendar(result) => self.website_answered(result),
                // A list that could not be read after a write arrives as a failure in its place: the write may have
                // changed the calendars all the same (ADR 0026). A failure that changed nothing costs a run that writes
                // nothing.
                StoreEvent::Failed(failure) => {
                    self.website_changed();
                    tracing::warn!(?failure, "storage failed");
                    // A failed check of a customer arrives like any failed read, without naming the customer: a
                    // delete dialog that waits for the answer must not wait for good.
                    if failure.kind == FailureKind::Load {
                        self.dialogs.check_failed();
                    }
                    self.last_error = Some(failure);
                }
            }
        }
        // Before the page is drawn, which shows the status.
        if self.worker_gone() {
            let picked: Vec<SaveId> = self.quick_saves.iter().map(|waiting| waiting.save).collect();
            for save in picked {
                self.quick_saved(save, Some(gone()));
            }
        }
    }

    /// Sends what a sheet or dialog confirmed. A save of an edited entry shows its values at once, keeping the entry it
    /// replaced; a command that cannot be queued fails the save it carries, or the check of a customer it asks for (any other
    /// change is told by [`OH3App::send`]).
    pub(super) fn send_from_dialogs(&mut self, command: StoreCommand) {
        let check = matches!(command, StoreCommand::CheckCustomer(..));
        let save = command.save();
        if let StoreCommand::SaveEntry {
            save,
            editing: Some(id),
            entry,
            ..
        } = &command
        {
            self.keep_unsaved(*save, *id);
            self.show_update(*id, entry);
        }
        if self.send(command) {
            return;
        }
        if let Some(save) = save {
            self.saved(save, Err(gone()));
        }
        if check {
            self.dialogs.check_failed();
        }
    }

    /// Remembers the entry `id` as it is, for the save `save` that is about to replace it in the lists: a cancelled
    /// booking's entry is only among the watched booking's.
    fn keep_unsaved(&mut self, save: SaveId, id: EntryId) {
        let old = self.shown_entry(id).cloned();
        self.unsaved = old.map(|old| (save, old));
    }

    /// The worker's answer (or, when it is gone, ours) to the save `save`: the sheet closes or shows the failure. A
    /// refused edit is taken back, where no list may follow to do it (the worker is gone, or reading the list failed):
    /// the old entry comes back in each list that still has it. A booking saved counts from now on, also a new one, as its
    /// list may not follow (the directory has it at once, so that its page can open): a status picked next is sent with
    /// all its data. No status of it waits by then: the worker answers in the order of the saves, and none can be picked
    /// under the sheet.
    pub(super) fn saved(&mut self, save: SaveId, result: Result<SavedId, Failure>) {
        let old = self
            .unsaved
            .take_if(|(pending, _)| *pending == save)
            .map(|(_, old)| old);
        if let Err(failure) = &result {
            tracing::warn!(?failure, "not saved");
            if let Some(old) = old {
                self.show_entry(&old);
            }
        }
        if let Some(booking) = self.dialogs.saved(save, result) {
            self.directory.set_booking(booking);
        }
    }

    /// Whether there is no worker to answer (any more), as far as the last events or command told.
    fn worker_gone(&self) -> bool {
        match &self.state {
            State::Ready(store) => store.worker_gone(),
            // No store of the app's own answers: the backup thread holds it, or there is none.
            State::Restoring | State::Failed(_) => true,
        }
    }

    /// Fails every pending save and a delete dialog's check when the worker has ended. Called after the frame's events: an
    /// answer that came just before the worker ended has closed its sheet already, and the dialog has its answer.
    pub(super) fn fail_what_waits_for_a_gone_worker(&mut self) {
        if !self.worker_gone() {
            return;
        }
        self.fail_dialogs_that_wait(&gone());
    }

    /// Fails every pending save of a sheet with `failure`, and a delete dialog's check.
    fn fail_dialogs_that_wait(&mut self, failure: &Failure) {
        let pending: Vec<SaveId> = self.dialogs.pending_saves().collect();
        for save in pending {
            self.saved(save, Err(failure.clone()));
        }
        self.dialogs.check_failed();
    }

    /// Settles what waits for the answers of a store the restore closed and replaced; they never come. A quick save is
    /// dropped without taking its value back: closing the store finished its write, and the new store's lists show the
    /// value it holds. A sheet save or a delete dialog's check cannot wait at a restore in practice (the pick waits
    /// until no sheet is open, and a sheet waiting for its save is open); any that does fails, saying why.
    pub(super) fn drop_what_waits_for_a_replaced_store(&mut self) {
        self.quick_saves.clear();
        let failure = Failure::new(
            FailureKind::Save,
            "the restore replaced the storage worker; check whether it was saved",
        );
        self.fail_dialogs_that_wait(&failure);
    }
}

/// The failure of a change whose worker is not running.
pub(super) fn gone() -> Failure {
    Failure::new(FailureKind::Save, "the storage worker is not running")
}

#[cfg(test)]
mod tests {
    use super::*;
    use oh3_core::{BreakLength, PeopleWorking, Planning};
    use oh3_ui::store::Store;

    #[test]
    fn the_planning_from_the_store_replaces_the_planning_known() {
        let (store, worker) = Store::fake();
        let mut app = OH3App::with_store(store);
        assert_eq!(app.planning, None, "known before the worker said");
        let planning = |people, minutes| Planning {
            people: PeopleWorking::new(people).unwrap(),
            break_length: BreakLength::new(minutes).unwrap(),
            ..Planning::default()
        };

        worker.emit(StoreEvent::Planning(planning(2, 15)));
        app.apply_store_events();
        worker.emit(StoreEvent::Planning(planning(9, 45)));
        app.apply_store_events();

        assert_eq!(app.planning, Some(planning(9, 45)));
    }
}
