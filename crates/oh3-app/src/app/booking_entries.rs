//! Which entries belong to the booking whose page is open.

use oh3_core::{BookingId, CalendarEntry, EntryLink};

/// The entries of `booking`, each once, ordered by start then id, from the app's two lists: those of the watched ranges
/// (`entries`) and those of the watched booking (`booking_entries`).
///
/// An entry's link decides, never the list that holds it: an edit that changes the link is shown at once in the lists
/// the entry is in already, and they follow only with the worker's answer. Of an entry in both lists the one in
/// `entries` counts, also when that one is no longer linked to `booking`.
pub(crate) fn entries_linked_to<'a>(
    booking: BookingId,
    entries: &'a [CalendarEntry],
    booking_entries: &'a [CalendarEntry],
) -> Vec<&'a CalendarEntry> {
    // The doubles go first: an old copy in the booking's list must not bring back an entry that `entries` has unlinked.
    let only_bookings = booking_entries
        .iter()
        .filter(|entry| !entries.iter().any(|shown| shown.id == entry.id));
    let mut linked: Vec<&CalendarEntry> = entries
        .iter()
        .chain(only_bookings)
        .filter(|entry| entry.link == EntryLink::Booking(booking))
        .collect();
    linked.sort_by_key(|entry| (entry.time.start(), entry.id));
    linked
}

/// What the day view on the page of `booking` draws: its own entries ([`entries_linked_to`]) and all others of the watched
/// ranges, each once, ordered by start then id.
pub(crate) fn around_booking(
    booking: BookingId,
    entries: &[CalendarEntry],
    booking_entries: &[CalendarEntry],
) -> Vec<CalendarEntry> {
    let own = entries_linked_to(booking, entries, booking_entries);
    let others = entries.iter().filter(|entry| entry.link != EntryLink::Booking(booking));
    let mut all: Vec<CalendarEntry> = own.into_iter().chain(others).cloned().collect();
    // As in the other calendars: the Tab key goes down a column.
    all.sort_by_key(|entry| (entry.time.start(), entry.id));
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use oh3_core::{EntryDetails, EntryId, TimeRange};
    use oh3_ui::test_support::id;
    use uuid::Uuid;

    const BOOKING: BookingId = BookingId(Uuid::from_u128(1));
    const LINKED: EntryLink = EntryLink::Booking(BOOKING);
    const ALONE: EntryLink = EntryLink::Standalone(None);

    /// Entry `n` from `hour` o'clock (Berlin) on 2026-03-30, one hour long, with `link`.
    fn entry(n: u128, hour: u8, link: EntryLink) -> CalendarEntry {
        let start = oh3_core::at(date(2026, 3, 30), oh3_core::Quarter::from_hm(hour, 0).unwrap());
        CalendarEntry {
            id: EntryId(Uuid::from_u128(n)),
            studio: id(1),
            kind: None,
            time: TimeRange::new(start, start + jiff::SignedDuration::from_hours(1)).unwrap(),
            link,
            details: EntryDetails::default(),
        }
    }

    #[rstest::rstest]
    #[case::unlinked_in_both_lists(&[entry(1, 10, ALONE)], &[entry(1, 10, ALONE)], &[])]
    #[case::unlinked_with_the_bookings_list_still_old(&[entry(1, 10, ALONE)], &[entry(1, 10, LINKED)], &[])]
    #[case::newly_linked_and_not_in_the_bookings_list(&[entry(1, 10, LINKED)], &[], &[entry(1, 10, LINKED)])]
    #[case::of_another_booking(&[entry(1, 10, EntryLink::Booking(BookingId(Uuid::from_u128(2))))], &[], &[])]
    #[case::in_both_lists_the_one_in_entries_counts(
        &[entry(1, 12, LINKED)],
        &[entry(1, 10, LINKED)],
        &[entry(1, 12, LINKED)],
    )]
    #[case::only_in_the_list_of_a_cancelled_booking(&[entry(2, 9, ALONE)], &[entry(1, 10, LINKED)], &[entry(1, 10, LINKED)])]
    #[case::by_start_then_id_across_the_lists(
        &[entry(4, 11, LINKED), entry(1, 12, LINKED)],
        &[entry(3, 9, LINKED), entry(2, 11, LINKED)],
        &[entry(3, 9, LINKED), entry(2, 11, LINKED), entry(4, 11, LINKED), entry(1, 12, LINKED)],
    )]
    fn the_link_decides_whose_entry_it_is(
        #[case] entries: &[CalendarEntry],
        #[case] booking_entries: &[CalendarEntry],
        #[case] expected: &[CalendarEntry],
    ) {
        let found = entries_linked_to(BOOKING, entries, booking_entries);

        assert_eq!(found, expected.iter().collect::<Vec<_>>());
    }

    #[rstest::rstest]
    #[case::by_start_then_id_whosever_they_are(
        &[entry(1, 9, ALONE), entry(5, 10, ALONE), entry(2, 10, LINKED)],
        &[entry(2, 10, LINKED), entry(3, 8, LINKED), entry(6, 10, LINKED)],
        &[entry(3, 8, LINKED), entry(1, 9, ALONE), entry(2, 10, LINKED), entry(5, 10, ALONE), entry(6, 10, LINKED)],
    )]
    #[case::of_another_booking(
        &[entry(1, 9, EntryLink::Booking(BookingId(Uuid::from_u128(2))))],
        &[],
        &[entry(1, 9, EntryLink::Booking(BookingId(Uuid::from_u128(2))))],
    )]
    #[case::taken_out_with_the_bookings_list_still_old(&[entry(1, 9, ALONE)], &[entry(1, 9, LINKED)], &[entry(1, 9, ALONE)])]
    fn around_a_booking_is_every_entry_once(
        #[case] entries: &[CalendarEntry],
        #[case] booking_entries: &[CalendarEntry],
        #[case] expected: &[CalendarEntry],
    ) {
        assert_eq!(around_booking(BOOKING, entries, booking_entries), expected);
    }
}
