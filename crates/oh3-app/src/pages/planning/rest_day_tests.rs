//! View tests of the rest days on the Planning tab, on the whole app with a fake store.

use super::tests::{AppHarness, planning, tab_planned, tab_with};
use super::{long_names, short_names};
use crate::app::OH3App;
use crate::test_support::{click, test_harness};
use egui::accesskit::{Role, Toggled};
use egui::{Key, Modifiers, vec2};
use egui_kittest::kittest::{NodeT as _, Queryable};
use jiff::civil::Weekday;
use oh3_core::{Planning, RestDays};
use oh3_ui::store::{FakeWorker, Store, StoreCommand, StoreEvent};
use oh3_ui::test_support::{focused_name, press, shapes};
use oh3_ui::website::{Website, WebsiteCommand};
use rstest::rstest;

const ALL: [Weekday; 7] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
    Weekday::Saturday,
    Weekday::Sunday,
];
/// The smallest window the tab is used in, 800 x 500, which does not hold the whole tab.
const SHORT: f32 = 500.0;
const FIRST_EXPLANATION: &str = "So viele Kalendereinträge, die eine Person aus dem Team binden";
const SECOND_EXPLANATION: &str = "An Ruhetagen ist das Studio geschlossen: Ab heute sind sie im Kalender grau und auf \
                                  der Website für alle Studios gesperrt.";

/// Two people, a break of 45 minutes, and the rest days `days`, set in that order.
fn planned(days: &[Weekday]) -> Planning {
    Planning {
        rest_days: days.iter().fold(RestDays::NONE, |set, day| set.with(*day, true)),
        ..planning(2)
    }
}

fn tab(days: &[Weekday]) -> (AppHarness, FakeWorker) {
    tab_with(Some(planned(days)))
}

/// The button of the rest days: the only dropdown of the tab.
fn button(harness: &AppHarness) -> egui_kittest::Node<'_> {
    harness.get_by_role(Role::ComboBox)
}

fn button_name(harness: &AppHarness) -> String {
    button(harness).accesskit_node().label().unwrap_or_default()
}

/// The texts painted inside the button.
fn button_texts(harness: &AppHarness) -> Vec<String> {
    let rect = button(harness).rect();
    shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) if rect.contains(text.pos) => Some(text.galley.text().to_owned()),
            _ => None,
        })
        .collect()
}

/// How many checkboxes are drawn: none while the list is closed.
fn boxes(harness: &AppHarness) -> usize {
    harness.query_all_by_role(Role::CheckBox).count()
}

fn open(harness: &mut AppHarness) {
    button(harness).click();
    harness.run();
}

fn tick(harness: &mut AppHarness, day: &str) {
    harness.get_by_role_and_label(Role::CheckBox, day).click();
    harness.run();
}

fn ticked(harness: &AppHarness, day: &str) -> bool {
    harness
        .get_by_role_and_label(Role::CheckBox, day)
        .accesskit_node()
        .toggled()
        == Some(Toggled::True)
}

#[rstest]
#[case::none(&[], "Keine", "Ruhetage: Keine")]
#[case::two_in_week_order(&[Weekday::Sunday, Weekday::Monday], "Mo, So", "Ruhetage: Montag, Sonntag")]
#[case::all(
    &ALL,
    "Mo, Di, Mi, Do, Fr, Sa, So",
    "Ruhetage: Montag, Dienstag, Mittwoch, Donnerstag, Freitag, Samstag, Sonntag"
)]
fn the_button_shows_the_short_names_and_is_named_with_the_full_ones(
    #[case] days: &[Weekday],
    #[case] shown: &str,
    #[case] name: &str,
) {
    let (harness, _worker) = tab(days);

    harness.get_by_role_and_label(Role::Label, "Ruhetage");
    assert_eq!(button_name(&harness), name);
    assert_eq!(button_texts(&harness), [shown]);
    assert_eq!(button(&harness).accesskit_node().value().as_deref(), Some(shown));
}

