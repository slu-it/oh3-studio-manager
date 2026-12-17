//! View tests of the rule that a deleted customer gets no upcoming entry again (ADR 0014), in the entry sheet. Today is
//! [`DAY`], Monday the 14th.

use rstest::rstest;

use super::super::Dialogs;
use super::super::tests::{Fixture, harness_with};
use super::booking_tests::{customers, edit, in_booking, new, own};
use super::flow_tests::{is_open, sent, titled};
use super::tests::*;
use super::*;
use crate::app::directory::Directory;
use crate::style::MIN_TOUCH;
use crate::test_support::{booked, click_button, press, save_is_disabled};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use jiff::civil::{Date, date};
use oh3_core::{BookingStatus, CalendarEntry, at};

const ERROR: &str = "Dieser Kunde ist gelöscht. Bitte einen anderen wählen.";
/// The error while the entry is in a booking: the sheet has no customer field then, only another booking helps.
const BOOKING_ERROR: &str = "Der Kunde dieser Buchung ist gelöscht. Bitte eine andere Buchung wählen.";
const SUNDAY: Date = date(2026, 12, 13);

/// Carla, who was deleted.
const CARLAS: EntryLink = own(3);

/// The entry 7, "Shooting" on `day` from 12:00 to 13:00, with `link`.
fn on(day: Date, link: EntryLink) -> CalendarEntry {
    CalendarEntry {
        time: TimeRange::new(at(day, quarter(12, 0)), at(day, quarter(13, 0))).unwrap(),
        link,
        ..titled(7, 1, "Shooting")
    }
}

/// The sheet editing `entry` in `locale`, with Carla's booking 8 on the day of `entry` having `status`.
fn edit_in(locale: &str, entry: &CalendarEntry, status: BookingStatus) -> Harness<'static, Fixture> {
    let day = oh3_core::local(entry.time.start()).0;
    let open = |dialogs: &mut Dialogs| dialogs.open_edit_entry(entry);
    harness_with(locale, egui::vec2(800.0, 1400.0), open, |fixture| {
        confirm(fixture, Vec::new());
        fixture.directory = Directory::of(customers(), vec![booked(8, 3, day, status, "", "")]);
    })
}

/// The link and day of the entry the last save carries.
fn saved(harness: &Harness<'static, Fixture>) -> Option<(EntryLink, Date)> {
    match sent(harness).pop() {
        Some(crate::store::StoreCommand::SaveEntry { entry, .. }) => {
            Some((entry.link, oh3_core::local(entry.time.start()).0))
        }
        _ => None,
    }
}

/// Carla's past entry with the date of today picked: the sheet refuses it.
fn moved_to_today() -> Harness<'static, Fixture> {
    let mut harness = edit_in("de", &on(SUNDAY, CARLAS), BookingStatus::Cancelled);
    assert!(!has_text(&harness, ERROR), "an error for a past entry");
    click_button(&mut harness, "Datum, Sonntag, 13. Dezember 2026");
    click_button(&mut harness, "Montag, 14. Dezember 2026");
    harness
}

#[test]
fn a_past_entry_of_a_deleted_customer_can_be_edited_in_the_past() {
    let mut harness = edit_in("de", &on(SUNDAY, CARLAS), BookingStatus::Cancelled);

    type_into(&mut harness, "Titel", " neu");
    click_button(&mut harness, "Datum, Sonntag, 13. Dezember 2026");
    click_button(&mut harness, "Samstag, 12. Dezember 2026");

    assert!(!has_text(&harness, ERROR));
    click_button(&mut harness, "Speichern");
    assert_eq!(saved(&harness), Some((CARLAS, date(2026, 12, 12))));
}

#[test]
fn a_past_entry_of_a_deleted_customer_moved_to_today_is_refused_with_the_error_under_the_customer() {
    let mut harness = moved_to_today();

    let error = harness.get_by_label(ERROR).rect();
    let customer = harness
        .get_by_role_and_label(Role::Button, "Kunde, Carla Alt (gelöscht)")
        .rect();
    let title = harness.get_by_role_and_label(Role::TextInput, "Titel").rect();
    assert!(
        customer.bottom() <= error.top() && error.bottom() <= title.top(),
        "{customer:?} {error:?} {title:?}"
    );
    assert!(save_is_disabled(&harness));
    text_field(&harness, "Titel").focus();
    harness.run();
    press(&mut harness, egui::Key::Enter);
    assert_eq!(
        (sent(&harness), is_open(&harness)),
        (Vec::new(), true),
        "Enter saved it"
    );
}

