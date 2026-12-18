use super::*;
use crate::test_support::{drag, focused_name, shapes};
use crate::widgets::status_dropdown::WIDTH;
use egui::accesskit::{Role, Toggled};
use egui::{Event, Key, Modifiers, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use rstest::rstest;

/// What the test filter holds and how often a frame reported a change.
struct Fixture {
    payment: Payment,
    reported: u32,
    /// The text of the text fields above and below.
    text: String,
    /// How many repeats of Enter or Space the widgets after the filter saw.
    repeats_seen: usize,
}

fn harness(locale: &str, payment: Payment) -> Harness<'static, Fixture> {
    rust_i18n::set_locale(locale);
    let mut harness = Harness::builder()
        .with_size(vec2(400.0, 500.0))
        .with_context_setup(crate::style::apply)
        .build_ui_state(
            |ui, state: &mut Fixture| {
                // A text field above the filter and one below its open list.
                let label = ui.label("Oben").id;
                ui.text_edit_singleline(&mut state.text).labelled_by(label);
                let changed = show(ui, Id::unique("payment"), WIDTH, &mut state.payment);
                state.reported += u32::from(changed);
                state.repeats_seen += ui.input(|input| {
                    input
                        .events
                        .iter()
                        .filter(|event| {
                            matches!(
                                event,
                                Event::Key {
                                    key: Key::Enter | Key::Space,
                                    repeat: true,
                                    ..
                                }
                            )
                        })
                        .count()
                });
                ui.add_space(200.0);
                let label = ui.label("Notiz").id;
                ui.text_edit_singleline(&mut state.text).labelled_by(label);
            },
            Fixture {
                payment,
                reported: 0,
                text: String::new(),
                repeats_seen: 0,
            },
        );
    harness.run();
    harness
}

fn open(harness: &mut Harness<'static, Fixture>) {
    harness.get_by_role(Role::ComboBox).click();
    harness.run();
}

/// The names of the buttons of the open list, top to bottom, with whether each is marked.
fn items(harness: &Harness<'static, Fixture>) -> Vec<(String, bool)> {
    let mut found: Vec<(f32, String, bool)> = harness
        .query_all_by_role(Role::Button)
        .map(|node| {
            let node_ = node.accesskit_node();
            (
                node.rect().top(),
                node_.label().unwrap_or_default(),
                node_.toggled() == Some(Toggled::True),
            )
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, name, marked)| (name, marked)).collect()
}

/// Right of the open list, above the text field below.
const OUTSIDE: egui::Pos2 = pos2(380.0, 100.0);

fn open_with_the_keyboard(harness: &mut Harness<'static, Fixture>) {
    harness.get_by_role(Role::ComboBox).focus();
    harness.run();
    crate::test_support::press(harness, Key::Space);
    assert!(!items(harness).is_empty(), "setup: the list opens");
}

fn key_event(key: Key, pressed: bool, repeat: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat,
        modifiers: Modifiers::NONE,
    }
}

/// Presses `key` without letting it go and runs that one frame.
fn hold(harness: &mut Harness<'static, Fixture>, key: Key) {
    harness.event(key_event(key, true, false));
    harness.step();
}

/// A repeat of the held `key`, in one frame.
fn repeat(harness: &mut Harness<'static, Fixture>, key: Key) {
    harness.event(key_event(key, true, true));
    harness.step();
}

fn release(harness: &mut Harness<'static, Fixture>, key: Key) {
    harness.event(key_event(key, false, false));
    harness.run();
}

/// How many painted texts contain `text`.
fn painted(harness: &Harness<'static, Fixture>, text: &str) -> usize {
    shapes(harness)
        .into_iter()
        .filter(|shape| matches!(shape, egui::Shape::Text(t) if t.galley.text().contains(text)))
        .count()
}

