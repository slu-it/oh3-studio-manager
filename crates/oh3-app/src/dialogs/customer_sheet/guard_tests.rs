//! More view tests of the customer sheet: hostile input, layout in odd windows, and the guards of Enter and the lock.

use super::tests::{
    TALL, anna, answer, disabled, edit_sheet, field, has, is_open, new_sheet, refused, sent, sheet_of, type_into,
};
use super::*;
use crate::dialogs::Dialogs;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use oh3_ui::store::{SaveId, StoreCommand};
use oh3_ui::test_support::{click_button, customer, focused_name, opacity_of, press};

#[test]
fn a_name_of_a_hundred_wide_characters_stays_inside_the_sheet_and_in_the_warning_line() {
    let long = "W".repeat(100);
    let existing = customer(2, &long, "", "0170 5");
    let mut harness = sheet_of("de", TALL, vec![existing], Dialogs::open_new_customer);

    type_into(&mut harness, "Name", &long);

    let name = harness.get_by_role_and_label(Role::TextInput, "Name").rect();
    let save = harness.get_by_role_and_label(Role::Button, "Speichern").rect();
    assert!(
        name.width() <= 440.0 + 0.5 && save.right() <= 620.5,
        "{name:?} {save:?}"
    );
    assert!(has(&harness, "Ähnliche Kunden:"), "the long name is similar to itself");
    let line = harness
        .query_all_by_label_contains("WWWW")
        .map(|node| node.rect())
        .next_back();
    assert!(
        line.is_some_and(|rect| rect.right() <= 620.5),
        "{line:?} sticks out of the sheet"
    );
}

#[test]
fn a_right_to_left_override_in_a_stored_name_opens_and_saves_unchanged_without_a_command() {
    let hostile = customer(1, "\u{202E}Anna", "", "");
    let mut harness = sheet_of("de", TALL, vec![hostile.clone()], |d| d.open_edit_customer(&hostile));
    assert_eq!(field(&harness, "Name").value().as_deref(), Some("\u{202E}Anna"));

    click_button(&mut harness, "Speichern");

    assert_eq!((sent(&harness).len(), is_open(&harness)), (0, false));
}

#[test]
fn among_five_thousand_customers_the_checks_still_find_the_one_with_the_same_email() {
    let crowd: Vec<Customer> = (1..=5000u128)
        .map(|n| customer(n, &format!("Kunde {n}"), &format!("kunde{n}@example.com"), ""))
        .collect();
    let mut harness = sheet_of("de", TALL, crowd, Dialogs::open_new_customer);
    type_into(&mut harness, "Name", "Neu");

    type_into(&mut harness, "E-Mail", "KUNDE4999@example.com");

    harness.get_by_role_and_label(Role::Label, "Diese E-Mail-Adresse hat schon Kunde 4999");
}

#[test]
fn undo_in_one_customer_sheet_does_not_bring_back_text_of_an_earlier_one() {
    let berta = customer(2, "Berta Klein", "", "");
    let mut harness = sheet_of("de", TALL, vec![anna(), berta.clone()], |d| {
        d.open_edit_customer(&anna());
    });
    type_into(&mut harness, "Name", " typed");
    click_button(&mut harness, "Abbrechen");
    harness.state_mut().dialogs.open_edit_customer(&berta);
    harness.run();
    assert_eq!(field(&harness, "Name").value().as_deref(), Some("Berta Klein"), "setup");

    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run();

    assert_eq!(field(&harness, "Name").value().as_deref(), Some("Berta Klein"));
}

#[test]
fn undo_in_a_new_customers_sheet_does_not_bring_back_text_of_an_earlier_new_one() {
    let mut harness = new_sheet("de", Vec::new());
    type_into(&mut harness, "Name", "Bert");
    click_button(&mut harness, "Abbrechen");
    harness.state_mut().dialogs.open_new_customer();
    harness.run();
    field(&harness, "Name").focus();
    harness.run();

    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run();

    assert_eq!(field(&harness, "Name").value().as_deref(), Some(""));
}

#[test]
fn a_fast_save_does_not_dim_the_sheet_and_a_slow_one_does() {
    let mut harness = sheet_of("de", TALL, Vec::new(), Dialogs::open_new_customer);
    type_into(&mut harness, "Name", "Anna");
    let before = (opacity_of(&harness, "Anna"), opacity_of(&harness, "Speichern"));

    harness.get_by_role_and_label(Role::Button, "Speichern").click();
    harness.step();
    harness.step();
    assert!(disabled(&harness, "Speichern"), "setup: saving");

    assert_eq!(
        (opacity_of(&harness, "Anna"), opacity_of(&harness, "Speichern")),
        before
    );
    harness.step();
    assert!(opacity_of(&harness, "Anna") < before.0);
    assert!(opacity_of(&harness, "Speichern") < before.1);
}

