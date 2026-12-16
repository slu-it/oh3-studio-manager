//! What the booking sheet does: Save, Delete and its confirmation, Escape and Enter, the overlap warning and the day
//! the app watches for it.

use super::tests::*;
use super::*;
use crate::store::StoreCommand;
use crate::test_support::{click_button, id, press, save_is_disabled};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::{Booking, BookingDetails, RawDetails};
use rstest::rstest;

use super::super::tests::Fixture;

pub(super) fn is_open(harness: &Harness<'static, Fixture>) -> bool {
    harness.state().dialogs.is_open()
}

pub(super) fn sent(harness: &Harness<'static, Fixture>) -> Vec<StoreCommand> {
    harness.state().sent.clone()
}

/// The sheet editing `stored`, the app having confirmed `others` besides it.
pub(super) fn edit_sheet(stored: &Booking, others: Vec<Booking>) -> Harness<'static, Fixture> {
    let mut bookings = others;
    bookings.push(stored.clone());
    let stored = stored.clone();
    sheet_in(
        "de",
        egui::vec2(800.0, 1400.0),
        move |dialogs| dialogs.open_edit_booking(&stored),
        bookings,
    )
}

/// The `NewBooking` the draft `draft` checks to.
pub(super) fn checked(draft: &BookingDraft) -> Box<oh3_core::NewBooking> {
    Box::new(draft.validate().unwrap())
}

/// The command the sheet sends for its `attempt`-th save (the dialogs count from 1).
pub(super) fn save_of(attempt: u64, editing: Option<BookingId>, booking: Box<oh3_core::NewBooking>) -> StoreCommand {
    StoreCommand::SaveBooking {
        save: crate::store::SaveId(attempt),
        editing,
        booking,
    }
}

pub(super) fn raw(title: &str, name: &str) -> RawDetails {
    RawDetails {
        title: title.to_owned(),
        customer_name: name.to_owned(),
        ..RawDetails::default()
    }
}

pub(super) fn titled(n: u128, studio: u128, title: &str, name: &str) -> Booking {
    Booking {
        details: BookingDetails::parse(&raw(title, name)).unwrap(),
        ..booking(n, studio, "10:00", "12:00", "")
    }
}

#[test]
fn saving_a_new_booking_sends_the_checked_values_and_waits_for_the_answer() {
    let mut harness = new_sheet("de", new_draft());
    type_into(&mut harness, "Titel", "  Shooting  ");
    type_into(&mut harness, "Name", "Anna");
    type_into(&mut harness, "Personen", "4");

    click_button(&mut harness, "Speichern");

    let mut expected = new_draft();
    expected.details = RawDetails {
        people: "4".to_owned(),
        ..raw("Shooting", "Anna")
    };
    assert_eq!(sent(&harness), [save_of(1, None, checked(&expected))]);
    assert!(is_open(&harness), "closed before the answer");
}

#[test]
fn saving_a_changed_edit_sends_the_new_values_for_that_booking_and_waits_for_the_answer() {
    let stored = titled(7, 1, "Shooting", "");
    let mut harness = edit_sheet(&stored, Vec::new());
    pick(&mut harness, "Studio", "B");
    type_into(&mut harness, "Titel", " neu");

    click_button(&mut harness, "Speichern");

    let mut expected = BookingDraft::from_booking(&stored);
    expected.studio = Some(id(2));
    expected.details.title = "Shooting neu".to_owned();
    assert_eq!(sent(&harness), [save_of(1, Some(stored.id), checked(&expected))]);
    assert!(is_open(&harness), "closed before the answer");
}

#[test]
fn saving_an_edit_without_a_change_closes_the_sheet_and_sends_nothing() {
    let stored = titled(7, 1, "Shooting", "Anna");
    let mut harness = edit_sheet(&stored, Vec::new());

    click_button(&mut harness, "Speichern");

    assert_eq!(sent(&harness), []);
    assert!(!is_open(&harness));
}

#[rstest]
#[case::cancel_button(false)]
#[case::escape(true)]
fn cancel_and_escape_close_the_sheet_without_a_command_even_with_typed_text(#[case] escape: bool) {
    let mut harness = new_sheet("de", new_draft());
    type_into(&mut harness, "Titel", "Umbau");

    if escape {
        press(&mut harness, egui::Key::Escape);
    } else {
        click_button(&mut harness, "Abbrechen");
    }

    assert_eq!(sent(&harness), []);
    assert!(!is_open(&harness));
}