#[rstest]
#[case::german_all("de", Payment::All, "Zahlung: Alle Zahlungen", "Alle Zahlungen")]
#[case::german_paid("de", Payment::Paid, "Zahlung: Bezahlt", "Bezahlt")]
#[case::german_unpaid("de", Payment::Unpaid, "Zahlung: Offen", "Offen")]
#[case::english_all("en", Payment::All, "Payment: Any payment", "Any payment")]
#[case::english_paid("en", Payment::Paid, "Payment: Paid", "Paid")]
#[case::english_unpaid("en", Payment::Unpaid, "Payment: Unpaid", "Unpaid")]
fn the_button_is_named_by_the_payment_and_its_value_is_the_shown_text_alone(
    #[case] locale: &str,
    #[case] payment: Payment,
    #[case] name: &str,
    #[case] value: &str,
) {
    let harness = harness(locale, payment);

    let node = harness.get_by_role(Role::ComboBox);
    assert_eq!(node.accesskit_node().label().as_deref(), Some(name));
    assert_eq!(node.accesskit_node().value().as_deref(), Some(value));
}

#[test]
fn the_list_has_any_payment_paid_and_unpaid_in_that_order_and_marks_the_shown_one() {
    let mut harness = harness("de", Payment::Paid);
    open(&mut harness);

    assert_eq!(
        items(&harness),
        [
            ("Alle Zahlungen".to_owned(), false),
            ("Bezahlt".to_owned(), true),
            ("Offen".to_owned(), false),
        ]
    );
}

#[test]
fn only_the_paid_item_and_the_button_showing_it_have_the_euro_icon() {
    let mut harness = harness("de", Payment::All);
    assert_eq!(painted(&harness, CURRENCY_EUR), 0, "the button of any payment");
    open(&mut harness);
    assert_eq!(painted(&harness, CURRENCY_EUR), 1, "the list");

    harness.get_by_role_and_label(Role::Button, "Bezahlt").click();
    harness.run();
    assert_eq!(
        painted(&harness, CURRENCY_EUR),
        1,
        "the button of paid, the list closed"
    );
}

#[rstest]
#[case::paid("Bezahlt", Payment::Paid)]
#[case::unpaid("Offen", Payment::Unpaid)]
fn a_click_picks_the_item_closes_the_list_and_reports_it_once(#[case] item: &str, #[case] expected: Payment) {
    let mut harness = harness("de", Payment::All);
    open(&mut harness);

    harness.get_by_role_and_label(Role::Button, item).click();
    harness.run();

    assert_eq!(harness.state().payment, expected);
    assert_eq!(harness.state().reported, 1, "reported once");
    assert!(items(&harness).is_empty(), "the list closed");
    assert_eq!(
        harness.get_by_role(Role::ComboBox).accesskit_node().value().as_deref(),
        Some(item)
    );
}

#[test]
fn a_click_on_the_shown_item_closes_the_list_and_reports_nothing() {
    let mut harness = harness("de", Payment::Paid);
    open(&mut harness);

    harness.get_by_role_and_label(Role::Button, "Bezahlt").click();
    harness.run();

    assert_eq!((harness.state().payment, harness.state().reported), (Payment::Paid, 0));
    assert!(items(&harness).is_empty(), "the list closed");
}

#[test]
fn the_keyboard_opens_the_list_and_enter_picks_the_item_the_arrows_reached() {
    let mut harness = harness("de", Payment::All);
    harness.get_by_role(Role::ComboBox).focus();
    harness.run();

    crate::test_support::press(&mut harness, Key::Space);
    assert!(!items(&harness).is_empty(), "setup: the list opens");
    for key in [Key::ArrowDown, Key::ArrowDown, Key::Enter] {
        crate::test_support::press(&mut harness, key);
    }

    assert_eq!(harness.state().payment, Payment::Paid);
    assert!(items(&harness).is_empty(), "the list closed");
    assert_eq!(
        crate::test_support::focused_name(&harness).as_deref(),
        Some("Zahlung: Bezahlt"),
        "the focus is on the button"
    );
}

