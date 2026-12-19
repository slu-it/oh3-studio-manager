//! Ids and the keyboard on the Backup tab: the focus stays on a button while the lines around it change, Tab goes in
//! order, and a held key acts once.

use std::path::PathBuf;

use super::pick_tests::scripted;
use super::tests::{TabHarness, answering, has, is_disabled, recording, settle, tab, tab_with};
use super::*;
use crate::app::backup_status::LastBackup;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use oh3_storage::STAGING_DIR_NAME;
use oh3_ui::test_support::{focused_name, press};

fn focus(harness: &mut TabHarness, name: &str) {
    harness.get_by_role_and_label(Role::Button, name).focus();
    harness.run();
}

fn picked() -> BackupSettings {
    BackupSettings {
        folder: Some(PathBuf::from("/x/y")),
        ..BackupSettings::default()
    }
}

#[test]
fn the_focus_on_back_up_now_stays_when_the_status_grows_from_one_line_to_three() {
    let mut harness = tab();
    focus(&mut harness, "Jetzt sichern");
    let before = harness.get_by_role_and_label(Role::Button, "Jetzt sichern").rect();

    harness.state_mut().status.last = Some(LastBackup::Failed {
        kind: None,
        detail: "word ".repeat(120),
        at: jiff::Timestamp::UNIX_EPOCH,
    });
    harness.run();

    let after = harness.get_by_role_and_label(Role::Button, "Jetzt sichern").rect();
    assert_eq!(
        after.top(),
        before.top(),
        "the button does not move (the status is below it)"
    );
    assert_eq!(focused_name(&harness).as_deref(), Some("Jetzt sichern"));
    let status = harness.get_by_label_contains("Sicherung fehlgeschlagen").rect();
    assert!(
        status.height() > 2.5 * oh3_ui::style::BODY,
        "the status is {status:?}: not three lines"
    );
}

#[test]
fn the_focus_on_default_stays_when_a_refusal_line_appears() {
    let (picker, answer) = scripted();
    let mut harness = tab_with("de", picked(), BackupStatus::default(), picker, recording().0);
    let data = harness.state().data.path().to_owned();
    *answer.lock().unwrap() = Some(data.join(STAGING_DIR_NAME));
    focus(&mut harness, "Standard");
    let ctx = harness.ctx.clone();
    harness.state_mut().tab.picker.start_folder_pick(&ctx, None, data);

    settle(&mut harness, |harness| {
        has(
            harness,
            "Diesen Ordner nutzt die App selbst; bitte einen anderen wählen.",
        )
    });

    assert!(!is_disabled(&harness, "Standard"), "setup");
    assert_eq!(focused_name(&harness).as_deref(), Some("Standard"));
}

#[test]
fn tab_goes_through_the_buttons_and_segments_in_order_skipping_disabled_ones() {
    let reveal = if cfg!(target_os = "macos") {
        "Im Finder zeigen"
    } else {
        "Ordner öffnen"
    };
    let segments = ["Aus", "15 Min.", "30 Min.", "1 Std.", "2 Std.", "4 Std."];
    let mut harness = tab_with("de", picked(), BackupStatus::default(), answering(None), recording().0);
    focus(&mut harness, "Ordner wählen …");
    let mut seen = Vec::new();
    for _ in 0..9 {
        press(&mut harness, egui::Key::Tab);
        seen.push(focused_name(&harness).unwrap_or_default());
    }
    let mut expected = vec!["Standard", reveal];
    expected.extend(segments);
    expected.push("Jetzt sichern");
    assert_eq!(seen, expected);

    // On the default folder "Standard" is disabled and Tab leaves it out.
    let mut on_default = tab();
    focus(&mut on_default, "Ordner wählen …");
    press(&mut on_default, egui::Key::Tab);
    assert_eq!(focused_name(&on_default).as_deref(), Some(reveal));
}

/// Sends `Space` with `repeat` to the focused widget and runs a frame.
fn space(harness: &mut TabHarness, repeat: bool) {
    harness.input_mut().events.push(egui::Event::Key {
        key: egui::Key::Space,
        physical_key: None,
        pressed: true,
        repeat,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
}

#[test]
fn a_held_space_on_back_up_now_sends_one_now_not_one_per_repeat() {
    let mut harness = tab();
    focus(&mut harness, "Jetzt sichern");

    space(&mut harness, false);
    space(&mut harness, true);
    space(&mut harness, true);

    let nows = harness.state().seen.iter().filter(|changes| changes.now).count();
    assert_eq!(nows, 1);
}
