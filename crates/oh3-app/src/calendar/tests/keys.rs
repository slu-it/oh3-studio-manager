//! The calendar's keyboard shortcuts.

use super::*;
use egui::{Key, Modifiers};
use rstest::rstest;

fn press(harness: &mut Harness<'static, Fixture>, key: Key) {
    harness.key_press(key);
    harness.run();
}

fn press_with(harness: &mut Harness<'static, Fixture>, modifiers: Modifiers, key: Key) {
    harness.key_press_modifiers(modifiers, key);
    harness.run();
}

#[rstest]
#[case::right(Key::ArrowRight, "KW 52 · 21.–27. Dez. 2026")]
#[case::left(Key::ArrowLeft, "KW 50 · 7.–13. Dez. 2026")]
fn the_arrow_keys_move_the_range_back_and_forward(#[case] key: Key, #[case] label: &str) {
    let mut harness = Fixture::new().harness("de");

    press(&mut harness, key);

    harness.get_by_label(label);
    let expected = harness.state().state.view.range();
    assert_eq!(harness.state().output.unwrap().range, expected);
}

#[test]
fn t_goes_to_today() {
    let mut harness = Fixture::new().harness("de");
    click(&mut harness, "Weiter");

    press(&mut harness, Key::T);

    harness.get_by_label("KW 51 · 14.–20. Dez. 2026");
}

#[rstest]
#[case::day(Key::D, CalendarMode::Day)]
#[case::week(Key::W, CalendarMode::Week)]
#[case::month(Key::M, CalendarMode::Month)]
fn d_w_and_m_switch_the_mode(#[case] key: Key, #[case] mode: CalendarMode) {
    // From a mode that is none of the three keys' target in turn: start from another one.
    let from = if mode == CalendarMode::Week {
        CalendarMode::Month
    } else {
        CalendarMode::Week
    };
    let mut harness = Fixture::new().mode(from).harness("de");

    press(&mut harness, key);

    assert_eq!(harness.state().state.mode(), mode);
}

#[rstest]
#[case::plus(Key::Plus, Modifiers::COMMAND, 11.2)]
#[case::equals(Key::Equals, Modifiers::COMMAND, 11.2)]
#[case::shifted_equals_as_on_a_us_keyboard(Key::Equals, Modifiers::COMMAND | Modifiers::SHIFT, 11.2)]
// What the platform layer reports for Ctrl on Linux and Windows: command follows ctrl.
#[case::ctrl_plus(Key::Plus, Modifiers { ctrl: true, command: true, ..Modifiers::NONE }, 11.2)]
#[case::minus(Key::Minus, Modifiers::COMMAND, 17.5)]
fn command_with_plus_equals_or_minus_zooms_the_hours_and_not_the_window(
    #[case] key: Key,
    #[case] modifiers: Modifiers,
    #[case] hours: f32,
) {
    let mut harness = Fixture::new().harness("de");

    press_with(&mut harness, modifiers, key);

    assert!((harness.state().state.span().hours() - hours).abs() < 1e-3);
    assert_eq!(harness.ctx.zoom_factor(), 1.0, "the whole UI is not scaled");
}

#[rstest]
#[case::plus(Key::Plus, 5)]
#[case::equals(Key::Equals, 5)]
#[case::minus(Key::Minus, 6)]
fn command_zoom_steps_the_weeks_in_the_month(#[case] key: Key, #[case] weeks: u8) {
    let mut harness = Fixture::new().mode(CalendarMode::Month).harness("de");

    press_with(&mut harness, Modifiers::COMMAND, key);

    assert_eq!(harness.state().state.weeks().weeks(), weeks);
    assert_eq!(harness.state().state.span(), HourSpan::default());
}

#[test]
fn command_n_asks_for_a_new_booking() {
    let mut harness = Fixture::new().harness("de");

    press_with(&mut harness, Modifiers::COMMAND, Key::N);

    assert_eq!(harness.state().actions, [CalendarAction::NewBooking]);
}

