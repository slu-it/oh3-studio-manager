//! What the user changes on a booking's page without a sheet: an entry put into the booking, another status, paid or
//! not.

use oh3_core::{Booking, BookingId, BookingStatus, EntryId, NewBooking};

use super::OH3App;
use crate::pages::BookingChange;
use oh3_ui::directory::Directory;
use oh3_ui::store::{Failure, SaveId, StoreCommand};

/// What a quick save changed: one field of the booking, which shows already.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Quick {
    Status {
        /// The status the booking has again if the save fails.
        before: BookingStatus,
        picked: BookingStatus,
    },
    Paid {
        /// The flag the booking has again if the save fails.
        before: bool,
        picked: bool,
    },
}

impl Quick {
    /// `new` with the picked value.
    fn apply(self, new: &mut NewBooking) {
        match self {
            Self::Status { picked, .. } => new.status = picked,
            Self::Paid { picked, .. } => new.paid = picked,
        }
    }

    /// Shows the picked value on `booking`.
    fn show(self, directory: &mut Directory, booking: BookingId) {
        match self {
            Self::Status { picked, .. } => directory.set_status(booking, picked),
            Self::Paid { picked, .. } => directory.set_paid(booking, picked),
        }
    }

    /// Gives `booking` the value it had before.
    fn restore(self, directory: &mut Directory, booking: BookingId) {
        match self {
            Self::Status { before, .. } => directory.set_status(booking, before),
            Self::Paid { before, .. } => directory.set_paid(booking, before),
        }
    }

    /// Takes the value `answered`, a failed save of the same field, had before it.
    fn take_before_of(&mut self, answered: Self) {
        match (self, answered) {
            (Self::Status { before, .. }, Self::Status { before: earlier, .. }) => *before = earlier,
            (Self::Paid { before, .. }, Self::Paid { before: earlier, .. }) => *before = earlier,
            _ => {}
        }
    }

    /// Whether `other` changes the same field.
    fn same_field(self, other: Self) -> bool {
        std::mem::discriminant(&self) == std::mem::discriminant(&other)
    }
}

/// A status or the paid flag changed on a booking's page whose save the worker has not answered: it shows already.
#[derive(Debug)]
pub(super) struct QuickSave {
    pub(super) save: SaveId,
    booking: BookingId,
    change: Quick,
}

impl OH3App {
    /// Does `change` and sends it.
    pub(super) fn change_booking(&mut self, change: BookingChange) {
        match change {
            BookingChange::Link(entry, booking) => self.link_entry(entry, booking),
            BookingChange::Status(booking, status) => self.change_status(booking, status),
            BookingChange::Paid(booking, paid) => self.change_paid(booking, paid),
        }
    }

    /// Puts `entry` into `booking`. The page follows with the worker's next lists; a failure shows in the banner.
    fn link_entry(&mut self, entry: EntryId, booking: BookingId) {
        self.send(StoreCommand::LinkEntry(entry, booking, self.today()));
    }

    /// Saves `booking` with the status `picked` and nothing else changed, and shows it at once.
    fn change_status(&mut self, booking: BookingId, picked: BookingStatus) {
        self.quick_save(booking, |stored| Quick::Status {
            before: stored.status,
            picked,
        });
    }

    /// Saves `booking` as paid or not and nothing else changed, and shows it at once.
    fn change_paid(&mut self, booking: BookingId, picked: bool) {
        self.quick_save(booking, |stored| Quick::Paid {
            before: stored.paid,
            picked,
        });
    }

    /// Saves `booking` as the directory shows it now (so with the pick of the other field that still waits) with the
    /// change `change` makes of it, and shows it at once.
    fn quick_save(&mut self, booking: BookingId, change: impl FnOnce(&Booking) -> Quick) {
        let Some(summary) = self.directory.booking(booking) else {
            return;
        };
        let stored = &summary.booking;
        let change = change(stored);
        let mut new = NewBooking {
            customer: stored.customer,
            day: stored.day,
            status: stored.status,
            paid: stored.paid,
            details: stored.details.clone(),
        };
        change.apply(&mut new);
        let save = self.dialogs.next_save();
        self.quick_saves.push(QuickSave { save, booking, change });
        change.show(&mut self.directory, booking);
        // Without a worker the next frame takes it back (`apply_store_events`).
        self.send(StoreCommand::SaveBooking {
            save,
            editing: Some(booking),
            booking: Box::new(new),
            today: self.today(),
        });
    }

    /// Takes in the answer to `save`, with the `failure` if there was one, if it is one of a quick save; returns
    /// whether it is. A failure shows in the banner, and the booking has the value of that field again that it had
    /// before, unless another one was picked since.
    pub(super) fn quick_saved(&mut self, save: SaveId, failure: Option<Failure>) -> bool {
        let Some(at) = self.quick_saves.iter().position(|waiting| waiting.save == save) else {
            return false;
        };
        let answered = self.quick_saves.remove(at);
        if let Some(failure) = failure {
            tracing::warn!(?failure, "quick change not saved");
            self.last_error = Some(failure);
            let mut later = self.quick_saves.iter_mut();
            match later
                .find(|waiting| waiting.booking == answered.booking && waiting.change.same_field(answered.change))
            {
                Some(next) => next.change.take_before_of(answered.change),
                None => answered.change.restore(&mut self.directory, answered.booking),
            }
        }
        true
    }

    /// Shows what was picked on each booking whose save waits, in the order it was sent: a list that has just come was
    /// read before it.
    pub(super) fn show_picked(&mut self) {
        for waiting in &self.quick_saves {
            waiting.change.show(&mut self.directory, waiting.booking);
        }
    }
}
