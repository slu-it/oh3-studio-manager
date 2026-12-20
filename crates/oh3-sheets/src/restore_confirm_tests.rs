//! View tests of the restore confirmation, on a bare [`Dialogs`] (the harness is in `tests.rs`, the held-key helpers in
//! `layer_tests.rs`).

use std::path::PathBuf;

use super::layer_tests::hold_frame;
use super::tests::{Fixture, focused, harness, is_open};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use oh3_ui::test_support::{click_button, press};

const TITLE: &str = "Daten wiederherstellen?";
const LABEL: &str = "Sicherung vom Fr., 18.12.2026, 18:05 (manuell)";
const FILE: &str = "/b/oh3-backup_2026-12-18_18-05-00_manual.sqlite3";

fn asking() -> Harness<'static, Fixture> {
    harness("de", |d| d.open_restore(PathBuf::from(FILE), LABEL.to_owned()))
}

fn confirmed(harness: &mut Harness<'static, Fixture>) -> Option<PathBuf> {
    harness.state_mut().dialogs.take_restore_confirmed()
}

#[test]
fn the_dialog_names_the_backup_and_says_what_is_replaced() {
    let harness = asking();

    assert!(is_open(&harness, TITLE), "title");
    harness.get_by_label(LABEL);
    harness.get_by_label(
        "Alle jetzigen Daten werden durch diese Sicherung ersetzt. Vorher sichert die App die jetzigen Daten (vor Wiederherstellung).",
    );
    harness.get_by_role_and_label(Role::Button, "Abbrechen");
    harness.get_by_role_and_label(Role::Button, "Wiederherstellen");
}

#[test]
fn the_dialog_speaks_english() {
    let harness = harness("en", |d| d.open_restore(PathBuf::from(FILE), "Backup of x".to_owned()));

    harness.get_by_label("Restore data?");
    harness.get_by_label(
        "All current data is replaced by this backup. Before that, the app backs up the current data (before restore).",
    );
    harness.get_by_role_and_label(Role::Button, "Cancel");
    harness.get_by_role_and_label(Role::Button, "Restore");
}

#[test]
fn an_open_dialog_counts_as_open() {
    assert!(asking().state().dialogs.is_open());
}

#[test]
fn cancel_has_the_focus_when_the_dialog_opens() {
    let harness = asking();

    assert_eq!(focused(&harness).as_deref(), Some("Abbrechen"));
}

#[test]
fn enter_on_cancel_cancels() {
    let mut harness = asking();
    assert!(is_open(&harness, TITLE), "setup");

    press(&mut harness, egui::Key::Enter);

    assert!(!is_open(&harness, TITLE), "still open");
    assert_eq!(confirmed(&mut harness), None);
}

#[test]
fn escape_cancels() {
    let mut harness = asking();
    assert!(is_open(&harness, TITLE), "setup");

    press(&mut harness, egui::Key::Escape);

    assert!(!is_open(&harness, TITLE), "still open");
    assert_eq!(confirmed(&mut harness), None);
}

#[test]
fn the_cancel_button_cancels() {
    let mut harness = asking();

    click_button(&mut harness, "Abbrechen");

    assert!(!is_open(&harness, TITLE), "still open");
    assert_eq!(confirmed(&mut harness), None);
}

#[test]
fn restore_is_not_confirmed_before_the_button_is_pressed() {
    let mut harness = asking();
    harness.run_steps(3);

    assert!(is_open(&harness, TITLE));
    assert_eq!(confirmed(&mut harness), None);
}

#[test]
fn the_restore_button_confirms_with_the_file_and_closes_the_dialog() {
    let mut harness = asking();

    click_button(&mut harness, "Wiederherstellen");

    assert!(!is_open(&harness, TITLE), "still open");
    assert_eq!(confirmed(&mut harness), Some(PathBuf::from(FILE)));
    assert_eq!(confirmed(&mut harness), None, "read once");
}

#[test]
fn tab_then_enter_confirms() {
    let mut harness = asking();

    press(&mut harness, egui::Key::Tab);
    assert_eq!(focused(&harness).as_deref(), Some("Wiederherstellen"));
    press(&mut harness, egui::Key::Enter);

    assert_eq!(confirmed(&mut harness), Some(PathBuf::from(FILE)));
}

#[test]
fn the_enter_that_opened_the_dialog_does_not_act_while_it_is_held() {
    let mut harness = harness("de", |_| {});
    hold_frame(&mut harness, egui::Key::Enter);
    harness
        .state_mut()
        .dialogs
        .open_restore(PathBuf::from(FILE), LABEL.to_owned());

    // The frame it opens in, and the repeats after it.
    for _ in 0..4 {
        hold_frame(&mut harness, egui::Key::Enter);
    }

    assert!(is_open(&harness, TITLE), "closed by the held Enter");
    assert_eq!(confirmed(&mut harness), None);
}

#[test]
fn a_held_escape_closes_the_dialog_once() {
    let mut harness = harness("de", |_| {});
    hold_frame(&mut harness, egui::Key::Escape);
    harness
        .state_mut()
        .dialogs
        .open_restore(PathBuf::from(FILE), LABEL.to_owned());
    harness.run_steps(3);

    hold_frame(&mut harness, egui::Key::Escape);
    assert!(harness.state().dialogs.is_open(), "closed by the repeat");

    harness.event(egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.step();
    hold_frame(&mut harness, egui::Key::Escape);
    assert!(!harness.state().dialogs.is_open(), "not closed by a new press");
    assert_eq!(confirmed(&mut harness), None);
}

#[test]
fn the_dialog_is_400_wide() {
    let harness = asking();

    let restore = harness.get_by_role_and_label(Role::Button, "Wiederherstellen").rect();
    assert!((restore.right() - 580.0).abs() < 1.0, "{restore:?}");
}
