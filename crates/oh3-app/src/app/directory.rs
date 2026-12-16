//! All customers and bookings the storage worker last sent, found by id.

use std::collections::HashMap;

use oh3_core::{BookingId, BookingSummary, Customer, CustomerId};

/// The customers and bookings, each list with the place of every id in it. The places are worked out once per list that
/// arrives, not per frame, because these lists grow over the years.
#[derive(Debug, Default)]
pub(crate) struct Directory {
    customers: Vec<Customer>,
    customer_at: HashMap<CustomerId, usize>,
    bookings: Vec<BookingSummary>,
    booking_at: HashMap<BookingId, usize>,
}

impl Directory {
    /// Replaces all customers.
    pub(super) fn set_customers(&mut self, customers: Vec<Customer>) {
        self.customer_at = places(customers.iter().map(|customer| customer.id));
        self.customers = customers;
    }

    /// Replaces all bookings.
    pub(super) fn set_bookings(&mut self, bookings: Vec<BookingSummary>) {
        self.booking_at = places(bookings.iter().map(|summary| summary.booking.id));
        self.bookings = bookings;
    }
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the pages and pickers of customers and bookings, which read them, follow"
    )
)]
impl Directory {
    /// All customers as the worker sent them, the archived ones included and flagged.
    pub(crate) fn customers(&self) -> &[Customer] {
        &self.customers
    }

    /// The customer `id`, also an archived one: past bookings and entries name them.
    pub(crate) fn customer(&self, id: CustomerId) -> Option<&Customer> {
        self.customer_at.get(&id).and_then(|at| self.customers.get(*at))
    }

    /// All bookings as the worker sent them, cancelled ones included, archived ones not.
    pub(crate) fn bookings(&self) -> &[BookingSummary] {
        &self.bookings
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
