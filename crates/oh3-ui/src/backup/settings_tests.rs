//! The settings sent to a running thread: another folder, another interval, a picked folder that is missing.

use super::tests::{Thread, data_folder, default_folder, done, file, files, set, started};
use super::*;
use crate::test_support::name;
use oh3_core::{BackupInterval, StudioColor};
use oh3_storage::StorageError;

#[test]
fn another_folder_is_answered_with_its_newest_backup_and_keeps_the_due_time() {
    let (tmp, db) = data_folder();
    let picked = tempfile::tempdir().unwrap();
    std::fs::write(picked.path().join(file("06:00", "exit")), "").unwrap();
    let mut thread = started(&tmp);
    // A manual backup off the grid: a timer counted again from it would be due at 09:40.
    thread.clock.set("08:40");
    assert_eq!(thread.answer(BackupCommand::Now, 2).len(), 2);
    thread.clock.set("08:50");

    let latest = thread.answer(
        BackupCommand::SetSettings(BackupSettings {
            folder: Some(picked.path().to_path_buf()),
            ..BackupSettings::default()
        }),
        1,
    );
    db.add_studio(&name("A"), StudioColor::Blue).unwrap();
    let due = thread.at("09:00");

    assert_eq!(
        latest,
        vec![BackupEvent::Latest(BackupName::parse(&file("06:00", "exit")))]
    );
    assert_eq!(
        due,
        vec![
            BackupEvent::Running(BackupKind::Interval),
            done(picked.path(), &file("09:00", "interval"))
        ]
    );
    assert_eq!(
        files(picked.path()),
        set(&[file("06:00", "exit"), file("09:00", "interval")])
    );
    assert_eq!(files(&default_folder(&tmp)), set(&[file("08:40", "manual")]));
}

#[test]
fn a_shorter_interval_that_is_past_runs_at_once_and_keeps_the_folder() {
    let (tmp, _db) = data_folder();
    let mut thread = started(&tmp);
    thread.clock.set("08:20");

    let events = thread.answer(
        BackupCommand::SetSettings(BackupSettings {
            interval: BackupInterval::Minutes15,
            ..BackupSettings::default()
        }),
        2,
    );

    assert_eq!(
        events,
        vec![
            BackupEvent::Running(BackupKind::Interval),
            done(&default_folder(&tmp), &file("08:20", "interval"))
        ]
    );
}

#[test]
fn an_interval_turned_off_writes_nothing_while_hours_pass() {
    let (tmp, _db) = data_folder();
    let mut thread = started(&tmp);
    let off = BackupSettings {
        interval: BackupInterval::Off,
        ..BackupSettings::default()
    };

    assert_eq!(thread.answer(BackupCommand::SetSettings(off), 0), vec![]);
    assert_eq!(thread.at("09:00"), vec![]);
    assert_eq!(thread.at("13:00"), vec![]);

    assert_eq!(files(&default_folder(&tmp)), set(&[]));
}

#[test]
fn a_missing_picked_folder_fails_and_the_timer_keeps_running() {
    let (tmp, _db) = data_folder();
    let missing = tmp.path().join("iCloud Drive");
    let mut thread = Thread::start(
        tmp.path(),
        BackupSettings {
            folder: Some(missing.clone()),
            ..BackupSettings::default()
        },
    );
    assert_eq!(thread.until_now(), vec![BackupEvent::Latest(None)]);

    let failed = thread.at("09:00");
    std::fs::create_dir(&missing).unwrap();
    let written = thread.at("10:00");

    let detail = StorageError::BackupFolderMissing { path: missing.clone() }.to_string();
    assert!(detail.contains("iCloud Drive"), "{detail}");
    assert_eq!(
        failed,
        vec![
            BackupEvent::Running(BackupKind::Interval),
            BackupEvent::Failed {
                kind: Some(BackupKind::Interval),
                detail
            }
        ]
    );
    assert_eq!(
        written,
        vec![
            BackupEvent::Running(BackupKind::Interval),
            done(&missing, &file("10:00", "interval"))
        ]
    );
    assert_eq!(files(&missing), set(&[file("10:00", "interval")]));
}
