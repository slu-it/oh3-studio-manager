//! Tests of the main window as a whole: the startup error screen, store events and commands.

use super::*;
use crate::test_support::test_harness;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use oh3_storage::{Database, StorageError};
use oh3_ui::store::{FailureKind, StoreEvent};
use oh3_ui::test_support::{id, studio};
use std::path::PathBuf;
use std::time::Duration;

// nextest runs every test in its own process, so setting the global locale here cannot leak into other tests.
fn harness(startup: Startup, locale: &str) -> Harness<'static, OH3App> {
    rust_i18n::set_locale(locale);
    let mut harness = test_harness(OH3App::new(
        startup,
        Settings::default(),
        BackupSettings::default(),
        None,
        Language::German,
        || {},
    ));
    harness.run();
    harness
}

fn too_new() -> StorageError {
    StorageError::SchemaTooNew {
        path: PathBuf::from("/data/db.sqlite3"),
        found: 7,
        known: 1,
    }
}

#[test]
fn error_heading_sits_a_quarter_down_the_window() {
    rust_i18n::set_locale("de");
    let mut harness = test_harness(OH3App::new(
        Startup::Failed(too_new()),
        Settings::default(),
        BackupSettings::default(),
        None,
        Language::German,
        || {},
    ));
    harness.run();

    let top = harness
        .get_by_label("Die Datenbank kann nicht geöffnet werden")
        .rect()
        .top();

    // A quarter of the panel's height below its top margin: visible, and not glued to the top edge.
    assert!((130.0..=170.0).contains(&top), "heading top at {top}");
}

#[test]
fn ready_window_shows_no_error() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Database::open_in(tmp.path()).unwrap();

    let harness = harness(Startup::Ready(db), "de");

    assert!(
        harness
            .query_by_label("Die Datenbank kann nicht geöffnet werden")
            .is_none()
    );
}

#[test]
fn newer_database_shows_the_update_hint_in_german() {
    let harness = harness(Startup::Failed(too_new()), "de");

    harness.get_by_label("Die Datenbank kann nicht geöffnet werden");
    harness.get_by_label_contains("Die Datenbank /data/db.sqlite3 stammt von einer neueren Version");
    assert!(harness.query_by_label("Übersicht").is_none(), "no sidebar");
}

#[test]
fn newer_database_shows_the_update_hint_in_english() {
    let harness = harness(Startup::Failed(too_new()), "en");

    harness.get_by_label("The database cannot be opened");
    harness.get_by_label_contains("The database /data/db.sqlite3 was written by a newer version");
}

#[test]
fn other_errors_show_the_generic_text_and_the_technical_detail() {
    let err = StorageError::NoDataDir;
    let detail = err.to_string();

    let harness = harness(Startup::Failed(err), "de");

    harness.get_by_label_contains("Beim Öffnen der Datenbank ist ein Fehler aufgetreten");
    harness.get_by_label(&detail);
}

#[rstest::rstest]
#[case::german(
    "de",
    "Vor dem Aktualisieren der Daten konnte keine Sicherung geschrieben werden. Die Daten wurden nicht verändert."
)]
#[case::english(
    "en",
    "No backup could be written before updating the data. The data was not changed."
)]
fn a_failed_backup_before_the_update_says_so_and_shows_the_technical_text_below(
    #[case] locale: &str,
    #[case] text: &str,
) {
    let err = StorageError::PreUpdateBackup {
        attempts: vec![(PathBuf::from("/backups"), "disk full".to_owned())],
    };
    let detail = err.to_string();

    let harness = harness(Startup::Failed(err), locale);

    let words = harness.get_by_label(text).rect();
    let technical = harness.get_by_label(&detail).rect();
    assert!(technical.top() >= words.bottom(), "{technical:?} below {words:?}");
    assert!(harness.query_by_label_contains("Beim Öffnen der Datenbank").is_none());
    assert!(
        harness
            .query_by_label_contains("An error occurred while opening")
            .is_none()
    );
}

#[test]
fn a_list_from_the_store_replaces_the_shown_studios() {
    let (store, worker) = Store::fake();
    let mut harness = test_harness(OH3App::with_store(store));
    worker.emit(StoreEvent::Studios(vec![studio(1, "A"), studio(2, "B")]));
    harness.run();

    worker.emit(StoreEvent::Studios(vec![studio(2, "B")]));
    harness.run();

    assert_eq!(harness.state().studios(), [studio(2, "B")]);
}

#[test]
fn a_failure_from_the_store_is_kept_as_the_last_error() {
    let (store, worker) = Store::fake();
    let mut harness = test_harness(OH3App::with_store(store));

    let failure = Failure::new(FailureKind::Save, "disk full");
    worker.emit(StoreEvent::Failed(failure.clone()));
    harness.run();

    assert_eq!(harness.state().last_error, Some(failure));
}

#[test]
fn send_hands_the_command_to_the_store() {
    let (store, worker) = Store::fake();
    let mut app = OH3App::with_store(store);

    app.send(StoreCommand::Delete(id(3)));

    assert_eq!(worker.commands(), [StoreCommand::Delete(id(3))]);
}

#[test]
fn a_ready_app_shows_the_studios_the_worker_loaded() {
    let tmp = tempfile::tempdir().unwrap();
    let db = Database::open_in(tmp.path()).unwrap();
    let stored = db
        .add_studio(&oh3_core::StudioName::parse("A").unwrap(), oh3_core::StudioColor::Blue)
        .unwrap();
    let (repaint, repaints) = std::sync::mpsc::channel();
    let app = OH3App::new(
        Startup::Ready(db),
        Settings::default(),
        BackupSettings::default(),
        None,
        Language::German,
        move || {
            repaint.send(()).unwrap();
        },
    );
    let mut harness = test_harness(app);

    // The backup thread calls `notify` too (it reports the newest backup at start): wait for the studios, not the
    // first repaint.
    harness.run();
    while harness.state().studios().is_empty() {
        repaints
            .recv_timeout(Duration::from_secs(10))
            .expect("the worker has nothing more to say");
        harness.run();
    }

    assert_eq!(harness.state().studios(), [stored]);
}
