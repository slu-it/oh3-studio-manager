//! Keyboard focus in a window too short for the fields: it never lands on a control scrolled out of view.

#![allow(
    clippy::redundant_closure_for_method_calls,
    reason = "the method path does not infer the node's lifetime"
)]

use super::tests::*;
use super::warning_tests::crowded;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};

use super::super::tests::Fixture;

const WINDOW: egui::Vec2 = egui::vec2(800.0, 500.0);

fn short_sheet() -> Harness<'static, Fixture> {
    let mut harness = sheet_in("de", WINDOW, |d| d.open_new_entry(new_draft()), Vec::new());
    harness.run_steps(5);
    harness
}

/// The rows the fields show: between the heading and the overlap warning, or the buttons without one.
fn visible_band(harness: &Harness<'static, Fixture>) -> (f32, f32) {
    let heading = harness
        .get_by_role_and_label(Role::Label, "Neuer Kalendereintrag")
        .rect();
    let below = harness.query_by_label("Überschneidet sich mit:").map_or_else(
        || harness.get_by_role_and_label(Role::Button, "Speichern").rect(),
        |warning| warning.rect(),
    );
    (heading.bottom(), below.top())
}

fn focused_rect(harness: &Harness<'static, Fixture>) -> Option<egui::Rect> {
    harness.query_by(|node| node.is_focused()).map(|node| node.rect())
}

#[test]
fn the_title_is_in_view_below_the_heading_when_the_sheet_opens_in_a_short_window() {
    let harness = short_sheet();

    let (top, bottom) = visible_band(&harness);
    let title = focused_rect(&harness).expect("nothing focused");
    assert_eq!(harness.get_by_role_and_label(Role::TextInput, "Titel").rect(), title);
    assert!(
        title.top() >= top && title.bottom() <= bottom,
        "{title:?} outside {top}..{bottom}"
    );
}

/// egui scrolls to the cursor when the text or the cursor changes, not when Tab brings the focus.
#[rstest::rstest]
#[case::without_a_warning(short_sheet())]
#[case::with_an_overlap_warning(crowded(WINDOW, 1))]
fn tab_never_lands_on_a_control_outside_the_visible_fields(#[case] mut harness: Harness<'static, Fixture>) {
    let mut roles = std::collections::HashSet::new();

    for step in 1..=16 {
        harness.key_press(egui::Key::Tab);
        harness.run_steps(4);
        let (top, bottom) = visible_band(&harness);
        let rect = focused_rect(&harness).unwrap_or_else(|| panic!("nothing focused after {step} Tabs"));
        roles.extend(
            harness
                .query_by(|node| node.is_focused())
                .map(|node| node.accesskit_node().role()),
        );
        // The buttons by their row, not as anything below the fields: that would also pass a hidden field.
        let buttons = harness.get_by_role_and_label(Role::Button, "Speichern").rect().top();
        let footer = (rect.top() - buttons).abs() < 1.0
            && ["Abbrechen", "Speichern"]
                .iter()
                .any(|label| harness.get_by_role_and_label(Role::Button, label).is_focused());
        assert!(
            footer || (rect.top() >= top && rect.bottom() <= bottom),
            "Tab {step}: {rect:?} outside {top}..{bottom}"
        );
    }
    for role in [Role::TextInput, Role::MultilineTextInput, Role::ComboBox, Role::Button] {
        assert!(roles.contains(&role), "Tab never reached a {role:?}");
    }
}

/// The note's own area is scrolled to its end, so the field (its whole text) starts far above what the area shows.
#[test]
fn tab_back_to_a_long_note_brings_its_area_into_view() {
    let mut harness = short_sheet();
    let lines = vec!["Zeile"; 30].join("\n");
    // In view before the typing, as for a user: only then does the note's area follow the cursor.
    harness.get_by_role_and_label(Role::MultilineTextInput, "Notiz").focus();
    harness.run_steps(5);
    harness
        .get_by_role_and_label(Role::MultilineTextInput, "Notiz")
        .type_text(&lines);
    harness.run_steps(5);
    let note = |harness: &Harness<'static, Fixture>| {
        harness
            .get_by_role_and_label(Role::MultilineTextInput, "Notiz")
            .is_focused()
    };
    let label = harness.get_by_role_and_label(Role::Label, "Notiz").rect();
    let text = harness.get_by_role_and_label(Role::MultilineTextInput, "Notiz").rect();
    assert!(text.top() < label.top(), "the note's area is not scrolled: {text:?}");

    for _ in 0..16 {
        harness.key_press(egui::Key::Tab);
        harness.run_steps(4);
        if note(&harness) {
            break;
        }
    }

    assert!(note(&harness), "Tab never came back to the note");
    let (top, bottom) = visible_band(&harness);
    let label = harness.get_by_role_and_label(Role::Label, "Notiz").rect();
    let body = egui::TextStyle::Body.resolve(&harness.ctx.global_style());
    let row = harness.ctx.fonts_mut(|fonts| fonts.row_height(&body));
    // Eight rows and the field's margins.
    assert!(
        label.bottom() >= top && label.bottom() + 8.0 * row + 16.0 <= bottom,
        "note below {label:?} outside {top}..{bottom}"
    );
}

#[test]
fn the_title_has_the_focus_when_the_sheet_opens_in_a_tall_window() {
    let harness = sheet_in(
        "de",
        egui::vec2(800.0, 1400.0),
        |d| d.open_new_entry(new_draft()),
        Vec::new(),
    );

    assert_eq!(super::super::tests::focused(&harness).as_deref(), Some("Titel"));
}

#[test]
fn tab_goes_from_the_info_icon_to_the_title_and_on_to_the_studio() {
    let mut harness = sheet_in(
        "de",
        egui::vec2(800.0, 1400.0),
        |d| d.open_new_entry(new_draft()),
        Vec::new(),
    );
    harness.get_by_role_and_label(Role::Button, "Hinweis zum Titel").focus();
    harness.run();
    let focused = |harness: &Harness<'static, Fixture>| super::super::tests::focused(harness).unwrap_or_default();
    assert_eq!(focused(&harness), "Hinweis zum Titel", "setup");

    harness.key_press(egui::Key::Tab);
    harness.run();
    assert_eq!(focused(&harness), "Titel");

    harness.key_press(egui::Key::Tab);
    harness.run();
    assert!(
        harness.get_by_role_and_label(Role::ComboBox, "Studio").is_focused(),
        "the studio dropdown, not {}",
        focused(&harness)
    );
}

#[test]
fn escape_with_the_info_popup_open_closes_the_popup_and_not_the_sheet() {
    let mut harness = sheet_in(
        "de",
        egui::vec2(800.0, 1400.0),
        |d| d.open_new_entry(new_draft()),
        Vec::new(),
    );
    harness.get_by_role_and_label(Role::Button, "Hinweis zum Titel").click();
    harness.run_steps(10);
    assert!(egui::Popup::is_any_open(&harness.ctx), "setup");

    crate::dialogs::layer_tests::hold_frame(&mut harness, egui::Key::Escape);
    harness.run_steps(5);

    assert!(!egui::Popup::is_any_open(&harness.ctx), "popup closed");
    assert!(super::flow_tests::is_open(&harness), "sheet closed too");
}
