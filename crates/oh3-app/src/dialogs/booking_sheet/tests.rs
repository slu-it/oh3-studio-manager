//! View tests of the booking sheet: what it shows, its fields and errors, the hint for the entries, the deleted
//! customer and what Save does, on a bare [`Dialogs`] (the harness is in `dialogs/tests.rs`).

use super::super::Dialogs;
use super::super::tests::{Fixture, harness_with};
use super::*;
use crate::store::{Failure, FailureKind, SaveId, SavedId, StoreCommand};
use crate::test_support::{booked, click_button, customer, customer_id, focused_name, press, save_is_disabled};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use jiff::civil::date;
use oh3_core::BookingStatus::{Confirmed, Paid};
use oh3_core::{BookingInfo, BookingSummary, Customer, RawBooking};

mod delete;
mod errors;
mod saving;
mod stacked;

pub(in crate::dialogs) const TALL: egui::Vec2 = egui::vec2(800.0, 1400.0);
/// The fixture's today.
pub(in crate::dialogs) const TODAY: Date = date(2026, 12, 14);

pub(in crate::dialogs) fn anna() -> Customer {
    customer(1, "Anna Weber", "anna@example.com", "0170 111")
}

/// A customer who was deleted.
pub(in crate::dialogs) fn dora() -> Customer {
    let mut dora = customer(2, "Dora Gone", "", "");
    dora.archived = true;
    dora
}

pub(in crate::dialogs) fn bert() -> Customer {
    customer(3, "Bert Braun", "", "")
}

/// The app's confirmed customers in these tests: Anna, the deleted Dora and Bert.
pub(in crate::dialogs) fn people() -> Vec<Customer> {
    vec![anna(), dora(), bert()]
}

/// Booking 7 of Anna on the 20th, confirmed, titled "Hochzeit", for 4 people, with a note.
pub(in crate::dialogs) fn stored() -> BookingSummary {
    let mut summary = booked(7, 1, date(2026, 12, 20), Confirmed, "Hochzeit", "4");
    summary.booking.details = BookingInfo::parse(&RawBooking {
        title: "Hochzeit".to_owned(),
        note: "Rechnung folgt".to_owned(),
        people: "4".to_owned(),
    })
    .unwrap();
    summary
}

/// The sheet opened by `open` in `locale`, the app having confirmed `people()` and `bookings`.
pub(in crate::dialogs) fn sheet_of(
    locale: &str,
    bookings: Vec<BookingSummary>,
    open: impl FnOnce(&mut Dialogs, &Directory),
) -> Harness<'static, Fixture> {
    let directory = Directory::of(people(), bookings.clone());
    harness_with(
        locale,
        TALL,
        |dialogs| open(dialogs, &directory),
        |fixture| fixture.directory = Directory::of(people(), bookings),
    )
}

pub(in crate::dialogs) fn new_sheet(locale: &str) -> Harness<'static, Fixture> {
    sheet_of(locale, Vec::new(), |dialogs, _| dialogs.open_new_booking(TODAY))
}

/// The sheet editing `summary`.
pub(in crate::dialogs) fn edit_sheet(summary: &BookingSummary) -> Harness<'static, Fixture> {
    let shown = summary.clone();
    sheet_of("de", vec![summary.clone()], move |dialogs, directory| {
        dialogs.open_edit_booking(&shown, TODAY, directory);
    })
}

pub(in crate::dialogs) fn text_input<'h>(
    harness: &'h Harness<'static, Fixture>,
    label: &'h str,
) -> egui_kittest::Node<'h> {
    let role = if label == "Notiz" || label == "Note" {
        Role::MultilineTextInput
    } else {
        Role::TextInput
    };
    harness.get_by_role_and_label(role, label)
}

pub(in crate::dialogs) fn type_into(harness: &mut Harness<'static, Fixture>, label: &str, text: &str) {
    let field = text_input(harness, label);
    field.focus();
    field.type_text(text);
    harness.run_steps(12);
}

