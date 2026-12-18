//! The ids of the unpaid bookings the Overview's panel lists, worked out once per bookings list, not per frame.

use oh3_core::BookingId;

use super::directory::Directory;

/// The ids of [`oh3_core::unpaid`] of the directory's bookings, in its order, and which bookings list they are of.
#[derive(Debug, Default)]
pub(crate) struct UnpaidList {
    ids: Vec<BookingId>,
    /// The [`Directory::bookings_generation`] the ids were worked out from; `None` before the first time.
    generation: Option<u64>,
}

impl UnpaidList {
    /// Works the ids out again from `directory` when its bookings changed since the last time.
    pub(crate) fn update(&mut self, directory: &Directory) {
        let generation = directory.bookings_generation();
        if self.generation == Some(generation) {
            return;
        }
        self.ids = oh3_core::unpaid(directory.bookings())
            .iter()
            .map(|summary| summary.booking.id)
            .collect();
        self.generation = Some(generation);
    }

    /// The unpaid bookings' ids, earliest first.
    pub(crate) fn ids(&self) -> &[BookingId] {
        &self.ids
    }

    /// How many bookings are unpaid.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the sidebar's count of unpaid bookings will read it; only tests use it yet"
        )
    )]
    pub(crate) fn len(&self) -> usize {
        self.ids.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{booking, booking_id, customer, with_entry};
    use jiff::civil::date;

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
        let mut list = UnpaidList::default();

        list.update(&directory);

        let expected: Vec<BookingId> = oh3_core::unpaid(directory.bookings())
            .iter()
            .map(|summary| summary.booking.id)
            .collect();
        assert_eq!(list.ids(), [booking_id(3), booking_id(1), booking_id(2)]);
        assert_eq!(list.ids(), expected);
        assert_eq!(list.len(), 3);
    }

    #[test]
    fn the_list_is_not_worked_out_again_while_the_bookings_generation_is_the_same() {
        let mut list = UnpaidList::default();
        list.update(&directory());
        // Another directory whose bookings list is its first too: the same generation, other bookings.
        let other = Directory::of(Vec::new(), vec![booking(9, 1, date(2026, 3, 1))]);
        assert_eq!(other.bookings_generation(), directory().bookings_generation());

        list.update(&other);

        assert_eq!(list.ids(), [booking_id(3), booking_id(1), booking_id(2)]);
    }

    #[test]
    fn the_list_is_worked_out_again_when_the_bookings_changed() {
        let mut directory = directory();
        let mut list = UnpaidList::default();
        list.update(&directory);

        directory.set_paid(booking_id(2), true);
        list.update(&directory);

        assert_eq!(list.ids(), [booking_id(3), booking_id(1)]);
        assert_eq!(list.len(), 2);
    }
}