#[test]
fn before_the_worker_answered_the_button_is_a_disabled_dash() {
    let (mut harness, worker) = tab_with(None);

    assert_eq!(button_name(&harness), "Ruhetage: –");
    assert_eq!(button_texts(&harness), ["–"]);
    assert!(button(&harness).accesskit_node().is_disabled());
    open(&mut harness);
    assert!(harness.query_by_role(Role::CheckBox).is_none(), "opened");
    assert_eq!(worker.commands(), []);
}

#[test]
fn a_tick_on_and_off_sends_one_command_each_shows_at_once_and_keeps_the_rest() {
    let (mut harness, worker) = tab(&[Weekday::Sunday]);
    open(&mut harness);

    tick(&mut harness, "Montag");

    assert_eq!(
        worker.commands(),
        [StoreCommand::SetRestDay {
            day: Weekday::Monday,
            rest: true
        }]
    );
    assert_eq!(
        harness.state().planning(),
        Some(planned(&[Weekday::Monday, Weekday::Sunday]))
    );
    assert_eq!(button_name(&harness), "Ruhetage: Montag, Sonntag");

    tick(&mut harness, "Sonntag");

    assert_eq!(
        worker.commands(),
        [StoreCommand::SetRestDay {
            day: Weekday::Sunday,
            rest: false
        }]
    );
    assert_eq!(harness.state().planning(), Some(planned(&[Weekday::Monday])));
    assert_eq!(button_name(&harness), "Ruhetage: Montag");
}

#[test]
fn two_ticks_in_a_row_send_two_commands_and_both_show() {
    let (mut harness, worker) = tab(&[]);
    open(&mut harness);

    tick(&mut harness, "Dienstag");
    tick(&mut harness, "Mittwoch");

    assert_eq!(
        worker.commands(),
        [
            StoreCommand::SetRestDay {
                day: Weekday::Tuesday,
                rest: true
            },
            StoreCommand::SetRestDay {
                day: Weekday::Wednesday,
                rest: true
            }
        ]
    );
    assert_eq!(button_name(&harness), "Ruhetage: Dienstag, Mittwoch");
    assert!(ticked(&harness, "Dienstag") && ticked(&harness, "Mittwoch"));
}

#[test]
fn the_answer_of_the_worker_replaces_the_optimistic_days() {
    let (mut harness, worker) = tab(&[Weekday::Sunday]);
    open(&mut harness);
    tick(&mut harness, "Montag");

    // A failed write: the worker sends the stored days again.
    worker.emit(StoreEvent::Planning(planned(&[Weekday::Sunday])));
    harness.run();

    assert_eq!(button_name(&harness), "Ruhetage: Sonntag");
    assert!(!ticked(&harness, "Montag"));
}

#[test]
fn the_list_stays_open_after_a_tick_with_the_focus_on_its_checkbox() {
    let (mut harness, _worker) = tab(&[]);
    button(&harness).focus();
    harness.run();
    press(&mut harness, Key::Space);
    press(&mut harness, Key::Tab);
    press(&mut harness, Key::Tab);
    assert_eq!(focused_name(&harness).as_deref(), Some("Dienstag"), "setup");

    press(&mut harness, Key::Space);

    assert!(ticked(&harness, "Dienstag"), "open and ticked");
    assert_eq!(focused_name(&harness).as_deref(), Some("Dienstag"));
}

