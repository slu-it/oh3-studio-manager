//! Ids and the keyboard on the Backup tab: the focus stays on a button while the lines around it change, Tab goes in
//! order, and a held key acts once.

use std::path::PathBuf;

use super::pick_tests::scripted;
use super::tests::{TabHarness, answering, has, recording, reveal_name, settle, tab, tab_with};
use super::*;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use oh3_storage::STAGING_DIR_NAME;
use oh3_ui::test_support::{focused_name, press};
use rstest::rstest;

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

/// How a line comes up above the interval and the button: a refused pick, or a picked folder "Show in Finder" cannot find.
#[derive(Debug, Clone, Copy)]
enum Notice {
    Refusal,
    /// The refusal as the tab shows it, without the pick that made it.
    RefusalSet,
    NotFound,
}

#[rstest]
#[case::now_and_refusal("Jetzt sichern", Notice::Refusal)]
#[case::now_and_not_found("Jetzt sichern", Notice::NotFound)]
// While a pick is open "Wiederherstellen …" is disabled (and a disabled button has no focus), so its refusal is set at once.
#[case::restore_and_refusal("Wiederherstellen …", Notice::RefusalSet)]
#[case::restore_and_not_found("Wiederherstellen …", Notice::NotFound)]
#[case::segment_and_refusal("2 Std.", Notice::Refusal)]
#[case::segment_and_not_found("2 Std.", Notice::NotFound)]
fn the_focus_stays_on_a_control_below_when_a_line_appears_above_it(#[case] control: &str, #[case] notice: Notice) {
    let (picker, answer) = scripted();
    let gone = tempfile::tempdir().unwrap().path().join("gone");
    let settings = BackupSettings {
        folder: Some(gone.clone()),
        ..BackupSettings::default()
    };
    let mut harness = tab_with("de", settings, BackupStatus::default(), picker, recording().0);
    let data = harness.state().data.path().to_owned();
    *answer.lock().unwrap() = Some(data.join(STAGING_DIR_NAME));
    focus(&mut harness, control);
    let ctx = harness.ctx.clone();
    let line = match notice {
        Notice::Refusal => {
            harness.state_mut().tab.picker.start_folder_pick(&ctx, None, data);
            "Diesen Ordner nutzt die App selbst; bitte einen anderen wählen.".to_owned()
        }
        Notice::RefusalSet => {
            harness.state_mut().tab.notice = Some(super::Notice::Refused(crate::pickers::Refusal::Staging));
            "Diesen Ordner nutzt die App selbst; bitte einen anderen wählen.".to_owned()
        }
        Notice::NotFound => {
            let runner = recording().0;
            harness.state_mut().tab.reveal = crate::reveal::reveal(gone.clone(), false, runner, &ctx);
            format!("Ordner nicht gefunden: {}", gone.display())
        }
    };

    settle(&mut harness, |harness| has(harness, &line));

    assert_eq!(focused_name(&harness).as_deref(), Some(control));
}

#[test]
fn tab_goes_through_the_buttons_and_segments_in_order_skipping_disabled_ones() {
    let reveal = reveal_name("de");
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
