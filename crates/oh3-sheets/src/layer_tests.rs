//! View tests of a sheet with another layer above it: where the keyboard focus is once that closes, and that the sheet
//! takes no key meant for it.

use super::entry_sheet::tests::{confirm, entry, new_draft, text_field, type_into};
use super::tests::{Fixture, focused, harness_with};
use super::*;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use oh3_ui::test_support::{click_button, customer, press};
use rstest::rstest;

pub(super) const TALL: egui::Vec2 = egui::vec2(800.0, 1400.0);

/// The sheet opened by `open`, with a changed text in its field `field`.
fn changed(open: impl FnOnce(&mut Dialogs), field: &str) -> Harness<'static, Fixture> {
    let mut harness = harness_with("de", TALL, open, |fixture| {
        confirm(fixture, Vec::new());
        fixture.directory = Directory::of_customers(vec![customer(1, "Anna", "", "")]);
    });
    type_into(&mut harness, field, " neu");
    harness
}

/// The customer sheet editing Anna.
fn customer_sheet() -> Harness<'static, Fixture> {
    changed(|d| d.open_edit_customer(&customer(1, "Anna", "", "")), "Name")
}

/// The entry sheet editing an entry.
fn entry_sheet() -> Harness<'static, Fixture> {
    changed(
        |d| d.open_edit_entry(&entry(7, 1, "10:00", "11:00", "Shooting")),
        "Titel",
    )
}

/// The booking sheet editing a booking, its title changed.
fn booking_sheet() -> Harness<'static, Fixture> {
    use super::booking_sheet::tests::{edit_sheet, stored, type_into};
    let mut harness = edit_sheet(&stored());
    type_into(&mut harness, "Titel", " neu");
    harness
}

/// [`booking_sheet`], asking whether to delete the booking.
fn booking_asking() -> Harness<'static, Fixture> {
    asking(booking_sheet())
}

/// `harness` after a click on the sheet's Delete: the dialog asks.
fn asking(mut harness: Harness<'static, Fixture>) -> Harness<'static, Fixture> {
    click_button(&mut harness, "Löschen");
    assert!(dialog_is_open(&harness), "setup");
    harness
}

/// [`customer_sheet`], asking whether to delete her.
fn customer_asking() -> Harness<'static, Fixture> {
    asking(customer_sheet())
}

/// [`entry_sheet`], asking whether to delete it.
fn entry_asking() -> Harness<'static, Fixture> {
    asking(entry_sheet())
}

fn dialog_is_open(harness: &Harness<'static, Fixture>) -> bool {
    harness.query_by_label("Kunde löschen?").is_some()
        || harness.query_by_label("Kalendereintrag löschen?").is_some()
        || harness.query_by_label("Buchung löschen?").is_some()
}

fn key_event(key: egui::Key, pressed: bool) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

/// One frame in which `key` is pressed and released.
pub(super) fn key_frame(harness: &mut Harness<'static, Fixture>, key: egui::Key) {
    let events = [key_event(key, true), key_event(key, false)];
    harness.input_mut().events.extend(events);
    harness.step();
}

/// One frame in which `key` goes down and stays down. Again without a release between, it is the repeat of a held key.
pub(super) fn hold_frame(harness: &mut Harness<'static, Fixture>, key: egui::Key) {
    harness.event(key_event(key, true));
    harness.step();
}

/// Clicks the button `name`, which opens a layer, and presses `key` in the frame of that click or, with `after`, so many
/// frames later.
pub(super) fn open_layer_and_press(harness: &mut Harness<'static, Fixture>, name: &str, key: egui::Key, after: usize) {
    let pos = harness.get_by_role_and_label(Role::Button, name).rect().center();
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    harness.hover_at(pos);
    harness.run();
    harness.event(button(true));
    harness.step();
    harness.input_mut().events.push(button(false));
    if after > 0 {
        harness.step();
        harness.run_steps(after - 1);
    }
    key_frame(harness, key);
    harness.run_steps(8);
}

#[rstest]
#[case::customer(customer_sheet, "Name")]
#[case::entry(entry_sheet, "Titel")]
#[case::booking(booking_sheet, "Titel")]
fn a_key_while_the_delete_dialog_opens_is_not_for_the_sheet(
    #[case] sheet: fn() -> Harness<'static, Fixture>,
    #[case] field: &str,
    #[values(egui::Key::Enter, egui::Key::Escape)] key: egui::Key,
    #[values(0, 1, 2)] after: usize,
) {
    let mut harness = sheet();

    open_layer_and_press(&mut harness, "Löschen", key, after);

    assert_eq!(harness.state().sent, [], "saved");
    let text = harness
        .query_by_role_and_label(Role::TextInput, field)
        .and_then(|field| field.value());
    assert!(text.is_some_and(|text| text.ends_with(" neu")), "the sheet closed");
    // Escape is the dialog's from the third frame on; before, nothing has it.
    assert!(
        dialog_is_open(&harness) || key == egui::Key::Escape,
        "the dialog closed"
    );
}

/// Opens one of the modals.
type Opener = fn(&mut Dialogs);