#[test]
fn command_n_does_nothing_without_studios() {
    let mut harness = Fixture::new().studios(Vec::new()).harness("de");

    press_with(&mut harness, Modifiers::COMMAND, Key::N);

    assert_eq!(harness.state().actions, []);
}

#[test]
fn a_plain_key_with_command_held_is_not_a_shortcut() {
    let mut harness = Fixture::new().harness("de");

    press_with(&mut harness, Modifiers::COMMAND, Key::D);
    press_with(&mut harness, Modifiers::COMMAND, Key::ArrowRight);

    assert_eq!(harness.state().state.mode(), CalendarMode::Week);
    harness.get_by_label("KW 51 · 14.–20. Dez. 2026");
}

/// Every shortcut, as the keys to press.
const ALL: [(Modifiers, Key); 11] = [
    (Modifiers::NONE, Key::ArrowLeft),
    (Modifiers::NONE, Key::ArrowRight),
    (Modifiers::NONE, Key::T),
    (Modifiers::NONE, Key::D),
    (Modifiers::NONE, Key::M),
    (Modifiers::COMMAND, Key::Plus),
    (Modifiers::COMMAND, Key::Equals),
    (Modifiers::COMMAND, Key::Minus),
    (Modifiers::COMMAND, Key::N),
    (Modifiers::NONE, Key::W),
    (Modifiers::NONE, Key::ArrowRight),
];

/// What the shortcuts could have changed.
fn snapshot(harness: &Harness<'static, Fixture>) -> (CalendarMode, Date, HourSpan, MonthWeeks, usize) {
    let fixture = harness.state();
    (
        fixture.state.mode(),
        fixture.state.view.anchor,
        fixture.state.span(),
        fixture.state.weeks(),
        fixture.actions.len(),
    )
}

#[test]
fn no_shortcut_acts_while_a_sheet_or_dialog_is_open() {
    let mut harness = Fixture::new().without_shortcuts().harness("de");
    let before = snapshot(&harness);

    for (modifiers, key) in ALL {
        press_with(&mut harness, modifiers, key);
    }

    assert_eq!(snapshot(&harness), before);
}

#[test]
fn no_shortcut_acts_while_a_text_field_has_the_focus() {
    let mut harness = Fixture::new().with_field().harness("de");
    harness.get_by_role(Role::TextInput).focus();
    harness.run();
    let before = snapshot(&harness);

    for (modifiers, key) in ALL {
        press_with(&mut harness, modifiers, key);
    }

    assert_eq!(snapshot(&harness), before);
}

#[test]
fn the_shortcuts_act_again_when_the_text_field_loses_the_focus() {
    let mut harness = Fixture::new().with_field().harness("de");
    harness.get_by_role(Role::TextInput).focus();
    harness.run();
    press(&mut harness, Key::D);
    assert_eq!(harness.state().state.mode(), CalendarMode::Week);

    press(&mut harness, Key::Escape);
    press(&mut harness, Key::D);

    assert_eq!(harness.state().state.mode(), CalendarMode::Day);
}

#[rstest]
#[case::right(Key::ArrowRight)]
#[case::left(Key::ArrowLeft)]
fn an_arrow_key_with_a_widget_focused_moves_the_focus_and_not_the_range(#[case] key: Key) {
    let mut harness = Fixture::new().harness("de");
    harness.get_by_role_and_label(Role::Button, "Heute").focus();
    harness.run();

    press(&mut harness, key);

    harness.get_by_label("KW 51 · 14.–20. Dez. 2026");
}

#[rstest]
#[case::shift(Modifiers::SHIFT)]
#[case::alt(Modifiers::ALT)]
fn a_plain_key_with_shift_or_alt_held_is_not_a_shortcut(#[case] modifiers: Modifiers) {
    let mut harness = Fixture::new().harness("de");

    for key in [Key::T, Key::D, Key::M, Key::ArrowRight] {
        press_with(&mut harness, modifiers, key);
    }

    assert_eq!(harness.state().state.mode(), CalendarMode::Week);
    harness.get_by_label("KW 51 · 14.–20. Dez. 2026");
}
