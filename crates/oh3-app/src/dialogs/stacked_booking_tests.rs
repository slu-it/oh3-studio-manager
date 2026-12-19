//! View tests of the booking sheet opened above the entry sheet to add a booking: who gets the saved booking, which sheet a
//! key is for, and what each of the two waits for. The customer sheet above both is in `three_sheets_tests.rs`.

use super::entry_sheet::tests::{confirm, entry, has_text, point_at};
use super::layer_tests::{
    TALL, hold_frame, keep_holding_escape, key_frame, open_layer_and_press, release_escape_and_press_enter,
};
use super::tests::{Fixture, focused, harness_with};
use super::*;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::{BookingStatus, Customer, EntryLink};
use oh3_ui::store::{FailureKind, SaveId, SavedId};
use oh3_ui::test_support::{booked, click_button, customer, customer_id, press};
use rstest::rstest;

pub(super) const ADD: &str = "Neue Buchung …";
const DAY_BUTTON: &str = "Datum, Montag, 14. Dezember 2026";
pub(super) const ENTRY_FAILED: &str = "Der Kalendereintrag konnte nicht gespeichert werden.";
pub(super) const BOOKING_FAILED: &str = "Die Buchung konnte nicht gespeichert werden.";

pub(super) const BOOKING: BookingId = BookingId(uuid::Uuid::from_u128(20));
pub(super) const SAVED: SavedId = SavedId::Booking(BOOKING);

const fn in_booking(n: u128) -> EntryLink {
    EntryLink::Booking(BookingId(uuid::Uuid::from_u128(n)))
}

const fn own(n: u128) -> EntryLink {
    EntryLink::Standalone(Some(customer_id(n)))
}

/// Anna (1) and Carla (3), who was deleted, with the bookings 5, Anna's, and 6, Carla's, on the 14th.
fn directory() -> Directory {
    let day = jiff::civil::date(2026, 12, 14);
    let carla = Customer {
        archived: true,
        ..customer(3, "Carla", "", "")
    };
    Directory::of(
        vec![customer(1, "Anna", "", ""), carla],
        vec![
            booked(5, 1, day, BookingStatus::Editing, "", "2"),
            booked(6, 3, day, BookingStatus::Editing, "", ""),
        ],
    )
}

/// The sheet of an entry with `link` on the 14th, its title changed to "Shooting neu".
fn entry_sheet(link: EntryLink) -> Harness<'static, Fixture> {
    let stored = CalendarEntry {
        link,
        ..entry(7, 1, "10:00", "11:00", "Shooting")
    };
    let open = |dialogs: &mut Dialogs| dialogs.open_edit_entry(&stored);
    let mut harness = harness_with("de", TALL, open, |fixture| {
        confirm(fixture, Vec::new());
        fixture.directory = directory();
    });
    type_in_last(&mut harness, "Titel", " neu");
    harness
}

/// [`entry_sheet`] with the booking sheet above it, opened from the list of bookings.
pub(super) fn stacked(link: EntryLink) -> Harness<'static, Fixture> {
    let mut harness = entry_sheet(link);
    point_at(&mut harness, Role::ComboBox, "Buchung");
    point_at(&mut harness, Role::Button, ADD);
    harness
}

/// Types `text` into the field `label` of the topmost sheet that has one.
pub(super) fn type_in_last(harness: &mut Harness<'static, Fixture>, label: &str, text: &str) {
    let field = harness.query_all_by_role_and_label(Role::TextInput, label).last();
    let field = field.expect("no such field");
    field.focus();
    field.type_text(text);
    harness.run();
}

/// The values of the fields `label`, the lowest sheet's first.
fn values(harness: &Harness<'static, Fixture>, label: &str) -> Vec<String> {
    harness
        .query_all_by_role_and_label(Role::TextInput, label)
        .map(|field| field.value().unwrap_or_default())
        .collect()
}

pub(super) fn saves(harness: &Harness<'static, Fixture>) -> Vec<String> {
    let name = |command: &StoreCommand| match command {
        StoreCommand::SaveCustomer { save, .. } => format!("customer {}", save.0),
        StoreCommand::SaveBooking { save, .. } => format!("booking {}", save.0),
        StoreCommand::SaveEntry { save, .. } => format!("entry {}", save.0),
        other => format!("{other:?}"),
    };
    harness.state().sent.iter().map(name).collect()
}