#[test]
fn a_click_on_the_backdrop_does_not_close_the_sheet() {
    let mut harness = new_sheet("de", new_draft());
    type_into(&mut harness, "Titel", "Umbau");

    harness.hover_at(egui::pos2(5.0, 5.0));
    harness.run();
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: egui::pos2(5.0, 5.0),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        harness.step();
    }
    harness.run();

    assert!(is_open(&harness));
    assert_eq!(text_field(&harness, "Titel").value().as_deref(), Some("Umbau"));
}

#[test]
fn escape_closes_an_open_dropdown_and_leaves_the_sheet() {
    let mut harness = new_sheet("de", new_draft());
    point_at(&mut harness, Role::ComboBox, "Studio");
    harness.get_by_role_and_label(Role::Button, "B");

    press(&mut harness, egui::Key::Escape);

    assert!(
        harness.query_by_role_and_label(Role::Button, "B").is_none(),
        "list still open"
    );
    assert!(is_open(&harness), "the sheet closed with the list");
}

#[test]
fn escape_closes_the_month_picker_and_leaves_the_sheet() {
    let mut harness = new_sheet("de", new_draft());
    point_at(&mut harness, Role::Button, "Datum, Montag, 14. Dezember 2026");
    harness.get_by_role_and_label(Role::Button, "Nächster Monat");

    press(&mut harness, egui::Key::Escape);

    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Nächster Monat")
            .is_none(),
        "picker still open"
    );
    assert!(is_open(&harness), "the sheet closed with the picker");
}

#[rstest]
#[case::title(titled(7, 1, "Shooting", "Anna"), "„Shooting“")]
#[case::customer_when_untitled(titled(7, 1, "", "Anna"), "„Anna“")]
#[case::time_when_neither(titled(7, 1, "", ""), "„10:00–12:00“")]
fn deleting_asks_first_naming_the_booking_and_its_day(#[case] stored: Booking, #[case] label: &str) {
    let mut harness = edit_sheet(&stored, Vec::new());

    click_button(&mut harness, "Löschen");

    harness.get_by_role_and_label(Role::Label, "Termin löschen?");
    harness.get_by_label(&format!(
        "{label} am Montag, 14. Dezember 2026 wird endgültig gelöscht."
    ));
    assert_eq!(sent(&harness), [], "deleted without asking");
    assert!(is_open(&harness));
}

#[test]
fn the_delete_dialog_is_english_in_english() {
    let stored = titled(7, 1, "Shooting", "");
    let mut harness = sheet_in(
        "en",
        egui::vec2(800.0, 1400.0),
        |dialogs| dialogs.open_edit_booking(&stored),
        Vec::new(),
    );

    click_button(&mut harness, "Delete");

    harness.get_by_role_and_label(Role::Label, "Delete booking?");
    harness.get_by_label("\"Shooting\" on Monday 14 December 2026 will be deleted permanently.");
}

#[test]
fn confirming_the_delete_sends_it_and_closes_the_dialog_and_the_sheet() {
    let stored = titled(7, 1, "Shooting", "");
    let mut harness = edit_sheet(&stored, Vec::new());
    click_button(&mut harness, "Löschen");

    // Two buttons are named Delete now: the sheet's and the dialog's; the dialog's is the one above everything.
    let delete = harness
        .query_all_by_role_and_label(Role::Button, "Löschen")
        .last()
        .unwrap();
    delete.click();
    harness.run();

    assert_eq!(sent(&harness), [StoreCommand::DeleteBooking(stored.id)]);
    assert!(!is_open(&harness), "the dialog or the sheet is still open");
}

#[test]
fn cancelling_the_delete_keeps_the_sheet_open_with_its_text_and_sends_nothing() {
    let stored = titled(7, 1, "Shooting", "");
    let mut harness = edit_sheet(&stored, Vec::new());
    type_into(&mut harness, "Titel", " neu");
    click_button(&mut harness, "Löschen");

    harness
        .query_all_by_role_and_label(Role::Button, "Abbrechen")
        .last()
        .unwrap()
        .click();
    harness.run();

    assert_eq!(sent(&harness), []);
    assert!(harness.query_by_label("Termin löschen?").is_none(), "dialog still open");
    assert_eq!(text_field(&harness, "Titel").value().as_deref(), Some("Shooting neu"));
}

#[test]
fn escape_closes_only_the_delete_dialog_and_leaves_the_sheet() {
    let stored = titled(7, 1, "Shooting", "");
    let mut harness = edit_sheet(&stored, Vec::new());
    click_button(&mut harness, "Löschen");
    harness.get_by_label("Termin löschen?");

    press(&mut harness, egui::Key::Escape);

    assert!(harness.query_by_label("Termin löschen?").is_none(), "dialog still open");
    harness.get_by_role_and_label(Role::Label, "Termin bearbeiten");
    assert_eq!(sent(&harness), []);
}

