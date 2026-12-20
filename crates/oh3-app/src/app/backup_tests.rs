//! The app and the backup thread: the status the events make, the banner rule, the settings and the end (ADR 0024).

use super::backup_status::{BackupStatus, GONE_DETAIL, LastBackup, banner_for};
use super::*;
use crate::test_support::test_harness;
use jiff::civil::date;
use oh3_core::BackupInterval;
use oh3_storage::{BackupKind, BackupName};
use oh3_ui::backup::{BackupCommand, BackupEvent, FakeBackupThread};
use oh3_ui::settings::BackupSettings;
use oh3_ui::store::{FailureKind, Store};
use oh3_ui::test_support::MemoryStorage;
use rstest::rstest;
use std::cell::RefCell;
use std::path::PathBuf;

fn name(kind: BackupKind, minute: i8) -> BackupName {
    let time = date(2026, 12, 19).at(14, minute, 0, 0).in_tz("Europe/Berlin").unwrap();
    BackupName::new(&time, kind)
}

fn at(second: i64) -> Timestamp {
    Timestamp::from_second(1_800_000_000 + second).unwrap()
}

fn fixed_clock() -> Timestamp {
    at(0)
}

fn failed(kind: Option<BackupKind>) -> BackupEvent {
    BackupEvent::Failed {
        kind,
        detail: "disk full".to_owned(),
    }
}

fn disk_full() -> Failure {
    Failure::new(FailureKind::Backup, "disk full")
}

#[rstest]
#[case::the_first_failure(false, Some(BackupKind::Interval), Some(disk_full()))]
#[case::the_second_failure_of_a_run(true, Some(BackupKind::Interval), None)]
#[case::a_manual_failure_in_a_run(true, Some(BackupKind::Manual), Some(disk_full()))]
#[case::a_first_manual_failure(false, Some(BackupKind::Manual), Some(disk_full()))]
#[case::a_source_that_cannot_open_is_first(false, None, Some(disk_full()))]
#[case::a_source_that_cannot_open_is_second(true, None, None)]
fn the_banner_shows_the_first_failure_of_a_run_and_every_manual_one(
    #[case] failing: bool,
    #[case] kind: Option<BackupKind>,
    #[case] expected: Option<Failure>,
) {
    assert_eq!(banner_for(failing, kind, "disk full"), expected);
}

#[test]
fn a_written_or_unchanged_backup_ends_a_run_of_failures() {
    let mut status = BackupStatus::default();
    let name = name(BackupKind::Interval, 1);
    let done = BackupEvent::Done {
        name,
        path: "/b/x.sqlite3".into(),
    };

    for end in [done, BackupEvent::Skipped] {
        assert_eq!(
            status.apply(failed(Some(BackupKind::Interval)), at(1)),
            Some(disk_full())
        );
        assert_eq!(status.apply(failed(Some(BackupKind::Interval)), at(2)), None, "second");
        status.apply(end, at(3));
        assert_eq!(
            status.apply(failed(Some(BackupKind::Interval)), at(4)),
            Some(disk_full()),
            "the first after the end"
        );
        status.apply(BackupEvent::Skipped, at(5));
    }
}

#[test]
fn running_sets_the_kind_and_done_clears_it_with_the_name_and_the_end_of_the_failures() {
    let mut status = BackupStatus::default();
    status.apply(failed(Some(BackupKind::Interval)), at(1));
    let written = name(BackupKind::Manual, 2);

    status.apply(BackupEvent::Running(BackupKind::Manual), at(2));
    assert_eq!(status.running, Some(BackupKind::Manual));
    status.apply(
        BackupEvent::Done {
            name: written.clone(),
            path: "/b/x.sqlite3".into(),
        },
        at(3),
    );

    assert_eq!(
        status,
        BackupStatus {
            running: None,
            last: Some(LastBackup::Written(written)),
            failing: false,
            ..BackupStatus::default()
        }
    );
}

#[test]
fn skipped_says_when_and_clears_the_run() {
    let mut status = BackupStatus::default();
    status.apply(failed(None), at(1));
    status.apply(BackupEvent::Running(BackupKind::Interval), at(2));

    status.apply(BackupEvent::Skipped, at(3));

    assert_eq!(
        status,
        BackupStatus {
            running: None,
            last: Some(LastBackup::Unchanged(at(3))),
            failing: false,
            ..BackupStatus::default()
        }
    );
}