pub(in crate::dialogs) fn has(harness: &Harness<'static, Fixture>, text: &str) -> bool {
    harness.query_by_label(text).is_some()
}

pub(in crate::dialogs) fn is_open(harness: &Harness<'static, Fixture>) -> bool {
    has(harness, "Neue Buchung") || has(harness, "Buchung bearbeiten")
}

pub(in crate::dialogs) fn sent<'h>(harness: &'h Harness<'static, Fixture>) -> &'h [StoreCommand] {
    &harness.state().sent
}

/// The booking the last `SaveBooking` carried, with its attempt and what it replaces; it was sent with the fixture's today.
pub(in crate::dialogs) fn saved(
    harness: &Harness<'static, Fixture>,
) -> Option<(SaveId, Option<BookingId>, NewBooking)> {
    match sent(harness).last() {
        Some(StoreCommand::SaveBooking {
            save,
            editing,
            booking,
            today,
        }) => {
            assert_eq!(*today, TODAY);
            Some((*save, *editing, (**booking).clone()))
        }
        _ => None,
    }
}

/// Picks the customer `name` from the open picker list (opening it first).
pub(in crate::dialogs) fn pick(harness: &mut Harness<'static, Fixture>, button: &str, name: &str) {
    click_button(harness, button);
    click_button(harness, name);
}

/// Picks the day `label` ("Mittwoch, 16. Dezember 2026") in the month picker.
pub(in crate::dialogs) fn pick_day(harness: &mut Harness<'static, Fixture>, button: &str, label: &str) {
    click_button(harness, button);
    click_button(harness, label);
}

/// Opens the status list.
pub(in crate::dialogs) fn open_status(harness: &mut Harness<'static, Fixture>) {
    harness.get_by_role_and_label(Role::ComboBox, "Status").click();
    harness.run();
}

/// The names of the sheet's controls from top to bottom, those of the fields only.
pub(in crate::dialogs) fn controls(harness: &Harness<'static, Fixture>) -> Vec<String> {
    let mut found: Vec<(f32, String)> = [Role::Button, Role::ComboBox, Role::TextInput, Role::MultilineTextInput]
        .into_iter()
        .flat_map(|role| harness.query_all_by_role(role))
        .map(|node| (node.rect().top(), node.accesskit_node().label().unwrap_or_default()))
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, label)| label).collect()
}

#[test]
fn a_new_sheet_has_its_title_and_its_fields_in_this_order_in_german() {
    let harness = new_sheet("de");

    assert!(has(&harness, "Neue Buchung"), "title");
    assert_eq!(
        controls(&harness),
        [
            "Kunde, Kunde wählen",
            "Datum, Montag, 14. Dezember 2026",
            "Status",
            "Personen",
            "Titel",
            "Notiz",
            "Abbrechen",
            "Speichern",
        ]
    );
}

#[test]
fn a_new_sheet_is_english_in_english() {
    let harness = new_sheet("en");

    assert!(has(&harness, "New booking"), "title");
    assert_eq!(
        controls(&harness),
        [
            "Customer, Choose customer",
            "Date, Monday 14 December 2026",
            "Status",
            "People",
            "Title",
            "Note",
            "Cancel",
            "Save",
        ]
    );
}

#[test]
fn a_new_booking_is_for_today_confirmed_and_has_no_text_and_the_title_has_the_focus() {
    let harness = new_sheet("de");

    let status = harness.get_by_role_and_label(Role::ComboBox, "Status");
    assert_eq!(status.accesskit_node().value().as_deref(), Some("Bestätigt"));
    for label in ["Personen", "Titel", "Notiz"] {
        assert_eq!(text_input(&harness, label).value().unwrap_or_default(), "", "{label}");
    }
    assert_eq!(focused_name(&harness).as_deref(), Some("Titel"));
    assert!(save_is_disabled(&harness), "no customer yet");
}

