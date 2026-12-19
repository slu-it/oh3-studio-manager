//! View tests of three sheets above each other, an entry's, its new booking's and that one's new customer's: the saves are
//! answered from the top, each record goes to the sheet below, and a key is for the top one.

use super::entry_sheet::tests::{has_text, point_at, text_field};
use super::stacked_booking_tests::*;
use super::tests::{Fixture, focused};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use oh3_core::EntryLink;
use oh3_ui::store::SavedId;
use oh3_ui::test_support::{click_button, customer_id, press};

const ADD_CUSTOMER: &str = "Neuer Kunde …";
const CUSTOMER_FAILED: &str = "Der Kunde konnte nicht gespeichert werden.";

fn customer_sheet_is_open(harness: &Harness<'static, Fixture>) -> bool {
    has_text(harness, "Neuer Kunde")
}

/// Three sheets: above [`stacked`], for an entry of nobody, the customer sheet with the name "Clara Neu".
fn three() -> Harness<'static, Fixture> {
    let mut harness = stacked(EntryLink::Standalone(None));
    click_button(&mut harness, "Kunde, Kunde wählen");
    click_button(&mut harness, ADD_CUSTOMER);
    type_in_last(&mut harness, "Name", "Clara Neu");
    assert!(
        entry_sheet_is_open(&harness) && booking_sheet_is_open(&harness) && customer_sheet_is_open(&harness),
        "setup"
    );
    harness
}

const CLARA: SavedId = SavedId::Customer(customer_id(9));

#[test]
fn three_sheets_save_one_after_the_other_each_for_the_one_below_also_when_no_list_comes() {
    let mut harness = three();

    press(&mut harness, egui::Key::Enter);
    answer(&mut harness, 1, Err(refused()));
    assert!(has_text(&harness, CUSTOMER_FAILED));
    assert!(!has_text(&harness, BOOKING_FAILED) && !has_text(&harness, ENTRY_FAILED));
    press(&mut harness, egui::Key::Enter);
    answer(&mut harness, 2, Ok(CLARA));
    assert!(!customer_sheet_is_open(&harness) && booking_sheet_is_open(&harness));
    assert_eq!(customers_shown(&harness), ["Kunde, Kein Kunde", "Kunde, Clara Neu"]);

    type_in_last(&mut harness, "Titel", "");
    press(&mut harness, egui::Key::Enter);
    answer(&mut harness, 3, Err(refused()));
    assert!(has_text(&harness, BOOKING_FAILED) && !has_text(&harness, ENTRY_FAILED));
    press(&mut harness, egui::Key::Enter);
    answer(&mut harness, 4, Ok(SAVED));
    assert!(!booking_sheet_is_open(&harness) && entry_sheet_is_open(&harness));
    assert_eq!(booking_shown(&harness), "Bestätigt, Clara Neu");
    assert!(
        harness.query_by_role_and_label(Role::Label, "Kunde").is_none(),
        "the booking's item names the customer; the field is gone"
    );

    text_field(&harness, "Titel").focus();
    harness.run();
    press(&mut harness, egui::Key::Enter);
    assert_eq!(
        saves(&harness),
        ["customer 1", "customer 2", "booking 3", "booking 4", "entry 5"]
    );
    assert_eq!(saved_link(&harness), Some(EntryLink::Booking(BOOKING)));
    answer(&mut harness, 5, Err(refused()));
    assert!(has_text(&harness, ENTRY_FAILED) && entry_sheet_is_open(&harness));
}

#[test]
fn a_customer_added_for_the_booking_is_the_entrys_once_it_leaves_the_booking() {
    let mut harness = three();
    press(&mut harness, egui::Key::Enter);
    answer(&mut harness, 1, Ok(CLARA));
    type_in_last(&mut harness, "Titel", "");
    press(&mut harness, egui::Key::Enter);
    answer(&mut harness, 2, Ok(SAVED));

    point_at(&mut harness, Role::ComboBox, "Buchung");
    point_at(&mut harness, Role::Button, "Ohne Buchung");

    assert_eq!(customers_shown(&harness), ["Kunde, Clara Neu"]);
    // And the other way round: a new booking gets the customer who is known by that name alone.
    point_at(&mut harness, Role::ComboBox, "Buchung");
    point_at(&mut harness, Role::Button, ADD);
    assert_eq!(customers_shown(&harness), ["Kunde, Clara Neu", "Kunde, Clara Neu"]);
}

#[test]
fn escape_closes_three_sheets_one_at_a_time_from_the_top() {
    let mut harness = three();

    press(&mut harness, egui::Key::Escape);
    assert!(!customer_sheet_is_open(&harness) && booking_sheet_is_open(&harness));
    press(&mut harness, egui::Key::Escape);
    assert!(!booking_sheet_is_open(&harness) && entry_sheet_is_open(&harness));
    press(&mut harness, egui::Key::Escape);

    assert!(!harness.state().dialogs.is_open());
    assert_eq!(saves(&harness), Vec::<String>::new());
}

#[test]
fn with_nothing_focused_enter_in_the_third_sheet_is_not_for_the_two_below() {
    let mut harness = three();
    type_in_last(&mut harness, "Telefon", "x");
    harness.ctx.memory_mut(egui::Memory::stop_text_input);
    harness.run();
    assert_eq!(focused(&harness), None, "setup");

    press(&mut harness, egui::Key::Enter);

    assert!(customer_sheet_is_open(&harness));
    // The booking has no customer yet: an Enter for it would save nothing, but say so.
    assert!(
        !has_text(&harness, "Bitte einen Kunden wählen"),
        "for the booking sheet"
    );
    assert_eq!(saves(&harness), Vec::<String>::new());
}