/// The link of the entry the last save carries.
pub(super) fn saved_link(harness: &Harness<'static, Fixture>) -> Option<EntryLink> {
    match harness.state().sent.last() {
        Some(StoreCommand::SaveEntry { entry, .. }) => Some(entry.link),
        _ => None,
    }
}

pub(super) fn booking_sheet_is_open(harness: &Harness<'static, Fixture>) -> bool {
    has_text(harness, "Neue Buchung")
}

pub(super) fn entry_sheet_is_open(harness: &Harness<'static, Fixture>) -> bool {
    has_text(harness, "Kalendereintrag bearbeiten")
}

/// What the entry sheet's booking dropdown shows.
pub(super) fn booking_shown(harness: &Harness<'static, Fixture>) -> String {
    let dropdown = harness.get_by_role_and_label(Role::ComboBox, "Buchung");
    dropdown.value().unwrap_or_default()
}

/// What the customer pickers show, the lowest sheet's first.
pub(super) fn customers_shown(harness: &Harness<'static, Fixture>) -> Vec<String> {
    harness
        .query_all_by_role(Role::Button)
        .filter_map(|node| node.accesskit_node().label())
        .filter(|name| name.starts_with("Kunde, "))
        .collect()
}

fn focused_combo(harness: &Harness<'static, Fixture>) -> bool {
    harness
        .get_by_role_and_label(Role::ComboBox, "Buchung")
        .accesskit_node()
        .is_focused()
}

pub(super) fn refused() -> Failure {
    Failure::new(FailureKind::Save, "database is locked")
}

pub(super) fn answer(harness: &mut Harness<'static, Fixture>, save: u64, result: Result<SavedId, Failure>) {
    harness.state_mut().dialogs.saved(SaveId(save), result);
    harness.run();
}

/// [`stacked`] above an entry of Anna's, the booking titled "Hochzeit" sent to the worker as attempt 1.
fn saving() -> Harness<'static, Fixture> {
    let mut harness = stacked(own(1));
    type_in_last(&mut harness, "Titel", "Hochzeit");
    press(&mut harness, egui::Key::Enter);
    assert_eq!(saves(&harness), ["booking 1"], "setup");
    harness
}

#[rstest]
#[case::of_the_entrys_customer(own(1), "Kunde, Anna")]
#[case::of_nobody(EntryLink::Standalone(None), "Kunde, Kunde wählen")]
#[case::of_its_bookings_customer(in_booking(5), "Kunde, Anna")]
// A deleted customer gets no new booking.
#[case::of_a_deleted_customer(own(3), "Kunde, Kunde wählen")]
#[case::of_its_bookings_deleted_customer(in_booking(6), "Kunde, Kunde wählen")]
fn a_new_booking_opens_its_sheet_above_for_the_entrys_customer_on_its_day(
    #[case] link: EntryLink,
    #[case] customer: &str,
) {
    let harness = stacked(link);

    assert!(booking_sheet_is_open(&harness) && entry_sheet_is_open(&harness));
    assert_eq!(customers_shown(&harness).last().map(String::as_str), Some(customer));
    let mut days = harness.query_all_by_role_and_label(Role::Button, DAY_BUTTON);
    let day = days.next_back().expect("not on the entry's day");
    assert!(day.accesskit_node().is_disabled(), "the day can be changed");
    assert_eq!(values(&harness, "Titel"), ["Shooting neu", ""]);
    assert_eq!(focused(&harness).as_deref(), Some("Titel"));
    assert!(!has_text(&harness, "Bitte einen Kunden wählen"), "an error at once");
    assert_eq!(saves(&harness), Vec::<String>::new());
}

#[test]
fn the_new_booking_is_on_the_day_the_entry_was_moved_to() {
    let mut harness = entry_sheet(own(1));
    click_button(&mut harness, DAY_BUTTON);
    click_button(&mut harness, "Dienstag, 15. Dezember 2026");
    point_at(&mut harness, Role::ComboBox, "Buchung");
    point_at(&mut harness, Role::Button, ADD);

    press(&mut harness, egui::Key::Enter);

    let Some(StoreCommand::SaveBooking { booking, editing, .. }) = harness.state().sent.last() else {
        panic!("{:?}", saves(&harness))
    };
    assert_eq!((booking.day, *editing), (jiff::civil::date(2026, 12, 15), None));
    assert_eq!(booking.customer, customer_id(1));
}

