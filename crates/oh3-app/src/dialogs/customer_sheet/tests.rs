//! View tests of the customer sheet: what it shows, its errors and warnings, and what Save, Delete, Enter and Escape do,
//! on a bare [`Dialogs`] (the harness is in `dialogs/tests.rs`).

use rstest::rstest;

use super::super::Dialogs;
use super::super::tests::{Fixture, harness_with};
use super::*;
use crate::app::directory::Directory;
use crate::store::{Failure, FailureKind, SaveId, SavedId, StoreCommand};
use crate::test_support::{click_button, customer, customer_id, focused_name, press, save_is_disabled};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};

pub(super) fn anna() -> Customer {
    customer(1, "Anna Weber", "anna@example.com", "0170 111")
}

/// The sheet opened by `open` in a window of `size`, the app having confirmed `customers`.
fn sheet_of(
    locale: &str,
    size: egui::Vec2,
    customers: Vec<Customer>,
    open: impl FnOnce(&mut Dialogs),
) -> Harness<'static, Fixture> {
    harness_with(locale, size, open, |fixture| {
        fixture.directory = Directory::of_customers(customers);
    })
}

const TALL: egui::Vec2 = egui::vec2(800.0, 1400.0);

fn new_sheet(locale: &str, customers: Vec<Customer>) -> Harness<'static, Fixture> {
    sheet_of(locale, TALL, customers, Dialogs::open_new_customer)
}

/// The sheet editing Anna, with Anna among the confirmed customers and `others` besides.
fn edit_sheet(others: Vec<Customer>) -> Harness<'static, Fixture> {
    let mut customers = vec![anna()];
    customers.extend(others);
    sheet_of("de", TALL, customers, |dialogs| dialogs.open_edit_customer(&anna()))
}

fn field<'h>(harness: &'h Harness<'static, Fixture>, label: &'h str) -> egui_kittest::Node<'h> {
    let role = if label == "Notizen" || label == "Notes" {
        Role::MultilineTextInput
    } else {
        Role::TextInput
    };
    harness.get_by_role_and_label(role, label)
}

fn type_into(harness: &mut Harness<'static, Fixture>, label: &str, text: &str) {
    let field = field(harness, label);
    field.focus();
    field.type_text(text);
    harness.run_steps(12);
}

/// Replaces the text of the field `label` with `text`.
fn replace_in(harness: &mut Harness<'static, Fixture>, label: &str, text: &str) {
    field(harness, label).focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    harness.key_press(egui::Key::Delete);
    harness.run();
    if !text.is_empty() {
        type_into(harness, label, text);
    }
}

fn has(harness: &Harness<'static, Fixture>, text: &str) -> bool {
    harness.query_by_label(text).is_some()
}

fn is_open(harness: &Harness<'static, Fixture>) -> bool {
    has(harness, "Neuer Kunde") || has(harness, "Kunde bearbeiten")
}

fn sent<'h>(harness: &'h Harness<'static, Fixture>) -> &'h [StoreCommand] {
    &harness.state().sent
}

fn details(name: &str, email: &str, phone: &str) -> CustomerDetails {
    customer(0, name, email, phone).details
}

fn disabled(harness: &Harness<'static, Fixture>, label: &str) -> bool {
    harness
        .get_by_role_and_label(Role::Button, label)
        .accesskit_node()
        .is_disabled()
}

#[rstest]
#[case::german("de", "Neuer Kunde", ["Name", "E-Mail", "Telefon", "Notizen"])]
#[case::english("en", "New customer", ["Name", "Email", "Phone", "Notes"])]
fn a_new_sheet_has_its_title_and_four_fields_and_the_name_has_the_focus(
    #[case] locale: &str,
    #[case] title: &str,
    #[case] labels: [&str; 4],
) {
    let harness = new_sheet(locale, Vec::new());

    assert!(has(&harness, title), "title");
    for label in labels {
        field(&harness, label);
    }
    assert_eq!(focused_name(&harness).as_deref(), Some(labels[0]));
}

