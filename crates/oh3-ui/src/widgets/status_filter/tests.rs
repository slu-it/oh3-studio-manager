use super::*;
use crate::booking_status::{self, StatusSet};
use crate::test_support::{drag, focused_name, shapes};
use crate::widgets::status_dropdown::WIDTH;
use egui::accesskit::{Role, Toggled};
use egui::{Event, Key, Modifiers, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use egui_phosphor::regular::{CALENDAR_CHECK, CHECK, MAGIC_WAND, PROHIBIT, QUESTION};
use oh3_core::BookingStatus::{self, Cancelled, Done, Editing, Requested};
use rstest::rstest;

/// What the test filter holds and what it reported.
struct Fixture {
    selected: StatusSet,
    /// Whether the last frame reported a change.
    changed: bool,
    /// How many frames reported one.
    reported: u32,
    /// The text of the text fields above and below.
    text: String,
}

fn harness(locale: &str, selected: StatusSet) -> Harness<'static, Fixture> {
    rust_i18n::set_locale(locale);
    let fixture = Fixture {
        selected,
        changed: false,
        reported: 0,
        text: String::new(),
    };
    let mut harness = Harness::builder()
        .with_size(vec2(400.0, 500.0))
        .with_context_setup(crate::style::apply)
        .build_ui_state(
            |ui, state: &mut Fixture| {
                // A text field above the filter and one below its open list.
                let label = ui.label("Oben").id;
                ui.text_edit_singleline(&mut state.text).labelled_by(label);
                state.changed = show(ui, Id::unique("status filter"), WIDTH, &mut state.selected);
                state.reported += u32::from(state.changed);
                ui.add_space(300.0);
                let label = ui.label("Notiz").id;
                ui.text_edit_singleline(&mut state.text).labelled_by(label);
            },
            fixture,
        );
    harness.run();
    harness
}

/// The default filter's accessible name.
const FOUR: &str = "Status: Angefragt, Bestätigt, Nachbearbeitung, Abgeschlossen";
const NAMES: [&str; 5] = [
    "Angefragt",
    "Bestätigt",
    "Nachbearbeitung",
    "Abgeschlossen",
    "Storniert",
];
/// Right of the open list, above the text field.
const OUTSIDE: egui::Pos2 = pos2(380.0, 100.0);

fn open_with_the_mouse(harness: &mut Harness<'static, Fixture>) {
    harness.get_by_role(Role::ComboBox).click();
    harness.run();
    assert!(is_open(harness), "setup: the list opens");
}

fn open_with_the_keyboard(harness: &mut Harness<'static, Fixture>) {
    harness.get_by_role(Role::ComboBox).focus();
    harness.run();
    press(harness, Key::Space);
    assert!(is_open(harness), "setup: the list opens");
}

fn press(harness: &mut Harness<'static, Fixture>, key: Key) {
    harness.key_press(key);
    harness.run();
}

/// Presses `key` without letting it go and runs that one frame.
fn hold(harness: &mut Harness<'static, Fixture>, key: Key) {
    harness.event(Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    harness.step();
}

fn release(harness: &mut Harness<'static, Fixture>, key: Key) {
    harness.event(Event::Key {
        key,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    harness.run();
}

/// The checkboxes of the open list, top to bottom, with whether each is ticked.
fn boxes(harness: &Harness<'static, Fixture>) -> Vec<(String, bool)> {
    let mut found: Vec<(f32, String, bool)> = harness
        .query_all_by_role(Role::CheckBox)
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
    found.into_iter().map(|(_, name, ticked)| (name, ticked)).collect()
}

fn is_open(harness: &Harness<'static, Fixture>) -> bool {
    !boxes(harness).is_empty()
}

/// Every text painted but the text fields' labels, top to bottom and left to right, without spaces.
fn painted(harness: &Harness<'static, Fixture>) -> String {
    let mut texts: Vec<(f32, f32, String)> = shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) if !["Oben", "Notiz"].contains(&text.galley.text()) => {
                Some((text.pos.y, text.pos.x, text.galley.text().to_owned()))
            }
            _ => None,
        })
        .collect();
    texts.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    texts
        .into_iter()
        .map(|(_, _, text)| text)
        .collect::<String>()
        .replace(' ', "")
}

