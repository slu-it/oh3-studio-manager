//! View tests of the break stepper on the Planning tab, on the whole app with a fake store.

use super::tests::{AppHarness, is_disabled, people, tab_planned, tab_with};
use crate::app::OH3App;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use oh3_core::{BreakLength, Planning};
use oh3_ui::store::{FakeWorker, StoreCommand, StoreEvent};
use oh3_ui::test_support::{focused_name, press, shapes};
use rstest::rstest;

/// Two people working and a break of `minutes`.
fn planned(minutes: u8) -> Planning {
    Planning {
        people: people(2),
        break_length: BreakLength::new(minutes).unwrap(),
        ..Planning::default()
    }
}

fn minutes(n: u8) -> BreakLength {
    BreakLength::new(n).unwrap()
}

fn tab(minutes: u8) -> (AppHarness, FakeWorker) {
    tab_with(Some(planned(minutes)))
}

/// The texts painted inside `rect` in the last frame.
fn painted_in(harness: &Harness<'static, OH3App>, rect: egui::Rect) -> Vec<String> {
    shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) if rect.contains(text.pos) => Some(text.galley.text().to_owned()),
            _ => None,
        })
        .collect()
}

#[test]
fn before_the_worker_answered_the_value_is_a_dash_and_both_buttons_are_disabled() {
    let (harness, _worker) = tab_with(None);

    harness.get_by_label("Pause nach jedem Eintrag");
    harness.get_by_label("Pause nach jedem Eintrag: –");
    assert!(is_disabled(&harness, "Kürzer"), "shorter enabled");
    assert!(is_disabled(&harness, "Länger"), "longer enabled");
}

#[test]
fn the_value_shows_the_minutes_and_is_named_with_them() {
    let (harness, _worker) = tab(30);

    let value = harness.get_by_role_and_label(Role::Label, "Pause nach jedem Eintrag: 30 Minuten");
    assert_eq!(painted_in(&harness, value.rect()), ["30 Min."]);
    assert!(!is_disabled(&harness, "Kürzer") && !is_disabled(&harness, "Länger"));
}

#[rstest]
#[case::longer("Länger", 30, 35)]
#[case::shorter("Kürzer", 30, 25)]
fn a_click_shows_the_new_minutes_at_once_keeps_the_people_and_sends_it(
    #[case] button: &str,
    #[case] before: u8,
    #[case] after: u8,
) {
    let (mut harness, worker) = tab(before);

    harness.get_by_role_and_label(Role::Button, button).click();
    harness.run();

    assert_eq!(worker.commands(), [StoreCommand::SetBreakLength(minutes(after))]);
    assert_eq!(harness.state().planning(), Some(planned(after)));
    harness.get_by_label(&format!("Pause nach jedem Eintrag: {after} Minuten"));
}

#[rstest]
#[case::shortest("Kürzer", 5)]
#[case::longest("Länger", 60)]
fn a_button_that_would_leave_five_to_sixty_is_disabled(#[case] button: &str, #[case] at: u8) {
    let (harness, _worker) = tab(at);

    assert!(is_disabled(&harness, button));
}

#[test]
fn the_focus_stays_on_longer_while_the_minutes_change() {
    let (mut harness, worker) = tab(30);
    harness.get_by_role_and_label(Role::Button, "Länger").focus();
    harness.run();

    press(&mut harness, egui::Key::Space);
    press(&mut harness, egui::Key::Space);

    assert_eq!(focused_name(&harness).as_deref(), Some("Länger"));
    assert_eq!(
        worker.commands(),
        [
            StoreCommand::SetBreakLength(minutes(35)),
            StoreCommand::SetBreakLength(minutes(40))
        ]
    );
    harness.get_by_label("Pause nach jedem Eintrag: 40 Minuten");
}

