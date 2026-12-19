use super::*;
use jiff::civil::{Date, date};
use oh3_core::{BookingDraft, BookingStatus, CustomerId, RawBooking};
use rstest::rstest;

const TODAY: Date = date(2026, 12, 14);

fn draft(customer: bool) -> BookingDraft {
    BookingDraft {
        customer: customer.then_some(CustomerId(uuid::Uuid::from_u128(1))),
        day: TODAY,
        status: BookingStatus::Confirmed,
        paid: false,
        text: RawBooking::default(),
    }
}

#[test]
fn the_outcome_is_invalid_for_an_invalid_or_refused_draft_unchanged_for_an_unchanged_edit_and_else_send() {
    let checked = || draft(true).validate();

    assert_eq!(
        outcome(draft(false).validate(), false, false, false),
        Outcome::Invalid,
        "no customer"
    );
    assert_eq!(outcome(checked(), true, false, false), Outcome::Invalid, "refused");
    assert_eq!(
        outcome(checked(), true, true, true),
        Outcome::Invalid,
        "refused and unchanged"
    );
    assert_eq!(
        outcome(checked(), false, true, true),
        Outcome::Unchanged,
        "an edit without a change"
    );
    assert_eq!(
        outcome(checked(), false, false, true),
        Outcome::Send(Box::new(checked().unwrap())),
        "a new booking is saved even if equal to its start"
    );
    assert_eq!(
        outcome(checked(), false, true, false),
        Outcome::Send(Box::new(checked().unwrap())),
        "a changed edit"
    );
}

#[rstest]
#[case::german_one("de", 1, Some("Der Kalendereintrag der Buchung zieht mit um."))]
#[case::german_many("de", 3, Some("Die 3 Kalendereinträge der Buchung ziehen mit um."))]
#[case::english_one("en", 1, Some("The booking's calendar entry moves along."))]
#[case::english_many("en", 30, Some("The booking's 30 calendar entries move along."))]
#[case::none("de", 0, None)]
fn the_hint_says_how_many_entries_move_along(
    #[case] locale: &str,
    #[case] count: usize,
    #[case] expected: Option<&str>,
) {
    rust_i18n::set_locale(locale);

    assert_eq!(moves_along(count).as_deref(), expected);
}

#[rstest]
#[case::known(Some(1), Some("Anna Weber"))]
#[case::deleted(Some(2), Some("Dora Gone (gelöscht)"))]
#[case::just_added(Some(3), Some("Neu Kunde"))]
#[case::unknown(Some(9), None)]
#[case::nobody(None, None)]
fn the_title_hint_is_the_shown_name_of_the_picked_customer_and_nothing_else(
    #[case] customer: Option<u128>,
    #[case] expected: Option<&str>,
) {
    use oh3_ui::test_support::{customer as person, customer_id};
    // nextest runs every test in its own process, so setting the global locale here cannot leak into other tests.
    rust_i18n::set_locale("de");
    let mut dora = person(2, "Dora Gone", "", "");
    dora.archived = true;
    let directory = Directory::of_customers(vec![person(1, "Anna Weber", "", ""), dora]);
    let mut picker = CustomerPicker::default();
    picker.added(customer_id(3), "Neu Kunde".to_owned());

    let hint = title_hint(customer.map(customer_id), &picker, &directory);

    assert_eq!(hint.as_deref(), expected);
}