#[test]
fn enter_while_the_delete_dialog_is_open_does_not_save_the_sheet() {
    let mut harness = edit_sheet(Vec::new());
    type_into(&mut harness, "Name", " neu");
    click_button(&mut harness, "Löschen");
    field(&harness, "Name").focus();
    harness.run();

    press(&mut harness, egui::Key::Enter);

    assert_eq!(
        sent(&harness)
            .iter()
            .filter(|c| matches!(c, StoreCommand::SaveCustomer { .. }))
            .count(),
        0
    );
    assert!(is_open(&harness));
}

#[test]
fn enter_while_a_save_waits_does_not_send_a_second_one() {
    let mut harness = new_sheet("de", Vec::new());
    type_into(&mut harness, "Name", "Bert");
    press(&mut harness, egui::Key::Enter);
    assert_eq!(sent(&harness).len(), 1, "setup: the first save");
    field(&harness, "Name").focus();
    harness.run();

    press(&mut harness, egui::Key::Enter);

    assert_eq!(sent(&harness).len(), 1);
}

#[test]
fn the_frame_a_failure_arrives_in_ignores_enter() {
    let mut harness = new_sheet("de", Vec::new());
    type_into(&mut harness, "Name", "Bert");
    press(&mut harness, egui::Key::Enter);
    assert_eq!(sent(&harness).len(), 1, "setup: the first save");
    field(&harness, "Name").focus();
    harness.run();
    harness.state_mut().dialogs.saved(SaveId(1), Err(refused()));

    press(&mut harness, egui::Key::Enter);

    assert_eq!(sent(&harness).len(), 1, "saved again by the Enter of that frame");
    assert!(has(&harness, "Der Kunde konnte nicht gespeichert werden."));
}

#[test]
fn enter_saves_the_text_typed_in_the_same_frame() {
    let mut harness = new_sheet("de", Vec::new());
    field(&harness, "Name").focus();
    harness.run();

    // A slow frame holds both (`Harness::event` would give each a frame of its own).
    harness.input_mut().events.extend([
        egui::Event::Text("Bert".to_owned()),
        egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        },
    ]);
    harness.run();

    assert!(
        matches!(sent(&harness), [StoreCommand::SaveCustomer { customer, .. }] if customer.name() == "Bert"),
        "{:?}",
        sent(&harness)
    );
}

#[test]
fn the_enter_of_the_frame_the_sheet_opens_in_shows_no_error() {
    // The Enter that pressed "New customer" is still in that frame; nothing has the focus yet.
    let mut harness = sheet_of("de", TALL, Vec::new(), |_| {});
    harness.key_press(egui::Key::Enter);
    harness.state_mut().dialogs.open_new_customer();

    harness.run();

    assert!(is_open(&harness), "setup");
    assert!(!has(&harness, "Bitte einen Namen eingeben"), "tried to save");
}

#[test]
fn enter_while_a_popup_is_open_and_nothing_is_focused_sends_nothing() {
    let mut harness = new_sheet("de", Vec::new());
    type_into(&mut harness, "Name", "Bert");
    harness.ctx.memory_mut(egui::Memory::stop_text_input);
    harness.run();
    assert_eq!(focused_name(&harness), None, "setup: nothing focused");
    egui::Popup::open_id(&harness.ctx, Id::unique("a popup"));

    press(&mut harness, egui::Key::Enter);
    assert_eq!(sent(&harness), []);

    press(&mut harness, egui::Key::Enter);
    assert_eq!(sent(&harness).len(), 1, "without the popup Enter saves");
}

#[test]
fn after_a_failure_the_focus_is_back_in_the_field_clicked_just_before_enter() {
    let mut harness = new_sheet("de", Vec::new());
    type_into(&mut harness, "Name", "Bert");
    let phone = field(&harness, "Telefon").rect().center();
    harness.hover_at(phone);
    harness.run();
    let button = |pressed| egui::Event::PointerButton {
        pos: phone,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };

    // The frame of the press still starts with the focus in the name; the next one has the Enter.
    harness.event(button(true));
    harness.step();
    harness.key_press(egui::Key::Enter);
    harness.step();
    harness.event(button(false));
    harness.run();
    assert_eq!(sent(&harness).len(), 1, "setup: saving");
    answer(&mut harness, Err(refused()));

    assert_eq!(focused_name(&harness).as_deref(), Some("Telefon"));
}