#[rstest]
#[case::longer_to_sixty("Länger", 55, "Kürzer")]
#[case::shorter_to_five("Kürzer", 10, "Länger")]
fn stepping_to_a_limit_with_the_keyboard_moves_the_focus_to_the_other_button(
    #[case] button: &str,
    #[case] from: u8,
    #[case] other: &str,
) {
    let (mut harness, _worker) = tab(from);
    harness.get_by_role_and_label(Role::Button, button).focus();
    harness.run();

    press(&mut harness, egui::Key::Space);

    assert!(is_disabled(&harness, button), "setup: {button} reached its limit");
    assert_eq!(focused_name(&harness).as_deref(), Some(other));
}

#[test]
fn the_minutes_the_worker_sends_back_replace_the_optimistic_ones() {
    let (mut harness, worker) = tab(30);
    harness.get_by_role_and_label(Role::Button, "Länger").click();
    harness.run();
    harness.get_by_label("Pause nach jedem Eintrag: 35 Minuten");

    // A failed write: the worker sends the stored minutes again.
    worker.emit(StoreEvent::Planning(planned(30)));
    harness.run();

    assert!(
        harness.query_by_label("Pause nach jedem Eintrag: 35 Minuten").is_none(),
        "optimistic minutes kept"
    );
    harness.get_by_label("Pause nach jedem Eintrag: 30 Minuten");
}

#[test]
fn the_buttons_are_at_least_44_points_square() {
    let (harness, _worker) = tab(30);

    for name in ["Kürzer", "Länger"] {
        let rect = harness.get_by_role_and_label(Role::Button, name).rect();
        assert!(
            rect.width() >= oh3_ui::style::MIN_TOUCH && rect.height() >= oh3_ui::style::MIN_TOUCH,
            "{name}: {rect:?}"
        );
    }
}

#[test]
fn the_stepper_is_as_wide_at_five_minutes_as_at_sixty() {
    let width = |minutes: u8| {
        let (harness, _worker) = tab(minutes);
        let shorter = harness.get_by_role_and_label(Role::Button, "Kürzer").rect();
        let longer = harness.get_by_role_and_label(Role::Button, "Länger").rect();
        longer.right() - shorter.left()
    };

    assert_eq!(width(5), width(60));
}

#[test]
fn the_break_row_is_below_the_people_row_and_the_explanation_under_both() {
    let (harness, _worker) = tab(30);

    let people_label = harness.get_by_label("Personen im Dienst").rect();
    let people_more = harness.get_by_role_and_label(Role::Button, "Mehr").rect();
    let label = harness.get_by_label("Pause nach jedem Eintrag").rect();
    let shorter = harness.get_by_role_and_label(Role::Button, "Kürzer").rect();
    let longer = harness.get_by_role_and_label(Role::Button, "Länger").rect();
    let value = harness
        .get_by_role_and_label(Role::Label, "Pause nach jedem Eintrag: 30 Minuten")
        .rect();
    let explanation = harness
        .get_by_label_contains("So viele Kalendereinträge, die eine Person aus dem Team binden")
        .rect();
    assert!(people_label.top() < people_more.top(), "people label over its stepper");
    assert!(people_more.bottom() <= label.top(), "{people_more:?} over {label:?}");
    assert!(label.bottom() <= shorter.top(), "{label:?} over {shorter:?}");
    assert!(
        shorter.right() <= value.left() && value.right() <= longer.left(),
        "order"
    );
    assert_eq!(shorter.center().y, longer.center().y);
    assert!(
        longer.bottom() <= explanation.top() && shorter.bottom() <= explanation.top(),
        "{longer:?} over {explanation:?}"
    );
}

#[test]
fn the_tab_speaks_english() {
    let (harness, _worker) = tab_planned("en", Some(planned(30)));

    harness.get_by_label("Break after each entry");
    harness.get_by_label("Break after each entry: 30 minutes");
    harness.get_by_role_and_label(Role::Button, "Shorter");
    harness.get_by_role_and_label(Role::Button, "Longer");
    let value = harness.get_by_role_and_label(Role::Label, "Break after each entry: 30 minutes");
    assert_eq!(painted_in(&harness, value.rect()), ["30 min"]);
    harness.get_by_label_contains("After each, that person needs the break set here.");
}
