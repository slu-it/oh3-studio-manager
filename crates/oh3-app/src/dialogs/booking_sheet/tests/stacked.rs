//! The customer sheet opened above the booking sheet to add a customer: who gets the saved customer, which sheet a key
//! is for and what each of the two waits for. The delete dialog above the sheet is covered in `layer_tests`.

use super::*;
use crate::dialogs::layer_tests::{
    hold_frame, keep_holding_escape, key_frame, open_layer_and_press, release_escape_and_press_enter,
};
use crate::dialogs::tests::focused;
use rstest::rstest;

const ADD: &str = "Neuer Kunde …";
const CLARA: SavedId = SavedId::Customer(customer_id(9));

/// The booking sheet of a new booking for Anna, its title "Shooting".
fn booking_sheet() -> Harness<'static, Fixture> {
    let mut harness = new_sheet("de");
    pick(&mut harness, "Kunde, Kunde wählen", "Anna Weber, 0170 111");
    type_into(&mut harness, "Titel", "Shooting");
    harness
}

/// [`booking_sheet`] with the customer sheet above it, opened from the picker with `query` searched for.
fn stacked(query: &str) -> Harness<'static, Fixture> {
    let mut harness = booking_sheet();
    click_button(&mut harness, "Kunde, Anna Weber");
    let add = if query.is_empty() {
        ADD.to_owned()
    } else {
        harness.event(egui::Event::Text(query.to_owned()));
        harness.run();
        format!("„{query}“ als neuen Kunden anlegen …")
    };
    click_button(&mut harness, &add);
    harness
}

fn customer_sheet_is_open(harness: &Harness<'static, Fixture>) -> bool {
    has(harness, "Neuer Kunde")
}

fn picker_shows(harness: &Harness<'static, Fixture>) -> String {
    harness
        .query_all_by_role(Role::Button)
        .filter_map(|node| node.accesskit_node().label())
        .find(|name| name.starts_with("Kunde, "))
        .unwrap_or_default()
}

fn saves(harness: &Harness<'static, Fixture>) -> Vec<String> {
    sent(harness)
        .iter()
        .map(|command| match command {
            StoreCommand::SaveCustomer { save, .. } => format!("customer {}", save.0),
            StoreCommand::SaveBooking { save, .. } => format!("booking {}", save.0),
            other => format!("{other:?}"),
        })
        .collect()
}

#[rstest]
#[case::with_a_search_text("Clara Neu")]
#[case::without_one("")]
fn the_row_that_adds_a_customer_opens_the_customer_sheet_above_with_the_text_as_the_name(#[case] query: &str) {
    let harness = stacked(query);

    assert!(customer_sheet_is_open(&harness) && is_open(&harness));
    assert_eq!(text_input(&harness, "Name").value().as_deref(), Some(query));
    assert_eq!(focused(&harness).as_deref(), Some("Name"));
    assert_eq!(text_input(&harness, "Titel").value().as_deref(), Some("Shooting"));
    assert_eq!(saves(&harness), Vec::<String>::new());
}

#[test]
fn a_saved_customer_is_the_bookings_customer_and_the_focus_returns_to_the_picker() {
    let mut harness = stacked("Clara Neu");
    press(&mut harness, egui::Key::Enter);
    assert_eq!(saves(&harness), ["customer 1"], "setup");

    harness.state_mut().dialogs.saved(SaveId(1), Ok(CLARA));
    harness.run();

    assert!(!customer_sheet_is_open(&harness), "still open");
    assert_eq!(picker_shows(&harness), "Kunde, Clara Neu");
    assert_eq!(focused(&harness).as_deref(), Some("Kunde, Clara Neu"));
    click_button(&mut harness, "Speichern");
    assert_eq!(
        saved(&harness).map(|(_, _, booking)| booking.customer),
        Some(customer_id(9))
    );
}

#[rstest]
#[case::cancel(false)]
#[case::escape(true)]
fn a_customer_sheet_left_without_saving_changes_nothing_below_and_gives_the_focus_back(#[case] escape: bool) {
    let mut harness = stacked("Clara Neu");

    if escape {
        press(&mut harness, egui::Key::Escape);
    } else {
        harness
            .query_all_by_role_and_label(Role::Button, "Abbrechen")
            .last()
            .expect("no Cancel")
            .click();
        harness.run();
    }

    assert!(
        !customer_sheet_is_open(&harness) && is_open(&harness),
        "one layer at a time"
    );
    assert_eq!(picker_shows(&harness), "Kunde, Anna Weber");
    assert_eq!(focused(&harness).as_deref(), Some("Kunde, Anna Weber"));
    press(&mut harness, egui::Key::Escape);
    assert!(!is_open(&harness), "the second Escape is for the booking sheet");
    assert_eq!(saves(&harness), Vec::<String>::new());
}

