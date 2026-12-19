//! Tests of which notes a block has and how many of them fit.

use super::*;
use jiff::civil::date;
use oh3_core::{BookingInfo, Customer, CustomerDetails, RawBooking, RawCustomer};
use oh3_ui::test_support::{booking, booking_id, customer, customer_id};
use rstest::rstest;

/// Anna (1) with the notes "Kundin", Carla (3), deleted, with "Alt", and Berta (2) without notes; the bookings 5 of
/// Anna with the note "Buchung", 6 of Carla and 7 of Berta without notes.
fn directory() -> Directory {
    let with_notes = |n, name: &str, notes: &str, archived| Customer {
        details: CustomerDetails::parse(&RawCustomer {
            name: name.to_owned(),
            email: String::new(),
            phone: String::new(),
            notes: notes.to_owned(),
        })
        .unwrap(),
        archived,
        ..customer(n, name, "", "")
    };
    let day = date(2026, 12, 14);
    let mut noted = booking(5, 1, day);
    noted.booking.details = BookingInfo::parse(&RawBooking {
        title: String::new(),
        note: "Buchung".to_owned(),
        people: String::new(),
    })
    .unwrap();
    Directory::of(
        vec![
            with_notes(1, "Anna", "Kundin", false),
            with_notes(2, "Berta", "", false),
            with_notes(3, "Carla", "Alt", true),
        ],
        vec![noted, booking(6, 3, day), booking(7, 2, day)],
    )
}

const fn own(n: u128) -> EntryLink {
    EntryLink::Standalone(Some(customer_id(n)))
}

const fn booked(n: u128) -> EntryLink {
    EntryLink::Booking(booking_id(n))
}

const NOBODY: EntryLink = EntryLink::Standalone(None);

#[rstest]
#[case::all_three_in_order("Eintrag", booked(5), &["Eintrag", "Buchung", "Kundin"])]
#[case::standalone_with_a_customer("Eintrag", own(1), &["Eintrag", "Kundin"])]
#[case::standalone_without_one("Eintrag", NOBODY, &["Eintrag"])]
#[case::an_empty_entry_note_is_skipped("", booked(5), &["Buchung", "Kundin"])]
#[case::all_empty("", booked(7), &[])]
#[case::an_unknown_booking("Eintrag", booked(99), &["Eintrag"])]
#[case::a_deleted_customers_notes("", own(3), &["Alt"])]
#[case::a_deleted_customers_bookings_notes("", booked(6), &["Alt"])]
#[case::equal_notes_are_both_kept("Kundin", own(1), &["Kundin", "Kundin"])]
fn a_blocks_notes_are_the_entrys_the_bookings_and_the_customers_without_the_empty_ones(
    #[case] entry: &str,
    #[case] link: EntryLink,
    #[case] expected: &[&str],
) {
    assert_eq!(notes(entry, link, &directory()), expected);
}

#[rstest]
#[case::all_fit(0.0, 100.0, &[10.0, 20.0], 2)]
#[case::exactly_fits(0.0, 13.0, &[10.0], 1)]
#[case::a_point_short(0.0, 12.9, &[10.0], 0)]
#[case::only_the_gap_does_not_fit(0.0, 10.0, &[10.0], 0)]
#[case::the_second_does_not_fit(0.0, 30.0, &[10.0, 20.0], 1)]
#[case::the_first_does_not_fit_though_a_smaller_later_one_would(0.0, 20.0, &[30.0, 5.0], 0)]
#[case::the_gap_is_before_each(10.0, 35.0, &[10.0, 10.0], 1)]
#[case::from_a_top_other_than_zero(50.0, 70.0, &[10.0, 5.0], 1)]
#[case::none(0.0, 100.0, &[], 0)]
fn the_notes_that_fit_are_counted_up_to_the_first_that_does_not(
    #[case] top: f32,
    #[case] bottom: f32,
    #[case] heights: &[f32],
    #[case] count: usize,
) {
    assert_eq!(fitting(top, bottom, heights), count);
}