#[test]
fn escape_closes_the_list_and_the_focus_is_on_the_button() {
    let mut harness = harness("de", Payment::All);
    harness.get_by_role(Role::ComboBox).focus();
    harness.run();
    crate::test_support::press(&mut harness, Key::Space);
    crate::test_support::press(&mut harness, Key::ArrowDown);
    assert_eq!(
        crate::test_support::focused_name(&harness).as_deref(),
        Some("Alle Zahlungen"),
        "setup: the focus is in the list"
    );

    crate::test_support::press(&mut harness, Key::Escape);

    assert!(items(&harness).is_empty(), "the list closed");
    assert_eq!(
        crate::test_support::focused_name(&harness).as_deref(),
        Some("Zahlung: Alle Zahlungen")
    );
    assert_eq!((harness.state().payment, harness.state().reported), (Payment::All, 0));
}

#[rstest]
#[case::german_all("de", Payment::All)]
#[case::english_all("en", Payment::All)]
#[case::german_paid("de", Payment::Paid)]
fn the_button_is_as_wide_as_the_status_dropdown_and_shows_the_longest_text_whole(
    #[case] locale: &str,
    #[case] payment: Payment,
) {
    let harness = harness(locale, payment);

    let control = harness.get_by_role(Role::ComboBox).rect();
    assert!((control.width() - WIDTH).abs() < 0.5, "{control:?}");
    let text = shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(t) if control.contains_rect(t.visual_bounding_rect()) => Some(t),
            _ => None,
        })
        .filter(|t| t.galley.text() != CURRENCY_EUR)
        .count();
    assert_eq!(text, 1, "{locale} {payment:?}: the shown text, whole inside the button");
}

#[test]
fn the_hover_text_is_the_shown_text() {
    let mut harness = harness("de", Payment::Unpaid);
    let button = harness.get_by_role(Role::ComboBox).rect();
    let before = painted(&harness, "Offen");

    harness.hover_at(button.center());
    harness.run_steps(8); // a tooltip waits until the pointer rests

    assert_eq!(painted(&harness, "Offen"), before + 1);
}

const ANY: &str = "Zahlung: Alle Zahlungen";

#[rstest]
#[case::on_the_button(0)]
#[case::on_an_item(1)]
fn escape_closes_the_list_with_the_key_still_down_and_the_focus_stays_on_the_button(#[case] tabs: usize) {
    let mut harness = harness("de", Payment::All);
    open_with_the_keyboard(&mut harness);
    for _ in 0..tabs {
        crate::test_support::press(&mut harness, Key::Tab);
    }

    hold(&mut harness, Key::Escape);
    assert_eq!(focused_name(&harness).as_deref(), Some(ANY), "in the frame of the key");
    // egui draws the list in the key's frame and closes it at that frame's end.
    harness.step();
    assert!(items(&harness).is_empty(), "closed with the key still down");
    assert_eq!(focused_name(&harness).as_deref(), Some(ANY), "with the key still down");
    release(&mut harness, Key::Escape);

    assert_eq!(focused_name(&harness).as_deref(), Some(ANY));
    let above = harness.get_by_role_and_label(Role::TextInput, "Oben").rect().center();
    drag(&mut harness, above, above);
    assert_eq!(
        focused_name(&harness).as_deref(),
        Some("Oben"),
        "the closed filter lets the focus go"
    );
}

#[test]
fn enter_on_an_item_picks_it_and_a_held_enter_does_not_open_the_list_again() {
    let mut harness = harness("de", Payment::All);
    open_with_the_keyboard(&mut harness);
    crate::test_support::press(&mut harness, Key::Tab);
    crate::test_support::press(&mut harness, Key::Tab);
    assert_eq!(focused_name(&harness).as_deref(), Some("Bezahlt"), "setup");

    hold(&mut harness, Key::Enter);
    assert_eq!(harness.state().payment, Payment::Paid, "picked in the frame of the key");
    harness.step();
    assert!(items(&harness).is_empty(), "closed with the key still down");
    for _ in 0..3 {
        repeat(&mut harness, Key::Enter);
        assert!(items(&harness).is_empty(), "a repeat of the held key opened it again");
    }
    release(&mut harness, Key::Enter);

    assert!(items(&harness).is_empty(), "closed");
    assert_eq!(focused_name(&harness).as_deref(), Some("Zahlung: Bezahlt"));
    assert_eq!((harness.state().payment, harness.state().reported), (Payment::Paid, 1));
}

