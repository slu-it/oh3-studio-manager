//! The folder dialog and "Show in Finder" of the Backup tab, with a fake dialog and a fake file manager.

use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::tests::{TabHarness, answering, has, is_disabled, recording, reveal_name, settle, tab_with};
use super::*;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use oh3_core::BackupInterval;
use oh3_storage::STAGING_DIR_NAME;

const REFUSED_STAGING: &str = "Diesen Ordner nutzt die App selbst; bitte einen anderen wählen.";
const CHOOSE: &str = "Ordner wählen …";

/// A picker that answers what `answer` holds when the dialog is asked, so that a test can name a folder of the fixture's
/// data folder after the fixture exists.
pub(super) fn scripted() -> (Picker, Arc<Mutex<Option<PathBuf>>>) {
    let answer = Arc::new(Mutex::new(None));
    let read = Arc::clone(&answer);
    (Arc::new(move |_| read.lock().unwrap().clone()), answer)
}

fn german(settings: BackupSettings, picker: Picker) -> TabHarness {
    let (runner, _) = recording();
    tab_with("de", settings, BackupStatus::default(), picker, runner)
}

fn picked_folder(folder: &str) -> BackupSettings {
    BackupSettings {
        folder: Some(PathBuf::from(folder)),
        interval: BackupInterval::Hours2,
    }
}

/// Clicks "Ordner wählen …" and waits until the dialog has answered.
fn choose(harness: &mut TabHarness) {
    harness.get_by_role_and_label(Role::Button, CHOOSE).click();
    // The click is taken in the first frame, which starts the pick: no longer pending means it has answered.
    settle(harness, |harness| !harness.state().tab.picker.is_pending());
}

#[test]
fn choosing_starts_a_pick_and_the_button_is_disabled_until_the_dialog_answers() {
    let (release, wait) = mpsc::channel::<()>();
    let wait = Mutex::new(wait);
    let mut harness = german(
        BackupSettings::default(),
        Arc::new(move |_| {
            wait.lock().unwrap().recv_timeout(Duration::from_secs(5)).ok();
            None
        }),
    );
    assert!(!is_disabled(&harness, CHOOSE), "setup");

    harness.get_by_role_and_label(Role::Button, CHOOSE).click();
    harness.run();

    assert!(is_disabled(&harness, CHOOSE), "enabled while the dialog is open");
    release.send(()).unwrap();
    settle(&mut harness, |harness| !harness.state().tab.picker.is_pending());
}

#[test]
fn a_folder_that_arrives_on_a_later_frame_is_sent_with_the_interval() {
    let other = tempfile::tempdir().unwrap();
    let mut harness = german(picked_folder("/x/y"), answering(Some(other.path().to_owned())));

    choose(&mut harness);

    assert_eq!(
        harness.state().seen,
        [BackupChanges {
            settings: Some(BackupSettings {
                folder: Some(other.path().to_owned()),
                interval: BackupInterval::Hours2
            }),
            now: false
        }]
    );
    harness.get_by_label(&other.path().display().to_string());
}

#[test]
fn a_refused_folder_says_why_sends_nothing_and_the_next_good_pick_clears_it() {
    let (picker, answer) = scripted();
    let mut harness = german(BackupSettings::default(), picker);
    let staging = harness.state().data.path().join(STAGING_DIR_NAME);
    *answer.lock().unwrap() = Some(staging.join("inside"));

    choose(&mut harness);

    harness.get_by_role_and_label(Role::Label, REFUSED_STAGING);
    assert_eq!(harness.state().seen, [], "a refused folder was sent");
    let other = tempfile::tempdir().unwrap();
    *answer.lock().unwrap() = Some(other.path().to_owned());
    harness.get_by_role_and_label(Role::Button, CHOOSE).click();
    settle(&mut harness, |harness| !has(harness, REFUSED_STAGING));
    assert_eq!(harness.state().seen.len(), 1);
}

#[test]
fn the_refusal_is_in_the_error_colour() {
    let (picker, answer) = scripted();
    let mut harness = german(BackupSettings::default(), picker);
    *answer.lock().unwrap() = Some(harness.state().data.path().join(STAGING_DIR_NAME));

    choose(&mut harness);

    let error = harness.ctx.global_style().visuals.error_fg_color;
    assert_eq!(super::tests::text_color(&harness, REFUSED_STAGING), error);
}

#[cfg(unix)]
#[test]
fn a_folder_that_is_not_utf8_is_refused_with_its_own_text() {
    use std::os::unix::ffi::OsStrExt;
    let odd = PathBuf::from(std::ffi::OsStr::from_bytes(b"/tmp/caf\xe9"));
    let mut harness = german(BackupSettings::default(), answering(Some(odd)));

    choose(&mut harness);

    harness.get_by_label("Der Pfad dieses Ordners enthält Zeichen, die die App nicht speichern kann.");
    assert_eq!(harness.state().seen, []);
}

#[test]
fn a_cancel_changes_nothing_and_says_nothing() {
    let mut harness = german(picked_folder("/x/y"), answering(None));

    choose(&mut harness);

    assert_eq!(harness.state().seen, []);
    assert!(!has(&harness, REFUSED_STAGING));
    harness.get_by_label("/x/y");
}

