//! View tests of the entry sheet: what it shows, its fields and their errors. What Save, Delete, Escape and Enter
//! do, and the overlap warning, are in `flow_tests.rs`.

use oh3_core::TypePattern;
use rstest::rstest;

use super::super::Dialogs;
use super::super::tests::{Fixture, harness_with};
use super::*;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use jiff::civil::{Date, date};
use oh3_core::{CalendarEntry, EntryDetails, RawDetails, StudioColor, at};
use oh3_ui::test_support::{coloured, id, kind, save_is_disabled, type_id};

pub(super) const DAY: Date = date(2026, 12, 14);

pub(super) fn quarter(hour: u8, minute: u8) -> Quarter {
    Quarter::from_hm(hour, minute).unwrap()
}

/// A new entry's draft at 12:00 to 13:00 on [`DAY`] in studio 1 (A).
pub(in crate::dialogs) fn new_draft() -> EntryDraft {
    EntryDraft::new_at(Some(id(1)), DAY, quarter(12, 0))
}

/// Entry `n` of studio `studio` from `start` to `end` ("HH:MM") on [`DAY`], titled `title`.
pub(in crate::dialogs) fn entry(n: u128, studio: u128, start: &str, end: &str, title: &str) -> CalendarEntry {
    let time = |text: &str| {
        let (hour, minute) = text.split_once(':').unwrap();
        at(DAY, quarter(hour.parse().unwrap(), minute.parse().unwrap()))
    };
    CalendarEntry {
        id: EntryId(uuid::Uuid::from_u128(n)),
        studio: id(studio),
        kind: None,
        time: TimeRange::new(time(start), time(end)).unwrap(),
        link: oh3_core::EntryLink::Standalone(None),
        details: EntryDetails::parse(&RawDetails {
            title: title.to_owned(),
            ..RawDetails::default()
        })
        .unwrap(),
    }
}

/// The app's confirmed lists in the sheet's tests: studios A (blue) and B (orange), the types Event and Blockiert.
pub(in crate::dialogs) fn confirm(fixture: &mut Fixture, entries: Vec<CalendarEntry>) {
    fixture.studios = vec![
        coloured(1, "A", StudioColor::Blue),
        coloured(2, "B", StudioColor::Orange),
    ];
    fixture.types = vec![
        kind(1, "Event", TypePattern::Plain),
        kind(2, "Blockiert", TypePattern::Stripes),
    ];
    fixture.entries = entries;
}

/// The sheet for a new entry from `draft` in `locale`, in a window tall enough to show every field.
pub(super) fn new_sheet(locale: &str, draft: EntryDraft) -> Harness<'static, Fixture> {
    sheet_in(
        locale,
        egui::vec2(800.0, 1400.0),
        |dialogs| dialogs.open_new_entry(draft),
        Vec::new(),
    )
}

/// The sheet opened by `open` in a window of `size`, the app having confirmed `entries`.
pub(super) fn sheet_in(
    locale: &str,
    size: egui::Vec2,
    open: impl FnOnce(&mut Dialogs),
    entries: Vec<CalendarEntry>,
) -> Harness<'static, Fixture> {
    harness_with(locale, size, open, |fixture| confirm(fixture, entries))
}

pub(in crate::dialogs) fn text_field<'h>(
    harness: &'h Harness<'static, Fixture>,
    label: &'h str,
) -> egui_kittest::Node<'h> {
    harness.get_by_role_and_label(Role::TextInput, label)
}

/// Types `text` into the field labelled `label` and runs the frames that follow.
pub(in crate::dialogs) fn type_into(harness: &mut Harness<'static, Fixture>, label: &str, text: &str) {
    let field = text_field(harness, label);
    field.focus();
    field.type_text(text);
    harness.run();
}

/// The value shown by the dropdown labelled `label`.
pub(super) fn combo_value(harness: &Harness<'static, Fixture>, label: &str) -> String {
    harness
        .get_by_role_and_label(Role::ComboBox, label)
        .value()
        .unwrap_or_default()
}

/// Presses and releases the primary button at the centre of the node `role` named `label`: the way a pointer clicks
/// a dropdown (an accessibility click does not open one) or an item of its list.
pub(in crate::dialogs) fn point_at(harness: &mut Harness<'static, Fixture>, role: Role, label: &str) {
    let pos = harness.get_by_role_and_label(role, label).rect().center();
    harness.hover_at(pos);
    harness.run();
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        harness.step();
    }
    harness.run();
}

