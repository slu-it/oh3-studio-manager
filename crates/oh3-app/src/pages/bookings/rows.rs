//! Which bookings the table shows and in which order: a pure function of the list, the period, the status filter, the
//! search text and the sort, and a cache that works it out again only when one of them changed.

use std::cmp::Ordering;

use jiff::Timestamp;
use jiff::civil::Date;
use oh3_core::{
    BookedEntry, BookingStatus, BookingSummary, CustomerId, Studio, clip_to_day, is_upcoming, matches, sort_key,
};

use crate::app::directory::Directory;
use crate::booking_status::{Payment, StatusSet};
use crate::calendar::format;
use crate::names::{name_of, studio_name};
use crate::widgets::table::{Direction, Sort};

/// A column of the bookings table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::pages) enum Column {
    Status,
    Paid,
    Date,
    Customer,
    Title,
    People,
    Entries,
}

/// Which bookings by their day, against today.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(in crate::pages) enum Period {
    /// Today and later.
    #[default]
    Upcoming,
    /// Before today.
    Past,
    All,
}

impl Period {
    /// The order the table has after the user switched to this period: the nearest day first, the past the other way.
    pub(in crate::pages) fn sort(self) -> Sort<Column> {
        let direction = match self {
            Period::Upcoming | Period::All => Direction::Ascending,
            Period::Past => Direction::Descending,
        };
        Sort {
            column: Column::Date,
            direction,
        }
    }

    /// Whether a booking on `day` belongs to the period.
    fn contains(self, day: Date, today: Date) -> bool {
        match self {
            Period::Upcoming => is_upcoming(day, today),
            Period::Past => !is_upcoming(day, today),
            Period::All => true,
        }
    }
}

/// What picks the bookings: the period, the status filter, the payment filter, the search text and, on a customer's
/// page, the customer.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(in crate::pages) struct Listing {
    pub(in crate::pages) period: Period,
    /// The statuses shown.
    pub(in crate::pages) status: StatusSet,
    pub(in crate::pages) payment: Payment,
    pub(in crate::pages) query: String,
    /// Only this customer's bookings: a customer's page lists those.
    pub(in crate::pages) customer: Option<CustomerId>,
}

impl Default for Listing {
    /// The upcoming bookings of every status and customer: no filter. The bookings page starts with another status filter
    /// (`BookingsState`).
    fn default() -> Self {
        Self {
            period: Period::default(),
            status: StatusSet::ALL,
            payment: Payment::default(),
            query: String::new(),
            customer: None,
        }
    }
}

/// What a column sorts a booking by.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Primary {
    Number(i64),
    Day(Date),
    Text(String),
}

/// A row on its way to its place: what it is sorted by, and what breaks a tie.
struct Keyed {
    at: usize,
    /// `None` where the booking has no value in the column: it comes last in both directions.
    primary: Option<Primary>,
    day: Date,
    first_start: Option<Timestamp>,
}

/// The places in `directory.bookings()` of the rows to show: the bookings of the period `listing` names, with its
/// status and payment and matching its search text (every word in the customer's name, email or phone, the title or the
/// note), in the order `sort` asks for. Equal values sort by day, then first start (none last), then id, whichever
/// direction.
pub(super) fn visible_rows(directory: &Directory, today: Date, listing: &Listing, sort: Sort<Column>) -> Vec<usize> {
    let bookings = directory.bookings();
    let mut rows: Vec<Keyed> = bookings
        .iter()
        .enumerate()
        .filter(|(_, summary)| found(directory, summary, today, listing))
        .map(|(at, summary)| Keyed {
            at,
            primary: primary(directory, summary, sort.column),
            day: summary.booking.day,
            first_start: first_start(summary),
        })
        .collect();
    rows.sort_by(|a, b| {
        let by_value = match (&a.primary, &b.primary) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(a), Some(b)) => match sort.direction {
                Direction::Ascending => a.cmp(b),
                Direction::Descending => b.cmp(a),
            },
        };
        by_value
            .then_with(|| a.day.cmp(&b.day))
            .then_with(|| none_last(a.first_start).cmp(&none_last(b.first_start)))
            .then_with(|| bookings[a.at].booking.id.cmp(&bookings[b.at].booking.id))
    });
    rows.into_iter().map(|row| row.at).collect()
}

/// `value` as a sort key that puts `None` after every time.
fn none_last(value: Option<Timestamp>) -> (bool, Option<Timestamp>) {
    (value.is_none(), value)
}

