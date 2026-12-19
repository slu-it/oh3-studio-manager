//! The Customers page's actions: the new customer button, the keys, the row and its icons, on the whole app.

use super::tests::{ANNA, WIDE, has_text, page, page_at, people, search};
use crate::app::OH3App;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};

fn sheet_title_shown(harness: &Harness<'static, OH3App>) -> Option<&'static str> {
    ["Neuer Kunde", "Kunde bearbeiten"]
        .into_iter()
        .find(|title| harness.query_by_role_and_label(Role::Label, title).is_some())
}

#[test]
fn the_new_customer_button_has_a_plus_and_opens_the_empty_sheet() {
    let (mut harness, _worker) = page(people());
    assert_eq!(sheet_title_shown(&harness), None, "setup");
    let plus = oh3_ui::test_support::shapes(&harness).into_iter().any(
        |shape| matches!(shape, egui::Shape::Text(text) if text.galley.text().starts_with(egui_phosphor::regular::PLUS)),
    );
    assert!(plus, "no plus before the text");

    harness.get_by_role_and_label(Role::Button, "Neuer Kunde").click();
    harness.run();

    assert_eq!(sheet_title_shown(&harness), Some("Neuer Kunde"));
}

#[test]
fn the_new_customer_button_is_english_with_locale_en() {
    let (harness, _worker) = page_at("en", WIDE, people());

    harness.get_by_role_and_label(Role::Button, "New customer");
}

#[test]
fn cmd_n_opens_the_new_customer_sheet() {
    let (mut harness, _worker) = page(people());

    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::N);
    harness.run();

    assert_eq!(sheet_title_shown(&harness), Some("Neuer Kunde"));
}

#[test]
fn the_pencil_opens_the_edit_sheet_of_that_customer() {
    let (mut harness, _worker) = page(people());

    harness
        .get_by_role_and_label(Role::Button, "Anna Weber bearbeiten")
        .click();
    harness.run();

    assert_eq!(sheet_title_shown(&harness), Some("Kunde bearbeiten"));
    let name = harness.get_by_role_and_label(Role::TextInput, "Name");
    assert_eq!(name.value().as_deref(), Some("Anna Weber"));
}

#[test]
fn a_click_on_the_row_opens_the_page_of_that_customer_and_no_sheet() {
    let (mut harness, _worker) = page(people());

    harness.get_by_role_and_label(Role::Button, ANNA).click();
    harness.run();

    assert_eq!(oh3_ui::test_support::heading(&harness), "Anna Weber");
    assert_eq!(sheet_title_shown(&harness), None);
    let row = crate::test_support::sidebar_button(&harness, "Kunden")
        .accesskit_node()
        .toggled();
    assert_eq!(row, Some(egui::accesskit::Toggled::True));
}

#[test]
fn the_trash_opens_the_delete_dialog_of_that_customer() {
    let (mut harness, _worker) = page(people());

    harness
        .get_by_role_and_label(Role::Button, "Cleo Claus löschen")
        .click();
    harness.run();

    assert!(has_text(
        &harness,
        "„Cleo Claus“ wird aus der Kundenliste entfernt. Bisherige Buchungen und Kalendereinträge behalten den Namen."
    ));
}

#[test]
fn the_keys_belong_to_the_sheet_while_it_is_open() {
    let (mut harness, _worker) = page(people());
    harness.get_by_role_and_label(Role::Button, "Neuer Kunde").click();
    harness.run();
    harness.get_by_role_and_label(Role::TextInput, "Name").type_text("Bert");
    harness.run();

    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::N);
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::F);
    harness.run();

    let name = harness.get_by_role_and_label(Role::TextInput, "Name");
    assert_eq!(name.value().as_deref(), Some("Bert"), "Cmd+N opened another sheet");
    assert!(
        name.accesskit_node().is_focused(),
        "Cmd+F took the focus from the sheet"
    );
}

#[rstest::rstest]
#[case::cmd_n(egui::Key::N)]
#[case::cmd_f(egui::Key::F)]
fn the_keys_belong_to_an_open_popup(#[case] key: egui::Key) {
    let (mut harness, _worker) = page(people());
    // egui drops a popup that no widget keeps open at the end of the frame: the key comes in that frame.
    egui::Popup::open_id(&harness.ctx, egui::Id::unique("some popup"));
    harness.key_press_modifiers(egui::Modifiers::COMMAND, key);

    harness.step();

    assert_eq!(sheet_title_shown(&harness), None, "Cmd+N opened the sheet");
    assert!(
        !search(&harness).accesskit_node().is_focused(),
        "Cmd+F focused the search"
    );
}