#[test]
fn the_default_folder_picked_sends_no_folder_and_keeps_the_interval() {
    let (picker, answer) = scripted();
    let mut harness = german(picked_folder("/x/y"), picker);
    *answer.lock().unwrap() = Some(harness.state().default_folder());
    std::fs::create_dir(harness.state().default_folder()).unwrap();

    choose(&mut harness);

    assert_eq!(
        harness.state().seen,
        [BackupChanges {
            settings: Some(BackupSettings {
                folder: None,
                interval: BackupInterval::Hours2
            }),
            now: false
        }]
    );
}

#[test]
fn show_in_finder_makes_a_missing_default_folder_and_then_shows_it() {
    let (runner, seen) = recording();
    let mut harness = tab_with(
        "de",
        BackupSettings::default(),
        BackupStatus::default(),
        answering(None),
        runner,
    );
    let folder = harness.state().default_folder();
    assert!(!folder.exists(), "setup");

    harness.get_by_role_and_label(Role::Button, reveal_name("de")).click();
    settle(&mut harness, |_| !seen.lock().unwrap().is_empty());

    assert!(folder.is_dir(), "not made");
    assert_eq!(*seen.lock().unwrap(), [folder]);
}

#[test]
fn show_in_finder_shows_a_picked_folder_that_is_there() {
    let picked = tempfile::tempdir().unwrap();
    let (runner, seen) = recording();
    let mut harness = tab_with(
        "de",
        BackupSettings {
            folder: Some(picked.path().to_owned()),
            ..BackupSettings::default()
        },
        BackupStatus::default(),
        answering(None),
        runner,
    );

    harness.get_by_role_and_label(Role::Button, reveal_name("de")).click();
    settle(&mut harness, |_| !seen.lock().unwrap().is_empty());

    assert_eq!(*seen.lock().unwrap(), [picked.path().to_owned()]);
    assert!(
        !harness.state().default_folder().exists(),
        "the default folder was made"
    );
}

#[test]
fn show_in_finder_on_a_missing_picked_folder_says_so_in_the_error_colour_and_runs_nothing() {
    let gone = tempfile::tempdir().unwrap().path().join("gone");
    let (runner, seen) = recording();
    let mut harness = tab_with(
        "de",
        BackupSettings {
            folder: Some(gone.clone()),
            ..BackupSettings::default()
        },
        BackupStatus::default(),
        answering(None),
        runner,
    );
    let text = format!("Ordner nicht gefunden: {}", gone.display());

    harness.get_by_role_and_label(Role::Button, reveal_name("de")).click();
    settle(&mut harness, |harness| has(harness, &text));

    assert!(seen.lock().unwrap().is_empty(), "runner called");
    assert!(!gone.exists(), "made");
    let error = harness.ctx.global_style().visuals.error_fg_color;
    assert_eq!(super::tests::text_color(&harness, &text), error);
}

/// The tab on a picked folder that is gone, after "Show in Finder" said so.
fn not_found(gone: &std::path::Path) -> (TabHarness, Arc<Mutex<Vec<PathBuf>>>, String) {
    let (runner, seen) = recording();
    let mut harness = tab_with(
        "de",
        BackupSettings {
            folder: Some(gone.to_owned()),
            ..BackupSettings::default()
        },
        BackupStatus::default(),
        answering(None),
        runner,
    );
    let text = format!("Ordner nicht gefunden: {}", gone.display());
    harness.get_by_role_and_label(Role::Button, reveal_name("de")).click();
    settle(&mut harness, |harness| has(harness, &text));
    (harness, seen, text)
}

#[test]
fn the_folder_not_found_line_goes_when_the_folder_is_reset_to_the_default() {
    let gone = tempfile::tempdir().unwrap().path().join("gone");
    let (mut harness, _seen, text) = not_found(&gone);

    harness.get_by_role_and_label(Role::Button, "Standard").click();
    harness.run();

    assert!(!has(&harness, &text), "the line stayed");
}

#[test]
fn the_folder_not_found_line_goes_when_a_later_show_in_finder_works() {
    let data = tempfile::tempdir().unwrap();
    let gone = data.path().join("gone");
    let (mut harness, seen, text) = not_found(&gone);
    std::fs::create_dir(&gone).unwrap();

    harness.get_by_role_and_label(Role::Button, reveal_name("de")).click();
    settle(&mut harness, |harness| !has(harness, &text));

    assert_eq!(*seen.lock().unwrap(), [gone]);
}

#[test]
fn the_frame_that_takes_the_dialogs_answer_already_shows_the_new_path() {
    let other = tempfile::tempdir().unwrap();
    let mut harness = german(picked_folder("/x/y"), answering(Some(other.path().to_owned())));
    harness.get_by_role_and_label(Role::Button, CHOOSE).click();
    harness.step();

    let deadline = Instant::now() + Duration::from_secs(5);
    while harness.state().tab.picker.is_pending() {
        assert!(Instant::now() < deadline, "no answer in 5 s");
        std::thread::sleep(Duration::from_millis(1));
        harness.step();
    }

    // One frame took the answer: the path is the new one in that very frame, not in the next.
    harness.get_by_label(&other.path().display().to_string());
}

#[test]
fn a_folder_not_found_answer_about_another_folder_than_the_current_one_is_not_shown() {
    let gone = tempfile::tempdir().unwrap().path().join("gone");
    let mut harness = german(picked_folder("/x/y"), answering(None));
    let ctx = harness.ctx.clone();
    harness.state_mut().tab.reveal = crate::reveal::reveal(gone.clone(), false, recording().0, &ctx);

    settle(&mut harness, |harness| harness.state().tab.reveal.is_none());

    assert!(!has(&harness, &format!("Ordner nicht gefunden: {}", gone.display())));
}
