//! Which customers the table and the customer picker show and in which order: a pure function of the list, the search
//! text and the sort, and a cache that works it out again only when one of them changed.

use std::cmp::Ordering;

use oh3_core::{Customer, CustomerDetails, matches, sort_key};

use crate::widgets::table::{Direction, Sort};

/// A column of the customers table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Column {
    Name,
    Email,
    Phone,
}

/// By name, A first: how the table starts and the customer picker lists.
pub(crate) const BY_NAME: Sort<Column> = Sort {
    column: Column::Name,
    direction: Direction::Ascending,
};

/// The places in `customers` of the rows to show: the customers who are not archived and match `query` (every word in
/// the name or the email; a query that looks like a phone number also matches by the phone's digits), in the order
/// `sort` asks for. Texts sort by [`sort_key`], equal ones by id; customers without a value in the column come last in
/// both directions.
fn visible_rows(customers: &[Customer], query: &str, sort: Sort<Column>) -> Vec<usize> {
    let mut rows: Vec<(usize, String, &str)> = customers
        .iter()
        .enumerate()
        .filter(|(_, customer)| !customer.archived && found(customer, query))
        .map(|(at, customer)| {
            let text = column_text(&customer.details, sort.column);
            (at, sort_key(text), text)
        })
        .collect();
    rows.sort_by(|(a_at, a_key, a_text), (b_at, b_key, b_text)| {
        let by_text = match (a_text.is_empty(), b_text.is_empty()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            (false, false) => match sort.direction {
                Direction::Ascending => a_key.cmp(b_key),
                Direction::Descending => b_key.cmp(a_key),
            },
        };
        by_text.then_with(|| customers[*a_at].id.cmp(&customers[*b_at].id))
    });
    rows.into_iter().map(|(at, _, _)| at).collect()
}

/// Whether `customer` matches the search text `query`.
fn found(customer: &Customer, query: &str) -> bool {
    let details = &customer.details;
    matches(query, &[details.name(), details.email()], &[details.phone()])
}

/// What `column` shows of `details`.
pub(crate) fn column_text(details: &CustomerDetails, column: Column) -> &str {
    match column {
        Column::Name => details.name(),
        Column::Email => details.email(),
        Column::Phone => details.phone(),
    }
}

/// What the rows were last worked out from.
#[derive(Debug)]
struct Seen {
    /// [`crate::app::directory::Directory::customers_generation`].
    generation: u64,
    query: String,
    sort: Sort<Column>,
}

/// The rows to show, kept until the list, the search text or the sort changes.
#[derive(Debug, Default)]
pub(crate) struct RowCache {
    seen: Option<Seen>,
    rows: Vec<usize>,
    /// How many times the rows were worked out.
    computed: u32,
}

impl RowCache {
    /// The places in `customers` of the rows to show for `query` and `sort` ([`visible_rows`]); `generation` tells which
    /// list `customers` is.
    pub(crate) fn rows(
        &mut self,
        generation: u64,
        customers: &[Customer],
        query: &str,
        sort: Sort<Column>,
    ) -> &[usize] {
        let current = self
            .seen
            .as_ref()
            .is_some_and(|seen| seen.generation == generation && seen.query == query && seen.sort == sort);
        if !current {
            self.computed += 1;
            self.rows = visible_rows(customers, query, sort);
            self.seen = Some(Seen {
                generation,
                query: query.to_owned(),
                sort,
            });
        }
        &self.rows
    }

    /// How many times the rows were worked out.
    #[cfg(test)]
    pub(crate) fn computed(&self) -> u32 {
        self.computed
    }
}

#[cfg(test)]
mod tests;