#[rstest]
#[case::another("Anna Weber, Telefon 0170 111", own(1))]
#[case::nobody("Kein Kunde", EntryLink::Standalone(None))]
fn another_customer_or_none_clears_the_error_of_the_deleted_one(#[case] row: &str, #[case] link: EntryLink) {
    let mut harness = moved_to_today();
    assert!(has_text(&harness, ERROR), "setup");

    click_button(&mut harness, "Kunde, Carla Alt (gelöscht)");
    click_button(&mut harness, row);

    assert!(!has_text(&harness, ERROR));
    click_button(&mut harness, "Speichern");
    assert_eq!(saved(&harness), Some((link, DAY)));
}

// The cancelled booking did not keep her from being deleted.
#[rstest]
#[case::german("de", "Buchung", "Ohne Buchung", ERROR)]
#[case::english("en", "Booking", "No booking", "This customer is deleted. Please choose another.")]
fn an_entry_taken_out_of_a_cancelled_booking_of_a_deleted_customer_is_refused_for_them(
    #[case] locale: &str,
    #[case] field: &str,
    #[case] none: &str,
    #[case] error: &str,
) {
    let mut harness = edit_in(locale, &on(DAY, in_booking(8)), BookingStatus::Cancelled);
    assert!(!has_text(&harness, error), "an error in the cancelled booking");

    pick(&mut harness, field, none);

    assert!(has_text(&harness, error));
}

// Such an entry shows as 12:00 to 12:00 in the dropdowns, which is no time; it is stored with its own.
#[test]
fn the_stored_time_of_an_entry_shorter_than_a_quarter_hour_counts() {
    let start = at(DAY, quarter(12, 0)) + jiff::SignedDuration::from_mins(5);
    let time = TimeRange::new(start, start + jiff::SignedDuration::from_mins(5)).unwrap();
    let short = CalendarEntry {
        time,
        ..on(DAY, in_booking(8))
    };
    let mut harness = edit_in("de", &short, BookingStatus::Cancelled);

    pick(&mut harness, "Buchung", "Ohne Buchung");

    assert!(has_text(&harness, ERROR));
}

#[test]
fn an_entry_that_was_upcoming_for_a_deleted_customer_stays_theirs_on_another_upcoming_day() {
    let mut harness = edit_in("de", &on(DAY, in_booking(8)), BookingStatus::Confirmed);

    pick(&mut harness, "Buchung", "Ohne Buchung");
    click_button(&mut harness, "Datum, Montag, 14. Dezember 2026");
    click_button(&mut harness, "Dienstag, 15. Dezember 2026");

    assert!(!has_text(&harness, ERROR));
    click_button(&mut harness, "Speichern");
    assert_eq!(saved(&harness), Some((CARLAS, date(2026, 12, 15))));
}

// Booking 8 is Carla's, upcoming since before she was deleted.
#[rstest]
#[case::a_new_entry(new(EntryLink::Standalone(None)))]
#[case::a_stored_one_of_another_customer(edit(own(1)))]
fn an_entry_put_into_an_upcoming_booking_of_a_deleted_customer_is_refused_until_it_is_taken_out(
    #[case] mut harness: Harness<'static, Fixture>,
) {
    pick(&mut harness, "Buchung", "Abgeschlossen, Carla Alt (gelöscht), 1 Person");

    // With the customer field left out, the error stands under the booking, which names the deleted customer, and asks
    // for another booking.
    assert!(!has_text(&harness, ERROR));
    let error = harness.get_by_label(BOOKING_ERROR).rect();
    let booking = harness.get_by_role_and_label(Role::ComboBox, "Buchung").rect();
    assert!(
        booking.bottom() <= error.top() && error.top() < booking.bottom() + MIN_TOUCH,
        "{booking:?} {error:?}"
    );
    assert!(harness.query_by_role_and_label(Role::Label, "Kunde").is_none());
    assert!(save_is_disabled(&harness));

    pick(&mut harness, "Buchung", "Ohne Buchung");
    assert!(!has_text(&harness, ERROR) && !has_text(&harness, BOOKING_ERROR) && !save_is_disabled(&harness));
}
