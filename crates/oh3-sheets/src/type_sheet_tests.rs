//! View tests of the entry type sheet, on a bare [`Dialogs`] with a recording `send` (the harness is in `tests.rs`).

use super::tests::{Fixture, harness, harness_sized, is_open};
use super::*;
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::TypePattern;
use oh3_ui::test_support::{click_button, kind, press, save_is_disabled, type_fields, type_id, type_text};

const NEW_TITLE: &str = "Neue Eintragsart";
const EDIT_TITLE: &str = "Eintragsart bearbeiten";

fn types() -> Vec<EntryType> {
    vec![
        kind(1, "Ärger", TypePattern::Plain),
        kind(2, "Shooting", TypePattern::Stripes),
    ]
}

fn open_with(open: impl FnOnce(&mut Dialogs)) -> Harness<'static, Fixture> {
    let mut harness = harness("de", open);
    harness.state_mut().types = types();
    harness.run();
    harness
}

pub(super) fn new_sheet() -> Harness<'static, Fixture> {
    open_with(Dialogs::open_new_type)
}

pub(super) fn editing(n: u128, text: &str, pattern: TypePattern) -> Harness<'static, Fixture> {
    open_with(|d| d.open_edit_type(&kind(n, text, pattern)))
}

/// The names of the pattern swatches that report themselves selected (not the role radios).
pub(super) fn selected(harness: &Harness<'static, Fixture>) -> Vec<String> {
    harness
        .query_all_by_role(Role::RadioButton)
        .filter(|node| node.accesskit_node().toggled() == Some(Toggled::True))
        .map(|node| node.accesskit_node().label().unwrap_or_default())
        // The role radios (type_sheet_staffing_tests.rs) are radio buttons too.
        .filter(|name| {
            ![
                "Bindet eine Person aus dem Team",
                "Braucht jemanden frei",
                "Nur Markierung",
            ]
            .contains(&name.as_str())
        })
        .collect()
}

pub(super) fn is_open_edit(harness: &Harness<'static, Fixture>) -> bool {
    is_open(harness, EDIT_TITLE)
}

pub(super) fn pick(harness: &mut Harness<'static, Fixture>, name: &str) {
    harness.get_by_role_and_label(Role::RadioButton, name).click();
    harness.run();
}

#[test]
fn a_new_sheet_has_a_focused_empty_field_plain_selected_a_disabled_save_and_a_hint() {
    let harness = new_sheet();

    assert!(is_open(&harness, NEW_TITLE), "title");
    harness.get_by_label("Name");
    assert!(harness.get_by_role(Role::TextInput).is_focused(), "focused");
    assert_eq!(harness.get_by_role(Role::TextInput).value().unwrap_or_default(), "");
    assert_eq!(selected(&harness), ["Ohne"]);
    assert!(save_is_disabled(&harness), "Save enabled");
    harness.get_by_label("Bitte einen Namen eingeben");
}

#[rstest::rstest]
#[case::stripes(TypePattern::Stripes, "Streifen")]
#[case::dots(TypePattern::Dots, "Punkte")]
#[case::plain(TypePattern::Plain, "Ohne")]
fn an_edit_sheet_has_the_types_name_and_its_pattern_selected(#[case] pattern: TypePattern, #[case] name: &str) {
    let harness = editing(2, "Shooting", pattern);

    assert!(is_open(&harness, EDIT_TITLE), "title");
    assert_eq!(
        harness.get_by_role(Role::TextInput).value().as_deref(),
        Some("Shooting")
    );
    assert_eq!(selected(&harness), [name]);
    assert!(!save_is_disabled(&harness), "Save disabled");
}

#[test]
fn a_valid_name_enables_save_and_hides_the_hint() {
    let mut harness = new_sheet();

    type_text(&mut harness, "Umbau");

    assert!(!save_is_disabled(&harness), "Save disabled");
    assert!(harness.query_by_label("Bitte einen Namen eingeben").is_none(), "hint");
}

