//! What a customer's page keeps during one visit: the segment, the order of the bookings and of the entries and the rows
//! worked out for the bookings.
//! Another customer, or coming back after another page, starts a new visit.

use oh3_core::CustomerId;

use super::entries::{self, EntryColumn};
use crate::pages::bookings::{Column, Listing, Period, RowCache};
use oh3_ui::booking_status::StatusSet;
use oh3_ui::widgets::table::{Direction, Sort};

/// The two tables of the page, one at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Segment {
    #[default]
    Bookings,
    Entries,
}

/// The newest day first: how a visit starts.
pub(super) const NEWEST_FIRST: Sort<Column> = Sort {
    column: Column::Date,
    direction: Direction::Descending,
};

/// The page's state, kept by the app. The tables keep their scroll position by their ids, so a visit counts in what they
/// list: a new one starts at the top.
#[derive(Debug)]
pub(crate) struct CustomerPageState {
    /// How many visits there were.
    visit: u64,
    /// Whose page is shown; `None` while another page is.
    customer: Option<CustomerId>,
    pub(super) segment: Segment,
    pub(super) sort: Sort<Column>,
    /// The order of the entries; apart from the bookings' because the columns differ.
    pub(super) entries_sort: Sort<EntryColumn>,
    pub(super) cache: RowCache,
}

impl Default for CustomerPageState {
    fn default() -> Self {
        Self {
            visit: 0,
            customer: None,
            segment: Segment::Bookings,
            sort: NEWEST_FIRST,
            entries_sort: entries::NEWEST_FIRST,
            cache: RowCache::default(),
        }
    }
}

impl CustomerPageState {
    /// The page of `customer` is drawn: a new visit unless it is the one in progress.
    pub(super) fn enter(&mut self, customer: CustomerId) {
        if self.customer != Some(customer) {
            *self = Self {
                visit: self.visit + 1,
                customer: Some(customer),
                ..Self::default()
            };
        }
    }

    /// Another page is drawn: the next visit starts anew.
    pub(crate) fn leave(&mut self) {
        self.customer = None;
    }

    /// Which visit this is.
    pub(super) fn visit(&self) -> u64 {
        self.visit
    }

    /// The bookings of `customer`, all periods and statuses, cancelled ones too: what the page's table lists.
    pub(super) fn listing(customer: CustomerId) -> Listing {
        Listing {
            period: Period::All,
            status: StatusSet::ALL,
            customer: Some(customer),
            ..Listing::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oh3_ui::test_support::customer_id;

    fn changed() -> CustomerPageState {
        CustomerPageState {
            segment: Segment::Entries,
            sort: Sort {
                column: Column::Title,
                direction: Direction::Ascending,
            },
            ..CustomerPageState::default()
        }
    }

    fn changed_entries() -> Sort<EntryColumn> {
        Sort {
            column: EntryColumn::Title,
            direction: Direction::Ascending,
        }
    }

    #[test]
    fn a_visit_starts_with_the_bookings_newest_first() {
        let mut state = CustomerPageState::default();

        state.enter(customer_id(1));

        assert_eq!((state.segment, state.sort), (Segment::Bookings, NEWEST_FIRST));
        assert_eq!(state.entries_sort, entries::NEWEST_FIRST);
    }

    #[test]
    fn the_same_customer_goes_on_with_their_visit() {
        let mut state = changed();
        state.enter(customer_id(1));
        state.segment = Segment::Entries;
        let visit = state.visit();

        state.enter(customer_id(1));

        assert_eq!((state.segment, state.visit()), (Segment::Entries, visit));
    }

    #[test]
    fn another_customer_starts_a_new_visit() {
        let mut state = CustomerPageState::default();
        state.enter(customer_id(1));
        state.segment = Segment::Entries;
        state.sort = changed().sort;
        state.entries_sort = changed_entries();
        let visit = state.visit();

        state.enter(customer_id(2));

        assert_eq!((state.segment, state.sort), (Segment::Bookings, NEWEST_FIRST));
        assert_eq!(state.entries_sort, entries::NEWEST_FIRST);
        assert_ne!(state.visit(), visit);
    }

    #[test]
    fn coming_back_to_the_same_customer_after_another_page_starts_a_new_visit() {
        let mut state = CustomerPageState::default();
        state.enter(customer_id(1));
        state.segment = Segment::Entries;
        state.sort = changed().sort;
        state.entries_sort = changed_entries();
        let visit = state.visit();

        state.leave();
        state.enter(customer_id(1));

        assert_eq!((state.segment, state.sort), (Segment::Bookings, NEWEST_FIRST));
        assert_eq!(state.entries_sort, entries::NEWEST_FIRST);
        assert_ne!(state.visit(), visit);
    }
}
