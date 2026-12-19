//! View tests of the customer sheet opened above the entry sheet to add a customer: who gets the saved customer, which
//! sheet a key is for, and what each of the two waits for.

use super::entry_sheet::tests::{confirm, entry, has_text, new_draft, text_field, type_into};
use super::layer_tests::{
    TALL, hold_frame, keep_holding_escape, key_frame, open_layer_and_press, release_escape_and_press_enter,
};
use super::tests::{Fixture, focused, harness_with};
use super::*;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::EntryLink;
use oh3_ui::store::{FailureKind, SaveId, SavedId};
use oh3_ui::test_support::{click_button, customer, customer_id, press};

const ADD: &str = "Neuer Kunde …";
const ENTRY_FAILED: &str = "Der Kalendereintrag konnte nicht gespeichert werden.";
const CUSTOMER_FAILED: &str = "Der Kunde konnte nicht gespeichert werden.";

/// The sheet of an entry for Anna (1), its title changed to "Shooting neu".
fn entry_sheet() -> Harness<'static, Fixture> {
    let stored = CalendarEntry {
        link: EntryLink::Standalone(Some(customer_id(1))),
        ..entry(7, 1, "10:00", "11:00", "Shooting")
    };
    let open = |dialogs: &mut Dialogs| dialogs.open_edit_entry(&stored);
    let mut harness = harness_with("de", TALL, open, |fixture| {
        confirm(fixture, Vec::new());
        fixture.directory = Directory::of_customers(vec![customer(1, "Anna", "", "")]);
    });
    type_into(&mut harness, "Titel", " neu");
    harness
}

/// [`entry_sheet`] with the customer sheet above it, opened from the picker with `query` searched for.
fn stacked(query: &str) -> Harness<'static, Fixture> {
    let mut harness = entry_sheet();
    click_button(&mut harness, "Kunde, Anna");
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

/// [`stacked`] with the new customer "Clara Neu" sent to the worker as attempt 1.
fn saving() -> Harness<'static, Fixture> {
    let mut harness = stacked("Clara Neu");
    press(&mut harness, egui::Key::Enter);
    assert_eq!(saves(&harness), ["customer 1"], "setup");
    harness
}

/// The saves sent: what of, and which attempt.
fn saves(harness: &Harness<'static, Fixture>) -> Vec<String> {
    let name = |command: &StoreCommand| match command {
        StoreCommand::SaveCustomer { save, .. } => format!("customer {}", save.0),
        StoreCommand::SaveEntry { save, .. } => format!("entry {}", save.0),
        other => format!("{other:?}"),
    };
    harness.state().sent.iter().map(name).collect()
}

/// Who the last entry sent is for.
fn saved_link(harness: &Harness<'static, Fixture>) -> Option<EntryLink> {
    match harness.state().sent.last() {
        Some(StoreCommand::SaveEntry { entry, .. }) => Some(entry.link),
        _ => None,
    }
}

fn customer_sheet_is_open(harness: &Harness<'static, Fixture>) -> bool {
    has_text(harness, "Neuer Kunde")
}

fn entry_sheet_is_open(harness: &Harness<'static, Fixture>) -> bool {
    has_text(harness, "Kalendereintrag bearbeiten")
}

fn picker_shows(harness: &Harness<'static, Fixture>) -> String {
    let mut names = harness
        .query_all_by_role(Role::Button)
        .filter_map(|node| node.accesskit_node().label())
        .filter(|name| name.starts_with("Kunde, "));
    names.next().unwrap_or_default()
}

fn refused() -> Failure {
    Failure::new(FailureKind::Save, "database is locked")
}

const CLARA: SavedId = SavedId::Customer(customer_id(2));

#[rstest::rstest]
#[case::with_a_search_text("Clara Neu")]
#[case::without_one("")]
fn the_row_that_adds_a_customer_opens_the_customer_sheet_above_with_the_text_as_the_name(#[case] query: &str) {
    let mut harness = stacked(query);

    assert!(customer_sheet_is_open(&harness) && entry_sheet_is_open(&harness));
    assert_eq!(text_field(&harness, "Name").value().as_deref(), Some(query));
    assert!(!has_text(&harness, "Bitte einen Namen eingeben"), "an error at once");
    assert_eq!(focused(&harness).as_deref(), Some("Name"));
    harness.event(egui::Event::Text("x".to_owned()));
    harness.run();
    assert_eq!(text_field(&harness, "Name").value(), Some(format!("{query}x")));
    assert_eq!(text_field(&harness, "Titel").value().as_deref(), Some("Shooting neu"));
    assert_eq!(saves(&harness), Vec::<String>::new());
}

#[test]
fn a_search_text_too_long_for_a_name_shows_its_error_at_once() {
    let harness = stacked(&"x".repeat(101));

    assert!(has_text(&harness, "Höchstens 100 Zeichen"));
}

