use super::*;
use crate::test_support::focused_name;
use egui::accesskit::Toggled;
use egui::{Event, IntoAtoms as _, Modifiers, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use rstest::rstest;

/// Two lists over numbers on one page: which numbers are ticked in each, and how many ticks each reported.
#[derive(Default)]
struct Fixture {
    ticked: [[bool; 3]; 2],
    reported: [Vec<(u8, bool)>; 2],
}

const LISTS: [&str; 2] = ["Erste", "Zweite"];
const ITEMS: [&str; 3] = ["Eins", "Zwei", "Drei"];

fn harness() -> Harness<'static, Fixture> {
    harness_with(true)
}

/// `warn_on_id_clash`: whether egui paints its warning for widgets that share an id.
fn harness_with(warn_on_id_clash: bool) -> Harness<'static, Fixture> {
    let mut harness = Harness::builder()
        .with_size(vec2(600.0, 500.0))
        .with_context_setup(move |ctx| {
            crate::style::apply(ctx);
            ctx.options_mut(|options| options.warn_on_id_clash = warn_on_id_clash);
        })
        .build_ui_state(
            |ui, state: &mut Fixture| {
                ui.horizontal_top(|ui| {
                    for (list, name) in LISTS.iter().enumerate() {
                        let items = (0..3u8)
                            .map(|n| Item {
                                key: n,
                                content: ITEMS[usize::from(n)].into_atoms(),
                                name: ITEMS[usize::from(n)].to_owned(),
                                ticked: state.ticked[list][usize::from(n)],
                            })
                            .collect();
                        let shown = Shown {
                            content: (*name).into_atoms(),
                            name: (*name).to_owned(),
                            value: String::new(),
                        };
                        let (_, changed) = show(ui, Id::unique(*name), (100.0, 300.0), shown, items);
                        if let Some((n, ticked)) = changed {
                            state.ticked[list][usize::from(n)] = ticked;
                            state.reported[list].push((n, ticked));
                        }
                    }
                });
            },
            Fixture::default(),
        );
    harness.run();
    harness
}

fn button<'a>(harness: &'a Harness<'static, Fixture>, name: &'a str) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(Role::ComboBox, name)
}

/// The names of the checkboxes drawn, with whether each is ticked.
fn boxes(harness: &Harness<'static, Fixture>) -> Vec<(String, bool)> {
    harness
        .query_all_by_role(Role::CheckBox)
        .map(|node| {
            let node = node.accesskit_node();
            (node.label().unwrap_or_default(), node.toggled() == Some(Toggled::True))
        })
        .collect()
}

fn key_event(harness: &mut Harness<'static, Fixture>, key: Key, pressed: bool) {
    harness.event(Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    harness.step();
}

/// Holds `key` down through two repeats, then lets it go.
fn hold_long(harness: &mut Harness<'static, Fixture>, key: Key) {
    key_event(harness, key, true);
    harness.step();
    key_event(harness, key, true);
    harness.step();
    harness.step();
    key_event(harness, key, false);
    harness.run();
}

#[test]
fn a_tick_reports_the_item_once_and_the_list_stays_open() {
    let mut harness = harness();
    button(&harness, "Erste").click();
    harness.run();

    harness.get_by_role_and_label(Role::CheckBox, "Zwei").click();
    harness.run();

    assert_eq!(harness.state().reported, [vec![(1, true)], vec![]]);
    assert_eq!(boxes(&harness).len(), ITEMS.len(), "open");
    harness.get_by_role_and_label(Role::CheckBox, "Zwei").click();
    harness.run();
    assert_eq!(harness.state().reported, [vec![(1, true), (1, false)], vec![]]);
}

#[rstest]
#[case::space(Key::Space)]
#[case::enter(Key::Enter)]
fn a_held_key_on_a_checkbox_ticks_it_once(#[case] key: Key) {
    let mut harness = harness();
    button(&harness, "Erste").focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();
    assert_eq!(focused_name(&harness).as_deref(), Some("Eins"), "setup");

    hold_long(&mut harness, key);

    assert_eq!(harness.state().reported, [vec![(0, true)], vec![]]);
}

#[test]
fn a_held_enter_on_the_button_opens_the_list_and_leaves_it_open() {
    let mut harness = harness();
    button(&harness, "Erste").focus();
    harness.run();

    key_event(&mut harness, Key::Enter, true);
    harness.step();
    key_event(&mut harness, Key::Enter, true);
    harness.step();
    harness.step();

    assert_eq!(boxes(&harness).len(), ITEMS.len(), "open with the key still down");
}

#[test]
fn two_lists_with_different_ids_do_not_share_their_open_state_or_focus() {
    // Lists that share an id fail on what they do, not on egui's painted warning.
    let mut harness = harness_with(false);
    button(&harness, "Zweite").focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();

    // One list is open: its own.
    assert_eq!(boxes(&harness).len(), ITEMS.len());
    harness.key_press(Key::Tab);
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    assert_eq!(harness.state().reported, [vec![], vec![(0, true)]]);

    harness.key_press(Key::Escape);
    harness.run();

    assert!(boxes(&harness).is_empty(), "closed");
    assert_eq!(focused_name(&harness).as_deref(), Some("Zweite"));
}