#[test]
fn tab_past_sunday_closes_the_list_and_the_focus_goes_on() {
    let (mut harness, _worker) = tab(&[]);
    button(&harness).focus();
    harness.run();
    press(&mut harness, Key::Space);
    for _ in ALL {
        press(&mut harness, Key::Tab);
    }
    assert_eq!(focused_name(&harness).as_deref(), Some("Sonntag"), "setup");

    harness.event(egui::Event::Key {
        key: Key::Tab,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    // egui has no widget after the checkbox: the focus is nowhere for a frame before it reaches the first one.
    for _ in 0..4 {
        harness.step();
    }

    assert_eq!(boxes(&harness), 0, "open with the key still down");
    assert_eq!(
        focused_name(&harness).as_deref(),
        Some("Übersicht"),
        "the sidebar's first row"
    );

    harness.event(egui::Event::Key {
        key: Key::Tab,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    harness.run();

    assert_eq!(boxes(&harness), 0, "open");
    assert_eq!(focused_name(&harness).as_deref(), Some("Übersicht"));
}

#[test]
fn escape_closes_the_list_and_the_focus_is_on_the_button() {
    let (mut harness, _worker) = tab(&[]);
    button(&harness).focus();
    harness.run();
    press(&mut harness, Key::Space);
    press(&mut harness, Key::Tab);

    press(&mut harness, Key::Escape);

    assert!(harness.query_by_role(Role::CheckBox).is_none(), "closed");
    assert_eq!(focused_name(&harness).as_deref(), Some("Ruhetage: Keine"));
}

#[test]
fn the_button_is_as_wide_with_none_as_with_all_seven() {
    let (none, _worker) = tab(&[]);
    let narrow = button(&none).rect();
    let (all, _worker) = tab(&ALL);

    assert_eq!(button(&all).rect().width(), narrow.width());
}

#[rstest]
#[case::german("de", "Mo, Di, Mi, Do, Fr, Sa, So")]
#[case::english("en", "Mon, Tue, Wed, Thu, Fri, Sat, Sun")]
fn all_seven_are_shown_uncut_in_one_row_and_the_button_is_no_wider_than_they_need(
    #[case] locale: &str,
    #[case] shown: &str,
) {
    let (harness, _worker) = tab_planned(locale, Some(planned(&ALL)));

    let rect = button(&harness).rect();
    let galleys: Vec<_> = shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) if rect.contains(text.pos) && text.galley.text().starts_with("Mo") => {
                Some(text.galley)
            }
            _ => None,
        })
        .collect();
    assert_eq!(galleys.len(), 1);
    assert_eq!(galleys[0].text(), shown);
    assert!(!galleys[0].elided, "cut");
    assert_eq!(galleys[0].rows.len(), 1, "wrapped");
    assert_eq!(galleys[0].rows[0].text(), shown);
    let spacing = harness.ctx.global_style().spacing.clone();
    let needed = galleys[0].size().x + 2.0 * spacing.button_padding.x + spacing.icon_width + spacing.icon_spacing;
    assert!(
        (rect.width() - needed).abs() < 1.5,
        "{} wide, {needed} needed",
        rect.width()
    );
}

#[test]
fn the_tab_speaks_english() {
    let (mut harness, _worker) = tab_planned("en", Some(planned(&[Weekday::Sunday, Weekday::Monday])));

    harness.get_by_label("Rest days");
    assert_eq!(button_name(&harness), "Rest days: Monday, Sunday");
    assert_eq!(button_texts(&harness), ["Mon, Sun"]);
    harness.get_by_label_contains("The studio is closed on rest days: from today on");
    open(&mut harness);
    assert!(ticked(&harness, "Monday") && !ticked(&harness, "Tuesday"));
}

#[test]
fn none_in_english_is_none() {
    let (harness, _worker) = tab_planned("en", Some(planned(&[])));

    assert_eq!(button_name(&harness), "Rest days: None");
    assert_eq!(button_texts(&harness), ["None"]);
}

#[test]
fn the_list_has_a_checkbox_per_weekday_monday_first() {
    let (mut harness, _worker) = tab(&[]);
    open(&mut harness);

    let mut names: Vec<(f32, String)> = harness
        .query_all_by_role(Role::CheckBox)
        .map(|node| (node.rect().top(), node.accesskit_node().label().unwrap_or_default()))
        .collect();
    names.sort_by(|a, b| a.0.total_cmp(&b.0));
    let names: Vec<String> = names.into_iter().map(|(_, name)| name).collect();
    assert_eq!(
        names,
        [
            "Montag",
            "Dienstag",
            "Mittwoch",
            "Donnerstag",
            "Freitag",
            "Samstag",
            "Sonntag"
        ]
    );
}

#[test]
fn the_rest_days_come_under_the_explanation_of_the_steppers() {
    let (harness, _worker) = tab(&[]);

    let first = harness.get_by_label_contains(FIRST_EXPLANATION).rect();
    let label = harness.get_by_role_and_label(Role::Label, "Ruhetage").rect();
    let button = button(&harness).rect();
    let second = harness.get_by_label(SECOND_EXPLANATION).rect();
    assert!(first.bottom() <= label.top(), "{first:?} over {label:?}");
    assert!(label.bottom() <= button.top(), "{label:?} over {button:?}");
    assert!(button.bottom() <= second.top(), "{button:?} over {second:?}");
}

#[test]
fn the_button_keeps_its_id_when_its_text_changes() {
    let (mut harness, worker) = tab(&[]);
    let before = button(&harness).accesskit_node().id();

    worker.emit(StoreEvent::Planning(planned(&ALL)));
    harness.run();

    assert_eq!(button(&harness).accesskit_node().id(), before);
}

#[test]
fn in_a_small_window_the_last_explanation_scrolls_into_view() {
    let (mut harness, _worker) = tab(&[]);
    harness.set_size(vec2(800.0, SHORT));
    harness.run();
    let below = harness.get_by_label(SECOND_EXPLANATION).rect();
    assert!(below.bottom() > SHORT, "setup: {below:?} is in view");

    // Over the content, inside the window.
    harness.hover_at(egui::pos2(500.0, 200.0));
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        source: egui::MouseWheelSource::Wheel,
        delta: vec2(0.0, -1000.0),
        phase: egui::TouchPhase::Move,
        modifiers: Modifiers::NONE,
    });
    harness.run();

    let after = harness.get_by_label(SECOND_EXPLANATION).rect();
    assert!(after.bottom() <= SHORT, "{after:?} is below the window");
}

