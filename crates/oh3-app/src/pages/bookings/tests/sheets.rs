//! The page opens the booking sheet and the delete dialog: the New button, Cmd/Ctrl+N, the pencil and the bin.

use super::*;
use oh3_ui::store::{SaveId, SavedId};
use oh3_ui::test_support::heading;

const NEW_SHEET: &str = "Neue Buchung";
const EDIT_SHEET: &str = "Buchung bearbeiten";

/// The label of the booking-sheet's title, which says that it is open (the page's own header says "Neue Buchung" on
/// a button, so the sheet's title is looked up as a label).
fn sheet_title(harness: &Harness<'static, OH3App>) -> Option<&'static str> {
    [NEW_SHEET, EDIT_SHEET]
        .into_iter()
        .find(|title| harness.query_by_role_and_label(Role::Label, title).is_some())
}

#[test]
fn nothing_is_open_when_the_page_opens() {
    let (harness, _worker) = page();

    assert_eq!(sheet_title(&harness), None);
}

#[test]
fn the_new_button_opens_a_sheet_for_a_new_booking_dated_today() {
    let (mut harness, _worker) = page();

    click(&mut harness, "Neue Buchung");

    assert_eq!(sheet_title(&harness), Some(NEW_SHEET));
    harness.get_by_role_and_label(Role::Button, "Datum, Mittwoch, 16. Dezember 2026");
}

#[test]
fn cmd_or_ctrl_n_opens_a_sheet_for_a_new_booking_unless_one_is_open_already() {
    let (mut harness, _worker) = page();

    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::N);
    harness.run();
    assert_eq!(sheet_title(&harness), Some(NEW_SHEET));

    // The sheet is open: the key belongs to it, and no second sheet replaces what was typed.
    let field = harness.get_by_role_and_label(Role::TextInput, "Titel");
    field.focus();
    field.type_text("abc");
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::N);
    harness.run();
    assert_eq!(
        harness
            .get_by_role_and_label(Role::TextInput, "Titel")
            .value()
            .as_deref(),
        Some("abc")
    );
}

#[test]
fn a_rows_pencil_opens_the_sheet_of_that_booking() {
    let (mut harness, _worker) = page();

    click(
        &mut harness,
        "Buchung von Anna Weber am Mittwoch, 16. Dezember 2026 bearbeiten",
    );

    assert_eq!(sheet_title(&harness), Some(EDIT_SHEET));
    assert_eq!(
        harness
            .get_by_role_and_label(Role::TextInput, "Titel")
            .value()
            .as_deref(),
        Some("Hochzeit")
    );
    harness.get_by_role_and_label(Role::Button, "Datum, Mittwoch, 16. Dezember 2026");
}

#[test]
fn the_bin_asks_which_booking_with_its_entries_and_confirming_archives_it() {
    let (mut harness, worker) = page();

    click(
        &mut harness,
        "Buchung von Anna Weber am Mittwoch, 16. Dezember 2026 löschen",
    );

    harness.get_by_label("Die Buchung von Anna Weber am Mittwoch, 16. Dezember 2026 wird gelöscht.");
    harness.get_by_label("2 Einträge verschwinden aus dem Kalender.");
    assert!(worker.commands().is_empty(), "deleted without asking");
    harness
        .get_all_by_role_and_label(Role::Button, "Löschen")
        .last()
        .expect("no dialog")
        .click();
    harness.run();
    let commands = worker.commands();
    assert!(
        matches!(commands.as_slice(), [oh3_ui::store::StoreCommand::ArchiveBooking(id, _)] if *id == bookings()[0].booking.id),
        "{commands:?}"
    );
}

#[test]
fn a_booking_saved_while_the_worker_ends_unlocks_the_sheet_with_the_failure() {
    let (mut harness, worker) = page();
    click(&mut harness, "Neue Buchung");
    click(&mut harness, "Kunde, Kunde wählen");
    click(&mut harness, "Anna Weber");
    click(&mut harness, "Speichern");
    assert!(
        harness.state_mut().dialogs_mut().pending_saves().next().is_some(),
        "setup: the save waits"
    );

    drop(worker);
    harness.step();
    harness.run();

    assert!(
        harness.state_mut().dialogs_mut().pending_saves().next().is_none(),
        "still waiting"
    );
    harness.get_by_label("Die Buchung konnte nicht gespeichert werden.");
    harness.get_by_label("the storage worker is not running");
}

/// The booking the worker names in its answers to a save.
const NEW: oh3_core::BookingId = oh3_core::BookingId(uuid::Uuid::from_u128(20));

fn saved_booking() -> StoreEvent {
    StoreEvent::Saved(SaveId(1), Ok(SavedId::Booking(NEW)))
}

/// Opens the sheet for a new booking by the button or the key, picks Anna and saves: attempt 1 waits.
fn save_new_booking(harness: &mut Harness<'static, OH3App>, by_key: bool) {
    if by_key {
        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::N);
        harness.run();
    } else {
        click(harness, "Neue Buchung");
    }
    click(harness, "Kunde, Kunde wählen");
    click(harness, "Anna Weber");
    click(harness, "Speichern");
    assert!(
        harness.state_mut().dialogs_mut().pending_saves().next().is_some(),
        "setup: the save waits"
    );
}

fn bookings_row_selected(harness: &Harness<'static, OH3App>) -> bool {
    let row = crate::test_support::sidebar_button(harness, "Buchungen");
    row.accesskit_node().toggled() == Some(Toggled::True)
}

#[rstest::rstest]
#[case::by_the_button(false)]
#[case::by_the_key(true)]
fn a_new_booking_saved_opens_its_page_with_the_bookings_as_the_way_back(#[case] by_key: bool) {
    let (mut harness, worker) = page();
    save_new_booking(&mut harness, by_key);

    worker.emit(saved_booking());
    harness.run();

    assert_eq!(
        harness.state().navigation().page(),
        oh3_core::Page::Booking(NEW),
        "{}",
        heading(&harness)
    );
    // The booking has no title: its page is named for its customer.
    assert_eq!(heading(&harness), "Anna Weber");
    assert!(!harness.state_mut().dialogs_mut().is_open(), "a sheet is open");
    assert!(bookings_row_selected(&harness), "Buchungen is not selected");
    click(&mut harness, "Zurück zu Buchungen");
    assert_eq!(heading(&harness), "Buchungen");
    assert!(bookings_row_selected(&harness));
}

#[test]
fn a_booking_edited_stays_on_the_bookings_page_also_after_a_new_sheet_was_left() {
    let (mut harness, worker) = page();
    click(&mut harness, "Neue Buchung");
    click(&mut harness, "Abbrechen");
    assert_eq!(sheet_title(&harness), None, "setup");
    click(
        &mut harness,
        "Buchung von Anna Weber am Mittwoch, 16. Dezember 2026 bearbeiten",
    );
    let field = harness.get_by_role_and_label(Role::TextInput, "Titel");
    field.focus();
    field.type_text(" neu");
    harness.run();
    click(&mut harness, "Speichern");
    assert!(
        harness.state_mut().dialogs_mut().pending_saves().next().is_some(),
        "setup: the save waits"
    );

    // The worker answers an edit with the id of the booking edited.
    let edited = bookings()[0].booking.id;
    worker.emit(StoreEvent::Saved(SaveId(1), Ok(SavedId::Booking(edited))));
    harness.run();

    assert_eq!(harness.state().navigation().page(), oh3_core::Page::Bookings);
    assert_eq!(sheet_title(&harness), None);
}
