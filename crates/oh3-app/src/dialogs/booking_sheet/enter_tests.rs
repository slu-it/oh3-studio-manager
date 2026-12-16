//! When Enter saves the booking sheet and when it does not.

use rstest::rstest;

use super::flow_tests::*;
use super::tests::*;
use crate::store::StoreCommand;
use crate::test_support::{click_button, press};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

#[test]
fn enter_while_the_delete_dialog_is_open_does_not_save_the_sheet() {
    let stored = titled(7, 1, "Shooting", "");
    let mut harness = edit_sheet(&stored, Vec::new());
    type_into(&mut harness, "Titel", " neu");
    click_button(&mut harness, "Löschen");
    text_field(&harness, "Titel").focus();
    harness.run();

    press(&mut harness, egui::Key::Enter);

    assert_eq!(sent(&harness), []);
    assert!(is_open(&harness));
}

#[rstest]
#[case::title("Titel")]
#[case::customer_name("Name")]
#[case::phone("Telefon")]
#[case::email("E-Mail")]
#[case::people("Personen")]
fn enter_in_a_single_line_field_saves_a_valid_sheet(#[case] field: &str) {
    let mut harness = new_sheet("de", new_draft());
    text_field(&harness, field).focus();
    harness.run();

    press(&mut harness, egui::Key::Enter);

    assert_eq!(sent(&harness), [StoreCommand::AddBooking(checked(&new_draft()))]);
    assert!(!is_open(&harness));
}

#[test]
fn enter_in_the_note_adds_a_line_and_does_not_save() {
    let mut harness = new_sheet("de", new_draft());
    let note = harness.get_by_role_and_label(Role::MultilineTextInput, "Notiz");
    note.focus();
    note.type_text("eins");
    harness.run();

    press(&mut harness, egui::Key::Enter);
    harness
        .get_by_role_and_label(Role::MultilineTextInput, "Notiz")
        .type_text("zwei");
    harness.run();

    assert_eq!(sent(&harness), []);
    assert!(is_open(&harness));
    let note = harness.get_by_role_and_label(Role::MultilineTextInput, "Notiz");
    assert_eq!(note.value().as_deref(), Some("eins\nzwei"));
}

#[test]
fn enter_on_the_focused_date_button_does_not_save() {
    let mut harness = new_sheet("de", new_draft());
    harness
        .get_by_role_and_label(Role::Button, "Datum, Montag, 14. Dezember 2026")
        .focus();
    harness.run();

    press(&mut harness, egui::Key::Enter);

    assert_eq!(sent(&harness), []);
    assert!(is_open(&harness));
}

#[test]
fn enter_on_a_focused_dropdown_does_not_save() {
    let mut harness = new_sheet("de", new_draft());
    harness.get_by_role_and_label(Role::ComboBox, "Terminart").focus();
    harness.run();

    press(&mut harness, egui::Key::Enter);

    assert_eq!(sent(&harness), []);
    assert!(is_open(&harness));
}

#[test]
fn enter_with_an_invalid_sheet_does_not_save() {
    let mut harness = new_sheet("de", new_draft());
    type_into(&mut harness, "Telefon", "abc");

    press(&mut harness, egui::Key::Enter);

    assert_eq!(sent(&harness), []);
    assert!(is_open(&harness));
}

#[test]
fn the_frame_the_sheet_opens_in_ignores_enter() {
    // The Enter that pressed the button opening the sheet is still in that frame; nothing has the focus yet.
    let mut harness = sheet_in("de", egui::vec2(800.0, 1400.0), |_| {}, Vec::new());
    harness.key_press(egui::Key::Enter);
    harness.state_mut().dialogs.open_new_booking(new_draft());

    harness.run();

    assert!(is_open(&harness), "closed by the Enter that opened it");
    assert_eq!(sent(&harness), []);
}

#[rstest]
#[case::start_dropdown(Role::ComboBox, "Beginn")]
#[case::date_picker(Role::Button, "Datum, Montag, 14. Dezember 2026")]
fn enter_while_a_dropdown_or_the_month_picker_is_open_does_not_save(#[case] role: Role, #[case] label: &str) {
    let mut harness = new_sheet("de", new_draft());
    // A click leaves no widget focused, which alone would let Enter save.
    point_at(&mut harness, role, label);

    press(&mut harness, egui::Key::Enter);

    assert_eq!(sent(&harness), []);
    assert!(is_open(&harness));
}

#[test]
fn a_held_enter_does_not_save_the_booking_sheet() {
    let mut harness = new_sheet("de", new_draft());
    let note = harness.get_by_role_and_label(Role::MultilineTextInput, "Notiz");
    note.focus();
    harness.run();
    // The press in the note adds a line and saves nothing; the key stays down.
    harness.event(egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
    text_field(&harness, "Titel").focus();
    harness.run();

    harness.event(egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();

    assert_eq!(sent(&harness), []);
    assert!(is_open(&harness));
}