#[rstest::rstest]
#[case::too_long(&"x".repeat(51), "Der Name darf höchstens 50 Zeichen lang sein")]
#[case::taken("Shooting", "Diese Eintragsart gibt es schon")]
#[case::taken_in_another_case("ÄRGER", "Diese Eintragsart gibt es schon")]
fn an_invalid_name_disables_save_and_says_why(#[case] text: &str, #[case] hint: &str) {
    let mut harness = new_sheet();

    type_text(&mut harness, text);

    assert!(save_is_disabled(&harness), "Save enabled");
    harness.get_by_label(hint);
    assert!(harness.query_by_label("Bitte einen Namen eingeben").is_none());
}

#[test]
fn the_sheets_own_name_in_another_case_is_valid_when_editing() {
    let mut harness = editing(1, "Ärger", TypePattern::Plain);

    for _ in 0.."Ärger".chars().count() {
        press(&mut harness, egui::Key::Backspace);
    }
    type_text(&mut harness, "ÄRGER");

    assert_eq!(harness.get_by_role(Role::TextInput).value().as_deref(), Some("ÄRGER"));
    assert!(!save_is_disabled(&harness), "Save disabled");
    assert!(
        harness.query_by_label("Diese Eintragsart gibt es schon").is_none(),
        "hint"
    );
    click_button(&mut harness, "Speichern");
    assert_eq!(
        harness.state().sent,
        [StoreCommand::UpdateType(
            type_id(1),
            type_fields("ÄRGER", TypePattern::Plain, false)
        )]
    );
}

#[test]
fn saving_sends_the_trimmed_name_with_the_picked_pattern_and_closes_the_sheet() {
    let mut harness = new_sheet();
    type_text(&mut harness, "  Umbau  ");
    pick(&mut harness, "Streifen");
    assert_eq!(selected(&harness), ["Streifen"]);

    click_button(&mut harness, "Speichern");

    assert_eq!(
        harness.state().sent,
        [StoreCommand::AddType(type_fields("Umbau", TypePattern::Stripes, false))]
    );
    assert!(!is_open(&harness, NEW_TITLE), "still open");
}

#[rstest::rstest]
#[case::plain_to_stripes(TypePattern::Plain, "Streifen", TypePattern::Stripes)]
#[case::stripes_to_plain(TypePattern::Stripes, "Ohne", TypePattern::Plain)]
#[case::dots_to_wide(TypePattern::Dots, "Breite Streifen", TypePattern::WideStripes)]
fn saving_an_edit_with_another_pattern_sends_the_update_with_the_types_id_and_the_new_pattern(
    #[case] pattern: TypePattern,
    #[case] pick_name: &str,
    #[case] saved: TypePattern,
) {
    let mut harness = editing(2, "Shooting", pattern);
    pick(&mut harness, pick_name);

    click_button(&mut harness, "Speichern");

    assert_eq!(
        harness.state().sent,
        [StoreCommand::UpdateType(
            type_id(2),
            type_fields("Shooting", saved, false)
        )]
    );
}

#[rstest::rstest]
#[case::stripes(TypePattern::Stripes)]
#[case::dots(TypePattern::Dots)]
fn saving_an_unchanged_edit_closes_without_a_command(#[case] pattern: TypePattern) {
    let mut harness = editing(2, "Shooting", pattern);

    click_button(&mut harness, "Speichern");

    assert_eq!(harness.state().sent, Vec::new());
    assert!(!is_open(&harness, EDIT_TITLE), "still open");
}

#[test]
fn enter_in_the_field_saves() {
    let mut harness = new_sheet();
    type_text(&mut harness, "Umbau");

    press(&mut harness, egui::Key::Enter);

    assert_eq!(
        harness.state().sent,
        [StoreCommand::AddType(type_fields("Umbau", TypePattern::Plain, false))]
    );
    assert!(!is_open(&harness, NEW_TITLE), "still open");
}

