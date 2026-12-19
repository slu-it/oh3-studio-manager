//! What the entry sheet does: Save, Delete and its confirmation, Escape and Enter, the overlap warning and the day
//! the app watches for it.

use super::tests::*;
use super::*;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::{BookingId, CalendarEntry, EntryDetails, EntryLink, RawDetails};
use oh3_ui::store::StoreCommand;
use oh3_ui::test_support::{click_button, id, press, save_is_disabled};
use rstest::rstest;

use super::super::tests::Fixture;

pub(super) fn is_open(harness: &Harness<'static, Fixture>) -> bool {
    harness.state().dialogs.is_open()
}

pub(super) fn sent(harness: &Harness<'static, Fixture>) -> Vec<StoreCommand> {
    harness.state().sent.clone()
}

/// The sheet editing `stored`, the app having confirmed `others` besides it.
pub(super) fn edit_sheet(stored: &CalendarEntry, others: Vec<CalendarEntry>) -> Harness<'static, Fixture> {
    let mut entries = others;
    entries.push(stored.clone());
    let stored = stored.clone();
    sheet_in(
        "de",
        egui::vec2(800.0, 1400.0),
        move |dialogs| dialogs.open_edit_entry(&stored),
        entries,
    )
}

/// The `NewEntry` the draft `draft` checks to.
pub(super) fn checked(draft: &EntryDraft) -> Box<oh3_core::NewEntry> {
    Box::new(draft.validate().unwrap())
}

/// The command the sheet sends for its `attempt`-th save (the dialogs count from 1).
pub(super) fn save_of(attempt: u64, editing: Option<EntryId>, entry: Box<oh3_core::NewEntry>) -> StoreCommand {
    StoreCommand::SaveEntry {
        save: oh3_ui::store::SaveId(attempt),
        editing,
        entry,
        today: DAY,
    }
}

pub(super) fn raw(title: &str) -> RawDetails {
    RawDetails {
        title: title.to_owned(),
        ..RawDetails::default()
    }
}

pub(super) fn titled(n: u128, studio: u128, title: &str) -> CalendarEntry {
    CalendarEntry {
        details: EntryDetails::parse(&raw(title)).unwrap(),
        ..entry(n, studio, "10:00", "12:00", "")
    }
}

#[test]
fn saving_a_new_entry_sends_the_checked_values_and_waits_for_the_answer() {
    let mut harness = new_sheet("de", new_draft());
    type_into(&mut harness, "Titel", "  Shooting  ");

    click_button(&mut harness, "Speichern");

    let mut expected = new_draft();
    expected.details = raw("Shooting");
    assert_eq!(sent(&harness), [save_of(1, None, checked(&expected))]);
    assert!(is_open(&harness), "closed before the answer");
}

#[test]
fn saving_a_changed_edit_sends_the_new_values_for_that_entry_and_waits_for_the_answer() {
    let link = EntryLink::Booking(BookingId(uuid::Uuid::from_u128(5)));
    let stored = CalendarEntry {
        link,
        ..titled(7, 1, "Shooting")
    };
    let mut harness = edit_sheet(&stored, Vec::new());
    pick(&mut harness, "Studio", "B");
    type_into(&mut harness, "Titel", " neu");

    click_button(&mut harness, "Speichern");

    let mut expected = EntryDraft::from_entry(&stored);
    expected.studio = Some(id(2));
    expected.link = link;
    expected.details.title = "Shooting neu".to_owned();
    assert_eq!(sent(&harness), [save_of(1, Some(stored.id), checked(&expected))]);
    assert!(is_open(&harness), "closed before the answer");
}

