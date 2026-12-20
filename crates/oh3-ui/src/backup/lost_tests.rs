//! A restore that ends without a store: the old database does not open again after a failed step.

use super::restore_tests::{
    backup_holding, live_store, pre_restore_done, staging, studios_in, until_restored, version_one_without_tables,
};
use super::tests::{Thread, data_folder, default_folder, file, files, set};
use super::*;
use oh3_storage::{DATABASE_FILE_NAME, StorageError};
use std::path::Path;

#[test]
fn a_pre_restore_backup_that_cannot_be_put_back_loses_the_store_and_names_the_backup() {
    let (tmp, db) = data_folder();
    let saved = tempfile::tempdir().unwrap();
    let picked = version_one_without_tables(&saved);
    let (store, _store_signals) = live_store(db, "Neu");
    // A `-wal` lands beside each backup (a sync client, say), so putting the pre-restore backup back is refused.
    let mut thread = Thread::start_with_write(
        tmp.path(),
        BackupSettings::default(),
        Box::new(|source, target, kind, now| {
            let written = source.write(target, kind, now)?;
            std::fs::write(format!("{}-wal", written.path.display()), "").unwrap();
            Ok(written)
        }),
    );
    assert_eq!(thread.until_now(), vec![BackupEvent::Latest(None)]);
    thread.clock.set("08:10");

    thread.backups.restore(picked, store).unwrap();

    let (events, outcome) = until_restored(&thread);
    let folder = default_folder(&tmp);
    let pre_restore = folder.join(file("08:10", "pre-restore"));
    assert_eq!(
        events,
        vec![
            BackupEvent::Running(BackupKind::PreRestore),
            pre_restore_done(&folder, "08:10")
        ]
    );
    let RestoreOutcome::Lost { detail, old_data } = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(old_data, pre_restore);
    let in_use = StorageError::NotRestorable {
        path: pre_restore.clone(),
        reason: oh3_storage::NotRestorable::InUse,
    };
    let migrate = format!(
        "cannot migrate database {} to schema version 2: ",
        tmp.path().join(DATABASE_FILE_NAME).display()
    );
    assert!(detail.starts_with(&migrate), "{detail}");
    assert!(
        detail.ends_with(&format!("; the old data did not open again: {in_use}")),
        "{detail}"
    );
    assert_eq!(studios_in(&pre_restore), ["Neu"]);
    assert_eq!(
        files(&folder),
        set(&[
            file("08:10", "pre-restore"),
            format!("{}-wal", file("08:10", "pre-restore")),
            file("08:10", "pre-update")
        ])
    );
    assert_eq!(files(&staging(&tmp)), set(&[]));
}

/// Puts a folder where the database file `database` was, so it cannot be opened again (the open connections keep the
/// file they have).
fn in_the_way(database: &Path) {
    std::fs::remove_file(database).unwrap();
    std::fs::create_dir(database).unwrap();
}

#[test]
fn a_failed_pre_restore_backup_and_a_database_that_does_not_open_again_name_the_database_file() {
    let (tmp, db) = data_folder();
    let saved = tempfile::tempdir().unwrap();
    let picked = backup_holding(&saved, &file("07:00", "manual"), "Alt");
    let (store, _store_signals) = live_store(db, "Neu");
    let database = tmp.path().join(DATABASE_FILE_NAME);
    let broken = database.clone();
    // The pre-restore backup fails, and the database's name is a folder now. Measured: bytes written over the file are
    // not enough, it still opened.
    let mut thread = Thread::start_with_write(
        tmp.path(),
        BackupSettings::default(),
        Box::new(move |_, _, _, _| {
            in_the_way(&broken);
            Err(StorageError::BackupFolderMissing {
                path: PathBuf::from("/gone"),
            })
        }),
    );
    assert_eq!(thread.until_now(), vec![BackupEvent::Latest(None)]);

    thread.backups.restore(picked, store).unwrap();

    let (_, outcome) = until_restored(&thread);
    let RestoreOutcome::Lost { detail, old_data } = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(old_data, database);
    let failure = StorageError::BackupFolderMissing {
        path: PathBuf::from("/gone"),
    };
    assert!(
        detail.starts_with(&format!("{failure}; the old data did not open again: ")),
        "{detail}"
    );
}

#[test]
fn a_failed_swap_and_a_database_that_does_not_open_again_name_the_pre_restore_backup() {
    let (tmp, db) = data_folder();
    let saved = tempfile::tempdir().unwrap();
    let picked = backup_holding(&saved, &file("07:00", "manual"), "Alt");
    let (store, _store_signals) = live_store(db, "Neu");
    let database = tmp.path().join(DATABASE_FILE_NAME);
    let broken = database.clone();
    // The pre-restore backup is written, then the database's name becomes a folder: the side files of the removed file
    // stay beside it, so the swap is refused, and the open fails.
    let mut thread = Thread::start_with_write(
        tmp.path(),
        BackupSettings::default(),
        Box::new(move |source, target, kind, now| {
            let written = source.write(target, kind, now)?;
            in_the_way(&broken);
            Ok(written)
        }),
    );
    assert_eq!(thread.until_now(), vec![BackupEvent::Latest(None)]);
    thread.clock.set("08:10");

    thread.backups.restore(picked, store).unwrap();

    let (events, outcome) = until_restored(&thread);
    let folder = default_folder(&tmp);
    assert_eq!(
        events,
        vec![
            BackupEvent::Running(BackupKind::PreRestore),
            pre_restore_done(&folder, "08:10")
        ]
    );
    let RestoreOutcome::Lost { detail, old_data } = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(old_data, folder.join(file("08:10", "pre-restore")));
    assert_eq!(studios_in(&old_data), ["Neu"]);
    let in_use = StorageError::DatabaseInUse { path: database };
    assert!(
        detail.starts_with(&format!("{in_use}; the old data did not open again: ")),
        "{detail}"
    );
    assert_eq!(files(&staging(&tmp)), set(&[]));
}
