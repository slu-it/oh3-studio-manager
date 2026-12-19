//! View tests of the colour dot in the Studios page's rows and of the leading slot it shares with the add row's plus.

use super::tests::{content_text, content_texts_equal, page, page_with, slot};
use crate::app::OH3App;
use crate::test_support::content_button;
use egui_kittest::Harness;
use oh3_core::StudioColor;
use oh3_ui::store::FakeWorker;
use oh3_ui::studio_colors;
use oh3_ui::style::SIDEBAR_WIDTH;
use oh3_ui::test_support::{coloured, filled_circles, heading};

/// The studios A (1, red) and B (2, purple) on the Studios page.
fn red_and_purple() -> (Harness<'static, OH3App>, FakeWorker) {
    page_with(
        "de",
        vec![
            coloured(1, "A", StudioColor::Red),
            coloured(2, "B", StudioColor::Purple),
        ],
    )
}

/// The centres and diameters of the circles of `color`'s fill painted in the content area.
fn dots_in_content(harness: &Harness<'static, OH3App>, color: StudioColor) -> Vec<(egui::Pos2, f32)> {
    let dark = harness.ctx.global_style().visuals.dark_mode;
    filled_circles(harness, studio_colors::fill(color, dark))
        .into_iter()
        .filter(|(centre, _)| centre.x >= SIDEBAR_WIDTH)
        .collect()
}

#[test]
fn every_row_shows_a_12_point_dot_of_its_colour_at_the_text_inset() {
    let (harness, _worker) = red_and_purple();

    for (label, color) in [("A", StudioColor::Red), ("B", StudioColor::Purple)] {
        let row = content_button(&harness, label).rect();
        let centre = egui::pos2(row.left() + 16.0 + slot(&harness) / 2.0, row.center().y);
        assert_eq!(dots_in_content(&harness, color), [(centre, 12.0)], "{label}");
    }
}

#[test]
fn the_add_rows_text_is_indented_like_a_name_and_its_plus_centred_on_the_dot() {
    let (harness, _worker) = red_and_purple();

    let add = content_button(&harness, "Studio hinzufügen").rect();
    let text = content_texts_equal(&harness, "Studio hinzufügen");
    let name = content_texts_equal(&harness, "A");
    let plus = content_texts_equal(&harness, egui_phosphor::regular::PLUS);
    let dots = dots_in_content(&harness, StudioColor::Red);

    assert_eq!(
        (text.len(), name.len(), plus.len(), dots.len()),
        (1, 1, 1, 1),
        "{text:?} {plus:?} {dots:?}"
    );
    assert_eq!(text[0].rect.left(), name[0].rect.left(), "indent");
    assert!(
        (plus[0].rect.center().x - dots[0].0.x).abs() < 0.01,
        "plus {:?}, dot {:?}",
        plus[0].rect,
        dots[0]
    );
    assert!(
        (plus[0].rect.center().y - add.center().y).abs() < 1.0,
        "{:?} in {add:?}",
        plus[0].rect
    );
}

#[test]
fn a_click_on_the_dot_opens_the_studio() {
    let (mut harness, _worker) = red_and_purple();
    let (centre, _) = dots_in_content(&harness, StudioColor::Purple)[0];

    harness.hover_at(centre);
    harness.run();
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: centre,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    harness.run();

    assert_eq!(heading(&harness), "B");
}

/// The colour dot sits in the leading slot at the 16-point text inset; the name follows 8 points after the slot.
#[test]
fn the_name_follows_the_colour_dot_and_is_centred_in_its_row() {
    let (harness, _worker) = page();

    let row = content_button(&harness, "A").rect();
    let text = content_text(&harness, "A");

    assert_eq!(text.rect.left(), row.left() + 16.0 + slot(&harness) + 8.0);
    assert!(
        (text.rect.center().y - row.center().y).abs() < 0.5,
        "{:?} in {row:?}",
        text.rect
    );
}