/// Picks `item` in the dropdown labelled `dropdown`.
pub(super) fn pick(harness: &mut Harness<'static, Fixture>, dropdown: &str, item: &str) {
    point_at(harness, Role::ComboBox, dropdown);
    point_at(harness, Role::Button, item);
}

pub(in crate::dialogs) fn has_text(harness: &Harness<'static, Fixture>, text: &str) -> bool {
    harness.query_by_label(text).is_some()
}

const LABELS_DE: [&str; 7] = ["Titel", "Studio", "Eintragsart", "Datum", "Beginn", "Ende", "Kunde"];
const LABELS_EN: [&str; 7] = ["Title", "Studio", "Entry type", "Date", "Start", "End", "Customer"];

#[rstest]
#[case::german("de", "Neuer Kalendereintrag", LABELS_DE, "Notiz", "Ohne Eintragsart")]
#[case::english("en", "New calendar entry", LABELS_EN, "Note", "No entry type")]
fn a_new_sheet_shows_its_title_and_its_fields_top_to_bottom_with_labels_above(
    #[case] locale: &str,
    #[case] title: &str,
    #[case] labels: [&str; 7],
    #[case] note: &str,
    #[case] no_kind: &str,
) {
    let harness = new_sheet(locale, new_draft());

    harness.get_by_role_and_label(Role::Label, title);
    let tops = |names: &[&str]| -> Vec<f32> {
        names
            .iter()
            .map(|name| harness.get_by_role_and_label(Role::Label, name).rect().top())
            .collect()
    };
    let mut names = labels.to_vec();
    names.push(note);
    let tops = tops(&names);
    // Studio and type share a row, and so do Start and End; every other label is below the one before it.
    for (left, right) in [(1, 2), (4, 5)] {
        assert!(
            (tops[left] - tops[right]).abs() < 1.0,
            "not in one row: {names:?} {tops:?}"
        );
    }
    let column: Vec<f32> = tops
        .iter()
        .copied()
        .enumerate()
        .filter(|(i, _)| ![2, 5].contains(i))
        .map(|(_, y)| y)
        .collect();
    assert!(column.windows(2).all(|pair| pair[0] < pair[1]), "{names:?} {tops:?}");
    assert_eq!(combo_value(&harness, labels[2]), no_kind);
    // The title's field, not only its label, is above the studio dropdown.
    let field = harness.get_by_role_and_label(Role::TextInput, labels[0]).rect();
    let studio = harness.get_by_role_and_label(Role::ComboBox, labels[1]).rect();
    assert!(field.bottom() < studio.top(), "{field:?} not above {studio:?}");
}

#[test]
fn a_new_sheet_starts_with_the_given_values_the_focus_in_the_title_and_save_enabled() {
    let harness = new_sheet("de", new_draft());

    assert!(text_field(&harness, "Titel").is_focused(), "focus");
    assert_eq!(combo_value(&harness, "Studio"), "A");
    assert_eq!(combo_value(&harness, "Beginn"), "12:00");
    assert_eq!(combo_value(&harness, "Ende"), "13:00");
    harness.get_by_role_and_label(Role::Button, "Datum, Montag, 14. Dezember 2026");
    assert!(!save_is_disabled(&harness));
    assert!(
        harness.query_by_role_and_label(Role::Button, "Löschen").is_none(),
        "Delete on a new entry"
    );
}

fn full_entry() -> CalendarEntry {
    CalendarEntry {
        kind: Some(type_id(2)),
        details: EntryDetails::parse(&RawDetails {
            title: "Shooting".to_owned(),
            note: "Erste Zeile\nZweite".to_owned(),
        })
        .unwrap(),
        ..entry(7, 2, "09:15", "11:45", "")
    }
}

#[test]
fn editing_shows_every_field_of_the_entry_and_a_delete_button() {
    let stored = full_entry();
    let harness = sheet_in(
        "de",
        egui::vec2(800.0, 1400.0),
        |dialogs| dialogs.open_edit_entry(&stored),
        Vec::new(),
    );

    harness.get_by_role_and_label(Role::Label, "Kalendereintrag bearbeiten");
    assert_eq!(combo_value(&harness, "Studio"), "B");
    assert_eq!(combo_value(&harness, "Eintragsart"), "Blockiert");
    harness.get_by_role_and_label(Role::Button, "Datum, Montag, 14. Dezember 2026");
    assert_eq!(combo_value(&harness, "Beginn"), "09:15");
    assert_eq!(combo_value(&harness, "Ende"), "11:45");
    assert_eq!(text_field(&harness, "Titel").value().as_deref(), Some("Shooting"));
    let note = harness.get_by_role_and_label(Role::MultilineTextInput, "Notiz");
    assert_eq!(note.value().as_deref(), Some("Erste Zeile\nZweite"));
    harness.get_by_role_and_label(Role::Button, "Löschen");
}

