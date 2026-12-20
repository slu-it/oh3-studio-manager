//! The "Wiederherstellen …" button of the Backup tab: where it is, when it is enabled and what its pick leads to.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use super::tests::{TabHarness, answering, is_disabled, recording, settle, tab, tab_with};
use super::*;
use crate::pickers::{BACKUP_FILTER, PickRequest, Picker};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use oh3_ui::test_support::{focused_name, press};
use rstest::rstest;

const RESTORE: &str = "Wiederherstellen …";

/// A picker that records what it was asked and answers `answer`.
fn asked(answer: Option<PathBuf>) -> (Picker, Arc<Mutex<Vec<PickRequest>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&seen);
    (
        Arc::new(move |request| {
            record.lock().unwrap().push(request);
            answer.clone()
        }),
        seen,
    )
}

fn click_restore(harness: &mut TabHarness) {
    harness.get_by_role_and_label(Role::Button, RESTORE).click();
    harness.run();
}

#[test]
fn the_button_is_below_back_up_now_and_in_english_too() {
    let harness = tab();
    let now = harness.get_by_role_and_label(Role::Button, "Jetzt sichern").rect();
    let restore = harness.get_by_role_and_label(Role::Button, RESTORE).rect();
    assert!(restore.top() >= now.bottom(), "{restore:?} not below {now:?}");
    assert!(restore.height() >= oh3_ui::style::MIN_TOUCH, "{restore:?}");

    let english = super::tests::tab_in("en", BackupStatus::default());
    english.get_by_role_and_label(Role::Button, "Restore …");
}

#[test]
fn the_status_line_stays_below_the_restore_button() {
    let harness = tab();
    let restore = harness.get_by_role_and_label(Role::Button, RESTORE).rect();
    let line = harness.get_by_label_contains("Noch keine Sicherung").rect();

    assert!(line.top() >= restore.bottom(), "{line:?} not below {restore:?}");
}

#[test]
fn tab_from_back_up_now_goes_to_restore() {
    let mut harness = tab();
    harness.get_by_role_and_label(Role::Button, "Jetzt sichern").focus();
    harness.run();

    press(&mut harness, egui::Key::Tab);

    assert_eq!(focused_name(&harness).as_deref(), Some(RESTORE));
}

#[rstest]
#[case::idle(false, false, false, false)]
#[case::a_backup_runs(true, false, false, true)]
#[case::a_restore_runs(false, false, true, true)]
#[case::a_pick_is_open(false, true, false, true)]
fn the_button_is_disabled_while_a_backup_a_pick_or_a_restore_runs(
    #[case] backup: bool,
    #[case] pick: bool,
    #[case] restoring: bool,
    #[case] disabled: bool,
) {
    let (release, wait) = std::sync::mpsc::channel::<()>();
    let wait = Mutex::new(wait);
    let picker: Picker = if pick {
        Arc::new(move |_| {
            wait.lock()
                .unwrap()
                .recv_timeout(std::time::Duration::from_secs(5))
                .ok();
            None
        })
    } else {
        answering(None)
    };
    let mut status = BackupStatus::default();
    status.running = backup.then_some(BackupKind::Manual);
    status.restoring = restoring;
    let mut harness = tab_with("de", BackupSettings::default(), status, picker, recording().0);
    if pick {
        harness.get_by_role_and_label(Role::Button, "Ordner wählen …").click();
        harness.run();
    }

    assert_eq!(is_disabled(&harness, RESTORE), disabled);
    release.send(()).unwrap();
    settle(&mut harness, |harness| !harness.state().tab.picker.is_pending());
}

#[test]
fn a_click_starts_a_file_pick_in_the_current_folder() {
    let current = tempfile::tempdir().unwrap();
    let (picker, seen) = asked(None);
    let settings = BackupSettings {
        folder: Some(current.path().to_owned()),
        ..BackupSettings::default()
    };
    let mut harness = tab_with("de", settings, BackupStatus::default(), picker, recording().0);

    click_restore(&mut harness);
    settle(&mut harness, |harness| !harness.state().tab.picker.is_pending());

    assert_eq!(
        *seen.lock().unwrap(),
        [PickRequest::File {
            start: current.path().to_owned(),
            filter: BACKUP_FILTER
        }]
    );
}

#[test]
fn a_click_starts_in_the_default_folder_when_the_current_one_is_gone() {
    let gone = tempfile::tempdir().unwrap().path().join("gone");
    let (picker, seen) = asked(None);
    let settings = BackupSettings {
        folder: Some(gone),
        ..BackupSettings::default()
    };
    let mut harness = tab_with("de", settings, BackupStatus::default(), picker, recording().0);
    let default = harness.state().default_folder();

    click_restore(&mut harness);
    settle(&mut harness, |harness| !harness.state().tab.picker.is_pending());

    assert_eq!(
        *seen.lock().unwrap(),
        [PickRequest::File {
            start: default,
            filter: BACKUP_FILTER
        }]
    );
}

#[test]
fn a_picked_file_is_handed_to_the_app_once_and_changes_nothing_else() {
    let file = PathBuf::from("/somewhere/oh3-backup.sqlite3");
    let mut harness = tab_with(
        "de",
        BackupSettings::default(),
        BackupStatus::default(),
        answering(Some(file.clone())),
        recording().0,
    );

    click_restore(&mut harness);
    settle(&mut harness, |harness| !harness.state().tab.picker.is_pending());
    harness.run();

    let tab = &mut harness.state_mut().tab;
    assert_eq!(tab.take_restore_pick(), Some(file));
    assert_eq!(tab.take_restore_pick(), None, "once");
    assert_eq!(harness.state().seen, [], "the settings changed");
}

#[test]
fn a_cancelled_pick_hands_nothing_to_the_app() {
    let mut harness = tab();

    click_restore(&mut harness);
    settle(&mut harness, |harness| !harness.state().tab.picker.is_pending());
    harness.run();

    assert_eq!(harness.state_mut().tab.take_restore_pick(), None);
}