#[test]
fn the_edit_sheet_holds_the_stored_values_and_has_delete_on_the_left_of_cancel() {
    let harness = edit_sheet(&stored());

    assert!(has(&harness, "Buchung bearbeiten"));
    assert_eq!(
        controls(&harness),
        [
            "Kunde, Anna Weber",
            "Datum, Sonntag, 20. Dezember 2026",
            "Status",
            "Personen",
            "Titel",
            "Notiz",
            "Löschen",
            "Abbrechen",
            "Speichern",
        ]
    );
    let values: Vec<Option<String>> = ["Personen", "Titel", "Notiz"]
        .iter()
        .map(|l| text_input(&harness, l).value())
        .collect();
    assert_eq!(
        values,
        [
            Some("4".to_owned()),
            Some("Hochzeit".to_owned()),
            Some("Rechnung folgt".to_owned())
        ]
    );
    assert_eq!(
        harness
            .get_by_role_and_label(Role::ComboBox, "Status")
            .accesskit_node()
            .value()
            .as_deref(),
        Some("Bestätigt")
    );
    let delete = harness.get_by_role_and_label(Role::Button, "Löschen").rect();
    let cancel = harness.get_by_role_and_label(Role::Button, "Abbrechen").rect();
    assert!(delete.right() < cancel.left(), "Delete {delete:?}, Cancel {cancel:?}");
}

#[test]
fn the_status_dropdown_lists_every_status_with_its_name_and_sets_the_status() {
    let mut harness = edit_sheet(&stored());

    open_status(&mut harness);
    for name in ["Angefragt", "Bestätigt", "Bezahlt", "Abgeschlossen", "Storniert"] {
        harness.get_by_role_and_label(Role::Button, name);
    }
    click_button(&mut harness, "Bezahlt");
    click_button(&mut harness, "Speichern");

    assert_eq!(saved(&harness).map(|(_, _, booking)| booking.status), Some(Paid));
}

#[test]
fn a_picked_customer_and_a_picked_day_are_what_is_saved() {
    let mut harness = new_sheet("de");

    pick(&mut harness, "Kunde, Kunde wählen", "Bert Braun");
    pick_day(
        &mut harness,
        "Datum, Montag, 14. Dezember 2026",
        "Mittwoch, 16. Dezember 2026",
    );
    type_into(&mut harness, "Personen", " 12 ");
    type_into(&mut harness, "Titel", "Shooting");
    type_into(&mut harness, "Notiz", "Im Park");
    click_button(&mut harness, "Speichern");

    let (save, editing, booking) = saved(&harness).expect("nothing was sent");
    assert_eq!((save, editing), (SaveId(1), None));
    assert_eq!(booking.customer, customer_id(3));
    assert_eq!(booking.day, date(2026, 12, 16));
    assert_eq!(booking.status, Confirmed);
    assert_eq!(
        (
            booking.details.people(),
            booking.details.title(),
            booking.details.note()
        ),
        (Some(12), "Shooting", "Im Park")
    );
    assert_eq!(sent(&harness).len(), 1);
}

#[test]
fn an_edit_sends_the_booking_it_edits_and_keeps_what_was_not_changed() {
    let mut harness = edit_sheet(&stored());

    type_into(&mut harness, "Titel", " neu");
    click_button(&mut harness, "Speichern");

    let (_, editing, booking) = saved(&harness).expect("nothing was sent");
    assert_eq!(editing, Some(stored().booking.id));
    assert_eq!(booking.customer, customer_id(1));
    assert_eq!((booking.day, booking.status), (date(2026, 12, 20), Confirmed));
    assert_eq!(
        (
            booking.details.people(),
            booking.details.title(),
            booking.details.note()
        ),
        (Some(4), "Hochzeit neu", "Rechnung folgt")
    );
}

