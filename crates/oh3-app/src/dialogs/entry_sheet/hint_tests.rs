//! The placeholder of the empty title: it agrees with what the calendar shows for an entry without a title, and knows
//! the records the sheet added itself.

use rstest::rstest;

use super::tests::*;
use super::*;
use crate::app::directory::Directory;
use crate::calendar::block::main_text;
use crate::test_support::{booked, booking, customer, customer_id};
use oh3_core::{BookingStatus, Customer};

fn customers() -> Vec<Customer> {
    vec![
        customer(1, "Anna Weber", "", ""),
        Customer {
            archived: true,
            ..customer(2, "Dora Gone", "", "")
        },
    ]
}

fn directory() -> Directory {
    Directory::of(
        customers(),
        vec![
            booking(5, 1, DAY),
            booked(6, 1, DAY, BookingStatus::Confirmed, "Hochzeit", ""),
            booking(7, 2, DAY),
        ],
    )
}

fn booking_link(n: u128) -> EntryLink {
    EntryLink::Booking(BookingId(uuid::Uuid::from_u128(n)))
}

fn form(link: EntryLink) -> Form {
    let mut draft = new_draft();
    draft.link = link;
    Form::new(None, None, draft)
}

#[rstest]
#[case::own_customer(EntryLink::Standalone(Some(customer_id(1))), Some("Anna Weber"))]
#[case::no_customer(EntryLink::Standalone(None), None)]
#[case::booking_with_title(booking_link(6), Some("Hochzeit"))]
#[case::booking_without_title(booking_link(5), Some("Anna Weber"))]
#[case::deleted_customer(EntryLink::Standalone(Some(customer_id(2))), Some("Dora Gone (gelöscht)"))]
#[case::deleted_customer_of_booking(booking_link(7), Some("Dora Gone (gelöscht)"))]
fn the_hint_is_what_the_calendar_shows_for_an_entry_without_a_title(
    #[case] link: EntryLink,
    #[case] expected: Option<&str>,
) {
    rust_i18n::set_locale("de");
    let directory = directory();

    let hint = form(link).placeholder(&directory);

    assert_eq!(hint.as_deref(), expected);
    assert_eq!(hint, main_text("", link, &directory).map(std::borrow::Cow::into_owned));
}

#[test]
fn a_booking_the_sheet_added_gives_its_title() {
    let mut sheet = EntrySheet::new(None, None, new_draft(), 1);
    let added = booked(8, 1, DAY, BookingStatus::Confirmed, "Taufe", "").booking;
    let id = added.id;
    sheet.booking_added(added, "Anna Weber".to_owned());

    assert_eq!(sheet.form.placeholder(&Directory::default()).as_deref(), Some("Taufe"));
    assert_eq!(sheet.form.draft.link, EntryLink::Booking(id));
}

#[test]
fn a_booking_the_sheet_added_without_a_title_gives_its_customers_name() {
    let mut sheet = EntrySheet::new(None, None, new_draft(), 1);
    sheet.booking_added(booking(8, 1, DAY).booking, "Anna Weber".to_owned());

    assert_eq!(
        sheet.form.placeholder(&Directory::default()).as_deref(),
        Some("Anna Weber")
    );
}

#[test]
fn a_booking_nobody_knows_gives_nothing() {
    assert_eq!(form(booking_link(99)).placeholder(&directory()), None);
}
