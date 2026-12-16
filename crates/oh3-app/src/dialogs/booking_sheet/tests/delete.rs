//! Deleting (archiving) a booking from its sheet: what the dialog says and what it sends.

use super::*;
use crate::test_support::with_entry;
use rstest::rstest;

/// The Delete button of the dialog: the second of the two, the sheet's own being below it.
fn confirm(harness: &mut Harness<'static, Fixture>) {
    harness
        .query_all_by_role_and_label(Role::Button, "Löschen")
        .nth(1)
        .expect("no dialog")
        .click();
    harness.run();
}

#[test]
fn delete_asks_first_naming_the_customer_and_the_day_and_sends_nothing() {
    let mut harness = edit_sheet(&stored());

    click_button(&mut harness, "Löschen");

    harness.get_by_role_and_label(Role::Label, "Buchung löschen?");
    harness.get_by_label("Die Buchung von Anna Weber am Sonntag, 20. Dezember 2026 wird gelöscht.");
    assert_eq!(sent(&harness), [], "deleted without asking");
    assert!(is_open(&harness));
}

#[test]
fn the_question_names_the_customer_and_day_the_sheet_opened_with_not_the_unsaved_ones() {
    let mut harness = edit_sheet(&stored());
    pick(&mut harness, "Kunde, Anna Weber", "Bert Braun");
    pick_day(
        &mut harness,
        "Datum, Sonntag, 20. Dezember 2026",
        "Montag, 21. Dezember 2026",
    );

    click_button(&mut harness, "Löschen");

    harness.get_by_label("Die Buchung von Anna Weber am Sonntag, 20. Dezember 2026 wird gelöscht.");
}

#[test]
fn the_question_is_english_in_english() {
    let summary = stored();
    let shown = summary.clone();
    let mut harness = sheet_of("en", vec![summary], move |dialogs, directory| {
        dialogs.open_edit_booking(&shown, TODAY, directory);
    });

    click_button(&mut harness, "Delete");

    harness.get_by_role_and_label(Role::Label, "Delete booking?");
    harness.get_by_label("The booking of Anna Weber on Sunday 20 December 2026 will be deleted.");
}

#[rstest]
#[case::none(0, None)]
#[case::one(1, Some("1 Termin verschwindet aus dem Kalender."))]
#[case::three(3, Some("3 Termine verschwinden aus dem Kalender."))]
fn the_question_counts_the_bookings_entries(#[case] count: u8, #[case] line: Option<&str>) {
    let summary = (0..count).fold(stored(), |summary, hour| with_entry(summary, 1, 8 + hour, 9 + hour));
    let mut harness = edit_sheet(&summary);

    click_button(&mut harness, "Löschen");

    for text in [
        "1 Termin verschwindet aus dem Kalender.",
        "3 Termine verschwinden aus dem Kalender.",
    ] {
        assert_eq!(has(&harness, text), line == Some(text), "{text}");
    }
    if line.is_none() {
        assert!(
            harness.query_by_label_contains("aus dem Kalender").is_none(),
            "a line about the calendar without entries"
        );
    }
}

#[rstest]
#[case::none(0, None)]
#[case::one(1, Some("Auch der Termin der Buchung wird gelöscht."))]
#[case::three(3, Some("Auch die 3 Termine der Buchung werden gelöscht."))]
fn the_question_for_a_cancelled_booking_says_that_its_entries_are_deleted_too(
    #[case] count: u8,
    #[case] line: Option<&str>,
) {
    let mut summary = (0..count).fold(stored(), |summary, hour| with_entry(summary, 1, 8 + hour, 9 + hour));
    summary.booking.status = oh3_core::BookingStatus::Cancelled;
    let mut harness = edit_sheet(&summary);

    click_button(&mut harness, "Löschen");

    for text in [
        "Auch der Termin der Buchung wird gelöscht.",
        "Auch die 3 Termine der Buchung werden gelöscht.",
    ] {
        assert_eq!(has(&harness, text), line == Some(text), "{text}");
    }
    assert!(
        harness.query_by_label_contains("aus dem Kalender").is_none(),
        "the line of an active booking"
    );
}

#[test]
fn the_cancelled_booking_question_is_english_in_english() {
    let mut summary = with_entry(with_entry(stored(), 1, 8, 9), 1, 10, 11);
    summary.booking.status = oh3_core::BookingStatus::Cancelled;
    let shown = summary.clone();
    let mut harness = sheet_of("en", vec![summary], move |dialogs, directory| {
        dialogs.open_edit_booking(&shown, TODAY, directory);
    });

    click_button(&mut harness, "Delete");

    harness.get_by_label("Its 2 entries will be deleted too.");
}

#[test]
fn the_cancelled_booking_question_for_one_entry_is_english_too() {
    let mut summary = with_entry(stored(), 1, 8, 9);
    summary.booking.status = oh3_core::BookingStatus::Cancelled;
    let shown = summary.clone();
    let mut harness = sheet_of("en", vec![summary], move |dialogs, directory| {
        dialogs.open_edit_booking(&shown, TODAY, directory);
    });

    click_button(&mut harness, "Delete");

    harness.get_by_label("Its 1 entry will be deleted too.");
}

#[test]
fn confirming_archives_the_booking_at_the_time_of_now_and_closes_the_sheet() {
    let mut harness = edit_sheet(&stored());
    click_button(&mut harness, "Löschen");

    confirm(&mut harness);

    let [StoreCommand::ArchiveBooking(id, at)] = sent(&harness) else {
        panic!("{:?}", sent(&harness));
    };
    assert_eq!(*id, stored().booking.id);
    assert_eq!(*at, crate::dialogs::tests::NOW.parse().unwrap());
    assert!(!is_open(&harness), "the sheet stays open");
    assert!(!has(&harness, "Buchung löschen?"), "the dialog stays open");
}

#[test]
fn cancelling_the_dialog_leaves_the_sheet_open_and_sends_nothing() {
    let mut harness = edit_sheet(&stored());
    click_button(&mut harness, "Löschen");

    harness
        .query_all_by_role_and_label(Role::Button, "Abbrechen")
        .last()
        .expect("no Cancel")
        .click();
    harness.run();

    assert!(is_open(&harness) && !has(&harness, "Buchung löschen?"));
    assert_eq!(sent(&harness), []);
}

#[test]
fn a_deleted_customer_of_the_booking_is_named_as_the_app_names_them() {
    let mut summary = stored();
    summary.booking.customer = customer_id(2);
    summary.booking.status = oh3_core::BookingStatus::Cancelled;
    let mut harness = edit_sheet(&summary);

    click_button(&mut harness, "Löschen");

    harness.get_by_label("Die Buchung von Dora Gone (gelöscht) am Sonntag, 20. Dezember 2026 wird gelöscht.");
}