#[test]
fn an_edit_without_a_change_closes_without_a_command() {
    let mut harness = edit_sheet(&stored());

    click_button(&mut harness, "Speichern");

    assert_eq!(sent(&harness), []);
    assert!(!is_open(&harness));
}

#[test]
fn the_sheet_stays_open_and_locked_until_the_worker_answers_and_closes_on_success() {
    let mut harness = new_sheet("de");
    pick(&mut harness, "Kunde, Kunde wählen", "Anna Weber, 0170 111");
    click_button(&mut harness, "Speichern");

    assert!(is_open(&harness), "closed before the answer");
    assert!(save_is_disabled(&harness), "not locked");
    harness
        .state_mut()
        .dialogs
        .saved(SaveId(1), Ok(SavedId::Booking(stored().booking.id)));
    harness.run();

    assert!(!is_open(&harness));
}

#[test]
fn a_failed_save_says_so_with_the_technical_text_and_keeps_what_was_typed() {
    let mut harness = new_sheet("de");
    pick(&mut harness, "Kunde, Kunde wählen", "Anna Weber, 0170 111");
    type_into(&mut harness, "Titel", "Shooting");
    click_button(&mut harness, "Speichern");

    let cannot_move = "an entry cannot move: the clock skips 02:30 on 2027-03-28";
    harness
        .state_mut()
        .dialogs
        .saved(SaveId(1), Err(Failure::new(FailureKind::Save, cannot_move)));
    harness.run();

    assert!(has(&harness, "Die Buchung konnte nicht gespeichert werden."));
    assert!(has(&harness, cannot_move));
    assert_eq!(text_input(&harness, "Titel").value().as_deref(), Some("Shooting"));
    assert!(!save_is_disabled(&harness), "Save can be tried again");
}

#[test]
fn the_failure_text_is_english_in_english() {
    let mut harness = new_sheet("en");
    pick(&mut harness, "Customer, Choose customer", "Anna Weber, 0170 111");
    click_button(&mut harness, "Save");

    harness
        .state_mut()
        .dialogs
        .saved(SaveId(1), Err(Failure::new(FailureKind::Save, "disk full")));
    harness.run();

    assert!(has(&harness, "The booking could not be saved."));
}

#[test]
fn enter_saves_from_the_people_and_the_title_but_not_from_the_note() {
    for (label, saves) in [("Personen", 1), ("Titel", 1), ("Notiz", 0)] {
        let mut harness = new_sheet("de");
        pick(&mut harness, "Kunde, Kunde wählen", "Anna Weber, 0170 111");
        text_input(&harness, label).focus();
        harness.run();

        press(&mut harness, egui::Key::Enter);

        assert_eq!(sent(&harness).len(), saves, "{label}");
    }
}

#[test]
fn escape_closes_the_sheet_without_saving() {
    let mut harness = edit_sheet(&stored());
    type_into(&mut harness, "Titel", " neu");

    press(&mut harness, egui::Key::Escape);

    assert!(!is_open(&harness));
    assert_eq!(sent(&harness), []);
}

#[test]
fn undo_in_one_sheet_does_not_bring_back_text_of_an_earlier_one() {
    let summary = stored();
    // A new booking after a new booking, and an edit after an edit: each opening has ids of its own.
    for edit in [false, true] {
        let shown = summary.clone();
        let mut harness = if edit { edit_sheet(&summary) } else { new_sheet("de") };
        type_into(&mut harness, "Titel", "getippt");
        click_button(&mut harness, "Abbrechen");
        let directory = Directory::of(people(), vec![summary.clone()]);
        if edit {
            harness.state_mut().dialogs.open_edit_booking(&shown, TODAY, &directory);
        } else {
            harness.state_mut().dialogs.open_new_booking(TODAY);
        }
        harness.run();
        let before = text_input(&harness, "Titel").value();

        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
        harness.run();

        assert_eq!(text_input(&harness, "Titel").value(), before, "edit: {edit}");
    }
}
