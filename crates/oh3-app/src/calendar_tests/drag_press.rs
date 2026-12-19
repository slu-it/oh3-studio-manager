//! What a press in the day and week grid holds on to: the thing under the point pressed, wherever the pointer is when
//! egui hands the press out (it hit-tests with the last position of a frame).

use super::*;
use egui::Event;
use oh3_ui::test_support::{pointer_button, press_and_move};

#[test]
fn a_drag_in_a_sheet_over_the_grid_stays_the_sheet_s() {
    let (mut harness, _worker) = super::drag_entry::app_showing(Vec::new());
    click(&mut harness, "Neuer Eintrag");
    let title = |harness: &Harness<'static, crate::app::OH3App>| {
        let node = harness.get_by_role_and_label(Role::TextInput, "Titel");
        (node.rect(), node.value().unwrap_or_default())
    };
    harness.get_by_role_and_label(Role::TextInput, "Titel").focus();
    harness.run();
    harness.event(Event::Text("Hochzeit".to_owned()));
    harness.run();
    let (field, text) = title(&harness);
    assert_eq!(text, "Hochzeit");

    // Selects the whole text; what is typed next replaces it.
    let (from, to) = (
        field.left_center() + vec2(2.0, 0.0),
        field.right_center() - vec2(4.0, 0.0),
    );
    press_and_move(&mut harness, from, to);
    pointer_button(&mut harness, to, false);
    harness.event(Event::Text("X".to_owned()));
    harness.run();

    assert_eq!(title(&harness).1, "X");
}