#[test]
fn enter_with_an_invalid_name_does_nothing() {
    let mut harness = new_sheet();
    type_text(&mut harness, "Shooting");

    press(&mut harness, egui::Key::Enter);

    assert_eq!(harness.state().sent, Vec::new());
    assert!(is_open(&harness, NEW_TITLE), "closed");
}

#[test]
fn escape_and_cancel_close_the_sheet_without_a_command() {
    let mut harness = new_sheet();
    type_text(&mut harness, "Umbau");
    press(&mut harness, egui::Key::Escape);
    assert!(!is_open(&harness, NEW_TITLE), "still open after Escape");
    assert_eq!(harness.state().sent, Vec::new());

    let mut harness = new_sheet();
    click_button(&mut harness, "Abbrechen");
    assert!(!is_open(&harness, NEW_TITLE), "still open after Cancel");
    assert_eq!(harness.state().sent, Vec::new());
}

#[test]
fn a_click_on_the_backdrop_keeps_the_sheet_open_with_its_text() {
    let mut harness = new_sheet();
    type_text(&mut harness, "Umbau");
    let corner = egui::pos2(5.0, 5.0);

    harness.hover_at(corner);
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: corner,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    harness.run();

    assert!(is_open(&harness, NEW_TITLE), "closed");
    assert_eq!(harness.get_by_role(Role::TextInput).value().as_deref(), Some("Umbau"));
}

#[test]
fn the_sheet_speaks_english() {
    let mut harness = harness("en", Dialogs::open_new_type);
    harness.state_mut().types = types();
    type_text(&mut harness, "Shooting");

    harness.get_by_label("New entry type");
    harness.get_by_label("This entry type already exists");
    harness.get_by_role_and_label(Role::RadioButton, "Stripes");
    harness.get_by_label("Pattern");
}

#[test]
fn the_sheet_is_480_wide_or_narrower_in_a_narrow_window() {
    let wide = harness_sized("de", egui::vec2(800.0, 600.0), Dialogs::open_new_type);
    let narrow = harness_sized("de", egui::vec2(400.0, 600.0), Dialogs::open_new_type);

    let field = |h: &Harness<'static, Fixture>| h.get_by_role(Role::TextInput).rect();
    let save = |h: &Harness<'static, Fixture>| h.get_by_role_and_label(Role::Button, "Speichern").rect();
    assert!((field(&wide).width() - 440.0).abs() < 1.0, "{:?}", field(&wide));
    assert!((save(&wide).right() - 620.0).abs() < 1.0, "{:?}", save(&wide));
    // 400 less 16 on each side, less the padding.
    assert!((field(&narrow).width() - 328.0).abs() < 1.0, "{:?}", field(&narrow));
    assert!((save(&narrow).right() - 364.0).abs() < 1.0, "{:?}", save(&narrow));
}

#[test]
fn undo_in_one_type_sheet_does_not_bring_back_text_of_an_earlier_one() {
    let mut harness = editing(1, "Ärger", TypePattern::Plain);
    type_text(&mut harness, " typed");
    click_button(&mut harness, "Abbrechen");
    harness
        .state_mut()
        .dialogs
        .open_edit_type(&kind(2, "Shooting", TypePattern::Stripes));
    harness.run();
    assert_eq!(
        harness.get_by_role(Role::TextInput).value().as_deref(),
        Some("Shooting"),
        "setup"
    );

    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run();

    assert_eq!(
        harness.get_by_role(Role::TextInput).value().as_deref(),
        Some("Shooting")
    );
}

#[test]
fn the_sheet_keeps_its_height_when_the_hint_goes_away() {
    let mut harness = new_sheet();
    let blank = harness.get_by_role_and_label(Role::Button, "Abbrechen").rect();
    harness.get_by_label("Bitte einen Namen eingeben");

    type_text(&mut harness, "Umbau");

    assert!(harness.query_by_label("Bitte einen Namen eingeben").is_none(), "setup");
    let valid = harness.get_by_role_and_label(Role::Button, "Abbrechen").rect();
    assert_eq!(valid, blank, "the buttons moved when the hint went away");
}