#[rstest]
#[case::all("de", StatusSet::ALL, &["Alle Status"])]
#[case::all_in_english("en", StatusSet::ALL, &["All statuses"])]
#[case::one("de", StatusSet::of(&[Editing]), &[MAGIC_WAND, "Nachbearbeitung"])]
#[case::one_in_english("en", StatusSet::of(&[Cancelled]), &[PROHIBIT, "Cancelled"])]
#[case::two("de", StatusSet::of(&[Cancelled, Requested]), &[QUESTION, PROHIBIT])]
#[case::four("de", StatusSet::default_filter(), &[QUESTION, CALENDAR_CHECK, MAGIC_WAND, CHECK])]
#[case::none("de", StatusSet::NONE, &["Kein Status"])]
#[case::none_in_english("en", StatusSet::NONE, &["No status"])]
fn the_button_shows_all_statuses_one_with_its_name_several_as_icons_alone_or_no_status(
    #[case] locale: &str,
    #[case] selected: StatusSet,
    #[case] shown: &[&str],
) {
    let harness = harness(locale, selected);

    assert_eq!(painted(&harness), shown.concat().replace(' ', ""));
}

#[rstest]
#[case::four(
    "de",
    StatusSet::default_filter(),
    FOUR,
    "Angefragt, Bestätigt, Nachbearbeitung, Abgeschlossen"
)]
#[case::four_in_english(
    "en",
    StatusSet::default_filter(),
    "Status: Requested, Confirmed, Editing, Done",
    "Requested, Confirmed, Editing, Done"
)]
#[case::one("de", StatusSet::of(&[Editing]), "Status: Nachbearbeitung", "Nachbearbeitung")]
#[case::all("de", StatusSet::ALL, "Alle Status", "Alle Status")]
#[case::all_in_english("en", StatusSet::ALL, "All statuses", "All statuses")]
#[case::none("de", StatusSet::NONE, "Kein Status", "Kein Status")]
#[case::none_in_english("en", StatusSet::NONE, "No status", "No status")]
fn the_buttons_name_is_status_and_the_ticked_names_and_its_value_has_no_icon(
    #[case] locale: &str,
    #[case] selected: StatusSet,
    #[case] name: &str,
    #[case] value: &str,
) {
    let harness = harness(locale, selected);

    let button = harness.get_by_role(Role::ComboBox);
    let node = button.accesskit_node();
    assert_eq!(node.label().as_deref(), Some(name));
    assert_eq!(node.value().as_deref(), Some(value));
}

#[test]
fn hovering_the_button_shows_the_ticked_names() {
    let mut harness = harness("de", StatusSet::default_filter());
    let button = harness.get_by_role(Role::ComboBox).rect();

    harness.hover_at(button.center());
    harness.run_steps(8); // a tooltip waits until the pointer rests

    let tooltip = "Angefragt, Bestätigt, Nachbearbeitung, Abgeschlossen";
    assert!(
        painted(&harness).contains(&tooltip.replace(' ', "")),
        "{}",
        painted(&harness)
    );
}

#[test]
fn the_list_has_a_checkbox_per_status_in_order_named_without_its_icon_and_ticked_as_the_set() {
    let mut harness = harness("de", StatusSet::default_filter());
    open_with_the_mouse(&mut harness);

    let expected: Vec<(String, bool)> = NAMES
        .iter()
        .map(|name| ((*name).to_owned(), *name != "Storniert"))
        .collect();
    assert_eq!(boxes(&harness), expected);
    let glyphs = |harness: &Harness<'static, Fixture>, glyph: &str| painted(harness).matches(glyph).count();
    for status in BookingStatus::ALL {
        // In the list, and on the button if ticked.
        let expected = 1 + usize::from(status != Cancelled);
        assert_eq!(glyphs(&harness, booking_status::glyph(status)), expected, "{status:?}");
    }
}

#[rstest]
#[case::space(Key::Space)]
#[case::enter(Key::Enter)]
fn space_or_enter_on_the_focused_button_opens_the_list(#[case] key: Key) {
    let mut harness = harness("de", StatusSet::default_filter());
    harness.get_by_role(Role::ComboBox).focus();
    harness.run();

    hold(&mut harness, key);
    // egui lays the new list out unseen in the key's frame and shows it in the next.
    harness.step();
    assert_eq!(boxes(&harness).len(), NAMES.len(), "open with the key still down");
    assert_eq!(harness.state().selected, StatusSet::default_filter(), "nothing ticked");
    release(&mut harness, key);

    assert_eq!(boxes(&harness).len(), NAMES.len());
    assert_eq!(harness.state().reported, 0);
}