#[test]
fn a_click_on_the_button_closes_the_list_and_gives_the_keyboards_focus_back_to_it() {
    let mut harness = harness("de", Payment::All);
    open_with_the_keyboard(&mut harness);
    crate::test_support::press(&mut harness, Key::Tab);
    assert_eq!(focused_name(&harness).as_deref(), Some("Alle Zahlungen"), "setup");
    let button = harness.get_by_role(Role::ComboBox).rect().center();

    drag(&mut harness, button, button);

    assert!(items(&harness).is_empty(), "closed");
    assert_eq!(focused_name(&harness).as_deref(), Some(ANY));
}

#[test]
fn a_click_outside_closes_the_list_and_gives_the_keyboards_focus_back_to_the_button() {
    let mut harness = harness("de", Payment::All);
    open_with_the_keyboard(&mut harness);
    crate::test_support::press(&mut harness, Key::Tab);

    drag(&mut harness, OUTSIDE, OUTSIDE);

    assert!(items(&harness).is_empty(), "closed");
    assert_eq!(focused_name(&harness).as_deref(), Some(ANY));
    assert_eq!((harness.state().payment, harness.state().reported), (Payment::All, 0));
}

#[test]
fn a_click_outside_a_list_the_mouse_opened_closes_it_and_focuses_nothing() {
    let mut harness = harness("de", Payment::All);
    open(&mut harness);

    drag(&mut harness, OUTSIDE, OUTSIDE);

    assert!(items(&harness).is_empty(), "closed");
    assert_eq!(focused_name(&harness), None);
}

#[rstest]
#[case::above("Oben")]
#[case::below("Notiz")]
fn a_click_into_a_text_field_closes_the_list_and_leaves_the_focus_in_the_field(#[case] field: &str) {
    let mut harness = harness("de", Payment::All);
    open_with_the_keyboard(&mut harness);
    crate::test_support::press(&mut harness, Key::Tab);
    let at = harness.get_by_role_and_label(Role::TextInput, field).rect().center();

    drag(&mut harness, at, at);

    assert!(items(&harness).is_empty(), "closed");
    assert_eq!(focused_name(&harness).as_deref(), Some(field));
}

#[rstest]
#[case::enter(Key::Enter)]
#[case::space(Key::Space)]
fn a_held_key_on_the_button_opens_the_list_once_and_its_repeats_do_not_close_it(#[case] key: Key) {
    let mut harness = harness("de", Payment::All);
    harness.get_by_role(Role::ComboBox).focus();
    harness.run();

    hold(&mut harness, key);
    harness.step();
    assert!(!items(&harness).is_empty(), "opened by the first press");
    for _ in 0..3 {
        repeat(&mut harness, key);
        harness.step();
        assert!(!items(&harness).is_empty(), "a repeat closed it");
    }
    release(&mut harness, key);

    assert!(!items(&harness).is_empty(), "still open");
}

#[rstest]
#[case::enter(Key::Enter)]
#[case::space(Key::Space)]
fn a_repeat_of_a_key_held_since_before_the_focus_came_to_an_item_does_not_pick_it(#[case] key: Key) {
    let mut harness = harness("de", Payment::All);
    harness.get_by_role(Role::ComboBox).focus();
    harness.run();
    // The key opens the list with its first press and stays down while Tab moves the focus to the first item.
    hold(&mut harness, key);
    harness.step();
    crate::test_support::press(&mut harness, Key::Tab);
    assert_eq!(focused_name(&harness).as_deref(), Some("Alle Zahlungen"), "setup");
    assert!(!items(&harness).is_empty(), "setup: open");

    repeat(&mut harness, key);
    harness.step();

    assert!(
        !items(&harness).is_empty(),
        "the repeat picked the item and closed the list"
    );
    assert_eq!(harness.state().reported, 0);
}

#[test]
fn the_repeats_of_a_held_space_stay_in_the_input_of_a_text_field_that_has_the_focus() {
    let mut harness = harness("de", Payment::All);
    harness.get_by_role_and_label(Role::TextInput, "Oben").focus();
    harness.run();

    hold(&mut harness, Key::Space);
    repeat(&mut harness, Key::Space);

    assert_eq!(harness.state().repeats_seen, 1);
}