#[test]
fn a_saved_booking_is_selected_in_the_entry_sheet_also_when_its_list_never_comes() {
    let mut harness = stacked(own(1));
    type_in_last(&mut harness, "Titel", "Hochzeit");
    type_in_last(&mut harness, "Personen", "4");
    press(&mut harness, egui::Key::Enter);
    assert_eq!(booking_shown(&harness), "Ohne Buchung", "before the answer");

    answer(&mut harness, 1, Ok(SAVED));

    assert!(!booking_sheet_is_open(&harness), "still open");
    assert_eq!(booking_shown(&harness), "Bestätigt, Hochzeit, Anna, 4 Personen");
    // The booking's item names customer and people; the customer field is gone.
    assert!(harness.query_by_role_and_label(Role::Label, "Kunde").is_none());
    assert!(focused_combo(&harness), "{:?}", focused(&harness));
    let day = harness.get_by_role_and_label(Role::Button, DAY_BUTTON);
    assert!(day.accesskit_node().is_disabled());
    click_button(&mut harness, "Speichern");
    assert_eq!(saves(&harness), ["booking 1", "entry 2"]);
    assert_eq!(saved_link(&harness), Some(EntryLink::Booking(BOOKING)));
}

#[test]
fn the_list_with_the_new_booking_takes_over_from_what_was_given() {
    let mut harness = saving();
    answer(&mut harness, 1, Ok(SAVED));
    let day = jiff::civil::date(2026, 12, 14);

    let listed = booked(20, 1, day, BookingStatus::Done, "Gala", "");
    harness.state_mut().directory.replace_bookings(vec![listed]);
    harness.run();

    assert_eq!(booking_shown(&harness), "Abgeschlossen, Gala, Anna");
}

#[test]
fn a_new_booking_that_is_cancelled_already_is_selected_and_listed_too() {
    let mut harness = stacked(own(1));
    point_at(&mut harness, Role::ComboBox, "Status");
    point_at(&mut harness, Role::Button, "Storniert");
    let save = harness.query_all_by_role_and_label(Role::Button, "Speichern").last();
    save.expect("no Save").click();
    harness.run();

    answer(&mut harness, 1, Ok(SAVED));

    assert_eq!(booking_shown(&harness), "Storniert, Anna");
    point_at(&mut harness, Role::ComboBox, "Buchung");
    harness.get_by_role_and_label(Role::Button, "Storniert, Anna");
}

#[test]
fn without_its_list_the_new_booking_can_be_left_and_picked_again() {
    let mut harness = saving();
    answer(&mut harness, 1, Ok(SAVED));

    point_at(&mut harness, Role::ComboBox, "Buchung");
    point_at(&mut harness, Role::Button, "Ohne Buchung");
    assert_eq!(customers_shown(&harness), ["Kunde, Anna"]);
    point_at(&mut harness, Role::ComboBox, "Buchung");
    point_at(&mut harness, Role::Button, "Bestätigt, Hochzeit, Anna");

    assert_eq!(booking_shown(&harness), "Bestätigt, Hochzeit, Anna");
}

#[rstest]
fn a_booking_sheet_left_without_saving_changes_nothing_below_and_gives_the_focus_back(
    #[values(true, false)] escape: bool,
    #[values((own(1), "Ohne Buchung"), (in_booking(5), "Nachbearbeitung, Anna, 2 Personen"))] (link, shown): (
        EntryLink,
        &str,
    ),
) {
    let mut harness = stacked(link);
    type_in_last(&mut harness, "Titel", "Hochzeit");

    if escape {
        press(&mut harness, egui::Key::Escape);
    } else {
        let cancel = harness.query_all_by_role_and_label(Role::Button, "Abbrechen").last();
        cancel.expect("no Cancel").click();
        harness.run();
    }

    assert!(
        !booking_sheet_is_open(&harness) && entry_sheet_is_open(&harness),
        "one layer at a time"
    );
    assert_eq!(booking_shown(&harness), shown);
    assert_eq!(values(&harness, "Titel"), ["Shooting neu"]);
    assert!(focused_combo(&harness), "{:?}", focused(&harness));
    press(&mut harness, egui::Key::Escape);
    assert!(
        !entry_sheet_is_open(&harness),
        "the second Escape is for the entry sheet"
    );
    assert_eq!(saves(&harness), Vec::<String>::new());
}

