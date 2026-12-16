//! View tests of scrolling in the picker's open list: which rows are drawn, and where it stands after a key, a wheel, another
//! search text and when it is opened again.

use super::tests::{Fixture, crowd, highlighted, is_open, open, opened, press, rows, search, type_text};
use super::*;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

#[test]
fn the_highlighted_row_stays_in_view() {
    let mut harness = opened("de", Fixture::of(crowd(20)));

    for (key, presses) in [(egui::Key::ArrowDown, 15), (egui::Key::ArrowUp, 12)] {
        for press_no in 1..=presses {
            // Only the frames of the key going down and up: with the key held, a slow scroll would lag behind.
            harness.key_press(key);
            harness.step();
            let names = highlighted(&harness);
            assert_eq!(names.len(), 1, "{key:?} {press_no}");
            let row = harness.get_by_role_and_label(Role::Button, &names[0]).rect();
            let list = harness.get_by_role(Role::ListBox).rect();
            assert!(
                list.expand(0.5).contains_rect(row),
                "{key:?} {press_no}: {row:?} outside {list:?}"
            );
        }
    }
}

/// Scrolls the open list down by `points` with the wheel.
fn wheel(harness: &mut Harness<'static, Fixture>, points: f32) {
    harness.hover_at(harness.get_by_role(Role::ListBox).rect().center());
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        source: egui::MouseWheelSource::Wheel,
        delta: vec2(0.0, -points),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run_steps(30);
}

#[test]
fn of_five_thousand_customers_only_the_rows_in_view_are_drawn_wherever_the_list_is_scrolled() {
    let mut harness = opened("de", Fixture::of(crowd(5000)));
    assert_eq!(rows(&harness).len(), 7, "{:?}", rows(&harness));

    wheel(&mut harness, 100_000.0);

    let names = rows(&harness);
    // Six whole rows, or five and a part of two more, and the row that adds one.
    assert!((7..=8).contains(&names.len()), "{names:?}");
    assert!(names[0].as_str() > "Kunde 02000", "{names:?}");
    type_text(&mut harness, "4999");
    assert_eq!(
        rows(&harness),
        ["Kein Kunde", "Kunde 04999", "„4999“ als neuen Kunden anlegen …"]
    );
}

#[test]
fn a_new_search_text_starts_at_the_top_of_what_it_finds() {
    let mut harness = opened("de", Fixture::of(crowd(5000)));
    wheel(&mut harness, 100_000.0);
    assert!(!rows(&harness).contains(&"Kein Kunde".to_owned()), "setup: scrolled");

    type_text(&mut harness, "k");

    assert_eq!(rows(&harness)[..2], ["Kein Kunde", "Kunde 00001"]);
}

#[test]
fn opened_again_the_list_starts_anew() {
    let mut harness = opened("de", Fixture::of(crowd(20)));
    type_text(&mut harness, "k");
    press(&mut harness, &[egui::Key::ArrowDown]);
    wheel(&mut harness, 100_000.0);
    press(&mut harness, &[egui::Key::Enter]);
    assert!(!is_open(&harness), "setup");

    open(&mut harness);

    assert_eq!(rows(&harness)[..2], ["Kein Kunde", "Kunde 00001"]);
    assert_eq!(search(&harness).and_then(|field| field.value()).as_deref(), Some(""));
    assert_eq!(highlighted(&harness), Vec::<String>::new());
}

#[test]
fn the_wheel_moves_the_list_away_from_the_highlighted_row() {
    let mut harness = opened("de", Fixture::of(crowd(20)));
    type_text(&mut harness, "k");
    assert_eq!(highlighted(&harness), ["Kunde 00001"], "setup");

    wheel(&mut harness, 100_000.0);

    let names = rows(&harness);
    assert_eq!(names[names.len() - 2], "Kunde 00020", "{names:?}");
}

#[test]
fn an_arrow_on_the_row_that_adds_a_customer_leaves_the_list_where_it_was_scrolled() {
    let mut harness = opened("de", Fixture::of(crowd(20)));
    press(&mut harness, &[egui::Key::ArrowDown; 22]);
    assert_eq!(highlighted(&harness), ["Neuer Kunde …"], "setup");
    wheel(&mut harness, -100_000.0);
    assert_eq!(rows(&harness)[0], "Kein Kunde", "setup");

    press(&mut harness, &[egui::Key::ArrowDown]);

    assert_eq!(rows(&harness)[0], "Kein Kunde");
}