#[test]
fn a_failure_is_kept_with_its_kind_text_and_time_and_ends_running() {
    let mut status = BackupStatus::default();
    status.apply(BackupEvent::Running(BackupKind::Manual), at(1));

    status.apply(failed(Some(BackupKind::Manual)), at(2));

    assert_eq!(status.running, None);
    assert!(status.failing);
    assert_eq!(
        status.last,
        Some(LastBackup::Failed {
            kind: Some(BackupKind::Manual),
            detail: "disk full".to_owned(),
            at: at(2)
        })
    );
}

#[rstest]
#[case::nothing_yet(None, true)]
#[case::an_older_find(Some(LastBackup::Found(name(BackupKind::Exit, 0))), true)]
#[case::a_newer_write(Some(LastBackup::Written(name(BackupKind::Manual, 5))), false)]
#[case::a_failure(
    Some(LastBackup::Failed { kind: None, detail: "x".to_owned(), at: at(1) }),
    false
)]
#[case::an_unchanged(Some(LastBackup::Unchanged(at(1))), false)]
fn the_newest_found_replaces_only_nothing_or_an_older_find(#[case] last: Option<LastBackup>, #[case] replaced: bool) {
    let found = name(BackupKind::Interval, 9);
    let mut status = BackupStatus {
        last: last.clone(),
        ..BackupStatus::default()
    };

    let banner = status.apply(BackupEvent::Latest(Some(found.clone())), at(2));

    let expected = if replaced { Some(LastBackup::Found(found)) } else { last };
    assert_eq!((status.last, banner), (expected, None));
}

#[test]
fn no_backup_in_the_folder_clears_an_older_find() {
    let mut status = BackupStatus {
        last: Some(LastBackup::Found(name(BackupKind::Exit, 0))),
        ..BackupStatus::default()
    };

    status.apply(BackupEvent::Latest(None), at(1));

    assert_eq!(status.last, None);
}

#[test]
fn the_gone_thread_is_a_failure_reported_once() {
    let mut status = BackupStatus::default();

    let first = status.thread_gone(at(1), false);
    let second = status.thread_gone(at(2), false);

    assert_eq!(first, Some(Failure::new(FailureKind::Backup, GONE_DETAIL)));
    assert_eq!(second, None);
    assert!(status.failing);
    assert_eq!(
        status.last,
        Some(LastBackup::Failed {
            kind: None,
            detail: GONE_DETAIL.to_owned(),
            at: at(1)
        })
    );
}

fn app() -> (OH3App, FakeBackupThread) {
    let (store, _worker) = Store::fake();
    let (backups, thread) = oh3_ui::backup::Backups::fake();
    let mut app = OH3App::with_backups(store, backups);
    app.clock = fixed_clock;
    (app, thread)
}

#[test]
fn the_events_of_the_thread_make_the_status_the_next_frame_shows() {
    let (app, thread) = app();
    let written = name(BackupKind::Manual, 3);
    let mut harness = test_harness(app);
    thread.emit(BackupEvent::Running(BackupKind::Interval));
    harness.run();
    assert_eq!(harness.state().backup_status.running, Some(BackupKind::Interval));

    thread.emit(BackupEvent::Done {
        name: written.clone(),
        path: "/b/x.sqlite3".into(),
    });
    harness.run();

    assert_eq!(harness.state().backup_status.running, None);
    assert_eq!(harness.state().backup_status.last, Some(LastBackup::Written(written)));
}

#[test]
fn skipped_takes_the_time_of_the_apps_clock() {
    let (app, thread) = app();
    let mut harness = test_harness(app);

    thread.emit(BackupEvent::Skipped);
    harness.run();

    assert_eq!(harness.state().backup_status.last, Some(LastBackup::Unchanged(at(0))));
}

#[test]
fn the_first_failure_of_a_run_shows_in_the_banner_and_the_second_does_not() {
    let (app, thread) = app();
    let mut harness = test_harness(app);

    thread.emit(failed(Some(BackupKind::Interval)));
    harness.run();
    assert_eq!(harness.state().last_error, Some(disk_full()));
    harness.state_mut().last_error = None;
    thread.emit(failed(Some(BackupKind::Interval)));
    harness.run();

    assert_eq!(harness.state().last_error, None);
}

#[test]
fn a_failed_backup_replaces_the_failure_the_banner_shows() {
    let (mut app, thread) = app();
    app.last_error = Some(Failure::new(FailureKind::Save, "other"));
    let mut harness = test_harness(app);

    thread.emit(failed(Some(BackupKind::Interval)));
    harness.run();

    assert_eq!(harness.state().last_error, Some(disk_full()));
}