#[test]
fn an_entry_sheet_cancelled_after_its_new_booking_was_saved_leaves_the_booking() {
    let mut harness = saving();
    answer(&mut harness, 1, Ok(SAVED));

    press(&mut harness, egui::Key::Escape);

    assert!(!harness.state().dialogs.is_open());
    assert_eq!(saves(&harness), ["booking 1"]);
}

#[test]
fn a_refused_booking_stays_open_above_the_entry_sheet_and_can_be_saved_again() {
    let mut harness = saving();

    answer(&mut harness, 1, Err(refused()));

    assert!(has_text(&harness, BOOKING_FAILED) && !has_text(&harness, ENTRY_FAILED));
    assert_eq!(booking_shown(&harness), "Ohne Buchung");
    press(&mut harness, egui::Key::Enter);
    assert_eq!(saves(&harness), ["booking 1", "booking 2"]);
    answer(&mut harness, 2, Ok(SAVED));
    assert_eq!(booking_shown(&harness), "Bestätigt, Hochzeit, Anna");
}

#[test]
fn with_nothing_focused_enter_in_the_booking_sheet_is_not_for_the_entry_below() {
    let mut harness = stacked(EntryLink::Standalone(None));
    // Nothing has the focus: Enter would save either sheet, so only the layer above decides.
    harness.ctx.memory_mut(egui::Memory::stop_text_input);
    harness.run();
    assert_eq!(focused(&harness), None, "setup");

    press(&mut harness, egui::Key::Enter);

    assert!(
        has_text(&harness, "Bitte einen Kunden wählen"),
        "not for the booking sheet"
    );
    assert_eq!(saves(&harness), Vec::<String>::new());
}

#[rstest]
fn a_key_while_the_booking_sheet_opens_is_not_for_the_entry_sheet(
    #[values(egui::Key::Enter, egui::Key::Escape)] key: egui::Key,
    #[values(0, 1, 2)] after: usize,
) {
    let mut harness = entry_sheet(EntryLink::Standalone(None));
    point_at(&mut harness, Role::ComboBox, "Buchung");

    open_layer_and_press(&mut harness, ADD, key, after);

    assert_eq!(
        values(&harness, "Titel").first().map(String::as_str),
        Some("Shooting neu")
    );
    assert_eq!(saves(&harness), Vec::<String>::new());
    assert!(booking_sheet_is_open(&harness) || key == egui::Key::Escape);
}

#[rstest]
fn an_enter_or_escape_in_the_frames_after_the_answer_is_not_for_the_entry_sheet(
    #[values(egui::Key::Enter, egui::Key::Escape)] key: egui::Key,
    #[values(1, 2)] frame: u8,
) {
    let mut harness = saving();
    harness.state_mut().dialogs.saved(SaveId(1), Ok(SAVED));

    for _ in 1..frame {
        harness.step();
    }
    key_frame(&mut harness, key);
    harness.run();

    assert_eq!(saves(&harness), ["booking 1"]);
    assert!(entry_sheet_is_open(&harness));
    assert!(!has_text(&harness, ADD), "the list is open again");
}

#[rstest]
#[case::since_the_save(false)]
#[case::pressed_again_as_the_sheet_closed(true)]
fn a_held_enter_does_not_open_the_list_again_after_the_booking_was_saved(#[case] again: bool) {
    let mut harness = stacked(own(1));
    if again {
        key_frame(&mut harness, egui::Key::Enter);
    } else {
        hold_frame(&mut harness, egui::Key::Enter);
    }
    assert_eq!(saves(&harness), ["booking 1"], "setup");
    harness.state_mut().dialogs.saved(SaveId(1), Ok(SAVED));
    if again {
        hold_frame(&mut harness, egui::Key::Enter);
    }
    harness.run();

    for _ in 0..3 {
        hold_frame(&mut harness, egui::Key::Enter);
        harness.step();
        assert!(focused_combo(&harness), "{:?}", focused(&harness));
    }

    assert_eq!(saves(&harness), ["booking 1"]);
    assert!(!has_text(&harness, ADD), "the list is open again");
}