// The window is as short as the focused control needs to start out of view: 800 x 500 for the dropdown, shorter for a
// stepper button.
#[rstest]
#[case::rest_days(SHORT, 5, "Ruhetage: Keine")]
#[case::longer(250.0, 4, "Länger")]
fn tab_brings_what_it_focuses_into_view(#[case] height: f32, #[case] tabs: usize, #[case] name: &str) {
    let (mut harness, _worker) = tab(&[]);
    harness.set_size(vec2(800.0, height));
    harness.run();
    assert!(harness.get_by_label(name).rect().bottom() > height, "setup: in view");
    harness.get_by_role_and_label(Role::Button, "Weniger").focus();
    harness.run();

    for _ in 1..tabs {
        press(&mut harness, Key::Tab);
    }

    assert_eq!(focused_name(&harness).as_deref(), Some(name), "setup");
    let rect = harness.get_by_label(name).rect();
    assert!(rect.bottom() <= height && rect.top() >= 0.0, "{rect:?}");
}

#[rstest]
#[case::none(&[], "Keine", "Keine")]
#[case::one(&[Weekday::Friday], "Fr", "Freitag")]
#[case::week_order(&[Weekday::Sunday, Weekday::Wednesday], "Mi, So", "Mittwoch, Sonntag")]
fn the_names_of_the_rest_days_are_listed_in_week_order(
    #[case] days: &[Weekday],
    #[case] short: &str,
    #[case] long: &str,
) {
    rust_i18n::set_locale("de");
    let days = planned(days).rest_days;

    assert_eq!(short_names(days), short);
    assert_eq!(long_names(days), long);
}

#[test]
fn a_tick_sends_the_day_and_the_planning_that_comes_back_tells_the_website_once() {
    rust_i18n::set_locale("de");
    let (store, worker) = Store::fake();
    let (website, thread) = Website::fake();
    let mut harness = test_harness(OH3App::with_website(store, website));
    worker.emit(StoreEvent::Planning(planned(&[])));
    harness.run();
    click(&mut harness, "Einstellungen aufklappen");
    click(&mut harness, "Planung");
    open(&mut harness);
    worker.commands();
    thread.commands();

    tick(&mut harness, "Montag");

    assert_eq!(
        worker.commands(),
        [StoreCommand::SetRestDay {
            day: Weekday::Monday,
            rest: true
        }]
    );
    assert_eq!(thread.commands(), [], "nothing before the worker answered");
    worker.emit(StoreEvent::Planning(planned(&[Weekday::Monday])));
    harness.run();
    assert_eq!(thread.commands(), [WebsiteCommand::Changed]);
}
