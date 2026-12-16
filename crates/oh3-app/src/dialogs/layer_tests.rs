//! View tests of a sheet with another layer above it: where the keyboard focus is once that closes, and that the sheet
//! takes no key meant for it.

use super::entry_sheet::tests::{confirm, entry, text_field, type_into};
use super::tests::{Fixture, focused, harness_with};
use super::*;
use crate::test_support::{click_button, customer, press};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rstest::rstest;

const TALL: egui::Vec2 = egui::vec2(800.0, 1400.0);

/// The sheet opened by `open`, with a changed text in its field `field`, and its Delete clicked: the dialog asks.
fn asking(open: impl FnOnce(&mut Dialogs), field: &str) -> Harness<'static, Fixture> {
    let mut harness = harness_with("de", TALL, open, |fixture| {
        confirm(fixture, Vec::new());
        fixture.directory = Directory::of_customers(vec![customer(1, "Anna", "", "")]);
    });
    type_into(&mut harness, field, " neu");
    click_button(&mut harness, "Löschen");
    assert!(dialog_is_open(&harness), "setup");
    harness
}

/// The customer sheet editing Anna, asking whether to delete her.
fn customer_asking() -> Harness<'static, Fixture> {
    asking(|d| d.open_edit_customer(&customer(1, "Anna", "", "")), "Name")
}

/// The entry sheet editing an entry, asking whether to delete it.
fn entry_asking() -> Harness<'static, Fixture> {
    asking(
        |d| d.open_edit_entry(&entry(7, 1, "10:00", "11:00", "Shooting")),
        "Titel",
    )
}

fn dialog_is_open(harness: &Harness<'static, Fixture>) -> bool {
    harness.query_by_label("Kunde löschen?").is_some() || harness.query_by_label("Termin löschen?").is_some()
}

/// One frame in which `key` goes down.
fn key_frame(harness: &mut Harness<'static, Fixture>, key: egui::Key) {
    harness.event(egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.step();
}

#[rstest]
fn when_the_delete_dialog_closes_the_focus_is_on_the_sheets_delete(
    #[values(customer_asking, entry_asking)] asking: fn() -> Harness<'static, Fixture>,
    #[values(true, false)] escape: bool,
) {
    let mut harness = asking();

    if escape {
        press(&mut harness, egui::Key::Escape);
    } else {
        let cancel = harness.query_all_by_role_and_label(Role::Button, "Abbrechen").last();
        cancel.expect("no Cancel").click();
        harness.run();
    }

    assert!(!dialog_is_open(&harness), "setup");
    assert_eq!(focused(&harness).as_deref(), Some("Löschen"));
    press(&mut harness, egui::Key::Enter);
    assert!(dialog_is_open(&harness), "Enter does not press it");
    assert_eq!(harness.state().sent, [], "saved");
}

#[rstest]
#[case::customer(customer_asking, "Name")]
#[case::entry(entry_asking, "Titel")]
fn an_enter_or_escape_right_after_the_dialog_closed_is_not_for_the_sheet(
    #[case] asking: fn() -> Harness<'static, Fixture>,
    #[case] field: &str,
    #[values(1, 2)] frame: u8,
) {
    for key in [egui::Key::Enter, egui::Key::Escape] {
        let mut harness = asking();
        key_frame(&mut harness, egui::Key::Escape);

        for _ in 1..frame {
            harness.step();
        }
        key_frame(&mut harness, key);
        harness.run();

        assert_eq!(harness.state().sent, [], "{key:?} saved");
        assert!(
            harness.query_by_role_and_label(Role::TextInput, field).is_some(),
            "{key:?} closed it"
        );
    }
}

#[test]
fn the_focus_comes_back_only_once() {
    let mut harness = customer_asking();
    press(&mut harness, egui::Key::Escape);
    assert_eq!(focused(&harness).as_deref(), Some("Löschen"), "setup");

    text_field(&harness, "Name").focus();
    harness.run();

    assert_eq!(focused(&harness).as_deref(), Some("Name"));
}
