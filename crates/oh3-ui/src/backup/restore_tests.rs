//! The restore on the backup thread: the store handed over and back, the steps of ADR 0024 and what each failure leaves.

use super::tests::{DEADLINE, Thread, data_folder, default_folder, file, files, set, started};
use super::*;
use crate::store::{Store, StoreEvent};
use crate::test_support::name;
use oh3_core::StudioColor;
use oh3_storage::{DATABASE_FILE_NAME, Database, STAGING_DIR_NAME};
use std::path::Path;
use tempfile::TempDir;

/// A closed database file holding the one studio `studio`, as a backup the user picks: `<folder>/<file_name>`.
fn backup_holding(folder: &TempDir, file_name: &str, studio: &str) -> PathBuf {
    let made = tempfile::tempdir().unwrap();
    let db = Database::open_in(made.path()).unwrap();
    db.add_studio(&name(studio), StudioColor::Blue).unwrap();
    // The last connection closes: the file holds everything, with no side file.
    drop(db);
    let picked = folder.path().join(file_name);
    std::fs::copy(made.path().join(DATABASE_FILE_NAME), &picked).unwrap();
    picked
}

/// The names of the studios in the database file at `path`, read without changing it.
fn studios_in(path: &Path) -> Vec<String> {
    let conn = rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    conn.prepare("SELECT name FROM studios ORDER BY position")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// The app's store on the database `db` holding the studio `studio`, with its own notify signals.
fn live_store(db: Database, studio: &str) -> (Store, mpsc::Receiver<()>) {
    db.add_studio(&name(studio), StudioColor::Blue).unwrap();
    let (signal, signals) = mpsc::channel();
    let store = Store::start(db, move || {
        let _ = signal.send(());
    });
    (store, signals)
}

/// The studio names of the next `count` studio lists `store` sends; `signals` are its notify calls.
fn studio_lists(store: &Store, signals: &mpsc::Receiver<()>, count: usize) -> Vec<Vec<String>> {
    let mut lists = Vec::new();
    loop {
        for event in store.try_events() {
            if let StoreEvent::Studios(studios) = event {
                lists.push(studios.iter().map(|studio| studio.name.as_str().to_owned()).collect());
            }
        }
        if lists.len() >= count {
            return lists;
        }
        assert_eq!(signals.recv_timeout(DEADLINE), Ok(()), "notify");
    }
}

/// The thread's events up to and including the first that `last` accepts. Counts no notify calls: a store the restore
/// started calls the same notify.
fn events_until(thread: &Thread, last: fn(&BackupEvent) -> bool) -> Vec<BackupEvent> {
    let mut events = Vec::new();
    loop {
        events.extend(thread.backups.try_events());
        if events.iter().any(last) {
            return events;
        }
        assert_eq!(thread.signals.recv_timeout(DEADLINE), Ok(()), "notify");
    }
}

/// The thread's events up to the restore's answer, and the answer.
fn until_restored(thread: &Thread) -> (Vec<BackupEvent>, RestoreOutcome) {
    let mut events = events_until(thread, |event| matches!(event, BackupEvent::Restored(_)));
    let Some(BackupEvent::Restored(outcome)) = events.pop() else {
        panic!("the answer comes last: {events:?}");
    };
    (events, outcome)
}

/// The `Done` of the pre-restore backup written at `hh:mm` into `folder`.
fn pre_restore_done(folder: &Path, time: &str) -> BackupEvent {
    BackupEvent::Done {
        name: BackupName::parse(&file(time, "pre-restore")).unwrap(),
        path: folder.join(file(time, "pre-restore")),
    }
}

/// The staging folder of the data folder `tmp`.
fn staging(tmp: &TempDir) -> PathBuf {
    tmp.path().join(STAGING_DIR_NAME)
}

#[test]
fn a_restore_puts_the_backup_in_place_and_answers_with_a_store_on_it() {
    let (tmp, db) = data_folder();
    let saved = tempfile::tempdir().unwrap();
    let picked = backup_holding(&saved, &file("07:00", "manual"), "Alt");
    let (store, _store_signals) = live_store(db, "Neu");
    let thread = started(&tmp);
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
    let RestoreOutcome::Done {
        store,
        restored,
        pre_restore,
    } = outcome
    else {
        panic!("{outcome:?}");
    };
    assert_eq!(restored, file("07:00", "manual"));
    assert_eq!(pre_restore, BackupName::parse(&file("08:10", "pre-restore")).unwrap());
    assert_eq!(studio_lists(&store, &thread.signals, 1), [["Alt"]]);
    assert_eq!(files(&folder), set(&[file("08:10", "pre-restore")]));
    assert_eq!(studios_in(&folder.join(file("08:10", "pre-restore"))), ["Neu"]);
    assert_eq!(files(&staging(&tmp)), set(&[]));
}
