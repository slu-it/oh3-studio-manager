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
#[case::german_one("de", 1, Some("Der Termin der Buchung zieht mit um."))]
#[case::german_many("de", 3, Some("Die 3 Termine der Buchung ziehen mit um."))]
#[case::english_one("en", 1, Some("The booking's entry moves along."))]
#[case::english_many("en", 30, Some("The booking's 30 entries move along."))]
#[case::none("de", 0, None)]
fn the_hint_says_how_many_entries_move_along(
    #[case] locale: &str,
    #[case] count: usize,
    #[case] expected: Option<&str>,
) {
    rust_i18n::set_locale(locale);

    assert_eq!(moves_along(count).as_deref(), expected);
}