#[test]
fn tab_and_shift_tab_move_through_the_checkboxes_in_order() {
    let mut harness = harness("de", StatusSet::default_filter());
    open_with_the_keyboard(&mut harness);

    let mut visited = Vec::new();
    for _ in NAMES {
        press(&mut harness, Key::Tab);
        visited.push(focused_name(&harness).unwrap_or_default());
    }
    assert_eq!(visited, NAMES);
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run();
    assert_eq!(focused_name(&harness).as_deref(), Some("Abgeschlossen"));
}

#[test]
fn tab_past_the_last_checkbox_closes_the_list_and_the_focus_goes_on() {
    let mut harness = harness("de", StatusSet::default_filter());
    open_with_the_keyboard(&mut harness);
    for _ in NAMES {
        press(&mut harness, Key::Tab);
    }
    assert_eq!(focused_name(&harness).as_deref(), Some("Storniert"), "setup");

    hold(&mut harness, Key::Tab);
    // egui moves the focus at the end of the key's frame; the next one, with the key still down, sees it on the field.
    harness.step();
    harness.step();
    assert!(!is_open(&harness), "closed with the key still down");
    assert_eq!(focused_name(&harness).as_deref(), Some("Notiz"));
    release(&mut harness, Key::Tab);

    assert!(!is_open(&harness), "closed");
    assert_eq!(focused_name(&harness).as_deref(), Some("Notiz"));
}

#[test]
fn a_list_opened_while_a_text_field_has_the_focus_stays_open() {
    let mut harness = harness("de", StatusSet::default_filter());
    harness.get_by_role_and_label(Role::TextInput, "Notiz").focus();
    harness.run();

    // A screen reader's press, which leaves the keyboard focus where it was.
    harness.get_by_role(Role::ComboBox).click_accesskit();
    harness.run();
    harness.run();

    assert!(is_open(&harness), "open");
    assert_eq!(
        focused_name(&harness).as_deref(),
        Some("Notiz"),
        "setup: the field kept the focus"
    );
}