/// The lines of the overlap warning: its header and the entries below it, or none.
fn warning(harness: &Harness<'static, Fixture>) -> Vec<String> {
    if harness.query_by_label("Überschneidet sich mit:").is_none() {
        return Vec::new();
    }
    let header = harness.get_by_label("Überschneidet sich mit:").rect();
    let mut lines: Vec<(f32, String)> = harness
        .query_all_by_role(Role::Label)
        .filter(|node| node.rect().top() > header.top() && node.rect().top() < header.bottom() + 400.0)
        .filter_map(|node| node.accesskit_node().value().map(|text| (node.rect().top(), text)))
        .filter(|(_, text)| text.contains('–') && text.chars().next().is_some_and(|c| c.is_ascii_digit()))
        .collect();
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    lines.into_iter().map(|(_, text)| text).collect()
}

#[test]
fn the_warning_lists_the_overlapping_bookings_of_the_same_studio_earliest_first() {
    let late = Booking {
        time: booking(9, 1, "11:30", "12:30", "").time,
        ..titled(9, 1, "", "Anna")
    };
    let early = booking(8, 1, "11:00", "12:15", "Shooting");
    let harness = sheet_in(
        "de",
        egui::vec2(800.0, 1400.0),
        |d| d.open_new_booking(new_draft()),
        vec![late, early],
    );

    harness.get_by_label("Überschneidet sich mit:");
    assert_eq!(warning(&harness), ["11:00–12:15 Shooting", "11:30–12:30 Anna"]);
    assert!(!save_is_disabled(&harness), "an overlap is a warning, not an error");
}

#[rstest]
#[case::another_studio(booking(8, 2, "12:00", "13:00", "Fremd"))]
#[case::ends_where_it_starts(booking(8, 1, "11:00", "12:00", "Davor"))]
#[case::starts_where_it_ends(booking(8, 1, "13:00", "14:00", "Danach"))]
fn no_warning_for_a_booking_of_another_studio_or_one_that_only_touches(#[case] other: Booking) {
    let harness = sheet_in(
        "de",
        egui::vec2(800.0, 1400.0),
        |d| d.open_new_booking(new_draft()),
        vec![other],
    );

    assert_eq!(warning(&harness), Vec::<String>::new());
    assert!(harness.query_by_label("Überschneidet sich mit:").is_none());
}

#[test]
fn a_booking_without_a_title_or_customer_is_listed_as_booking() {
    let harness = sheet_in(
        "en",
        egui::vec2(800.0, 1400.0),
        |d| d.open_new_booking(new_draft()),
        vec![booking(8, 1, "12:00", "12:30", "")],
    );

    harness.get_by_label("Overlaps with:");
    harness.get_by_label("12:00–12:30 Booking");
}

#[test]
fn the_edited_booking_is_not_its_own_overlap() {
    let stored = titled(7, 1, "Shooting", "");
    let harness = edit_sheet(&stored, Vec::new());

    assert!(harness.query_by_label("Überschneidet sich mit:").is_none());
}

#[test]
fn the_warning_follows_the_studio_and_the_times_chosen() {
    let others = vec![booking(8, 2, "12:00", "13:00", "Bei B")];
    let mut harness = sheet_in(
        "de",
        egui::vec2(800.0, 1400.0),
        |d| d.open_new_booking(new_draft()),
        others,
    );
    assert_eq!(warning(&harness), Vec::<String>::new());

    pick(&mut harness, "Studio", "B");

    assert_eq!(warning(&harness), ["12:00–13:00 Bei B"]);
}

#[test]
fn the_sheets_day_is_watched_while_it_is_open_and_not_after() {
    let mut harness = new_sheet("de", new_draft());
    assert_eq!(
        harness.state().dialogs.sheet_day(),
        Some(oh3_core::day_range(DAY)),
        "open"
    );

    click_button(&mut harness, "Abbrechen");

    assert_eq!(harness.state().dialogs.sheet_day(), None, "closed");
}

#[test]
fn undo_in_one_booking_sheet_does_not_bring_back_text_of_an_earlier_one() {
    let first = titled(7, 1, "Ärger", "");
    let second = titled(8, 1, "Shooting", "");
    let mut harness = edit_sheet(&first, Vec::new());
    type_into(&mut harness, "Titel", " typed");
    click_button(&mut harness, "Abbrechen");
    harness.state_mut().dialogs.open_edit_booking(&second);
    harness.run();
    assert_eq!(
        text_field(&harness, "Titel").value().as_deref(),
        Some("Shooting"),
        "setup"
    );

    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run();

    assert_eq!(text_field(&harness, "Titel").value().as_deref(), Some("Shooting"));
}
