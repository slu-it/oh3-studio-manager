//! Tests of the booking field's rules.

use super::*;
use jiff::civil::date;
use oh3_core::{BookingStatus, BookingSummary, Customer};
use oh3_ui::test_support::{booked, customer, customer_id};
use rstest::rstest;

const DAY: Date = date(2026, 12, 14);
const OTHER_DAY: Date = date(2026, 12, 15);

const fn id(n: u128) -> BookingId {
    BookingId(uuid::Uuid::from_u128(n))
}

fn on(n: u128, day: Date, status: BookingStatus) -> BookingSummary {
    booked(n, 1, day, status, "", "")
}

/// Two bookings on [`DAY`], a cancelled one, and one on each day around.
fn directory() -> Directory {
    let bookings = vec![
        on(1, date(2026, 12, 13), BookingStatus::Confirmed),
        on(2, DAY, BookingStatus::Requested),
        on(3, DAY, BookingStatus::Cancelled),
        on(4, DAY, BookingStatus::Done),
        on(5, OTHER_DAY, BookingStatus::Confirmed),
    ];
    Directory::of(Vec::new(), bookings)
}

#[rstest]
#[case::the_days_without_the_cancelled(DAY, None, &[], &[2, 4])]
#[case::another_day(OTHER_DAY, None, &[], &[5])]
#[case::the_cancelled_one_it_is_in(DAY, None, &[None, Some(id(3))], &[2, 3, 4])]
#[case::one_it_was_in_on_another_day(OTHER_DAY, None, &[Some(id(3)), Some(id(1))], &[5])]
#[case::one_just_added(DAY, Some(on(9, DAY, BookingStatus::Confirmed)), &[], &[2, 4, 9])]
#[case::one_just_added_that_the_list_has_by_now(DAY, Some(on(4, DAY, BookingStatus::Confirmed)), &[], &[2, 4])]
#[case::one_just_added_on_another_day(OTHER_DAY, Some(on(9, DAY, BookingStatus::Confirmed)), &[], &[5])]
fn the_bookings_to_pick_are_those_of_the_day_that_are_not_cancelled(
    #[case] day: Date,
    #[case] added: Option<BookingSummary>,
    #[case] keep: &[Option<BookingId>],
    #[case] expected: &[u128],
) {
    let directory = directory();
    let added = added.map(|summary| summary.booking);

    let found = listed(&directory, added.as_ref(), day, keep);

    let found: Vec<BookingId> = found.into_iter().map(|booking| booking.id).collect();
    assert_eq!(found, expected.iter().map(|n| id(*n)).collect::<Vec<_>>());
}

#[rstest]
#[case::the_customer("de", "", "", "Meier")]
#[case::the_title("de", "Hochzeit", "", "Hochzeit, Meier")]
#[case::with_people("de", "", "4", "Meier, 4 Personen")]
#[case::title_with_people("en", "Wedding", "4", "Wedding, Meier, 4 people")]
#[case::one_person("de", "", "1", "Meier, 1 Person")]
#[case::one_person_in_english("en", "", "1", "Meier, 1 person")]
fn a_booking_is_written_by_its_title_if_it_has_one_its_customer_and_its_people(
    #[case] locale: &str,
    #[case] title: &str,
    #[case] people: &str,
    #[case] expected: &str,
) {
    rust_i18n::set_locale(locale);
    let booking = booked(1, 1, DAY, BookingStatus::Confirmed, title, people).booking;

    assert_eq!(text(&booking, "Meier"), expected);
}

const ANNA: Option<CustomerId> = Some(customer_id(1));
const CARLA: Option<CustomerId> = Some(customer_id(3));
/// A customer whose list has not come yet.
const NEW: Option<CustomerId> = Some(customer_id(9));

#[rstest]
#[case::the_bookings_customer(ANNA, None, ANNA)]
#[case::one_not_in_the_list_yet(NEW, ANNA, NEW)]
#[case::a_deleted_one_it_was_for(CARLA, CARLA, CARLA)]
#[case::a_deleted_one_it_was_not_for(CARLA, ANNA, None)]
#[case::of_a_booking_not_known(None, None, None)]
fn an_entry_taken_out_of_a_booking_keeps_the_bookings_customer(
    #[case] of_booking: Option<CustomerId>,
    #[case] before: Option<CustomerId>,
    #[case] expected: Option<CustomerId>,
) {
    let carla = Customer {
        archived: true,
        ..customer(3, "Carla", "", "")
    };
    let directory = Directory::of_customers(vec![customer(1, "Anna", "", ""), carla]);

    assert_eq!(after_unlinking(&directory, of_booking, before), expected);
}
