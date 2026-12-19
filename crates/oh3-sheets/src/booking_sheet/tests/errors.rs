//! The sheet's errors and hints: the customer, the numbers and texts, the entries that move along, and a deleted
//! customer.

use super::*;
use oh3_core::BookingStatus;
use oh3_ui::test_support::with_entry;
use rstest::rstest;

const NO_CUSTOMER: &str = "Bitte einen Kunden wählen";
const DELETED: &str = "Dieser Kunde ist gelöscht. Bitte einen anderen wählen.";

fn pick_status(harness: &mut Harness<'static, Fixture>, status: &str) {
    open_status(harness);
    click_button(harness, status);
}

/// Booking 7 of Dora (deleted) on `day` with `status`.
fn dora_on(day: Date, status: BookingStatus) -> BookingSummary {
    let mut summary = stored();
    summary.booking.customer = customer_id(2);
    summary.booking.day = day;
    summary.booking.status = status;
    summary
}

#[test]
fn no_customer_is_an_error_only_once_the_user_tried_to_save_or_picked() {
    let mut harness = new_sheet("de");
    assert!(!has(&harness, NO_CUSTOMER), "an error at once");

    text_input(&harness, "Titel").focus();
    harness.run();
    press(&mut harness, egui::Key::Enter);

    assert!(has(&harness, NO_CUSTOMER));
    assert_eq!(sent(&harness), [], "saved without a customer");
    assert!(save_is_disabled(&harness));
    pick(&mut harness, "Kunde, Kunde wählen", ANNA_ROW);
    assert!(!has(&harness, NO_CUSTOMER), "still there after a customer was picked");
    assert!(!save_is_disabled(&harness));
}

#[test]
fn picking_a_status_or_a_day_does_not_show_the_missing_customer() {
    let mut harness = new_sheet("de");

    pick_status(&mut harness, "Nachbearbeitung");
    assert!(!has(&harness, NO_CUSTOMER), "after the status");
    pick_day(
        &mut harness,
        "Datum, Montag, 14. Dezember 2026",
        "Dienstag, 15. Dezember 2026",
    );
    assert!(!has(&harness, NO_CUSTOMER), "after the day");

    text_input(&harness, "Titel").focus();
    harness.run();
    press(&mut harness, egui::Key::Enter);
    assert!(has(&harness, NO_CUSTOMER), "after a try to save");
}

#[test]
fn the_customer_error_is_english_in_english_and_stands_under_the_customer() {
    let mut harness = new_sheet("en");
    text_input(&harness, "Title").focus();
    harness.run();
    press(&mut harness, egui::Key::Enter);

    let error = harness.get_by_label("Please choose a customer").rect();
    let customer = harness
        .get_by_role_and_label(Role::Button, "Customer, Choose customer")
        .rect();
    let date = harness
        .get_by_role_and_label(Role::Button, "Date, Monday 14 December 2026")
        .rect();
    assert!(
        customer.bottom() <= error.top() && error.bottom() <= date.top(),
        "{customer:?} {error:?} {date:?}"
    );
}

#[rstest]
#[case::zero("0")]
#[case::too_many("1000")]
#[case::letters("abc")]
#[case::negative("-3")]
fn a_wrong_number_of_people_is_an_error_under_it_and_blocks_save(#[case] text: &str) {
    let mut harness = new_sheet("de");
    pick(&mut harness, "Kunde, Kunde wählen", ANNA_ROW);

    type_into(&mut harness, "Personen", text);

    let error = harness.get_by_label("Eine ganze Zahl von 1 bis 999").rect();
    let people = harness.get_by_role_and_label(Role::TextInput, "Personen").rect();
    let note = harness.get_by_role_and_label(Role::MultilineTextInput, "Notiz").rect();
    assert!(
        people.bottom() <= error.top() && error.bottom() <= note.top(),
        "{people:?} {error:?} {note:?}"
    );
    assert!(save_is_disabled(&harness));
}

#[rstest]
#[case::one("1")]
#[case::most("999")]
#[case::padded(" 7 ")]
fn a_valid_number_of_people_is_no_error(#[case] text: &str) {
    let mut harness = new_sheet("de");
    pick(&mut harness, "Kunde, Kunde wählen", ANNA_ROW);

    type_into(&mut harness, "Personen", text);

    assert!(!has(&harness, "Eine ganze Zahl von 1 bis 999"));
    assert!(!save_is_disabled(&harness));
}

