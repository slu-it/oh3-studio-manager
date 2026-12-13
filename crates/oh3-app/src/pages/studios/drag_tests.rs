//! View tests of reordering studios by dragging a row's grip, on the whole app.

use super::tests::{content_texts, page_with, studio, theme};
use crate::app::{OH3App, content_button};
use crate::store::FakeWorker;
use crate::style::MIN_TOUCH;
use egui_kittest::Harness;
use egui_phosphor::regular::DOTS_SIX_VERTICAL;
use rstest::rstest;

/// The German page with studios A (1), B (2) and C (3) in that order.
fn three() -> (Harness<'static, OH3App>, FakeWorker) {
    page_with("de", vec![studio(1, "A"), studio(2, "B"), studio(3, "C")])
}

#[rstest]
#[case::dark(egui::Theme::Dark)]
#[case::light(egui::Theme::Light)]
fn every_row_ends_in_a_grip_drawn_like_the_pencil(#[case] which: egui::Theme) {
    let (mut harness, _worker) = three();
    theme(&mut harness, which);

    let icons = |icon: &str| {
        let texts = content_texts(&harness).into_iter();
        texts.filter(|t| t.text == icon).collect::<Vec<_>>()
    };
    let (grips, pencils) = (icons(DOTS_SIX_VERTICAL), icons(egui_phosphor::regular::PENCIL_SIMPLE));

    assert_eq!(grips.len(), 3, "one per studio, none in the add row: {grips:?}");
    for ((grip, pencil), name) in grips.iter().zip(&pencils).zip(["A", "B", "C"]) {
        let button = content_button(&harness, &format!("{name} verschieben")).rect();
        let row = content_button(&harness, name).rect();
        // The same font size gives the same line height.
        assert_eq!(
            (grip.color, grip.rect.height()),
            (pencil.color, pencil.rect.height()),
            "{name}: colour and size"
        );
        assert!(
            (grip.rect.center() - button.center()).length() < 1.0,
            "{name}: icon {:?} not centred in {button:?}",
            grip.rect
        );
        assert_eq!(
            (button.top(), button.bottom()),
            (row.top(), row.bottom()),
            "{name}: as tall as the row"
        );
    }
}

#[test]
fn the_grip_is_at_least_44_square_at_the_rows_right_end() {
    let (harness, _worker) = three();

    let grip = content_button(&harness, "A verschieben").rect();
    let add = content_button(&harness, "Studio hinzufügen").rect();

    assert!(grip.width() >= MIN_TOUCH && grip.height() >= MIN_TOUCH, "{grip:?}");
    assert_eq!(grip.right(), add.right(), "at the card's right edge");
}

// The grip senses drags without being focusable: there is no keyboard reorder, so Tab skips it.
#[test]
fn tab_skips_the_grip() {
    use egui_kittest::kittest::{NodeT as _, Queryable as _};
    let (mut harness, _worker) = three();
    content_button(&harness, "A löschen").focus();
    harness.run();

    harness.key_press(egui::Key::Tab);
    harness.run();

    let focused = harness
        .query_all_by_role(egui::accesskit::Role::Button)
        .find(|node| node.accesskit_node().is_focused())
        .expect("a focused button");
    assert_eq!(focused.accesskit_node().label().as_deref(), Some("B"));
}

#[test]
fn the_grip_is_named_in_english() {
    let (harness, _worker) = page_with("en", vec![studio(1, "A")]);

    content_button(&harness, "Move A");
}