/// Whether `summary` is in the period, has a ticked status, is of the payment filter and matches the search text of
/// `listing`: in the customer's name, email or phone, as the customers table searches them, the title or the note.
fn found(directory: &Directory, summary: &BookingSummary, today: Date, listing: &Listing) -> bool {
    let booking = &summary.booking;
    let details = directory.customer(booking.customer).map(|customer| &customer.details);
    let (name, email, phone) = details.map_or(("", "", ""), |details| {
        (details.name(), details.email(), details.phone())
    });
    listing.customer.is_none_or(|customer| customer == booking.customer)
        && listing.period.contains(booking.day, today)
        && listing.status.contains(booking.status)
        && listing.payment.contains(booking.paid)
        && matches(
            &listing.query,
            &[name, email, booking.details.title(), booking.details.note()],
            &[phone],
        )
}

/// The start of the booking's earliest entry; the list's order is not relied on.
fn first_start(summary: &BookingSummary) -> Option<Timestamp> {
    summary.entries.iter().map(|entry| entry.time.start()).min()
}

/// What `column` sorts `summary` by; `None` without a value.
fn primary(directory: &Directory, summary: &BookingSummary, column: Column) -> Option<Primary> {
    let booking = &summary.booking;
    match column {
        Column::Status => {
            let order = BookingStatus::ALL.iter().position(|status| *status == booking.status);
            order.map(|order| Primary::Number(i64::try_from(order).unwrap_or(i64::MAX)))
        }
        Column::Paid => Some(Primary::Number(i64::from(booking.paid))),
        Column::Date => Some(Primary::Day(booking.day)),
        Column::Customer => directory
            .customer(booking.customer)
            .map(|customer| Primary::Text(sort_key(customer.details.name()))),
        Column::Title => Some(booking.details.title())
            .filter(|title| !title.is_empty())
            .map(|title| Primary::Text(sort_key(title))),
        Column::People => booking
            .details
            .people()
            .map(|people| Primary::Number(i64::from(people))),
        Column::Entries => first_start(summary).map(|start| Primary::Number(start.as_second())),
    }
}

/// The text of a booking's customer: the name, marked if deleted, "–" for one the app cannot name.
pub(super) fn customer_text(directory: &Directory, summary: &BookingSummary) -> String {
    name_of(directory, Some(summary.booking.customer))
}

/// "Studio 1 10:00–12:00, Studio 2 14:00–15:00": the booking's entries by start, each with its studio and its time on
/// `day`; `None` without entries.
pub(super) fn entries_text(entries: &[BookedEntry], day: Date, studios: &[Studio]) -> Option<String> {
    if entries.is_empty() {
        return None;
    }
    let mut sorted: Vec<&BookedEntry> = entries.iter().collect();
    sorted.sort_by_key(|entry| (entry.time.start(), entry.id));
    let parts: Vec<String> = sorted
        .into_iter()
        .filter_map(|entry| {
            let (start, end) = clip_to_day(&entry.time, day)?;
            let studio = studio_name(studios, entry.studio);
            Some(format!("{studio} {}", format::time_span(start, end)))
        })
        .collect();
    Some(parts.join(", "))
}

/// What the rows were last worked out from.
#[derive(Debug)]
struct Seen {
    bookings: u64,
    customers: u64,
    today: Date,
    listing: Listing,
    sort: Sort<Column>,
}

/// The rows to show, kept until something they depend on changes.
#[derive(Debug, Default)]
pub(in crate::pages) struct RowCache {
    seen: Option<Seen>,
    rows: Vec<usize>,
    computed: u32,
}

impl RowCache {
    /// The places in `directory.bookings()` of the rows to show ([`visible_rows`]).
    pub(in crate::pages) fn rows(
        &mut self,
        directory: &Directory,
        today: Date,
        listing: &Listing,
        sort: Sort<Column>,
    ) -> &[usize] {
        let (bookings, customers) = (directory.bookings_generation(), directory.customers_generation());
        let current = self.seen.as_ref().is_some_and(|seen| {
            (seen.bookings, seen.customers, seen.today, seen.sort) == (bookings, customers, today, sort)
                && seen.listing == *listing
        });
        if !current {
            self.computed += 1;
            self.rows = visible_rows(directory, today, listing, sort);
            self.seen = Some(Seen {
                bookings,
                customers,
                today,
                listing: listing.clone(),
                sort,
            });
        }
        &self.rows
    }

    /// How many times the rows were worked out.
    #[cfg(test)]
    pub(super) fn computed(&self) -> u32 {
        self.computed
    }
}

#[cfg(test)]
mod tests;