#[test]
fn a_thread_that_runs_leaves_the_status_and_the_banner_empty() {
    let (app, _thread) = app();
    let harness = test_harness(app);

    assert_eq!(harness.state().backup_status, BackupStatus::default());
    assert_eq!(harness.state().last_error, None);
}

// A thread that could not be spawned says why and is gone in the same frame.
#[test]
fn a_thread_gone_after_saying_why_keeps_its_own_failure() {
    let (app, thread) = app();
    thread.emit(BackupEvent::Failed {
        kind: None,
        detail: "os error 11".to_owned(),
    });
    drop(thread);
    let mut harness = test_harness(app);

    harness.run();

    let why = Failure::new(FailureKind::Backup, "os error 11");
    assert_eq!(harness.state().last_error, Some(why));
    assert_eq!(
        harness.state().backup_status.last,
        Some(LastBackup::Failed {
            kind: None,
            detail: "os error 11".to_owned(),
            at: at(0)
        })
    );
    harness.state_mut().last_error = None;
    harness.run();
    assert_eq!(
        harness.state().last_error,
        None,
        "the end of the thread is not reported on top of it"
    );
}

#[test]
fn a_gone_thread_fails_the_status_and_shows_the_banner_once() {
    let (app, thread) = app();
    let mut harness = test_harness(app);
    drop(thread);

    harness.run();
    let shown = harness.state().last_error.clone();
    harness.state_mut().last_error = None;
    harness.run();

    assert_eq!(shown, Some(Failure::new(FailureKind::Backup, GONE_DETAIL)));
    assert_eq!(harness.state().last_error, None, "not again");
    assert_eq!(
        harness.state().backup_status.last,
        Some(LastBackup::Failed {
            kind: None,
            detail: GONE_DETAIL.to_owned(),
            at: at(0)
        })
    );
}

fn picked(interval: BackupInterval) -> BackupSettings {
    BackupSettings {
        folder: Some(PathBuf::from("/Volumes/Cloud/OH3")),
        interval,
    }
}

#[test]
fn other_backup_settings_are_sent_once_and_the_same_again_is_not() {
    let (mut app, thread) = app();
    let new = picked(BackupInterval::Minutes15);

    app.set_backup_settings(new.clone());
    app.set_backup_settings(new.clone());

    assert_eq!(thread.commands(), [BackupCommand::SetSettings(new.clone())]);
    assert_eq!(app.backup_settings, new);
}

#[test]
fn backup_now_sends_now() {
    let (mut app, thread) = app();

    app.backup_now();

    assert_eq!(thread.commands(), [BackupCommand::Now]);
}

#[test]
fn saving_writes_the_backup_folder_and_interval() {
    let (mut app, _thread) = app();
    app.set_backup_settings(picked(BackupInterval::Hours4));
    let mut storage = MemoryStorage::default();

    eframe::App::save(&mut app, &mut storage);

    assert_eq!(BackupSettings::load(Some(&storage)), picked(BackupInterval::Hours4));
}

thread_local! {
    /// What the hook below saw in the page's context.
    static SEEN: RefCell<Option<(BackupStatus, BackupSettings)>> = const { RefCell::new(None) };
}

#[test]
fn a_page_reads_the_backup_state_and_asks_through_its_context() {
    let (mut app, thread) = app();
    app.backup_settings = picked(BackupInterval::Hour1);
    app.page_hook = Some(|cx| {
        // Frames follow the first: ask once.
        if SEEN.with_borrow(Option::is_some) {
            return;
        }
        SEEN.set(Some((cx.backup_status.clone(), cx.backup_settings.clone())));
        cx.set_backup_settings = Some(picked(BackupInterval::Off));
        cx.backup_now = true;
    });
    thread.emit(BackupEvent::Skipped);

    // The harness draws the first frame as it is built.
    let harness = test_harness(app);

    let (status, settings) = SEEN.take().expect("the hook ran");
    assert_eq!(status.last, Some(LastBackup::Unchanged(at(0))));
    assert_eq!(settings, picked(BackupInterval::Hour1));
    assert_eq!(harness.state().backup_settings, picked(BackupInterval::Off));
    assert_eq!(
        thread.commands(),
        [
            BackupCommand::SetSettings(picked(BackupInterval::Off)),
            BackupCommand::Now
        ]
    );
}