#[test]
fn saving_an_edit_without_a_change_closes_the_sheet_and_sends_nothing() {
    let stored = titled(7, 1, "Shooting");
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
#[case::title(titled(7, 1, "Shooting"), "„Shooting“")]
#[case::time_when_untitled(titled(7, 1, ""), "„10:00–12:00“")]
fn deleting_asks_first_naming_the_entry_and_its_day(#[case] stored: CalendarEntry, #[case] label: &str) {
    let mut harness = edit_sheet(&stored, Vec::new());

    click_button(&mut harness, "Löschen");

    harness.get_by_role_and_label(Role::Label, "Kalendereintrag löschen?");
    harness.get_by_label(&format!(
        "{label} am Montag, 14. Dezember 2026 wird endgültig gelöscht."
    ));
    assert_eq!(sent(&harness), [], "deleted without asking");
    assert!(is_open(&harness));
}

#[test]
fn the_delete_dialog_is_english_in_english() {
    let stored = titled(7, 1, "Shooting");
    let mut harness = sheet_in(
        "en",
        egui::vec2(800.0, 1400.0),
        |dialogs| dialogs.open_edit_entry(&stored),
        Vec::new(),
    );

    click_button(&mut harness, "Delete");

    harness.get_by_role_and_label(Role::Label, "Delete calendar entry?");
    harness.get_by_label("\"Shooting\" on Monday 14 December 2026 will be deleted permanently.");
}

#[test]
fn confirming_the_delete_sends_it_and_closes_the_dialog_and_the_sheet() {
    let stored = titled(7, 1, "Shooting");
    let mut harness = edit_sheet(&stored, Vec::new());
    click_button(&mut harness, "Löschen");

    // Two buttons are named Delete now: the sheet's and the dialog's; the dialog's is the one above everything.
    let delete = harness
        .query_all_by_role_and_label(Role::Button, "Löschen")
        .last()
        .unwrap();
    delete.click();
    harness.run();

    assert_eq!(sent(&harness), [StoreCommand::DeleteEntry(stored.id)]);
    assert!(!is_open(&harness), "the dialog or the sheet is still open");
}

#[test]
fn cancelling_the_delete_keeps_the_sheet_open_with_its_text_and_sends_nothing() {
    let stored = titled(7, 1, "Shooting");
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
    assert!(
        harness.query_by_label("Kalendereintrag löschen?").is_none(),
        "dialog still open"
    );
    assert_eq!(text_field(&harness, "Titel").value().as_deref(), Some("Shooting neu"));
}

#[test]
fn escape_closes_only_the_delete_dialog_and_leaves_the_sheet() {
    let stored = titled(7, 1, "Shooting");
    let mut harness = edit_sheet(&stored, Vec::new());
    click_button(&mut harness, "Löschen");
    harness.get_by_label("Kalendereintrag löschen?");

    press(&mut harness, egui::Key::Escape);

    assert!(
        harness.query_by_label("Kalendereintrag löschen?").is_none(),
        "dialog still open"
    );
    harness.get_by_role_and_label(Role::Label, "Kalendereintrag bearbeiten");
    assert_eq!(sent(&harness), []);
}

/// The lines of the overlap warning: its header and the lines below it, or none.
fn warning(harness: &Harness<'static, Fixture>) -> Vec<String> {
    if harness.query_by_label("Überschneidet sich mit:").is_none() {
        return Vec::new();
    }
    let header = harness.get_by_label("Überschneidet sich mit:").rect();
    let mut lines: Vec<(f32, String)> = harness
        .query_all_by_role(Role::Label)
        .filter(|node| node.rect().top() > header.top() && node.rect().top() < header.bottom() + 400.0)
        .filter_map(|node| node.accesskit_node().value().map(|text| (node.rect().top(), text)))
        .filter(|(_, text)| text.contains('–') && text.contains(':'))
        .collect();
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    lines.into_iter().map(|(_, text)| text).collect()
}

#[test]
fn the_warning_lists_the_overlapping_entries_of_the_same_studio_earliest_first() {
    let late = CalendarEntry {
        time: entry(9, 1, "11:30", "12:30", "").time,
        ..titled(9, 1, "Anna")
    };
    let early = entry(8, 1, "11:00", "12:15", "Shooting");
    let harness = sheet_in(
        "de",
        egui::vec2(800.0, 1400.0),
        |d| d.open_new_entry(new_draft()),
        vec![late, early],
    );

    harness.get_by_label("Überschneidet sich mit:");
    assert_eq!(warning(&harness), ["11:00–12:15 Shooting", "11:30–12:30 Anna"]);
    assert!(!save_is_disabled(&harness), "an overlap is a warning, not an error");
}

#[rstest]
#[case::another_studio(entry(8, 2, "12:00", "13:00", "Fremd"))]
#[case::ends_where_it_starts(entry(8, 1, "11:00", "12:00", "Davor"))]
#[case::starts_where_it_ends(entry(8, 1, "13:00", "14:00", "Danach"))]
fn no_warning_for_an_entry_of_another_studio_or_one_that_only_touches(#[case] other: CalendarEntry) {
    let harness = sheet_in(
        "de",
        egui::vec2(800.0, 1400.0),
        |d| d.open_new_entry(new_draft()),
        vec![other],
    );

    assert_eq!(warning(&harness), Vec::<String>::new());
    assert!(harness.query_by_label("Überschneidet sich mit:").is_none());
}

#[test]
fn an_entry_without_a_title_is_listed_as_entry() {
    let harness = sheet_in(
        "en",
        egui::vec2(800.0, 1400.0),
        |d| d.open_new_entry(new_draft()),
        vec![entry(8, 1, "12:00", "12:30", "")],
    );

    harness.get_by_label("Overlaps with:");
    harness.get_by_label("12:00–12:30 Entry");
}

#[test]
fn the_edited_entry_is_not_its_own_overlap() {
    let stored = titled(7, 1, "Shooting");
    let harness = edit_sheet(&stored, Vec::new());

    assert!(harness.query_by_label("Überschneidet sich mit:").is_none());
}

#[test]
fn the_warning_follows_the_studio_and_the_times_chosen() {
    let others = vec![entry(8, 2, "12:00", "13:00", "Bei B")];
    let mut harness = sheet_in(
        "de",
        egui::vec2(800.0, 1400.0),
        |d| d.open_new_entry(new_draft()),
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
fn an_overlap_on_the_day_after_a_kept_time_over_midnight_has_its_own_date_and_times() {
    let next = DAY.tomorrow().unwrap();
    let mut stored = titled(7, 1, "Nachtschicht");
    stored.time = TimeRange::new(oh3_core::at(DAY, quarter(23, 0)), oh3_core::at(next, quarter(1, 0))).unwrap();
    let mut partner = titled(8, 1, "Frühdienst");
    partner.time = TimeRange::new(oh3_core::at(next, quarter(0, 15)), oh3_core::at(next, quarter(0, 45))).unwrap();

    let harness = edit_sheet(&stored, vec![partner]);

    assert_eq!(warning(&harness), ["Di 15.12. 00:15–00:45 Frühdienst"]);
}

#[test]
fn the_sheets_watch_covers_the_kept_time_over_midnight_as_well_as_the_day() {
    let next = DAY.tomorrow().unwrap();
    let mut stored = titled(7, 1, "Nachtschicht");
    stored.time = TimeRange::new(oh3_core::at(DAY, quarter(23, 0)), oh3_core::at(next, quarter(2, 0))).unwrap();
    let harness = edit_sheet(&stored, Vec::new());
    let watched = harness.state().dialogs.sheet_day().unwrap();
    assert_eq!(watched.end(), oh3_core::at(next, quarter(2, 0)), "kept time's end");
    assert_eq!(watched.start(), oh3_core::day_range(DAY).start(), "day's start");
}

#[test]
fn undo_in_one_entry_sheet_does_not_bring_back_text_of_an_earlier_one() {
    let first = titled(7, 1, "Ärger");
    let second = titled(8, 1, "Shooting");
    let mut harness = edit_sheet(&first, Vec::new());
    type_into(&mut harness, "Titel", " typed");
    click_button(&mut harness, "Abbrechen");
    harness.state_mut().dialogs.open_edit_entry(&second);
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