#[test]
fn a_title_over_100_and_a_note_over_2000_characters_are_errors_at_100_and_2000_they_are_not() {
    let mut harness = new_sheet("de");
    pick(&mut harness, "Kunde, Kunde wählen", ANNA_ROW);

    type_into(&mut harness, "Titel", &"x".repeat(100));
    assert!(!has(&harness, "Höchstens 100 Zeichen"), "100 characters");
    type_into(&mut harness, "Titel", "x");
    assert!(has(&harness, "Höchstens 100 Zeichen"), "101 characters");
    assert!(save_is_disabled(&harness));

    let mut harness = new_sheet("de");
    pick(&mut harness, "Kunde, Kunde wählen", ANNA_ROW);
    text_input(&harness, "Notiz").focus();
    harness.run();
    harness.event(egui::Event::Text("y".repeat(2000)));
    harness.run_steps(4);
    assert!(!has(&harness, "Höchstens 2000 Zeichen"), "2000 characters");
    harness.event(egui::Event::Text("y".to_owned()));
    harness.run_steps(4);
    assert!(has(&harness, "Höchstens 2000 Zeichen"), "2001 characters");
    assert!(save_is_disabled(&harness));
}

/// The stored booking 7 with `count` entries.
fn with_entries(count: u8) -> BookingSummary {
    (0..count).fold(stored(), |summary, hour| with_entry(summary, 1, 8 + hour, 9 + hour))
}

#[rstest]
#[case::one(1, "Der Kalendereintrag der Buchung zieht mit um.")]
#[case::two(2, "Die 2 Kalendereinträge der Buchung ziehen mit um.")]
#[case::thirty(30, "Die 30 Kalendereinträge der Buchung ziehen mit um.")]
fn a_changed_day_of_a_booking_with_entries_says_that_they_move_along(#[case] count: u8, #[case] hint: &str) {
    let summary = if count > 14 {
        (0..count).fold(stored(), |summary, n| with_entry(summary, 1, n % 12, n % 12 + 1))
    } else {
        with_entries(count)
    };
    let mut harness = edit_sheet(&summary);
    assert!(!has(&harness, hint), "a hint while the day is as stored");

    pick_day(
        &mut harness,
        "Datum, Sonntag, 20. Dezember 2026",
        "Montag, 21. Dezember 2026",
    );

    assert!(has(&harness, hint));
    let hint_rect = harness.get_by_label(hint).rect();
    let date = harness
        .get_by_role_and_label(Role::Button, "Datum, Montag, 21. Dezember 2026")
        .rect();
    let status = harness.get_by_role_and_label(Role::ComboBox, "Status").rect();
    assert!(
        date.bottom() <= hint_rect.top() && hint_rect.bottom() <= status.top(),
        "under the date: {hint_rect:?}"
    );
    pick_day(
        &mut harness,
        "Datum, Montag, 21. Dezember 2026",
        "Sonntag, 20. Dezember 2026",
    );
    assert!(!has(&harness, hint), "the day is the stored one again");
}

#[test]
fn the_hint_is_english_in_english_and_absent_without_entries_or_for_a_new_booking() {
    let mut harness = sheet_of("en", vec![with_entries(2)], |dialogs| {
        dialogs.open_edit_booking(&with_entries(2));
    });
    pick_day(&mut harness, "Date, Sunday 20 December 2026", "Monday 21 December 2026");
    assert!(has(&harness, "The booking's 2 calendar entries move along."));

    let mut harness = edit_sheet(&stored());
    pick_day(
        &mut harness,
        "Datum, Sonntag, 20. Dezember 2026",
        "Montag, 21. Dezember 2026",
    );
    assert!(
        harness.query_by_label_contains("mit um.").is_none(),
        "a hint without entries"
    );

    let mut harness = new_sheet("de");
    pick_day(
        &mut harness,
        "Datum, Montag, 14. Dezember 2026",
        "Dienstag, 15. Dezember 2026",
    );
    assert!(
        harness.query_by_label_contains("mit um.").is_none(),
        "a hint for a new booking"
    );
}

#[test]
fn an_active_upcoming_booking_may_not_be_saved_with_a_deleted_customer_and_the_error_stands_under_the_customer() {
    let mut harness = edit_sheet(&dora_on(date(2026, 12, 20), BookingStatus::Cancelled));
    assert!(!has(&harness, DELETED), "cancelled: allowed");
    type_into(&mut harness, "Titel", "!");
    assert!(!save_is_disabled(&harness), "setup");

    pick_status(&mut harness, "Bestätigt");

    assert!(has(&harness, DELETED));
    assert!(save_is_disabled(&harness));
    let error = harness.get_by_label(DELETED).rect();
    let customer = harness
        .get_by_role_and_label(Role::Button, "Kunde, Dora Gone (gelöscht)")
        .rect();
    let date = harness
        .get_by_role_and_label(Role::Button, "Datum, Sonntag, 20. Dezember 2026")
        .rect();
    assert!(
        customer.bottom() <= error.top() && error.bottom() <= date.top(),
        "{customer:?} {error:?} {date:?}"
    );
    pick_status(&mut harness, "Storniert");
    assert!(
        !has(&harness, DELETED) && !save_is_disabled(&harness),
        "cancelled again"
    );
}