#[test]
fn a_click_on_a_checkbox_ticks_it_reports_it_once_and_keeps_the_list_open() {
    let mut harness = harness("de", StatusSet::default_filter());
    open_with_the_mouse(&mut harness);
    let at = harness
        .get_by_role_and_label(Role::CheckBox, "Storniert")
        .rect()
        .center();
    harness.hover_at(at);
    harness.run();
    harness.event(Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.run();

    harness.event(Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.step();
    assert!(harness.state().changed, "reported in the frame of the click");
    assert_eq!(harness.state().selected, StatusSet::ALL);
    assert!(is_open(&harness), "open in the frame of the click");

    harness.run();
    assert!(is_open(&harness), "still open");
    assert_eq!(harness.state().reported, 1, "reported once");
    assert_eq!(boxes(&harness)[4], ("Storniert".to_owned(), true));
}

#[test]
fn space_on_a_focused_checkbox_ticks_it_keeps_the_list_open_and_the_focus_on_it() {
    let mut harness = harness("de", StatusSet::default_filter());
    open_with_the_keyboard(&mut harness);
    press(&mut harness, Key::Tab);
    press(&mut harness, Key::Tab);
    assert_eq!(focused_name(&harness).as_deref(), Some("Bestätigt"), "setup");

    hold(&mut harness, Key::Space);
    assert!(harness.state().changed, "reported in the frame of the key");
    assert!(is_open(&harness), "open in the frame of the key");
    assert_eq!(harness.state().selected, StatusSet::of(&[Requested, Editing, Done]));
    release(&mut harness, Key::Space);
    assert!(is_open(&harness), "still open");

    // The focused checkbox keeps the focus after its untick, and after its tick.
    assert_eq!(focused_name(&harness).as_deref(), Some("Bestätigt"));
    press(&mut harness, Key::Space);
    assert_eq!(harness.state().selected, StatusSet::default_filter());
    assert_eq!(focused_name(&harness).as_deref(), Some("Bestätigt"));
    assert_eq!(harness.state().reported, 2);
}

#[rstest]
#[case::on_the_button(0)]
#[case::on_a_checkbox(2)]
fn escape_closes_the_list_and_gives_the_focus_back_to_the_button_which_lets_it_go_again(#[case] tabs: usize) {
    let mut harness = harness("de", StatusSet::default_filter());
    open_with_the_keyboard(&mut harness);
    for _ in 0..tabs {
        press(&mut harness, Key::Tab);
    }

    hold(&mut harness, Key::Escape);
    assert_eq!(focused_name(&harness).as_deref(), Some(FOUR), "in the frame of the key");
    // egui draws the list in the key's frame and closes it at that frame's end.
    harness.step();
    assert!(!is_open(&harness), "closed with the key still down");
    assert_eq!(focused_name(&harness).as_deref(), Some(FOUR), "with the key still down");
    release(&mut harness, Key::Escape);

    assert!(!is_open(&harness), "closed");
    assert_eq!(focused_name(&harness).as_deref(), Some(FOUR));
    let above = harness.get_by_role_and_label(Role::TextInput, "Oben").rect().center();
    drag(&mut harness, above, above);
    assert_eq!(
        focused_name(&harness).as_deref(),
        Some("Oben"),
        "the closed filter lets the focus go"
    );
}

#[test]
fn a_click_outside_closes_the_list_and_gives_the_keyboards_focus_back_to_the_button() {
    let mut harness = harness("de", StatusSet::default_filter());
    open_with_the_keyboard(&mut harness);
    press(&mut harness, Key::Tab);

    drag(&mut harness, OUTSIDE, OUTSIDE);

    assert!(!is_open(&harness), "closed");
    assert_eq!(focused_name(&harness).as_deref(), Some(FOUR));
    assert_eq!(harness.state().selected, StatusSet::default_filter(), "nothing ticked");
}

#[test]
fn a_click_on_the_button_closes_the_list_and_gives_the_keyboards_focus_back_to_it() {
    let mut harness = harness("de", StatusSet::default_filter());
    open_with_the_keyboard(&mut harness);
    press(&mut harness, Key::Tab);
    assert_eq!(focused_name(&harness).as_deref(), Some("Angefragt"), "setup");
    let button = harness.get_by_role(Role::ComboBox).rect().center();

    drag(&mut harness, button, button);

    assert!(!is_open(&harness), "closed");
    assert_eq!(focused_name(&harness).as_deref(), Some(FOUR));
}

#[test]
fn a_click_outside_a_list_the_mouse_opened_closes_it_and_focuses_nothing() {
    let mut harness = harness("de", StatusSet::default_filter());
    open_with_the_mouse(&mut harness);

    drag(&mut harness, OUTSIDE, OUTSIDE);

    assert!(!is_open(&harness), "closed");
    assert_eq!(focused_name(&harness), None);
}

#[rstest]
#[case::above("Oben")]
#[case::below("Notiz")]
fn a_click_into_a_text_field_closes_the_list_and_leaves_the_focus_in_the_field(#[case] field: &str) {
    let mut harness = harness("de", StatusSet::default_filter());
    open_with_the_keyboard(&mut harness);
    press(&mut harness, Key::Tab);
    let at = harness.get_by_role_and_label(Role::TextInput, field).rect().center();

    drag(&mut harness, at, at);

    assert!(!is_open(&harness), "closed");
    assert_eq!(focused_name(&harness).as_deref(), Some(field));
}

/// Holds `key` down and lets the next frames see its repeats.
fn hold_long(harness: &mut Harness<'static, Fixture>, key: Key) {
    hold(harness, key);
    harness.step();
    hold(harness, key);
    harness.step();
    hold(harness, key);
    harness.step();
    release(harness, key);
}

#[rstest]
#[case::space(Key::Space)]
#[case::enter(Key::Enter)]
fn a_held_space_or_enter_on_a_checkbox_ticks_it_once(#[case] key: Key) {
    let mut harness = harness("de", StatusSet::default_filter());
    open_with_the_keyboard(&mut harness);
    press(&mut harness, Key::Tab);
    assert_eq!(focused_name(&harness).as_deref(), Some("Angefragt"), "setup");

    hold_long(&mut harness, key);

    assert_eq!(harness.state().reported, 1);
    assert_eq!(
        harness.state().selected,
        StatusSet::of(&[oh3_core::BookingStatus::Confirmed, Editing, Done])
    );
    assert!(is_open(&harness), "open");
}

#[rstest]
#[case::space(Key::Space)]
#[case::enter(Key::Enter)]
fn a_held_space_or_enter_on_the_button_leaves_the_list_open(#[case] key: Key) {
    let mut harness = harness("de", StatusSet::default_filter());
    harness.get_by_role(Role::ComboBox).focus();
    harness.run();

    hold(&mut harness, key);
    harness.step();
    hold(&mut harness, key);
    // A list reopened or closed by a repeat shows in the next frame.
    harness.step();
    harness.step();

    assert!(is_open(&harness), "open with the key still down");
    release(&mut harness, key);
    assert!(is_open(&harness), "open");
    assert_eq!(harness.state().reported, 0);
}
