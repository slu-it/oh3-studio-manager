//! Which customers the table and the customer picker show and in which order: a pure function of the list, the search
//! text and the sort, and a cache that works it out again only when one of them changed. The customers' booking counts
//! come from the same cache.

use std::cmp::Ordering;
use std::collections::HashMap;

use oh3_core::{BookingSummary, Customer, CustomerDetails, CustomerId, matches, sort_key};

use crate::app::directory::Directory;
use crate::widgets::table::{Direction, Sort};

/// A column of the customers table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Column {
    Name,
    Email,
    Phone,
    /// How many of the customer's bookings are neither cancelled nor archived (numbers, not text).
    Bookings,
}

/// By name, A first: how the table starts and the customer picker lists.
pub(crate) const BY_NAME: Sort<Column> = Sort {
    column: Column::Name,
    direction: Direction::Ascending,
};

/// The places in `customers` of the rows to show: the customers who are not archived and match `query` (every word in
/// the name, the email or, as a number, in the phone: [`matches()`]), in the order `sort` asks for. Texts sort by
/// [`sort_key`], equal ones by id; customers without a value in the column come last in both directions.
fn visible_rows(
    customers: &[Customer],
    counts: &HashMap<CustomerId, u32>,
    query: &str,
    sort: Sort<Column>,
) -> Vec<usize> {
    let mut rows: Vec<(usize, String, &str)> = customers
        .iter()
        .enumerate()
        .filter(|(_, customer)| !customer.archived && found(customer, query))
        .map(|(at, customer)| {
            // The count column's key is the name: what equal counts are ordered by, worked out once per row.
            let text = match sort.column {
                Column::Bookings => customer.details.name(),
                column => column_text(&customer.details, column),
            };
            (at, sort_key(text), text)
        })
        .collect();
    let count = |at: usize| counts.get(&customers[at].id).copied().unwrap_or(0);
    rows.sort_by(|(a_at, a_key, a_text), (b_at, b_key, b_text)| {
        let by_text = if sort.column == Column::Bookings {
            // Numbers, not text: the fewest first, or the most; equal ones by name in either direction.
            let by_count = count(*a_at).cmp(&count(*b_at));
            let by_count = match sort.direction {
                Direction::Ascending => by_count,
                Direction::Descending => by_count.reverse(),
            };
            by_count.then_with(|| a_key.cmp(b_key))
        } else {
            match (a_text.is_empty(), b_text.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => match sort.direction {
                    Direction::Ascending => a_key.cmp(b_key),
                    Direction::Descending => b_key.cmp(a_key),
                },
            }
        };
        by_text.then_with(|| customers[*a_at].id.cmp(&customers[*b_at].id))
    });
    rows.into_iter().map(|(at, _, _)| at).collect()
}

/// How many bookings each customer has that take up time: those in `bookings` (the archived ones are not among them)
/// that are not cancelled ([`oh3_core::BookingStatus::occupies`]). A customer without any has no entry.
fn booking_counts(bookings: &[BookingSummary]) -> HashMap<CustomerId, u32> {
    let mut counts = HashMap::new();
    for summary in bookings.iter().filter(|summary| summary.booking.status.occupies()) {
        *counts.entry(summary.booking.customer).or_insert(0) += 1;
    }
    counts
}

/// Whether `customer` matches the search text `query`.
fn found(customer: &Customer, query: &str) -> bool {
    let details = &customer.details;
    matches(query, &[details.name(), details.email()], &[details.phone()])
}

/// What `column` shows of `details`; nothing for [`Column::Bookings`], a count that is not part of the details (its callers
/// handle it before they ask).
pub(crate) fn column_text(details: &CustomerDetails, column: Column) -> &str {
    match column {
        Column::Name => details.name(),
        Column::Email => details.email(),
        Column::Phone => details.phone(),
        Column::Bookings => "",
    }
}

/// What the rows were last worked out from.
#[derive(Debug)]
struct Seen {
    /// [`crate::app::directory::Directory::customers_generation`].
    generation: u64,
    /// [`Directory::bookings_generation`].
    bookings_generation: u64,
    query: String,
    sort: Sort<Column>,
}

/// The rows to show, kept until the list, the search text or the sort changes.
#[derive(Debug, Default)]
pub(crate) struct RowCache {
    seen: Option<Seen>,
    rows: Vec<usize>,
    /// How many bookings each customer has, as of the last time the rows were worked out.
    counts: HashMap<CustomerId, u32>,
    /// How many times the rows were worked out.
    computed: u32,
}

impl RowCache {
    /// The places in the directory's customers of the rows to show for `query` and `sort` ([`visible_rows`]).
    pub(crate) fn rows(&mut self, directory: &Directory, query: &str, sort: Sort<Column>) -> &[usize] {
        self.rows_and_counts(directory, query, sort).0
    }

    /// [`Self::rows`] and how many bookings each customer has that are neither cancelled nor archived (none: no entry).
    pub(crate) fn rows_and_counts(
        &mut self,
        directory: &Directory,
        query: &str,
        sort: Sort<Column>,
    ) -> (&[usize], &HashMap<CustomerId, u32>) {
        let (generation, bookings_generation) = (directory.customers_generation(), directory.bookings_generation());
        let current = self.seen.as_ref().is_some_and(|seen| {
            seen.generation == generation
                && seen.bookings_generation == bookings_generation
                && seen.query == query
                && seen.sort == sort
        });
        if !current {
            self.computed += 1;
            self.counts = booking_counts(directory.bookings());
            self.rows = visible_rows(directory.customers(), &self.counts, query, sort);
            self.seen = Some(Seen {
                generation,
                bookings_generation,
                query: query.to_owned(),
                sort,
            });
        }
        (&self.rows, &self.counts)
    }

    /// How many times the rows were worked out.
    #[cfg(test)]
    pub(crate) fn computed(&self) -> u32 {
        self.computed
    }
}

#[cfg(test)]
mod tests;