#[test]
fn after_an_escape_held_on_the_booking_sheet_enter_opens_the_list_and_does_not_save() {
    let mut harness = stacked(own(1));
    hold_frame(&mut harness, egui::Key::Escape);
    harness.run_steps(8);
    assert!(!booking_sheet_is_open(&harness), "setup");

    keep_holding_escape(&mut harness);
    assert!(entry_sheet_is_open(&harness), "the held key closed it too");
    assert!(focused_combo(&harness), "{:?}", focused(&harness));
    release_escape_and_press_enter(&mut harness);

    assert_eq!(saves(&harness), Vec::<String>::new());
    assert!(has_text(&harness, ADD), "Enter does not open the list");
}

#[rstest]
#[case::a_new_one(|dialogs: &mut Dialogs| dialogs.open_new_booking(jiff::civil::date(2026, 12, 14)))]
#[case::an_edit(|dialogs: &mut Dialogs| {
    let summary = booked(5, 1, jiff::civil::date(2026, 12, 14), BookingStatus::Editing, "", "2");
    dialogs.open_edit_booking(&summary);
})]
fn a_booking_sheet_that_no_entry_asked_for_hands_its_booking_to_none_and_has_a_free_day(
    #[case] open: fn(&mut Dialogs),
) {
    let mut harness = stacked(own(1));
    press(&mut harness, egui::Key::Escape);
    open(&mut harness.state_mut().dialogs);
    harness.run();
    let days = harness.query_all_by_role_and_label(Role::Button, DAY_BUTTON);
    assert!(days.map(|day| day.accesskit_node().is_disabled()).eq([false, false]));
    if let Some(picker) = harness.query_by_role_and_label(Role::Button, "Kunde, Kunde wählen") {
        picker.click();
        harness.run();
        click_button(&mut harness, "Anna");
    }
    type_in_last(&mut harness, "Titel", "Gala");
    press(&mut harness, egui::Key::Enter);
    assert_eq!(saves(&harness), ["booking 1"], "setup");

    answer(&mut harness, 1, Ok(SAVED));

    assert_eq!(booking_shown(&harness), "Ohne Buchung");
}

#[test]
fn a_booking_added_for_the_entry_opens_no_page_also_after_a_new_booking_sheet_was_left() {
    let mut harness = stacked(own(1));
    press(&mut harness, egui::Key::Escape);
    // As the Bookings page opens a new-booking sheet: it sets the flag that its saved booking opens a page, and leaving it
    // must not leave the flag for the booking added from the entry sheet.
    harness
        .state_mut()
        .dialogs
        .open_new_booking(jiff::civil::date(2026, 12, 14));
    harness.run();
    press(&mut harness, egui::Key::Escape);
    assert!(!booking_sheet_is_open(&harness), "setup");
    point_at(&mut harness, Role::ComboBox, "Buchung");
    point_at(&mut harness, Role::Button, ADD);
    type_in_last(&mut harness, "Titel", "Gala");
    press(&mut harness, egui::Key::Enter);
    assert_eq!(saves(&harness), ["booking 1"], "setup");

    answer(&mut harness, 1, Ok(SAVED));

    assert_eq!(booking_shown(&harness), "Bestätigt, Gala, Anna");
    assert_eq!(harness.state_mut().dialogs.take_booking_to_open(), None);
}

#[test]
fn undo_in_a_new_booking_does_not_bring_back_the_text_of_the_one_before() {
    let mut harness = stacked(own(1));
    type_in_last(&mut harness, "Titel", "Hochzeit");
    // egui makes a text one to come back to once it has stood for a second.
    harness.run_steps(12);
    press(&mut harness, egui::Key::Escape);
    point_at(&mut harness, Role::ComboBox, "Buchung");
    point_at(&mut harness, Role::Button, ADD);
    assert_eq!(values(&harness, "Titel"), ["Shooting neu", ""], "setup");

    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run();

    assert_eq!(values(&harness, "Titel"), ["Shooting neu", ""]);
}
