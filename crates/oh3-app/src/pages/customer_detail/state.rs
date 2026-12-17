//! What a customer's page keeps: the segment, the order of the bookings and the rows worked out for it.

use oh3_core::CustomerId;

use crate::pages::bookings::{Column, Listing, Period, RowCache};
use crate::widgets::table::{Direction, Sort};

/// The two tables of the page, one at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Segment {
    #[default]
    Bookings,
    Entries,
}

/// The newest day first.
pub(super) const NEWEST_FIRST: Sort<Column> = Sort {
    column: Column::Date,
    direction: Direction::Descending,
};

/// The page's state, kept by the app.
#[derive(Debug)]
pub(crate) struct CustomerPageState {
    pub(super) segment: Segment,
    pub(super) sort: Sort<Column>,
    pub(super) cache: RowCache,
}

impl Default for CustomerPageState {
    fn default() -> Self {
        Self {
            segment: Segment::Bookings,
            sort: NEWEST_FIRST,
            cache: RowCache::default(),
        }
    }
}

impl CustomerPageState {
    /// The bookings of `customer`, all periods: what the page's table lists.
    pub(super) fn listing(customer: CustomerId) -> Listing {
        Listing {
            period: Period::All,
            customer: Some(customer),
            ..Listing::default()
        }
    }
}
