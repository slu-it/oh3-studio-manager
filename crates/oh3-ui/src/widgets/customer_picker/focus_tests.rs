//! View tests of the keyboard focus around the picker's open list, and of what closes the list.

use super::tests::{Fixture, buttons, is_open, opened, popup, press, search, some, type_text};
use super::*;
use crate::test_support::{customer_id, focused_name};
use egui::pos2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rstest::rstest;

const NOBODY: &str = "Kunde, Kein Kunde";

#[rstest]
#[case::nothing_typed("")]
#[case::a_text("an")]
fn escape_closes_the_list_and_puts_the_focus_on_the_button(#[case] typed: &str) {
    let mut harness = opened("de", Fixture::of(some()));
    type_text(&mut harness, typed);

    press(&mut harness, &[egui::Key::Escape]);

    assert!(!is_open(&harness), "still open");
    assert_eq!(focused_name(&harness).as_deref(), Some(NOBODY));
    assert_eq!(harness.state().choices, []);
}

/// Presses and releases the primary button at `pos`.
fn click_at(harness: &mut Harness<'static, Fixture>, pos: egui::Pos2) {
    crate::test_support::pointer_button(harness, pos, true);
    crate::test_support::pointer_button(harness, pos, false);
}

#[rstest]
#[case::beside_everything(|harness: &Harness<'static, Fixture>| pos2(popup(harness).center().x, 690.0), NOBODY)]
#[case::on_the_button(|harness: &Harness<'static, Fixture>| buttons(harness)[0].1.center(), NOBODY)]
fn a_click_outside_closes_the_list_and_puts_the_focus_on_the_button(
    #[case] place: fn(&Harness<'static, Fixture>) -> egui::Pos2,
    #[case] focus: &str,
) {
    let mut harness = opened("de", Fixture::of(some()));
    let place = place(&harness);

    click_at(&mut harness, place);

    assert!(!is_open(&harness), "still open");
    assert_eq!(focused_name(&harness).as_deref(), Some(focus));
    assert_eq!(harness.state().choices, []);
}

#[test]
fn a_click_into_a_text_field_outside_closes_the_list_and_leaves_the_focus_there() {
    let mut harness = opened("de", Fixture::of(some()).below_the_title());
    let title = harness.get_by_role_and_label(Role::TextInput, "Titel").rect().center();

    for pressed in [true, false] {
        crate::test_support::pointer_button(&mut harness, title, pressed);

        assert!(!is_open(&harness), "still open, pressed: {pressed}");
        assert_eq!(focused_name(&harness).as_deref(), Some("Titel"), "pressed: {pressed}");
    }
}

#[test]
fn a_click_beside_the_rows_leaves_the_list_open_and_the_focus_in_the_search_field() {
    let mut harness = opened("de", Fixture::of(some()));
    type_text(&mut harness, "zzz");
    let message = harness.get_by_role_and_label(Role::Label, "Keine Treffer").rect();

    click_at(&mut harness, message.center());

    assert!(is_open(&harness), "closed");
    assert!(search(&harness).is_some_and(|field| field.is_focused()));
}

#[test]
fn tab_goes_from_the_search_to_the_list_and_the_row_that_adds_one_and_then_closes_the_list() {
    let mut harness = opened("de", Fixture::of(some()));

    let mut stops = Vec::new();
    for _ in 0..3 {
        press(&mut harness, &[egui::Key::Tab]);
        stops.push((focused_name(&harness).unwrap_or_default(), is_open(&harness)));
    }

    let expected = [("Kunden", true), ("Neuer Kunde …", true), ("Titel", false)];
    assert_eq!(stops, expected.map(|(name, open)| (name.to_owned(), open)));
}

#[test]
fn shift_tab_from_the_search_field_closes_the_list_and_stays_on_the_button() {
    let mut harness = opened("de", Fixture::of(some()));

    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Tab);
    harness.run();

    assert_eq!(
        (is_open(&harness), focused_name(&harness).as_deref()),
        (false, Some(NOBODY))
    );
}

#[test]
fn the_arrows_and_enter_work_in_the_list_too() {
    let mut harness = opened("de", Fixture::of(some()));
    press(&mut harness, &[egui::Key::Tab]);
    assert_eq!(focused_name(&harness).as_deref(), Some("Kunden"), "setup");

    press(
        &mut harness,
        &[egui::Key::ArrowDown, egui::Key::ArrowDown, egui::Key::ArrowDown],
    );
    assert_eq!(focused_name(&harness).as_deref(), Some("Kunden"), "the focus moved on");
    press(&mut harness, &[egui::Key::Enter]);

    assert_eq!(harness.state().choices, [Choice::Picked(Some(customer_id(2)))]);
}

#[test]
fn enter_on_the_row_that_adds_one_asks_for_a_new_customer_and_picks_nothing() {
    let mut harness = opened("de", Fixture::of(some()));
    type_text(&mut harness, "berta");
    // The button that clears the text, the list, the row that adds one.
    press(&mut harness, &[egui::Key::Tab; 3]);

    press(&mut harness, &[egui::Key::Enter]);

    assert_eq!(harness.state().choices, [Choice::New("berta".to_owned())]);
}

#[rstest]
#[case::enter(egui::Key::Enter)]
#[case::space(egui::Key::Space)]
fn the_keys_of_a_button_open_the_list_and_pick_nothing(#[case] key: egui::Key) {
    let mut harness = Fixture::of(some()).harness("de");
    press(&mut harness, &[egui::Key::Tab]);
    assert_eq!(focused_name(&harness).as_deref(), Some(NOBODY), "setup");

    press(&mut harness, &[key]);

    assert!(is_open(&harness), "closed");
    assert!(search(&harness).is_some_and(|field| field.is_focused()));
    assert_eq!(search(&harness).and_then(|field| field.value()).as_deref(), Some(""));
    assert_eq!(harness.state().choices, []);
}

#[test]
fn the_focus_stays_on_the_button_when_a_line_appears_above_it() {
    let mut harness = opened("de", Fixture::of(some()));
    press(&mut harness, &[egui::Key::Escape]);
    assert_eq!(focused_name(&harness).as_deref(), Some(NOBODY), "setup");

    harness.state_mut().error_above = true;
    harness.run();

    assert_eq!(focused_name(&harness).as_deref(), Some(NOBODY));
}
