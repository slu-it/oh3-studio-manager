//! A finished restore: the app starts again on the new store and keeps what outlives the data (ADR 0024, Restore).

use super::backup_status::LastBackup;
use super::restore_tests::{FILE, app, confirm, done, fixed_clock, is_restoring, on_customers};
use super::*;
use egui_kittest::Harness;
use oh3_core::Page;
use oh3_ui::backup::FakeBackupThread;
use oh3_ui::store::{FailureKind, FakeWorker, StoreEvent};
use std::path::PathBuf;

/// An app with data of every list, a sheet, a banner and the Customers page open, and a restore that is done; also the
/// fake thread (the harness has the store it was handed) and the old and the new store's workers.
fn answered_with_done() -> (Harness<'static, OH3App>, FakeWorker, FakeWorker, FakeBackupThread) {
    let (mut harness, worker, thread) = on_customers();
    worker.emit(StoreEvent::Studios(vec![oh3_ui::test_support::studio(1, "Neu")]));
    worker.emit(StoreEvent::Customers(vec![oh3_ui::test_support::customer(
        1, "Anna", "", "",
    )]));
    harness.run();
    assert_eq!(harness.state().studios().len(), 1, "setup");
    harness.state_mut().last_error = Some(Failure::new(FailureKind::Save, "old"));
    confirm(&mut harness, FILE);
    let _taken = thread.take_restore();
    harness.state_mut().dialogs.open_new_customer();
    let (new_store, new_worker) = Store::fake();

    thread.emit(done(new_store));
    harness.run();
    (harness, worker, new_worker, thread)
}

#[test]
fn a_finished_restore_starts_the_app_again_on_the_new_store_at_the_overview() {
    let (harness, _old, new_worker, _thread) = answered_with_done();

    let app = harness.state();
    assert!(matches!(app.state, State::Ready(_)));
    assert_eq!(app.navigation().page(), Page::Overview);
    assert!(app.studios().is_empty(), "the old lists");
    assert_eq!(app.directory.customers().len(), 0, "the old customers");
    assert!(!app.dialogs.is_open(), "a dialog stays");
    assert_eq!(app.last_error, None);
    assert!(
        new_worker
            .commands()
            .iter()
            .any(|command| matches!(command, StoreCommand::Watch(watch) if watch.calendar.is_some())),
        "the new store was not asked for the calendar's entries"
    );
}

#[test]
fn a_finished_restore_shows_what_was_restored_and_keeps_the_settings_and_the_backup_state() {
    let (mut harness, _worker, thread) = app();
    let settings = harness.state().settings();
    harness.state_mut().backup_settings.interval = oh3_core::BackupInterval::Hours4;
    harness.state_mut().backup_status.failing = true;
    harness.state_mut().backup_tab = crate::pages::backup::BackupTabState::new(
        PathBuf::from("/data"),
        std::sync::Arc::new(|_| None),
        std::sync::Arc::new(|_| {}),
    );
    confirm(&mut harness, FILE);
    let _taken = thread.take_restore();
    let (new_store, _new_worker) = Store::fake();

    thread.emit(done(new_store));
    harness.run();

    let app = harness.state();
    assert_eq!(
        app.backup_status.last,
        Some(LastBackup::Restored("old.sqlite3".to_owned()))
    );
    assert!(!app.backup_status.restoring);
    assert_eq!(app.settings(), settings);
    assert_eq!(app.backup_settings.interval, oh3_core::BackupInterval::Hours4);
    assert!(app.backups.is_some(), "the backup thread's handle");
    assert!(app.backup_status.failing, "the status of the thread");
    assert_eq!(
        app.backup_tab.default_folder(),
        PathBuf::from("/data").join(oh3_storage::BACKUP_DIR_NAME),
        "the tab"
    );
    assert_eq!((app.clock)(), fixed_clock());
    assert_eq!(app.os_language, Language::English);
    // Still the thread of before: it hears the next command.
    harness.state_mut().backup_now();
    assert_eq!(thread.commands(), [oh3_ui::backup::BackupCommand::Now]);
}

#[test]
fn finishing_the_backups_while_restoring_takes_the_handle_for_the_exit() {
    let (mut harness, _worker, thread) = app();
    confirm(&mut harness, FILE);
    let _taken = thread.take_restore();
    assert!(is_restoring(&harness));

    harness.state_mut().finish_backups();

    assert!(harness.state().backups.is_none(), "the handle was not used up");
}
