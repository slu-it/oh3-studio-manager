//! What the user changes on a booking's page without a sheet: an entry put into the booking.

use super::OH3App;
use super::store_events::gone;
use crate::pages::BookingChange;
use crate::store::StoreCommand;

impl OH3App {
    /// Sends `change`. The page follows with the worker's next lists; a failure shows in the banner.
    pub(super) fn change_booking(&mut self, change: BookingChange) {
        let BookingChange::Link(entry, booking) = change;
        if !self.send(StoreCommand::LinkEntry(entry, booking)) {
            self.last_error = Some(gone());
        }
    }
}