#[test]
fn a_saved_customer_is_selected_in_the_entry_sheet_also_when_their_list_never_comes() {
    let mut harness = saving();

    harness.state_mut().dialogs.saved(SaveId(1), Ok(CLARA));
    harness.run();

    assert!(!customer_sheet_is_open(&harness), "still open");
    assert_eq!(picker_shows(&harness), "Kunde, Clara Neu");
    assert_eq!(text_field(&harness, "Titel").value().as_deref(), Some("Shooting neu"));
    assert_eq!(focused(&harness).as_deref(), Some("Kunde, Clara Neu"));
    click_button(&mut harness, "Speichern");
    assert_eq!(saved_link(&harness), Some(EntryLink::Standalone(Some(customer_id(2)))));
}

#[test]
fn the_list_with_the_new_customer_takes_over_from_the_name_given() {
    let mut harness = stacked("");
    type_into(&mut harness, "Name", "  Clara Neu ");
    press(&mut harness, egui::Key::Enter);
    harness.state_mut().dialogs.saved(SaveId(1), Ok(CLARA));
    harness.run();
    assert_eq!(picker_shows(&harness), "Kunde, Clara Neu", "the name as it was stored");

    harness.state_mut().directory = Directory::of_customers(vec![customer(2, "Clara Neumann", "", "")]);
    harness.run();

    assert_eq!(picker_shows(&harness), "Kunde, Clara Neumann");
}

#[rstest::rstest]
#[case::cancel(false)]
#[case::escape(true)]
fn a_customer_sheet_left_without_saving_changes_nothing_below_and_gives_the_focus_back(#[case] escape: bool) {
    let mut harness = stacked("Clara Neu");

    if escape {
        press(&mut harness, egui::Key::Escape);
    } else {
        let cancel = harness.query_all_by_role_and_label(Role::Button, "Abbrechen").last();
        cancel.expect("no Cancel").click();
        harness.run();
    }

    assert!(
        !customer_sheet_is_open(&harness) && entry_sheet_is_open(&harness),
        "one layer at a time"
    );
    assert_eq!(picker_shows(&harness), "Kunde, Anna");
    assert_eq!(text_field(&harness, "Titel").value().as_deref(), Some("Shooting neu"));
    assert_eq!(focused(&harness).as_deref(), Some("Kunde, Anna"));
    press(&mut harness, egui::Key::Escape);
    assert!(
        !entry_sheet_is_open(&harness),
        "the second Escape is for the entry sheet"
    );
    assert_eq!(saves(&harness), Vec::<String>::new());
}

#[test]
fn a_refused_customer_stays_open_above_the_entry_sheet_and_can_be_saved_again() {
    let mut harness = saving();

    harness.state_mut().dialogs.saved(SaveId(1), Err(refused()));
    harness.run();

    assert!(has_text(&harness, CUSTOMER_FAILED) && !has_text(&harness, ENTRY_FAILED));
    assert_eq!(picker_shows(&harness), "Kunde, Anna");
    assert_eq!(focused(&harness).as_deref(), Some("Name"));
    press(&mut harness, egui::Key::Enter);
    assert_eq!(saves(&harness), ["customer 1", "customer 2"]);
    harness.state_mut().dialogs.saved(SaveId(2), Ok(CLARA));
    harness.run();
    assert_eq!(picker_shows(&harness), "Kunde, Clara Neu");
}

#[test]
fn enter_in_the_customer_sheet_never_saves_the_entry_below_it() {
    let mut harness = stacked("");
    // Nothing has the focus: Enter would save either sheet.
    harness.ctx.memory_mut(egui::Memory::stop_text_input);
    harness.run();
    assert_eq!(focused(&harness), None, "setup");

    press(&mut harness, egui::Key::Enter);

    assert!(
        has_text(&harness, "Bitte einen Namen eingeben"),
        "not for the customer sheet"
    );
    assert_eq!(saves(&harness), Vec::<String>::new());
}

#[rstest::rstest]
fn an_enter_or_escape_in_the_frames_after_the_answer_is_not_for_the_entry_sheet(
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
    assert!(entry_sheet_is_open(&harness));
    assert!(!has_text(&harness, "Kein Kunde"), "the list is open again");
}

#[rstest::rstest]
fn a_key_while_the_customer_sheet_opens_is_not_for_the_entry_sheet(
    #[values(egui::Key::Enter, egui::Key::Escape)] key: egui::Key,
    #[values(0, 1, 2)] after: usize,
) {
    let mut harness = entry_sheet();
    click_button(&mut harness, "Kunde, Anna");
    harness.event(egui::Event::Text("Clara Neu".to_owned()));
    harness.run();

    open_layer_and_press(&mut harness, "„Clara Neu“ als neuen Kunden anlegen …", key, after);

    let title = harness
        .query_by_role_and_label(Role::TextInput, "Titel")
        .and_then(|field| field.value());
    assert_eq!(title.as_deref(), Some("Shooting neu"), "the entry sheet closed");
    let saves = saves(&harness);
    assert!(saves.is_empty() || saves == ["customer 1"], "{saves:?}");
    assert!(customer_sheet_is_open(&harness) || key == egui::Key::Escape);
}