#[rstest]
#[case::studio(|d: &mut Dialogs| d.open_new())]
#[case::entry_type(|d: &mut Dialogs| d.open_new_type())]
#[case::entry(|d: &mut Dialogs| d.open_new_entry(new_draft()))]
#[case::customer(|d: &mut Dialogs| d.open_new_customer())]
#[case::booking(|d: &mut Dialogs| d.open_new_booking(jiff::civil::date(2026, 12, 14)))]
#[case::delete_dialog(|d: &mut Dialogs| d.ask_delete_customer(&customer(1, "Anna", "", "")))]
fn only_a_first_press_of_escape_closes_a_modal(#[case] open: Opener) {
    let mut harness = harness_with("de", TALL, |_| {}, |fixture| confirm(fixture, Vec::new()));
    hold_frame(&mut harness, egui::Key::Escape);
    open(&mut harness.state_mut().dialogs);
    harness.run_steps(20);

    hold_frame(&mut harness, egui::Key::Escape);
    assert!(harness.state().dialogs.is_open(), "closed by the repeat");

    harness.event(key_event(egui::Key::Escape, false));
    harness.step();
    hold_frame(&mut harness, egui::Key::Escape);
    assert!(!harness.state().dialogs.is_open(), "not closed by a new press");
}

#[test]
fn a_held_escape_closes_the_delete_dialog_and_not_the_sheet_below() {
    let mut harness = entry_asking();

    hold_frame(&mut harness, egui::Key::Escape);
    harness.run_steps(20);
    assert!(!dialog_is_open(&harness), "setup");
    hold_frame(&mut harness, egui::Key::Escape);

    assert!(harness.state().dialogs.is_open(), "the sheet closed too");
}

/// Holds Escape, which is down already, for three more repeats, some frames apart.
pub(super) fn keep_holding_escape(harness: &mut Harness<'static, Fixture>) {
    for _ in 0..3 {
        hold_frame(harness, egui::Key::Escape);
        harness.run_steps(3);
    }
}

/// Lets go of Escape and presses Enter.
pub(super) fn release_escape_and_press_enter(harness: &mut Harness<'static, Fixture>) {
    harness.event(key_event(egui::Key::Escape, false));
    harness.run_steps(3);
    press(harness, egui::Key::Enter);
}

#[test]
fn after_an_escape_held_on_the_delete_dialog_enter_presses_delete_and_does_not_save() {
    let mut harness = entry_asking();
    hold_frame(&mut harness, egui::Key::Escape);
    harness.run_steps(8);
    assert!(!dialog_is_open(&harness), "setup");

    keep_holding_escape(&mut harness);
    release_escape_and_press_enter(&mut harness);

    assert_eq!(harness.state().sent, [], "saved");
    assert!(dialog_is_open(&harness), "Enter does not press Delete");
}

#[test]
fn a_held_escape_leaves_the_focus_where_the_user_moved_it() {
    let mut harness = entry_asking();
    hold_frame(&mut harness, egui::Key::Escape);
    harness.run_steps(8);
    text_field(&harness, "Titel").focus();
    harness.run();

    keep_holding_escape(&mut harness);

    assert_eq!(focused(&harness).as_deref(), Some("Titel"));
}

#[rstest]
#[case::entry(|d: &mut Dialogs| d.open_new_entry(new_draft()), "Titel")]
#[case::customer(|d: &mut Dialogs| d.open_new_customer(), "Name")]
fn the_enter_that_opened_a_sheet_leaves_the_focus_in_its_field_while_it_is_held(
    #[case] open: Opener,
    #[case] field: &str,
) {
    let mut harness = harness_with("de", TALL, |_| {}, |fixture| confirm(fixture, Vec::new()));
    harness.event(key_event(egui::Key::Enter, true));
    open(&mut harness.state_mut().dialogs);
    harness.run_steps(8);

    for repeat in 1..=3 {
        hold_frame(&mut harness, egui::Key::Enter);
        harness.step();
        assert_eq!(focused(&harness).as_deref(), Some(field), "repeat {repeat}");
    }

    type_into(&mut harness, field, "Neu");
    harness.event(key_event(egui::Key::Enter, false));
    harness.step();
    key_frame(&mut harness, egui::Key::Enter);
    assert_eq!(harness.state().sent.len(), 1, "a new press saves");
}

#[test]
fn an_enter_held_in_the_note_adds_lines_once_the_one_that_opened_the_sheet_was_released() {
    let mut harness = harness_with("de", TALL, |_| {}, |fixture| confirm(fixture, Vec::new()));
    harness.event(key_event(egui::Key::Enter, true));
    harness.state_mut().dialogs.open_new_entry(new_draft());
    harness.run_steps(4);
    harness.event(key_event(egui::Key::Enter, false));
    harness.get_by_role_and_label(Role::MultilineTextInput, "Notiz").focus();
    harness.run_steps(4);

    for _ in 0..3 {
        hold_frame(&mut harness, egui::Key::Enter);
    }

    let note = harness.get_by_role_and_label(Role::MultilineTextInput, "Notiz");
    assert_eq!(note.value().as_deref(), Some("\n\n\n"));
}

#[rstest]
fn when_the_delete_dialog_closes_the_focus_is_on_the_sheets_delete(
    #[values(customer_asking, entry_asking, booking_asking)] asking: fn() -> Harness<'static, Fixture>,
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
#[case::booking(booking_asking, "Titel")]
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
        assert!(!dialog_is_open(&harness), "{key:?} opened the dialog again");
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
