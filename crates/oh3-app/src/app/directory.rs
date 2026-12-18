//! All customers and bookings the storage worker last sent, found by id, and a booking saved in a sheet before its list
//! comes.

use std::collections::HashMap;

use oh3_core::{
    Booking, BookingId, BookingStatus, BookingSummary, Customer, CustomerId, EntryLink, moved_to_day,
    refused_for_deleted,
};

/// The customers and bookings, each list with the place of every id in it. The places are worked out once per list that
/// arrives, not per frame, because these lists grow over the years.
#[derive(Debug, Default)]
pub(crate) struct Directory {
    customers: Vec<Customer>,
    /// How many customer lists arrived: a view that derives something from the list asks again when it changed.
    customers_generation: u64,
    customer_at: HashMap<CustomerId, usize>,
    bookings: Vec<BookingSummary>,
    /// How often the bookings changed: with every list that arrived, as `customers_generation` counts, and with every
    /// booking or status shown before its list.
    bookings_generation: u64,
    booking_at: HashMap<BookingId, usize>,
}

impl Directory {
    /// Replaces all customers.
    pub(super) fn set_customers(&mut self, customers: Vec<Customer>) {
        self.customer_at = places(customers.iter().map(|customer| customer.id));
        self.customers = customers;
        self.customers_generation += 1;
    }

    /// Replaces all bookings.
    pub(super) fn set_bookings(&mut self, bookings: Vec<BookingSummary>) {
        self.booking_at = places(bookings.iter().map(|summary| summary.booking.id));
        self.bookings = bookings;
        self.bookings_generation += 1;
    }
}

impl Directory {
    /// Replaces the booking with the id of `booking` by it until the next list comes, with its entries on its day, as storage
    /// moves them. One the list lacks (a booking just added) is appended without entries, as the last one: it is found by id
    /// at once, and the next list replaces it.
    pub(super) fn set_booking(&mut self, booking: Booking) {
        let summary = self
            .booking_at
            .get(&booking.id)
            .and_then(|at| self.bookings.get_mut(*at));
        match summary {
            None => {
                self.booking_at.insert(booking.id, self.bookings.len());
                self.bookings.push(BookingSummary {
                    booking,
                    entries: Vec::new(),
                });
            }
            Some(summary) => {
                // Not onto the day they are on: that would change a time in the hour that happens twice.
                if summary.booking.day != booking.day {
                    for entry in &mut summary.entries {
                        // Storage saves no booking whose entries cannot all move.
                        entry.time = moved_to_day(&entry.time, booking.day).unwrap_or(entry.time);
                    }
                }
                summary.booking = booking;
            }
        }
        self.bookings_generation += 1;
    }

    /// Gives the booking `id` the status `status` until the next list comes; nothing for one it does not have.
    pub(super) fn set_status(&mut self, id: BookingId, status: BookingStatus) {
        let summary = self.booking_at.get(&id).and_then(|at| self.bookings.get_mut(*at));
        if let Some(summary) = summary {
            summary.booking.status = status;
            self.bookings_generation += 1;
        }
    }

    /// Marks the booking `id` as paid or not until the next list comes; nothing for one it does not have.
    pub(super) fn set_paid(&mut self, id: BookingId, paid: bool) {
        let summary = self.booking_at.get(&id).and_then(|at| self.bookings.get_mut(*at));
        if let Some(summary) = summary {
            summary.booking.paid = paid;
            self.bookings_generation += 1;
        }
    }
}

impl Directory {
    /// A directory of `customers` and no bookings (view tests).
    #[cfg(test)]
    pub(crate) fn of_customers(customers: Vec<Customer>) -> Self {
        let mut directory = Self::default();
        directory.set_customers(customers);
        directory
    }

    /// Replaces all customers, as the next list from the worker does (view tests).
    #[cfg(test)]
    pub(crate) fn replace_customers(&mut self, customers: Vec<Customer>) {
        self.set_customers(customers);
    }

    /// Replaces all bookings, as the next list from the worker does (view tests).
    #[cfg(test)]
    pub(crate) fn replace_bookings(&mut self, bookings: Vec<BookingSummary>) {
        self.set_bookings(bookings);
    }

    /// A directory of `customers` and `bookings` (view tests).
    #[cfg(test)]
    pub(crate) fn of(customers: Vec<Customer>, bookings: Vec<BookingSummary>) -> Self {
        let mut directory = Self::of_customers(customers);
        directory.set_bookings(bookings);
        directory
    }

    /// All customers as the worker sent them, the archived ones included and flagged.
    pub(crate) fn customers(&self) -> &[Customer] {
        &self.customers
    }

    /// Which customer list this is: it differs after every list the worker sent, equal lists included.
    pub(crate) fn customers_generation(&self) -> u64 {
        self.customers_generation
    }
}

impl Directory {
    /// The customer `id`, also an archived one: past bookings and entries name them.
    pub(crate) fn customer(&self, id: CustomerId) -> Option<&Customer> {
        self.customer_at.get(&id).and_then(|at| self.customers.get(*at))
    }

    /// Whether a change would give a deleted customer something upcoming ([`refused_for_deleted`]), as far as the app knows:
    /// `before` and `after` are the customers the changed booking or entry is upcoming for. Storage checks it again.
    pub(crate) fn refuses(&self, before: Option<CustomerId>, after: Option<CustomerId>) -> bool {
        let customer = after.and_then(|id| self.customer(id));
        refused_for_deleted(before, after, customer.is_some_and(|customer| customer.archived))
    }

    /// The customer an entry with `link` is for: its own or its booking's.
    pub(crate) fn customer_of(&self, link: EntryLink) -> Option<&Customer> {
        let id = match link {
            EntryLink::Standalone(customer) => customer?,
            EntryLink::Booking(_) => self.booking_of(link)?.customer,
        };
        self.customer(id)
    }

    /// The booking an entry with `link` is part of; `None` while the app does not know it.
    pub(crate) fn booking_of(&self, link: EntryLink) -> Option<&Booking> {
        self.booking(link.booking()?).map(|summary| &summary.booking)
    }

    /// Whether an entry with `link` counts where entries are shown: not while its booking is cancelled, but for the page of
    /// that booking (`page`: the booking whose page asks, `None` for everything else). The worker leaves those entries out of
    /// the calendar's list too, but that list comes after the booking's new status, or not at all if reading it fails.
    pub(crate) fn shows(&self, link: EntryLink, page: Option<BookingId>) -> bool {
        self.booking_of(link)
            .is_none_or(|booking| booking.status.occupies() || page == Some(booking.id))
    }

    /// All bookings as the worker sent them, cancelled ones included, archived ones not; a booking just added in a sheet
    /// comes last, without entries, until the next list.
    pub(crate) fn bookings(&self) -> &[BookingSummary] {
        &self.bookings
    }

    /// Which booking list this is: it differs after every list the worker sent, equal lists included.
    pub(crate) fn bookings_generation(&self) -> u64 {
        self.bookings_generation
    }

    /// The booking `id` with the summary of its entries; `None` for an archived one.
    pub(crate) fn booking(&self, id: BookingId) -> Option<&BookingSummary> {
        self.booking_at.get(&id).and_then(|at| self.bookings.get(*at))
    }
}

/// The place of each id.
fn places<T: Eq + std::hash::Hash>(ids: impl Iterator<Item = T>) -> HashMap<T, usize> {
    ids.enumerate().map(|(at, id)| (id, at)).collect()
}