#[rstest]
#[case::requested(BookingStatus::Requested, "Angefragt")]
#[case::editing(BookingStatus::Editing, "Nachbearbeitung")]
#[case::done(BookingStatus::Done, "Abgeschlossen")]
fn every_status_but_cancelled_makes_an_upcoming_booking_active(#[case] status: BookingStatus, #[case] name: &str) {
    let mut harness = edit_sheet(&dora_on(date(2026, 12, 20), BookingStatus::Cancelled));

    pick_status(&mut harness, name);

    assert!(has(&harness, DELETED), "{status:?}");
}

#[test]
fn a_past_booking_may_keep_its_deleted_customer_but_not_move_into_the_future_with_them() {
    let mut harness = edit_sheet(&dora_on(date(2026, 12, 1), BookingStatus::Confirmed));
    type_into(&mut harness, "Titel", "!");
    assert!(!has(&harness, DELETED) && !save_is_disabled(&harness), "a past booking");

    pick_day(
        &mut harness,
        "Datum, Dienstag, 1. Dezember 2026",
        "Montag, 14. Dezember 2026",
    );

    assert!(has(&harness, DELETED), "today counts as upcoming");
    assert!(save_is_disabled(&harness));
}

#[test]
fn a_booking_that_was_active_and_upcoming_with_a_deleted_customer_may_stay_so() {
    let mut harness = edit_sheet(&dora_on(date(2026, 12, 20), BookingStatus::Confirmed));
    type_into(&mut harness, "Titel", "!");
    assert!(!has(&harness, DELETED) && !save_is_disabled(&harness), "as opened");

    // It leaves the state and returns to it: that is what it was.
    pick_status(&mut harness, "Storniert");
    pick_status(&mut harness, "Nachbearbeitung");
    pick_day(
        &mut harness,
        "Datum, Sonntag, 20. Dezember 2026",
        "Montag, 21. Dezember 2026",
    );

    assert!(!has(&harness, DELETED));
    click_button(&mut harness, "Speichern");
    assert_eq!(
        saved(&harness).map(|(_, _, booking)| booking.customer),
        Some(customer_id(2))
    );
}

// Another running app deleted her: the booking was upcoming for her before, so storage takes it as well.
#[test]
fn an_upcoming_booking_whose_customer_is_deleted_while_the_sheet_is_open_may_stay_theirs() {
    let mut harness = edit_sheet(&stored());
    type_into(&mut harness, "Titel", "!");
    let anna = Customer {
        archived: true,
        ..anna()
    };

    harness.state_mut().directory.replace_customers(vec![anna]);
    harness.run();

    assert!(has(&harness, "Kunde, Anna Weber (gelöscht)"), "setup");
    assert!(!has(&harness, DELETED) && !save_is_disabled(&harness));
}

#[test]
fn a_new_booking_for_a_customer_who_is_deleted_while_the_sheet_is_open_is_refused() {
    let mut harness = sheet_of("de", Vec::new(), |dialogs| {
        dialogs.open_new_booking_for(TODAY, customer_id(1));
    });
    assert!(!has(&harness, DELETED), "setup");

    let anna = Customer {
        archived: true,
        ..anna()
    };
    harness.state_mut().directory.replace_customers(vec![anna]);
    harness.run();

    assert!(has(&harness, DELETED) && save_is_disabled(&harness));
}

#[test]
fn the_deleted_customer_error_is_english_in_english() {
    let summary = dora_on(date(2026, 12, 20), BookingStatus::Cancelled);
    let mut harness = sheet_of("en", vec![summary.clone()], move |dialogs| {
        dialogs.open_edit_booking(&summary);
    });

    open_status(&mut harness);
    click_button(&mut harness, "Confirmed");

    assert!(has(&harness, "This customer is deleted. Please choose another."));
}

#[test]
fn a_new_booking_picked_for_a_live_customer_has_no_deleted_error() {
    let mut harness = new_sheet("de");

    pick(&mut harness, "Kunde, Kunde wählen", "Bert Braun");

    assert!(!has(&harness, DELETED));
}