#[test]
fn the_edit_sheet_holds_the_stored_text_and_has_delete_on_the_left_of_cancel() {
    let harness = edit_sheet(Vec::new());

    assert!(has(&harness, "Kunde bearbeiten"));
    let values: Vec<Option<String>> = ["Name", "E-Mail", "Telefon"]
        .iter()
        .map(|l| field(&harness, l).value())
        .collect();
    assert_eq!(
        values,
        [
            Some("Anna Weber".to_owned()),
            Some("anna@example.com".to_owned()),
            Some("0170 111".to_owned())
        ]
    );
    let delete = harness.get_by_role_and_label(Role::Button, "Löschen").rect();
    let cancel = harness.get_by_role_and_label(Role::Button, "Abbrechen").rect();
    assert!(delete.right() < cancel.left(), "Delete {delete:?}, Cancel {cancel:?}");
    assert!(
        new_sheet("de", Vec::new())
            .query_by_role_and_label(Role::Button, "Löschen")
            .is_none(),
        "no Delete when new"
    );
}

#[test]
fn the_english_edit_sheet_is_titled_edit_customer() {
    let harness = sheet_of("en", TALL, vec![anna()], |d| d.open_edit_customer(&anna()));

    assert!(has(&harness, "Edit customer"));
}

#[rstest]
#[case::name("Name", &"x".repeat(101), "Höchstens 100 Zeichen")]
#[case::email("E-Mail", "nope", "Bitte eine E-Mail-Adresse wie name@beispiel.de eingeben")]
#[case::phone("Telefon", "abc", "Nur Ziffern, Leerzeichen und + - / ( )")]
#[case::notes("Notizen", &"x".repeat(2001), "Höchstens 2000 Zeichen")]
fn an_error_shows_under_its_field_once_edited_and_disables_save(
    #[case] label: &str,
    #[case] text: &str,
    #[case] error: &str,
) {
    let mut harness = new_sheet("de", Vec::new());
    type_into(&mut harness, "Name", "Anna");
    assert!(!has(&harness, error), "error before any edit");

    type_into(&mut harness, label, text);

    harness.get_by_role_and_label(Role::Label, error);
    assert!(save_is_disabled(&harness));
}

#[test]
fn an_emptied_name_shows_its_error_and_an_untouched_one_does_not() {
    let mut harness = new_sheet("de", Vec::new());
    assert!(!has(&harness, "Bitte einen Namen eingeben"), "untouched");
    assert!(save_is_disabled(&harness), "setup: no name, no save");

    type_into(&mut harness, "Name", "A");
    replace_in(&mut harness, "Name", "");

    assert!(has(&harness, "Bitte einen Namen eingeben"));
}

#[test]
fn enter_on_an_invalid_sheet_shows_every_error_and_sends_nothing() {
    let mut harness = new_sheet("de", Vec::new());
    assert!(!has(&harness, "Bitte einen Namen eingeben"), "setup: no error before");

    press(&mut harness, egui::Key::Enter);

    assert!(has(&harness, "Bitte einen Namen eingeben"));
    assert_eq!(sent(&harness), []);
}

#[rstest]
#[case::german("de", "Diese E-Mail-Adresse hat schon Anna Weber")]
#[case::english("en", "Anna Weber already has this email address")]
fn an_email_another_customer_has_is_an_error_naming_them_and_disables_save(#[case] locale: &str, #[case] error: &str) {
    let mut harness = new_sheet(locale, vec![anna()]);
    type_into(&mut harness, "Name", "Bert");

    type_into(
        &mut harness,
        if locale == "de" { "E-Mail" } else { "Email" },
        "ANNA@example.com",
    );

    harness.get_by_role_and_label(Role::Label, error);
    let save = if locale == "de" { "Speichern" } else { "Save" };
    assert!(disabled(&harness, save));
}

