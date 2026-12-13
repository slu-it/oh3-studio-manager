//! View tests of the booking type sheet, on a bare [`Dialogs`] with a recording `send` (the harness is in `tests.rs`).

use super::tests::{Fixture, harness, harness_sized, is_open};
use super::*;
use crate::test_support::{click_button, kind, press, type_id, type_name, type_text};
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};

const NEW_TITLE: &str = "Neue Terminart";
const EDIT_TITLE: &str = "Terminart bearbeiten";

fn types() -> Vec<BookingType> {
    vec![kind(1, "Ärger", false), kind(2, "Shooting", true)]
}

fn open_with(open: impl FnOnce(&mut Dialogs)) -> Harness<'static, Fixture> {
    let mut harness = harness("de", open);
    harness.state_mut().types = types();
    harness.run();
    harness
}

fn new_sheet() -> Harness<'static, Fixture> {
    open_with(Dialogs::open_new_type)
}

fn editing(n: u128, text: &str, striped: bool) -> Harness<'static, Fixture> {
    open_with(|d| d.open_edit_type(&kind(n, text, striped)))
}

fn save_is_disabled(harness: &Harness<'static, Fixture>) -> bool {
    harness
        .get_by_role_and_label(Role::Button, "Speichern")
        .accesskit_node()
        .is_disabled()
}

fn striped(harness: &Harness<'static, Fixture>) -> bool {
    harness
        .get_by_role_and_label(Role::CheckBox, "Gestreift darstellen")
        .accesskit_node()
        .toggled()
        == Some(Toggled::True)
}

fn toggle_striped(harness: &mut Harness<'static, Fixture>) {
    harness
        .get_by_role_and_label(Role::CheckBox, "Gestreift darstellen")
        .click();
    harness.run();
}

#[test]
fn a_new_sheet_has_a_focused_empty_field_an_unchecked_box_a_disabled_save_and_a_hint() {
    let harness = new_sheet();

    assert!(is_open(&harness, NEW_TITLE), "title");
    harness.get_by_label("Name");
    assert!(harness.get_by_role(Role::TextInput).is_focused(), "focused");
    assert_eq!(harness.get_by_role(Role::TextInput).value().unwrap_or_default(), "");
    assert!(!striped(&harness), "checked");
    assert!(save_is_disabled(&harness), "Save enabled");
    harness.get_by_label("Bitte einen Namen eingeben");
}

#[test]
fn an_edit_sheet_has_the_types_name_and_striping() {
    let harness = editing(2, "Shooting", true);

    assert!(is_open(&harness, EDIT_TITLE), "title");
    assert_eq!(
        harness.get_by_role(Role::TextInput).value().as_deref(),
        Some("Shooting")
    );
    assert!(striped(&harness), "unchecked");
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
#[case::taken("Shooting", "Diese Terminart gibt es schon")]
#[case::taken_in_another_case("ÄRGER", "Diese Terminart gibt es schon")]
fn an_invalid_name_disables_save_and_says_why(#[case] text: &str, #[case] hint: &str) {
    let mut harness = new_sheet();

    type_text(&mut harness, text);

    assert!(save_is_disabled(&harness), "Save enabled");
    harness.get_by_label(hint);
    assert!(harness.query_by_label("Bitte einen Namen eingeben").is_none());
}

#[test]
fn the_sheets_own_name_in_another_case_is_valid_when_editing() {
    let mut harness = editing(1, "Ärger", false);

    for _ in 0.."Ärger".chars().count() {
        press(&mut harness, egui::Key::Backspace);
    }
    type_text(&mut harness, "ÄRGER");

    assert_eq!(harness.get_by_role(Role::TextInput).value().as_deref(), Some("ÄRGER"));
    assert!(!save_is_disabled(&harness), "Save disabled");
    assert!(
        harness.query_by_label("Diese Terminart gibt es schon").is_none(),
        "hint"
    );
    click_button(&mut harness, "Speichern");
    assert_eq!(
        harness.state().sent,
        [StoreCommand::UpdateType(type_id(1), type_name("ÄRGER"), false)]
    );
}

#[test]
fn saving_sends_the_trimmed_name_with_the_checkbox_and_closes_the_sheet() {
    let mut harness = new_sheet();
    type_text(&mut harness, "  Umbau  ");
    toggle_striped(&mut harness);
    assert!(striped(&harness), "checkbox not toggled");

    click_button(&mut harness, "Speichern");

    assert_eq!(harness.state().sent, [StoreCommand::AddType(type_name("Umbau"), true)]);
    assert!(!is_open(&harness, NEW_TITLE), "still open");
}

#[test]
fn saving_an_edit_sends_the_update_with_the_types_id() {
    let mut harness = editing(2, "Shooting", true);
    toggle_striped(&mut harness);

    click_button(&mut harness, "Speichern");

    assert_eq!(
        harness.state().sent,
        [StoreCommand::UpdateType(type_id(2), type_name("Shooting"), false)]
    );
}

#[test]
fn saving_an_unchanged_edit_closes_without_a_command() {
    let mut harness = editing(2, "Shooting", true);

    click_button(&mut harness, "Speichern");

    assert_eq!(harness.state().sent, Vec::new());
    assert!(!is_open(&harness, EDIT_TITLE), "still open");
}

#[test]
fn enter_in_the_field_saves() {
    let mut harness = new_sheet();
    type_text(&mut harness, "Umbau");

    press(&mut harness, egui::Key::Enter);

    assert_eq!(harness.state().sent, [StoreCommand::AddType(type_name("Umbau"), false)]);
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

    harness.get_by_label("New booking type");
    harness.get_by_label("This booking type already exists");
    harness.get_by_role_and_label(Role::CheckBox, "Show striped");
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
    let mut harness = editing(1, "Ärger", false);
    type_text(&mut harness, " typed");
    click_button(&mut harness, "Abbrechen");
    harness.state_mut().dialogs.open_edit_type(&kind(2, "Shooting", true));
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
fn the_frame_the_sheet_opens_in_ignores_enter() {
    // The Enter that pressed the button opening the sheet is still in that frame; nothing has the focus yet.
    let mut harness = open_with(|_| {});
    harness.key_press(egui::Key::Enter);
    harness.state_mut().dialogs.open_edit_type(&kind(2, "Shooting", true));

    harness.run();

    assert!(is_open(&harness, EDIT_TITLE), "closed by the Enter that opened it");
    assert_eq!(harness.state().sent, Vec::new());
}

#[test]
fn enter_on_the_checkbox_focused_by_tab_toggles_it_and_keeps_the_sheet_open() {
    let mut harness = editing(2, "Shooting", true);
    press(&mut harness, egui::Key::Tab);
    assert!(
        harness
            .get_by_role_and_label(Role::CheckBox, "Gestreift darstellen")
            .is_focused(),
        "setup"
    );

    press(&mut harness, egui::Key::Enter);

    assert_eq!(harness.state().sent, Vec::new());
    assert!(is_open(&harness, EDIT_TITLE), "closed");
    assert!(!striped(&harness), "not toggled");
}

#[test]
fn enter_on_the_focused_cancel_button_cancels_instead_of_saving() {
    let mut harness = new_sheet();
    type_text(&mut harness, "Umbau");
    harness.get_by_role_and_label(Role::Button, "Abbrechen").focus();
    harness.run();

    press(&mut harness, egui::Key::Enter);

    assert_eq!(harness.state().sent, Vec::new());
    assert!(!is_open(&harness, NEW_TITLE), "still open");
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