#[test]
fn enter_in_the_customer_sheet_never_saves_the_booking_below_it() {
    let mut harness = stacked("Clara Neu");

    press(&mut harness, egui::Key::Enter);

    assert_eq!(saves(&harness), ["customer 1"]);
}

#[test]
fn with_nothing_focused_enter_in_the_customer_sheet_is_still_not_for_the_booking_below() {
    let mut harness = stacked("");
    // Nothing has the focus: Enter would save either sheet, so only the layer above decides.
    harness.ctx.memory_mut(egui::Memory::stop_text_input);
    harness.run();
    assert_eq!(focused(&harness), None, "setup");

    press(&mut harness, egui::Key::Enter);

    assert!(
        has(&harness, "Bitte einen Namen eingeben"),
        "not for the customer sheet"
    );
    assert_eq!(saves(&harness), Vec::<String>::new());
}

/// [`stacked`] with the new customer "Clara Neu" sent to the worker as attempt 1.
fn saving() -> Harness<'static, Fixture> {
    let mut harness = stacked("Clara Neu");
    press(&mut harness, egui::Key::Enter);
    assert_eq!(saves(&harness), ["customer 1"], "setup");
    harness
}

#[rstest]
fn an_enter_or_escape_in_the_frames_after_the_answer_is_not_for_the_booking_sheet(
    #[values(egui::Key::Enter, egui::Key::Escape)] key: egui::Key,
    #[values(1, 2)] frame: u8,
) {
    let mut harness = saving();
    harness.state_mut().dialogs.saved(SaveId(1), Ok(CLARA));

    for _ in 1..frame {
        harness.step();
    }
    key_frame(&mut harness, key);
    harness.run();

    assert_eq!(saves(&harness), ["customer 1"]);
    assert!(is_open(&harness), "the booking sheet closed");
    assert!(!has(&harness, "Kein Kunde"), "the list is open again");
}

#[rstest]
#[case::since_the_save(false)]
#[case::pressed_again_as_the_sheet_closed(true)]
fn a_held_enter_does_not_open_the_list_again_after_the_customer_was_saved(#[case] again: bool) {
    let mut harness = stacked("Clara Neu");
    if again {
        key_frame(&mut harness, egui::Key::Enter);
    } else {
        hold_frame(&mut harness, egui::Key::Enter);
    }
    assert_eq!(saves(&harness), ["customer 1"], "setup");
    harness.state_mut().dialogs.saved(SaveId(1), Ok(CLARA));
    if again {
        hold_frame(&mut harness, egui::Key::Enter);
    }
    harness.run();

    for _ in 0..3 {
        hold_frame(&mut harness, egui::Key::Enter);
        harness.step();
        assert_eq!(focused(&harness).as_deref(), Some("Kunde, Clara Neu"));
    }

    assert_eq!(saves(&harness), ["customer 1"]);
}

#[test]
fn a_refused_customer_stays_open_above_the_booking_sheet_and_can_be_saved_again() {
    let mut harness = stacked("Clara Neu");
    press(&mut harness, egui::Key::Enter);

    harness
        .state_mut()
        .dialogs
        .saved(SaveId(1), Err(Failure::new(FailureKind::Save, "database is locked")));
    harness.run();

    assert!(has(&harness, "Der Kunde konnte nicht gespeichert werden."));
    assert!(!has(&harness, "Die Buchung konnte nicht gespeichert werden."));
    press(&mut harness, egui::Key::Enter);
    assert_eq!(saves(&harness), ["customer 1", "customer 2"]);
}

#[rstest]
fn a_key_in_the_frame_the_customer_sheet_opens_or_after_is_not_for_the_booking_sheet(
    #[values(egui::Key::Enter, egui::Key::Escape)] key: egui::Key,
    #[values(0, 1, 2)] after: usize,
) {
    let mut harness = booking_sheet();
    click_button(&mut harness, "Kunde, Anna Weber");

    open_layer_and_press(&mut harness, ADD, key, after);

    assert!(is_open(&harness), "the booking sheet closed");
    assert!(
        !saves(&harness).iter().any(|save| save.starts_with("booking")),
        "the booking was saved: {:?}",
        saves(&harness)
    );
}

#[test]
fn a_held_escape_closes_the_customer_sheet_and_not_the_booking_sheet() {
    let mut harness = stacked("");
    hold_frame(&mut harness, egui::Key::Escape);
    harness.run_steps(20);
    assert!(!customer_sheet_is_open(&harness), "setup");

    keep_holding_escape(&mut harness);

    assert!(is_open(&harness), "the held key closed the booking sheet too");
    release_escape_and_press_enter(&mut harness);
    assert_eq!(saves(&harness), Vec::<String>::new(), "saved");
}