#[test]
fn the_enter_that_took_the_row_that_adds_a_customer_leaves_the_focus_in_the_name_while_it_is_held() {
    let mut harness = entry_sheet();
    click_button(&mut harness, "Kunde, Anna");
    harness.event(egui::Event::Text("Clara Neu".to_owned()));
    harness.run();
    hold_frame(&mut harness, egui::Key::Enter);
    harness.run();
    assert!(customer_sheet_is_open(&harness), "setup");

    for repeat in 1..=3 {
        hold_frame(&mut harness, egui::Key::Enter);
        harness.step();
        assert_eq!(focused(&harness).as_deref(), Some("Name"), "repeat {repeat}");
    }
    assert_eq!(saves(&harness), Vec::<String>::new());
}

#[rstest::rstest]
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
fn an_enter_held_in_the_notes_of_the_customer_sheet_adds_lines() {
    let mut harness = stacked("Clara Neu");
    harness
        .get_by_role_and_label(Role::MultilineTextInput, "Notizen")
        .focus();
    harness.run();

    for _ in 0..3 {
        hold_frame(&mut harness, egui::Key::Enter);
    }

    let notes = harness.get_by_role_and_label(Role::MultilineTextInput, "Notizen");
    assert_eq!(notes.value().as_deref(), Some("\n\n\n"));
}

#[rstest::rstest]
#[case::a_new_one(Dialogs::open_new_customer)]
#[case::an_edit(|dialogs: &mut Dialogs| dialogs.open_edit_customer(&customer(2, "Clara", "", "")))]
fn a_customer_sheet_that_no_sheet_asked_for_hands_its_customer_to_none(#[case] open: fn(&mut Dialogs)) {
    let mut harness = stacked("Clara Neu");
    press(&mut harness, egui::Key::Escape);
    open(&mut harness.state_mut().dialogs);
    harness.run();
    type_into(&mut harness, "Name", " Neu");
    press(&mut harness, egui::Key::Enter);
    assert_eq!(saves(&harness), ["customer 1"], "setup");

    harness.state_mut().dialogs.saved(SaveId(1), Ok(CLARA));
    harness.run();

    assert_eq!(picker_shows(&harness), "Kunde, Anna");
}

#[rstest::rstest]
#[case::the_customer_sheet(|| stacked("Clara Neu"))]
#[case::the_open_list(|| {
    let mut harness = entry_sheet();
    click_button(&mut harness, "Kunde, Anna");
    harness
})]
fn after_an_escape_held_on_the_layer_above_enter_opens_the_list_and_does_not_save(
    #[case] open: fn() -> Harness<'static, Fixture>,
) {
    let mut harness = open();
    hold_frame(&mut harness, egui::Key::Escape);
    harness.run_steps(8);
    assert!(
        !customer_sheet_is_open(&harness) && !has_text(&harness, "Kein Kunde"),
        "setup"
    );

    keep_holding_escape(&mut harness);
    assert_eq!(focused(&harness).as_deref(), Some("Kunde, Anna"));
    release_escape_and_press_enter(&mut harness);

    assert_eq!(saves(&harness), Vec::<String>::new());
    assert!(has_text(&harness, "Kein Kunde"), "Enter does not open the list");
}

/// A new entry whose save waits as attempt 1, with a customer sheet above it whose save waits as attempt 2.
fn both_waiting() -> Harness<'static, Fixture> {
    let mut harness = harness_with(
        "de",
        TALL,
        |d| d.open_new_entry(new_draft()),
        |fixture| {
            confirm(fixture, Vec::new());
        },
    );
    text_field(&harness, "Titel").focus();
    harness.run();
    press(&mut harness, egui::Key::Enter);
    harness.state_mut().dialogs.open_waiting_customer(0.0);
    harness.run_steps(8);
    harness
}

#[test]
fn when_both_saves_fail_each_sheet_says_so_and_the_keys_are_for_the_upper_one() {
    let mut harness = both_waiting();

    for save in [1, 2] {
        harness.state_mut().dialogs.saved(SaveId(save), Err(refused()));
    }
    harness.run();

    assert!(has_text(&harness, ENTRY_FAILED) && has_text(&harness, CUSTOMER_FAILED));
    press(&mut harness, egui::Key::Escape);
    assert!(
        !customer_sheet_is_open(&harness) && has_text(&harness, "Neuer Kalendereintrag"),
        "one layer at a time"
    );
    assert_eq!(saves(&harness), ["entry 1"]);
}

#[test]
fn a_failure_of_the_lower_sheet_leaves_the_focus_in_the_upper_one_and_comes_back_later() {
    let mut harness = both_waiting();
    harness.state_mut().dialogs.saved(SaveId(2), Err(refused()));
    harness.run();
    text_field(&harness, "Name").focus();
    harness.run();

    harness.state_mut().dialogs.saved(SaveId(1), Err(refused()));
    harness.run();

    assert_eq!(focused(&harness).as_deref(), Some("Name"));
    press(&mut harness, egui::Key::Escape);
    assert_eq!(
        focused(&harness).as_deref(),
        Some("Titel"),
        "where the entry was saved from"
    );
}
