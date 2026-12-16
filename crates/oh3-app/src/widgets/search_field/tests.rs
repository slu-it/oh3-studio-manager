//! Where the search field draws its icons and when the clear button lights up.

use egui::accesskit::Role;
use egui::{Id, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::*;
use crate::test_support::below_the_middle;

fn harness(text: &str) -> Harness<'static, String> {
    let id = Id::unique("search");
    Harness::builder()
        .with_size(egui::vec2(400.0, 100.0))
        .with_context_setup(crate::style::apply)
        .build_ui_state(
            move |ui, text: &mut String| {
                show(ui, id, "Suchen", "Suche leeren", text);
            },
            text.to_owned(),
        )
}

/// The centre and first vertex colour of the text `glyph` painted in the last frame.
fn painted(harness: &Harness<'static, String>, glyph: &str) -> (Pos2, egui::Color32) {
    let found: Vec<_> = harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == glyph => {
                let color = shape.galley.rows[0].row.visuals.mesh.vertices[0].color;
                Some((shape.pos + shape.galley.size() / 2.0, color))
            }
            _ => None,
        })
        .collect();
    assert_eq!(found.len(), 1, "{glyph:?} painted {found:?}");
    found[0]
}

#[test]
fn the_magnifier_is_centred_in_its_slot_at_the_left_of_the_field() {
    let harness = harness("");

    let field = harness.get_by_role(Role::TextInput).rect();
    let (center, _) = painted(&harness, MAGNIFYING_GLASS);

    assert!(
        (center.x - (field.left() + 20.0)).abs() < 1.5,
        "{center:?} in {field:?}"
    );
    assert!((center.y - field.center().y).abs() < 1.5, "{center:?} in {field:?}");
}

#[test]
fn the_clear_button_is_weak_until_it_is_hovered_or_has_the_keyboard_focus() {
    let mut harness = harness("Anna");
    harness.run();
    let (_, idle) = painted(&harness, X);

    harness.get_by_role_and_label(Role::Button, "Suche leeren").hover();
    harness.run();
    let (_, hovered) = painted(&harness, X);
    assert_ne!(hovered, idle, "hovered");

    harness.get_by_role(Role::TextInput).hover();
    harness.get_by_role_and_label(Role::Button, "Suche leeren").focus();
    harness.run();
    harness.get_by_role(Role::TextInput).hover();
    harness.run();
    let (_, focused) = painted(&harness, X);
    assert_ne!(focused, idle, "focused");
}

#[rstest::rstest]
#[case::the_hint("", "Suchen")]
#[case::the_text("Anna", "Anna")]
fn the_text_the_hint_and_the_cursor_are_in_the_middle_of_the_field_like_the_magnifier(
    #[case] text: &str,
    #[case] shown: &str,
) {
    let mut harness = harness(text);
    harness.get_by_role(Role::TextInput).focus();
    harness.run();

    let field = harness.get_by_role(Role::TextInput).rect();
    assert_eq!(field.height(), MIN_TOUCH, "setup");
    let (text, cursor) = below_the_middle(&harness, field, shown);
    assert!(
        text.abs() <= 0.5 && cursor.abs() <= 0.5,
        "text {text}, cursor {cursor} below the middle"
    );
    let (magnifier, _) = painted(&harness, MAGNIFYING_GLASS);
    assert!(
        (magnifier.y - field.center().y).abs() <= 0.5,
        "{magnifier:?} in {field:?}"
    );
}
