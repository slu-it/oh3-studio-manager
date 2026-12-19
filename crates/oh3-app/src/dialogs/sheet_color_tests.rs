//! View tests of the sheet's colour picker, on a bare [`Dialogs`] with a recording `send` (the harness is in
//! `tests.rs`).

use super::tests::{Fixture, focused, harness, harness_sized, is_open, new_sheet, studio_in, swatch_names};
use super::*;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use oh3_core::StudioColor;
use oh3_ui::test_support::{click_button, id, name, press, type_text};

/// The swatches' rects, in focus order.
fn swatch_rects(harness: &Harness<'static, Fixture>) -> Vec<egui::Rect> {
    harness
        .query_all_by_role(Role::RadioButton)
        .map(|node| node.rect())
        .collect()
}

#[test]
fn the_colour_label_and_the_eight_swatches_follow_the_name_and_precede_the_buttons() {
    let harness = new_sheet();

    let hint = harness.get_by_label("Bitte einen Namen eingeben").rect();
    let label = harness.get_by_label("Farbe").rect();
    let cancel = harness.get_by_role_and_label(Role::Button, "Abbrechen").rect();
    let swatches = swatch_rects(&harness);
    assert_eq!(
        swatch_names(&harness),
        ["Rot", "Orange", "Gelb", "Grün", "Türkis", "Blau", "Lila", "Pink"]
    );
    assert!(
        hint.bottom() <= label.top(),
        "label {label:?} not below the hint {hint:?}"
    );
    for swatch in swatches {
        assert!(
            label.bottom() <= swatch.top() && swatch.bottom() <= cancel.top(),
            "{swatch:?} not between {label:?} and {cancel:?}"
        );
    }
}

/// The name of every swatch that reports itself selected.
fn selected_swatches(harness: &Harness<'static, Fixture>) -> Vec<String> {
    harness
        .query_all_by_role(Role::RadioButton)
        .filter(|node| node.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True))
        .map(|node| node.accesskit_node().label().unwrap_or_default())
        .collect()
}

#[rstest::rstest]
#[case::new_is_blue(None, "Blau")]
#[case::edit_is_the_studios_colour(Some(StudioColor::Red), "Rot")]
#[case::edit_of_a_blue_studio(Some(StudioColor::Blue), "Blau")]
fn the_sheet_starts_with_blue_or_the_studios_colour(#[case] editing: Option<StudioColor>, #[case] selected: &str) {
    let harness = harness("de", |d| match editing {
        Some(color) => d.open_edit(&studio_in(color)),
        None => d.open_new(),
    });

    assert_eq!(selected_swatches(&harness), [selected]);
}

#[test]
fn a_picked_colour_is_selected_and_saved_with_the_new_studio() {
    let mut harness = new_sheet();

    type_text(&mut harness, "Studio C");
    click_swatch(&mut harness, "Grün");
    assert_eq!(selected_swatches(&harness), ["Grün"]);
    click_button(&mut harness, "Speichern");

    assert_eq!(
        harness.state().sent,
        [StoreCommand::Add(name("Studio C"), StudioColor::Green)]
    );
}

#[test]
fn picking_another_colour_alone_lets_the_edit_save_an_update() {
    let mut harness = harness("de", |d| d.open_edit(&studio_in(StudioColor::Red)));

    click_swatch(&mut harness, "Lila");
    click_button(&mut harness, "Speichern");

    assert_eq!(
        harness.state().sent,
        [StoreCommand::Update(id(7), name("Studio A"), StudioColor::Purple)]
    );
}

#[rstest::rstest]
#[case::cancel(None)]
#[case::escape(Some(egui::Key::Escape))]
fn cancelling_after_a_pick_sends_nothing_and_the_next_sheet_starts_blue(#[case] key: Option<egui::Key>) {
    let mut harness = new_sheet();
    type_text(&mut harness, "Studio C");
    click_swatch(&mut harness, "Grün");

    match key {
        Some(key) => press(&mut harness, key),
        None => click_button(&mut harness, "Abbrechen"),
    }
    harness.state_mut().dialogs.open_new();
    harness.run();

    assert_eq!(harness.state().sent, Vec::new());
    assert_eq!(selected_swatches(&harness), ["Blau"]);
}

#[test]
fn enter_on_a_swatch_focused_by_tab_picks_it_and_keeps_the_sheet_open() {
    let mut harness = new_sheet();
    type_text(&mut harness, "Studio C");
    press(&mut harness, egui::Key::Tab);
    assert_eq!(focused(&harness).as_deref(), Some("Rot"), "setup");

    press(&mut harness, egui::Key::Enter);

    assert_eq!(harness.state().sent, Vec::new());
    assert!(is_open(&harness, "Neues Studio"), "closed");
    assert_eq!(selected_swatches(&harness), ["Rot"]);
}

/// Clicks the swatch named `name` and runs a frame.
fn click_swatch(harness: &mut Harness<'static, Fixture>, name: &str) {
    harness.get_by_role_and_label(Role::RadioButton, name).click();
    harness.run();
}

/// Wide, the eight swatches (8 x 44 plus 7 x 12) fit in one row of the 440-point content; at 400 points the content
/// is 328 wide and they wrap.
#[rstest::rstest]
#[case::wide(egui::vec2(800.0, 600.0), 1)]
#[case::narrow(egui::vec2(400.0, 600.0), 2)]
fn the_swatches_fit_in_the_sheet_and_wrap_when_it_is_narrow(#[case] size: egui::Vec2, #[case] rows: usize) {
    let harness = harness_sized("de", size, Dialogs::open_new);

    let field = harness.get_by_role(Role::TextInput).rect();
    let swatches = swatch_rects(&harness);
    let mut tops: Vec<f32> = swatches.iter().map(egui::Rect::top).collect();
    tops.dedup();
    assert_eq!(swatches.len(), 8);
    for swatch in &swatches {
        assert!(
            field.left() <= swatch.left() && swatch.right() <= field.right(),
            "{swatch:?} outside the sheet's content {field:?}"
        );
    }
    assert_eq!(tops.len(), rows, "{swatches:?}");
}