#[test]
fn the_customer_being_edited_may_keep_her_email() {
    let mut harness = edit_sheet(Vec::new());

    type_into(&mut harness, "Telefon", "9");

    assert!(!has(&harness, "Diese E-Mail-Adresse hat schon Anna Weber"));
    assert!(!save_is_disabled(&harness));
}

#[test]
fn similar_customers_show_in_a_warning_with_name_and_phone_and_save_still_works() {
    let mut harness = new_sheet("de", vec![anna(), customer(2, "Bert", "", "")]);

    type_into(&mut harness, "Name", "anna weber");

    assert!(has(&harness, "Ähnliche Kunden:"));
    assert!(has(&harness, "Anna Weber, 0170 111"));
    assert!(!has(&harness, "Bert"), "Bert is not similar");
    assert!(!save_is_disabled(&harness));
}

#[test]
fn a_customer_without_a_phone_is_listed_by_name_alone_and_the_box_is_english_with_locale_en() {
    let mut harness = new_sheet("en", vec![customer(2, "Bert", "", "")]);

    type_into(&mut harness, "Name", "bert");

    assert!(has(&harness, "Similar customers:"));
    assert!(has(&harness, "Bert"));
}

#[test]
fn at_most_three_similar_customers_are_listed_and_the_rest_is_counted() {
    let others: Vec<Customer> = (2..=6).map(|n| customer(n, "Anna", "", "")).collect();
    let mut harness = new_sheet("de", others);

    type_into(&mut harness, "Name", "Anna");

    assert!(has(&harness, "+2 weitere"));
}

#[test]
fn an_edit_warns_about_similar_customers_only_when_the_name_or_phone_changed() {
    let mut harness = edit_sheet(vec![customer(2, "Anna Weber", "", "")]);
    type_into(&mut harness, "Notizen", "x");
    assert!(!has(&harness, "Ähnliche Kunden:"), "notes changed: no box");

    type_into(&mut harness, "Telefon", "9");

    assert!(has(&harness, "Ähnliche Kunden:"));
}

#[test]
fn saving_a_new_customer_sends_the_checked_data_and_keeps_the_sheet_open_and_locked() {
    let mut harness = new_sheet("de", Vec::new());
    type_into(&mut harness, "Name", "  Bert  ");
    type_into(&mut harness, "Telefon", "0170 5");

    click_button(&mut harness, "Speichern");

    assert_eq!(
        sent(&harness),
        [StoreCommand::SaveCustomer {
            save: SaveId(1),
            editing: None,
            customer: Box::new(details("Bert", "", "0170 5")),
        }]
    );
    assert!(is_open(&harness), "closed before the answer");
    assert_eq!(
        field(&harness, "Name").value().as_deref(),
        Some("  Bert  "),
        "the text stays"
    );
    assert!(disabled(&harness, "Speichern") && disabled(&harness, "Abbrechen"));
}

#[test]
fn saving_an_edit_sends_the_customers_id_and_an_edit_without_a_change_sends_nothing() {
    let mut harness = edit_sheet(Vec::new());
    click_button(&mut harness, "Speichern");
    assert_eq!(
        (sent(&harness).len(), is_open(&harness)),
        (0, false),
        "no change: closed, no command"
    );

    let mut harness = edit_sheet(Vec::new());
    type_into(&mut harness, "Telefon", "9");
    click_button(&mut harness, "Speichern");

    assert_eq!(
        sent(&harness),
        [StoreCommand::SaveCustomer {
            save: SaveId(1),
            editing: Some(customer_id(1)),
            customer: Box::new(details("Anna Weber", "anna@example.com", "0170 1119")),
        }]
    );
}

fn refused() -> Failure {
    Failure::new(FailureKind::Save, "database is locked")
}

/// A new sheet with a name typed and Save pressed: it waits for the answer to attempt 1.
fn saving() -> Harness<'static, Fixture> {
    let mut harness = new_sheet("de", Vec::new());
    type_into(&mut harness, "Name", "Bert");
    click_button(&mut harness, "Speichern");
    harness
}