#[test]
fn the_studio_dropdown_lists_every_studio_in_order_each_with_its_colour_dot() {
    let mut harness = new_sheet("de", new_draft());
    let dark = harness.ctx.global_style().visuals.dark_mode;
    let blue = oh3_ui::studio_colors::fill(StudioColor::Blue, dark);
    let orange = oh3_ui::studio_colors::fill(StudioColor::Orange, dark);

    point_at(&mut harness, Role::ComboBox, "Studio");

    let (a, b) = (
        harness.get_by_role_and_label(Role::Button, "A").rect(),
        harness.get_by_role_and_label(Role::Button, "B").rect(),
    );
    assert!(a.bottom() <= b.top(), "A above B: {a:?} {b:?}");
    let dots = |fill| oh3_ui::test_support::filled_circles(&harness, fill);
    // A is also the shown value, so it has a dot there too.
    assert_eq!(dots(blue).len(), 2, "{:?}", dots(blue));
    let [(centre, diameter)] = dots(orange)[..] else {
        panic!("{:?}", dots(orange))
    };
    assert!(b.contains(centre) && diameter > 0.0, "{centre:?} in {b:?}");
}

#[test]
fn picking_a_studio_and_a_type_changes_the_dropdowns_values() {
    let mut harness = new_sheet("de", new_draft());

    pick(&mut harness, "Studio", "B");
    pick(&mut harness, "Eintragsart", "Event");

    assert_eq!(combo_value(&harness, "Studio"), "B");
    assert_eq!(combo_value(&harness, "Eintragsart"), "Event");
    pick(&mut harness, "Eintragsart", "Ohne Eintragsart");
    assert_eq!(combo_value(&harness, "Eintragsart"), "Ohne Eintragsart");
}

#[test]
fn the_type_dropdown_lists_no_type_then_the_types_in_order() {
    let mut harness = new_sheet("de", new_draft());

    point_at(&mut harness, Role::ComboBox, "Eintragsart");

    let tops: Vec<f32> = ["Ohne Eintragsart", "Event", "Blockiert"]
        .map(|name| harness.get_by_role_and_label(Role::Button, name).rect().top())
        .into();
    assert!(tops.windows(2).all(|pair| pair[0] < pair[1]), "{tops:?}");
}

#[test]
fn a_dropdown_of_times_opens_scrolled_to_the_current_value() {
    let draft = EntryDraft::new_at(Some(id(1)), DAY, quarter(18, 0));
    let mut harness = new_sheet("de", draft);
    let combo = harness.get_by_role_and_label(Role::ComboBox, "Beginn").rect();

    point_at(&mut harness, Role::ComboBox, "Beginn");

    let (current, first) = (
        harness.get_by_role_and_label(Role::Button, "18:00").rect(),
        harness.get_by_role_and_label(Role::Button, "00:00").rect(),
    );
    assert!(
        current.top() > combo.bottom() && current.bottom() < combo.bottom() + 280.0,
        "{current:?} {combo:?}"
    );
    assert!(
        first.bottom() < combo.bottom(),
        "00:00 is scrolled out above: {first:?}"
    );
}

#[test]
fn the_end_list_runs_from_quarter_past_midnight_to_24_00_and_the_start_list_up_to_23_45() {
    let mut harness = new_sheet("de", new_draft());

    point_at(&mut harness, Role::ComboBox, "Ende");
    let ends = ["00:15", "24:00"].map(|name| harness.query_by_role_and_label(Role::Button, name).is_some());
    let no_end_at_midnight_start = harness.query_by_role_and_label(Role::Button, "00:00").is_none();
    harness.key_press(egui::Key::Escape);
    harness.run();
    point_at(&mut harness, Role::ComboBox, "Beginn");
    let starts = ["00:00", "23:45"].map(|name| harness.query_by_role_and_label(Role::Button, name).is_some());
    let no_start_at_24 = harness.query_by_role_and_label(Role::Button, "24:00").is_none();

    assert_eq!((ends, no_end_at_midnight_start), ([true, true], true));
    assert_eq!((starts, no_start_at_24), ([true, true], true));
}

