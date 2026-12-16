//! The app's side of the storage worker's answers.

use super::{OH3App, State};
use crate::store::StoreEvent;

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
                // Until the sheet shows its own failure, a failed save is the banner's.
                StoreEvent::BookingSaved(_, Ok(())) => {}
                StoreEvent::BookingSaved(_, Err(failure)) => self.last_error = Some(failure),
                StoreEvent::Failed(failure) => {
                    tracing::warn!(?failure, "storage failed");
                    self.last_error = Some(failure);
                }
            }
        }
    }
}