fn answer(harness: &mut Harness<'static, Fixture>, result: Result<SavedId, Failure>) {
    harness.state_mut().dialogs.saved(SaveId(1), result);
    harness.run();
}

#[test]
fn the_answer_closes_the_sheet_and_a_failure_shows_below_the_kept_text_and_unlocks_it() {
    let mut harness = saving();
    answer(&mut harness, Err(refused()));

    assert!(has(&harness, "Der Kunde konnte nicht gespeichert werden."));
    assert!(has(&harness, "database is locked"));
    assert_eq!(field(&harness, "Name").value().as_deref(), Some("Bert"));
    assert!(!disabled(&harness, "Speichern"), "locked after the failure");

    click_button(&mut harness, "Speichern");
    assert_eq!(sent(&harness).len(), 2, "the retry is a second attempt");
    harness
        .state_mut()
        .dialogs
        .saved(SaveId(2), Ok(SavedId::Customer(customer_id(9))));
    harness.run();
    assert!(!is_open(&harness));
}

#[test]
fn a_failed_save_is_in_english_with_locale_en() {
    let mut harness = new_sheet("en", Vec::new());
    type_into(&mut harness, "Name", "Bert");
    click_button(&mut harness, "Save");

    answer(&mut harness, Err(refused()));

    assert!(has(&harness, "The customer could not be saved."));
}

#[test]
fn enter_in_a_line_field_saves_and_enter_in_the_notes_does_not() {
    let mut harness = new_sheet("de", Vec::new());
    type_into(&mut harness, "Name", "Bert");
    field(&harness, "Notizen").focus();
    harness.run();
    press(&mut harness, egui::Key::Enter);
    assert_eq!(sent(&harness), [], "Enter in the notes");

    field(&harness, "Telefon").focus();
    harness.run();
    press(&mut harness, egui::Key::Enter);

    assert_eq!(sent(&harness).len(), 1, "Enter in the phone field");
}

#[test]
fn escape_closes_the_sheet_unless_a_save_waits() {
    let mut harness = new_sheet("de", Vec::new());
    press(&mut harness, egui::Key::Escape);
    assert!(!is_open(&harness), "Escape closes");

    let mut harness = saving();
    press(&mut harness, egui::Key::Escape);
    assert!(is_open(&harness), "Escape while saving");
}

#[test]
fn delete_asks_to_confirm_and_a_confirmed_archive_closes_the_sheet() {
    let mut harness = edit_sheet(Vec::new());

    click_button(&mut harness, "Löschen");

    assert!(has(&harness, "Kunde löschen?"), "the dialog");
    assert!(is_open(&harness), "the sheet stays under it");
    assert_eq!(harness.state().checked.len(), 1, "the worker is asked");
    harness.state_mut().upcoming = Some((
        customer_id(1),
        oh3_storage::Upcoming {
            bookings: 0,
            entries: 0,
        },
    ));
    harness.run();
    harness
        .query_all_by_role_and_label(Role::Button, "Löschen")
        .nth(1)
        .unwrap()
        .click();
    harness.run();
    assert!(
        matches!(sent(&harness), [StoreCommand::ArchiveCustomer(id, ..)] if *id == customer_id(1)),
        "{:?}",
        sent(&harness)
    );
    assert!(!is_open(&harness), "the sheet is closed with the customer");
}

#[test]
fn cancelling_the_delete_dialog_leaves_the_sheet_open() {
    let mut harness = edit_sheet(Vec::new());
    click_button(&mut harness, "Löschen");

    harness
        .query_all_by_role_and_label(Role::Button, "Abbrechen")
        .nth(1)
        .unwrap()
        .click();
    harness.run();

    assert!(!has(&harness, "Kunde löschen?"));
    assert!(is_open(&harness));
}

#[test]
fn delete_is_locked_while_a_save_waits() {
    let mut harness = edit_sheet(Vec::new());
    type_into(&mut harness, "Telefon", "9");
    click_button(&mut harness, "Speichern");

    assert!(disabled(&harness, "Löschen"));
}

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