#[rstest]
#[case::within_the_day(quarter(12, 0), quarter(13, 0), quarter(14, 0), quarter(15, 0))]
#[case::earlier(quarter(12, 0), quarter(13, 30), quarter(8, 0), quarter(9, 30))]
#[case::capped_at_midnight(quarter(12, 0), quarter(14, 0), quarter(23, 30), Quarter::END_OF_DAY)]
#[case::to_the_last_start(quarter(12, 0), quarter(12, 15), quarter(23, 45), Quarter::END_OF_DAY)]
#[case::an_end_that_was_not_after_stays(quarter(15, 0), quarter(14, 0), quarter(9, 0), quarter(14, 0))]
#[case::an_equal_end_stays(quarter(15, 0), quarter(15, 0), quarter(9, 0), quarter(15, 0))]
fn moving_the_start_keeps_the_duration_capped_at_24_00(
    #[case] start: Quarter,
    #[case] end: Quarter,
    #[case] moved: Quarter,
    #[case] new_end: Quarter,
) {
    assert_eq!(end_after_moving_start(start, end, moved), new_end);
}

#[test]
fn picking_another_start_in_the_dropdown_moves_the_end_with_it() {
    let mut harness = new_sheet("de", new_draft());

    // The list opens with 12:00 in the middle, so only the items around it are in view to click.
    pick(&mut harness, "Beginn", "12:30");

    assert_eq!(combo_value(&harness, "Beginn"), "12:30");
    assert_eq!(combo_value(&harness, "Ende"), "13:30");
}

#[test]
fn picking_another_end_leaves_the_start() {
    let mut harness = new_sheet("de", new_draft());

    pick(&mut harness, "Ende", "13:30");

    assert_eq!(combo_value(&harness, "Beginn"), "12:00");
    assert_eq!(combo_value(&harness, "Ende"), "13:30");
}

#[rstest]
#[case::german("de", "Datum, Montag, 14. Dezember 2026")]
#[case::english("en", "Date, Monday 14 December 2026")]
fn the_date_button_is_named_with_its_field_and_the_weekday(#[case] locale: &str, #[case] name: &str) {
    let harness = new_sheet(locale, new_draft());

    harness.get_by_role_and_label(Role::Button, name);
}

#[test]
fn the_date_button_opens_the_month_picker_and_a_pick_changes_the_date() {
    let mut harness = new_sheet("de", new_draft());

    point_at(&mut harness, Role::Button, "Datum, Montag, 14. Dezember 2026");
    harness.get_by_role_and_label(Role::Button, "Nächster Monat");
    point_at(&mut harness, Role::Button, "Dienstag, 15. Dezember 2026");

    harness.get_by_role_and_label(Role::Button, "Datum, Dienstag, 15. Dezember 2026");
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Nächster Monat")
            .is_none(),
        "picker still open"
    );
    let day = harness.state().dialogs.sheet_day();
    assert_eq!(day, Some(oh3_core::day_range(date(2026, 12, 15))));
}

#[test]
fn a_draft_without_a_studio_shows_a_dash_in_the_studio_dropdown_and_picking_one_enables_save() {
    let mut harness = new_sheet("de", draft_with(None, quarter(12, 0), quarter(13, 0)));
    assert_eq!(combo_value(&harness, "Studio"), "–");

    pick(&mut harness, "Studio", "B");

    assert_eq!(combo_value(&harness, "Studio"), "B");
    assert!(!save_is_disabled(&harness));
}

/// A draft with `studio` and the times `start` to `end`, on [`DAY`].
pub(super) fn draft_with(studio: Option<u128>, start: Quarter, end: Quarter) -> EntryDraft {
    EntryDraft {
        studio: studio.map(id),
        start,
        end,
        ..new_draft()
    }
}

/// The placeholder of the title field.
pub(super) fn title_placeholder(harness: &Harness<'static, Fixture>) -> Option<String> {
    oh3_ui::test_support::placeholder_of(harness, "Titel")
}

/// The texts painted inside the title field in the last frame.
pub(super) fn painted_in_title(harness: &Harness<'static, Fixture>) -> Vec<String> {
    oh3_ui::test_support::painted_in_field(harness, "Titel")
}
