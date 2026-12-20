//! The ids of the bookings the Overview's to-do panel lists, worked out once per bookings list, not per frame.

use oh3_core::BookingId;

use oh3_ui::directory::Directory;

/// The ids of [`oh3_core::unpaid`] and [`oh3_core::editing`] of the directory's bookings, in their order, and which
/// bookings list they are of.
#[derive(Debug, Default)]
pub(crate) struct TodoLists {
    unpaid: Vec<BookingId>,
    editing: Vec<BookingId>,
    /// How many bookings are in either list, each once: a booking unpaid and in editing is in both.
    total: usize,
    /// The [`Directory::bookings_generation`] the ids were worked out from; `None` before the first time.
    generation: Option<u64>,
}

impl TodoLists {
    /// Works the ids out again from `directory` when its bookings changed since the last time.
    pub(crate) fn update(&mut self, directory: &Directory) {
        let generation = directory.bookings_generation();
        if self.generation == Some(generation) {
            return;
        }
        let ids = |list: Vec<&oh3_core::BookingSummary>| -> Vec<BookingId> {
            list.iter().map(|summary| summary.booking.id).collect()
        };
        self.unpaid = ids(oh3_core::unpaid(directory.bookings()));
        self.editing = ids(oh3_core::editing(directory.bookings()));
        let both: std::collections::HashSet<BookingId> = self.unpaid.iter().chain(&self.editing).copied().collect();
        self.total = both.len();
        self.generation = Some(generation);
    }

    /// The unpaid bookings' ids, earliest first.
    pub(crate) fn unpaid(&self) -> &[BookingId] {
        &self.unpaid
    }

    /// The ids of the bookings in editing, paid or not, oldest first.
    pub(crate) fn editing(&self) -> &[BookingId] {
        &self.editing
    }

    /// How many bookings are in either list, each counted once.
    pub(crate) fn total(&self) -> usize {
        self.total
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use oh3_ui::test_support::{booking, booking_id, customer, with_entry};
    use rstest::rstest;

    /// Unpaid bookings 1 (24 March, from 14:00), 2 (25 March) and 3 (24 March, from 10:00), and booking 4, paid: listed
    /// 3, 1, 2, neither id order.
    fn directory() -> Directory {
        let mut paid = booking(4, 1, date(2026, 3, 20));
        paid.booking.paid = true;
        Directory::of(
            vec![customer(1, "Anna Weber", "", "")],
            vec![
                with_entry(booking(1, 1, date(2026, 3, 24)), 1, 14, 15),
                booking(2, 1, date(2026, 3, 25)),
                with_entry(booking(3, 1, date(2026, 3, 24)), 1, 10, 11),
                paid,
            ],
        )
    }

    #[test]
    fn the_list_holds_the_unpaid_bookings_in_the_order_of_unpaid() {
        let directory = directory();
        let mut list = TodoLists::default();

        list.update(&directory);

        let expected: Vec<BookingId> = oh3_core::unpaid(directory.bookings())
            .iter()
            .map(|summary| summary.booking.id)
            .collect();
        assert_eq!(list.unpaid(), [booking_id(3), booking_id(1), booking_id(2)]);
        assert_eq!(list.unpaid(), expected);
        assert_eq!(list.total(), 3);
    }

    #[test]
    fn the_list_is_not_worked_out_again_while_the_bookings_generation_is_the_same() {
        let mut list = TodoLists::default();
        list.update(&directory());
        // Another directory whose bookings list is its first too: the same generation, other bookings.
        let other = Directory::of(Vec::new(), vec![booking(9, 1, date(2026, 3, 1))]);
        assert_eq!(other.bookings_generation(), directory().bookings_generation());

        list.update(&other);

        assert_eq!(list.unpaid(), [booking_id(3), booking_id(1), booking_id(2)]);
    }

    #[test]
    fn the_list_is_worked_out_again_when_the_bookings_changed() {
        let mut directory = directory();
        let mut list = TodoLists::default();
        list.update(&directory);

        directory.set_paid(booking_id(2), true);
        list.update(&directory);

        assert_eq!(list.unpaid(), [booking_id(3), booking_id(1)]);
        assert_eq!(list.total(), 2);
    }

    /// `(id, paid, in editing)` bookings on separate days of March 2026, in this order of days.
    fn directory_of(bookings: &[(u128, bool, bool)]) -> Directory {
        let list = bookings
            .iter()
            .map(|&(id, paid, editing)| {
                let mut summary = booking(id, 1, date(2026, 3, i8::try_from(id).unwrap()));
                summary.booking.paid = paid;
                if editing {
                    summary.booking.status = oh3_core::BookingStatus::Editing;
                }
                summary
            })
            .collect();
        Directory::of(vec![customer(1, "Anna Weber", "", "")], list)
    }

    #[rstest]
    #[case::none(&[], 0)]
    #[case::unpaid_only(&[(1, false, false), (2, false, false)], 2)]
    #[case::unpaid_and_editing_counts_once(&[(1, false, true)], 1)]
    #[case::editing_paid_is_counted(&[(1, true, true)], 1)]
    #[case::paid_and_not_editing_is_not_counted(&[(1, true, false)], 0)]
    #[case::all_kinds(&[(1, false, true), (2, true, true), (3, false, false), (4, true, false)], 3)]
    fn the_total_counts_each_booking_of_either_list_once(
        #[case] bookings: &[(u128, bool, bool)],
        #[case] total: usize,
    ) {
        let mut lists = TodoLists::default();

        lists.update(&directory_of(bookings));

        assert_eq!(lists.total(), total);
    }

    #[test]
    fn the_total_follows_the_bookings_when_they_change() {
        let mut directory = directory_of(&[(1, false, false), (2, false, false)]);
        let mut lists = TodoLists::default();
        lists.update(&directory);
        assert_eq!(lists.total(), 2);

        // Booking 1 is paid but goes to editing: it leaves the unpaid list and stays in the total.
        directory.set_paid(booking_id(1), true);
        directory.set_status(booking_id(1), oh3_core::BookingStatus::Editing);
        lists.update(&directory);
        assert_eq!(lists.total(), 2);

        directory.set_status(booking_id(1), oh3_core::BookingStatus::Done);
        lists.update(&directory);
        assert_eq!(lists.total(), 1);
    }
}
