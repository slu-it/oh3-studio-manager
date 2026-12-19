//! View tests of the entry type sheet's pattern picker and its "Also used by" note (the rest is in
//! `type_sheet_tests.rs`).

use super::tests::Fixture;
use super::type_sheet_tests::{editing, is_open_edit, new_sheet, pick, selected};
use super::*;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use oh3_core::TypePattern;
use oh3_ui::test_support::{click_button, focused_name, kind, press, type_text};

const NOTE: &str = "Auch bei: Shooting";

fn save_rect(harness: &Harness<'static, Fixture>) -> egui::Rect {
    harness.get_by_role_and_label(Role::Button, "Speichern").rect()
}

#[test]
fn escape_after_picking_a_pattern_sends_nothing() {
    let mut harness = editing(1, "Ärger", TypePattern::Plain);
    pick(&mut harness, "Punkte");

    press(&mut harness, egui::Key::Escape);

    assert_eq!(harness.state().sent, Vec::new());
    assert!(!is_open_edit(&harness), "still open");
}

#[test]
fn cancel_after_picking_a_pattern_sends_nothing() {
    let mut harness = editing(1, "Ärger", TypePattern::Plain);
    pick(&mut harness, "Punkte");

    click_button(&mut harness, "Abbrechen");

    assert_eq!(harness.state().sent, Vec::new());
}

#[test]
fn picking_does_not_send_before_save() {
    let mut harness = editing(1, "Ärger", TypePattern::Plain);

    pick(&mut harness, "Punkte");

    assert_eq!(harness.state().sent, Vec::new());
    assert_eq!(selected(&harness), ["Punkte"]);
}

#[test]
fn enter_on_a_swatch_focused_by_tab_picks_it_and_keeps_the_sheet_open() {
    let mut harness = editing(1, "Ärger", TypePattern::Plain);
    press(&mut harness, egui::Key::Tab);
    press(&mut harness, egui::Key::Tab);
    assert_eq!(focused_name(&harness).as_deref(), Some("Streifen"), "setup");

    press(&mut harness, egui::Key::Enter);

    assert_eq!(harness.state().sent, Vec::new());
    assert!(is_open_edit(&harness), "closed");
    assert_eq!(selected(&harness), ["Streifen"]);
}

#[test]
fn tab_goes_from_the_field_through_the_five_swatches_the_three_radios_and_the_icon_to_cancel_and_save() {
    let mut harness = new_sheet();
    type_text(&mut harness, "Umbau");
    let mut visited = vec![focused_name(&harness)];

    for _ in 0..11 {
        press(&mut harness, egui::Key::Tab);
        visited.push(focused_name(&harness));
    }

    let names = [
        "Name",
        "Ohne",
        "Streifen",
        "Gegenstreifen",
        "Punkte",
        "Breite Streifen",
        "Bindet eine Person aus dem Team",
        "Braucht jemanden frei",
        "Nur Markierung",
        "Hinweis zur Personalplanung",
        "Abbrechen",
        "Speichern",
    ];
    let expected: Vec<Option<String>> = names.iter().map(|name| Some((*name).to_owned())).collect();
    assert_eq!(visited, expected);
}

#[test]
fn the_pattern_label_stands_over_the_swatches_below_the_name_field() {
    let harness = new_sheet();

    // The hint line (the new name is empty) lies between the field and the label.
    let hint = harness.get_by_label("Bitte einen Namen eingeben").rect();
    let field = harness.get_by_role(Role::TextInput).rect();
    let label = harness.get_by_label("Muster").rect();
    assert!(hint.top() >= field.bottom(), "{hint:?} {field:?}");
    assert!(label.top() >= hint.bottom(), "{label:?} not below the hint {hint:?}");
    let first = harness.get_by_role_and_label(Role::RadioButton, "Ohne").rect();
    assert!(label.top() >= field.bottom(), "{label:?} {field:?}");
    assert!(first.top() >= label.bottom() - 1.0, "{first:?} {label:?}");
}

#[test]
fn a_pattern_other_types_have_names_them_in_a_note_and_plain_names_nobody() {
    let mut harness = new_sheet();
    assert!(
        harness.query_by_label_contains("Auch bei").is_none(),
        "note under plain"
    );

    pick(&mut harness, "Streifen");
    harness.get_by_label(NOTE);

    pick(&mut harness, "Ohne");
    assert!(
        harness.query_by_label_contains("Auch bei").is_none(),
        "note stays after plain"
    );
}

#[test]
fn the_edited_type_is_not_in_its_own_note() {
    let harness = editing(2, "Shooting", TypePattern::Stripes);

    assert!(harness.query_by_label_contains("Auch bei").is_none());
}

#[test]
fn the_note_speaks_english() {
    let mut harness = super::tests::harness("en", Dialogs::open_new_type);
    harness.state_mut().types = vec![oh3_ui::test_support::kind(2, "Shooting", TypePattern::Stripes)];
    harness.run();

    harness.get_by_role_and_label(Role::RadioButton, "Stripes").click();
    harness.run();

    harness.get_by_label("Also used by: Shooting");
}

#[test]
fn the_buttons_stay_put_when_the_note_appears() {
    let mut harness = new_sheet();
    let without = save_rect(&harness);

    pick(&mut harness, "Streifen");

    harness.get_by_label(NOTE);
    assert_eq!(save_rect(&harness), without, "the buttons moved with the note");
}

/// The names of three types sharing stripes: together their note wraps to two lines in the sheet.
const LONG_NAMES: [&str; 3] = [
    "Hochzeitsfotografie im Studio",
    "Produktfotografie mit Models",
    "Familienportrait am Wochenende",
];

#[test]
fn the_buttons_stay_put_whether_the_note_is_none_short_or_wraps_to_two_lines() {
    let mut harness = super::tests::harness_with("de", egui::vec2(800.0, 600.0), Dialogs::open_new_type, |fixture| {
        fixture.types = vec![
            kind(1, LONG_NAMES[0], TypePattern::Stripes),
            kind(2, LONG_NAMES[1], TypePattern::Stripes),
            kind(3, LONG_NAMES[2], TypePattern::Stripes),
            kind(4, "Event", TypePattern::Dots),
        ];
    });
    let plain = save_rect(&harness);

    pick(&mut harness, "Punkte");
    let short = harness.get_by_label("Auch bei: Event").rect();
    assert_eq!(save_rect(&harness), plain, "short note");

    pick(&mut harness, "Streifen");
    let long = harness.get_by_label_contains("Auch bei: Hochzeitsfotografie").rect();
    assert!(
        long.height() > 1.5 * short.height(),
        "the note does not wrap: {long:?} vs {short:?}"
    );
    assert_eq!(save_rect(&harness), plain, "the note wrapping to two lines");

    pick(&mut harness, "Ohne");
    assert_eq!(save_rect(&harness), plain, "back to plain");
}
