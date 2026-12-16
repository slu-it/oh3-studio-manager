//! The page opens the booking sheet and the delete dialog: the New button, Cmd/Ctrl+N, a click on a row, the pencil and
//! the bin.

use super::*;
use rstest::rstest;

const NEW_SHEET: &str = "Neue Buchung";
const EDIT_SHEET: &str = "Buchung bearbeiten";
const HOCHZEIT_ROW: &str = HOCHZEIT;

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

#[rstest]
#[case::row(HOCHZEIT_ROW)]
#[case::pencil("Buchung von Anna Weber am Mittwoch, 16. Dezember 2026 bearbeiten")]
fn a_row_and_its_pencil_open_the_sheet_of_that_booking(#[case] button: &str) {
    let (mut harness, _worker) = page();

    click(&mut harness, button);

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
    harness.get_by_label("2 Termine verschwinden aus dem Kalender.");
    assert!(worker.commands().is_empty(), "deleted without asking");
    harness
        .get_all_by_role_and_label(Role::Button, "Löschen")
        .last()
        .expect("no dialog")
        .click();
    harness.run();
    let commands = worker.commands();
    assert!(
        matches!(commands.as_slice(), [crate::store::StoreCommand::ArchiveBooking(id, _)] if *id == bookings()[0].booking.id),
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
