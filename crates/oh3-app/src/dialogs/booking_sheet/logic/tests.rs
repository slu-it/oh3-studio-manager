use super::*;
use jiff::civil::date;
use oh3_core::{BookingDraft, BookingStatus, CustomerId, RawBooking};
use rstest::rstest;

const TODAY: Date = date(2026, 12, 14);

fn draft(customer: bool) -> BookingDraft {
    BookingDraft {
        customer: customer.then_some(CustomerId(uuid::Uuid::from_u128(1))),
        day: TODAY,
        status: BookingStatus::Confirmed,
        text: RawBooking::default(),
    }
}

#[rstest]
// Deleted customer, active, today or later: refused, unless it was so when the sheet opened.
#[case::today(true, BookingStatus::Confirmed, TODAY, false, true)]
#[case::tomorrow(true, BookingStatus::Requested, date(2026, 12, 15), false, true)]
#[case::paid_in_a_year(true, BookingStatus::Paid, date(2027, 12, 14), false, true)]
#[case::done_upcoming(true, BookingStatus::Done, TODAY, false, true)]
// Past, or cancelled: may keep the deleted customer.
#[case::yesterday(true, BookingStatus::Confirmed, date(2026, 12, 13), false, false)]
#[case::cancelled_today(true, BookingStatus::Cancelled, TODAY, false, false)]
#[case::cancelled_next_week(true, BookingStatus::Cancelled, date(2026, 12, 21), false, false)]
// A customer who is not deleted is never the reason.
#[case::live_customer(false, BookingStatus::Confirmed, TODAY, false, false)]
// It was exactly that when the sheet opened.
#[case::tolerated(true, BookingStatus::Confirmed, TODAY, true, false)]
fn a_deleted_customer_is_refused_for_an_active_upcoming_booking_unless_it_was_one_already(
    #[case] deleted: bool,
    #[case] status: BookingStatus,
    #[case] day: Date,
    #[case] tolerated: bool,
    #[case] expected: bool,
) {
    assert_eq!(refused(deleted, status, day, TODAY, tolerated), expected);
}

#[rstest]
#[case::active_upcoming(true, BookingStatus::Confirmed, TODAY, true)]
#[case::past(true, BookingStatus::Confirmed, date(2026, 12, 13), false)]
#[case::cancelled(true, BookingStatus::Cancelled, TODAY, false)]
#[case::not_deleted(false, BookingStatus::Confirmed, TODAY, false)]
fn the_sheet_keeps_a_deleted_customer_only_of_a_booking_that_was_active_and_upcoming_when_it_opened(
    #[case] deleted: bool,
    #[case] status: BookingStatus,
    #[case] day: Date,
    #[case] expected: bool,
) {
    assert_eq!(live_with_deleted_customer(deleted, status, day, TODAY), expected);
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
