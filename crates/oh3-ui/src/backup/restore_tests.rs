//! The restore on the backup thread: the store handed over and back, the steps of ADR 0024 and what each failure leaves.

use super::exit_tests::never_started;
use super::tests::{DEADLINE, Thread, data_folder, default_folder, file, files, set, started};
use super::*;
use crate::store::{Store, StoreCommand, StoreEvent};
use crate::test_support::{id, name};
use oh3_core::StudioColor;
use oh3_storage::{DATABASE_FILE_NAME, Database, STAGING_DIR_NAME, StorageError};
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

/// How many studios a test adds right before it hands the store over.
const WRITES: usize = 300;

#[test]
fn writes_still_queued_at_the_handover_are_in_the_pre_restore_backup() {
    let (tmp, db) = data_folder();
    let saved = tempfile::tempdir().unwrap();
    let picked = backup_holding(&saved, &file("07:00", "manual"), "Alt");
    let (store, _store_signals) = live_store(db, "Neu");
    let thread = started(&tmp);
    thread.clock.set("08:10");
    // Many writes, so that the worker is still at them when the store is handed over: a pre-restore backup taken before
    // the store is closed would miss the last ones.
    for n in 0..WRITES {
        assert!(store.send(StoreCommand::Add(name(&format!("Late {n:03}")), StudioColor::Blue)));
    }

    thread.backups.restore(picked, store).unwrap();

    let (_, outcome) = until_restored(&thread);
    let RestoreOutcome::Done { store, .. } = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(studio_lists(&store, &thread.signals, 1), [["Alt"]]);
    let kept = studios_in(&default_folder(&tmp).join(file("08:10", "pre-restore")));
    assert_eq!(kept.len(), WRITES + 1, "every write is in it");
    assert_eq!(kept.last().map(String::as_str), Some("Late 299"));
}

/// The store's lists after `Add("Mehr")`: the one it had, then one with the new studio, so it still works.
fn still_working(store: &Store, signals: &mpsc::Receiver<()>) -> Vec<Vec<String>> {
    store.send(StoreCommand::Add(name("Mehr"), StudioColor::Blue));
    studio_lists(store, signals, 2)
}

#[test]
fn a_file_that_is_no_database_is_refused_with_the_same_store_and_no_backup() {
    let (tmp, db) = data_folder();
    let saved = tempfile::tempdir().unwrap();
    let picked = saved.path().join("notes.txt");
    std::fs::write(&picked, "no database").unwrap();
    let (store, store_signals) = live_store(db, "Neu");
    let thread = started(&tmp);

    thread.backups.restore(picked.clone(), store).unwrap();

    let (events, outcome) = until_restored(&thread);
    assert_eq!(events, vec![]);
    let RestoreOutcome::Refused { store, detail } = outcome else {
        panic!("{outcome:?}");
    };
    let refused = StorageError::NotRestorable {
        path: picked,
        reason: oh3_storage::NotRestorable::NotDatabase,
    };
    assert_eq!(detail, refused.to_string());
    assert_eq!(
        still_working(&store, &store_signals),
        [vec!["Neu"], vec!["Neu", "Mehr"]]
    );
    assert_eq!(files(&default_folder(&tmp)), set(&[]));
    assert_eq!(files(&staging(&tmp)), set(&[]));
}

#[test]
fn a_failed_pre_restore_backup_refuses_with_a_new_store_on_the_unchanged_data() {
    let (tmp, db) = data_folder();
    let saved = tempfile::tempdir().unwrap();
    let picked = backup_holding(&saved, &file("07:00", "manual"), "Alt");
    let (store, _store_signals) = live_store(db, "Neu");
    let missing = tmp.path().join("iCloud Drive");
    let settings = BackupSettings {
        folder: Some(missing.clone()),
        ..BackupSettings::default()
    };
    let mut thread = Thread::start(tmp.path(), settings);
    assert_eq!(thread.until_now(), vec![BackupEvent::Latest(None)]);

    thread.backups.restore(picked, store).unwrap();

    let (events, outcome) = until_restored(&thread);
    let failure = StorageError::BackupFolderMissing { path: missing.clone() }.to_string();
    assert_eq!(
        events,
        vec![
            BackupEvent::Running(BackupKind::PreRestore),
            BackupEvent::Failed {
                kind: Some(BackupKind::PreRestore),
                detail: failure.clone()
            }
        ]
    );
    let RestoreOutcome::Refused { store, detail } = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(detail, failure);
    // A new store: its notify is the thread's.
    assert_eq!(
        still_working(&store, &thread.signals),
        [vec!["Neu"], vec!["Neu", "Mehr"]]
    );
    assert_eq!(files(&missing), set(&[]));
    assert_eq!(files(&staging(&tmp)), set(&[]));
}

/// The studio names `db` reads.
fn studios_of(db: &Database) -> Vec<String> {
    db.studios()
        .unwrap()
        .iter()
        .map(|studio| studio.name.as_str().to_owned())
        .collect()
}

#[test]
fn a_database_another_connection_holds_is_not_swapped_and_a_new_store_reads_the_old_data() {
    let (tmp, db) = data_folder();
    let saved = tempfile::tempdir().unwrap();
    let picked = backup_holding(&saved, &file("07:00", "manual"), "Alt");
    let (store, _store_signals) = live_store(db, "Neu");
    // Another program's connection: open when the app's close, so `-wal` and `-shm` stay.
    let held = Database::open_in(tmp.path()).unwrap();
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
    let RestoreOutcome::Failed {
        store,
        detail,
        put_back,
    } = outcome
    else {
        panic!("{outcome:?}");
    };
    let in_use = StorageError::DatabaseInUse {
        path: tmp.path().join(DATABASE_FILE_NAME),
    };
    assert_eq!((detail, put_back), (in_use.to_string(), false));
    assert_eq!(studio_lists(&store, &thread.signals, 1), [["Neu"]]);
    assert_eq!(studios_of(&held), ["Neu"]);
    assert_eq!(files(&folder), set(&[file("08:10", "pre-restore")]));
    assert_eq!(files(&staging(&tmp)), set(&[]));
}

/// A file of schema version 1 without a table, as the user picks it: it passes the restore's checks, but migration 2
/// fails on its missing `planning` table.
fn version_one_without_tables(folder: &TempDir) -> PathBuf {
    let picked = folder.path().join(file("07:00", "manual"));
    let conn = rusqlite::Connection::open(&picked).unwrap();
    conn.pragma_update(None, "user_version", 1).unwrap();
    drop(conn);
    picked
}

/// The `user_version` and the table count of the file at `path`, read without changing it.
fn version_and_tables(path: &Path) -> (u32, u32) {
    let conn = rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let version = conn.pragma_query_value(None, "user_version", |row| row.get(0)).unwrap();
    let tables = conn
        .query_row("SELECT count(*) FROM sqlite_schema WHERE type = 'table'", [], |row| {
            row.get(0)
        })
        .unwrap();
    (version, tables)
}

#[test]
fn a_restored_file_that_does_not_migrate_is_replaced_by_the_pre_restore_backup() {
    let (tmp, db) = data_folder();
    let saved = tempfile::tempdir().unwrap();
    let picked = version_one_without_tables(&saved);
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
    let RestoreOutcome::Failed {
        store,
        detail,
        put_back,
    } = outcome
    else {
        panic!("{outcome:?}");
    };
    assert!(put_back);
    let migrate = format!(
        "cannot migrate database {} to schema version 2: ",
        tmp.path().join(DATABASE_FILE_NAME).display()
    );
    assert!(detail.starts_with(&migrate) && detail.contains("planning"), "{detail}");
    assert_eq!(studio_lists(&store, &thread.signals, 1), [["Neu"]]);
    // Opening the restored file wrote its pre-update backup before the migration failed.
    assert_eq!(
        files(&folder),
        set(&[file("08:10", "pre-restore"), file("08:10", "pre-update")])
    );
    assert_eq!(version_and_tables(&folder.join(file("08:10", "pre-update"))), (1, 0));
    assert_eq!(files(&staging(&tmp)), set(&[]));
}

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
    let RestoreOutcome::Lost {
        detail,
        pre_restore: named,
    } = outcome
    else {
        panic!("{outcome:?}");
    };
    assert_eq!(named, pre_restore);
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

#[test]
fn an_exit_after_a_restore_backs_up_the_restored_data() {
    let (tmp, db) = data_folder();
    let saved = tempfile::tempdir().unwrap();
    let picked = backup_holding(&saved, &file("07:00", "manual"), "Alt");
    let (store, _store_signals) = live_store(db, "Neu");
    let thread = started(&tmp);
    thread.clock.set("08:10");

    thread.backups.restore(picked, store).unwrap();
    let outcome = thread.backups.finish_with_exit(DEADLINE);

    let exit = default_folder(&tmp).join(file("08:10", "exit"));
    assert_eq!(outcome, ExitOutcome::Done(exit.clone()));
    assert_eq!(studios_in(&exit), ["Alt"]);
}

#[test]
fn after_a_restore_the_next_due_backup_writes_though_nothing_changed() {
    let (tmp, db) = data_folder();
    let saved = tempfile::tempdir().unwrap();
    let picked = backup_holding(&saved, &file("07:00", "manual"), "Alt");
    let (store, _store_signals) = live_store(db, "Neu");
    let thread = started(&tmp);
    thread.clock.set("08:10");
    thread.backups.restore(picked, store).unwrap();
    let (_, outcome) = until_restored(&thread);
    let RestoreOutcome::Done { store, .. } = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(studio_lists(&store, &thread.signals, 1), [["Alt"]]);

    thread.clock.set("09:00");
    let events = events_until(&thread, |event| {
        matches!(event, BackupEvent::Done { .. } | BackupEvent::Skipped)
    });

    let folder = default_folder(&tmp);
    assert_eq!(
        events,
        vec![
            BackupEvent::Running(BackupKind::Interval),
            BackupEvent::Done {
                name: BackupName::parse(&file("09:00", "interval")).unwrap(),
                path: folder.join(file("09:00", "interval")),
            }
        ]
    );
    assert_eq!(studios_in(&folder.join(file("09:00", "interval"))), ["Alt"]);
}

#[test]
fn a_restore_for_a_thread_that_is_gone_gives_the_store_back() {
    let (tmp, _db) = data_folder();
    let backups = never_started(&tmp);
    let (store, worker) = Store::fake();

    let Err(store) = backups.restore(PathBuf::from("picked.sqlite3"), store) else {
        panic!("a thread that never started took the store");
    };

    assert!(backups.gone());
    store.send(StoreCommand::Delete(id(1)));
    assert_eq!(worker.commands(), [StoreCommand::Delete(id(1))]);
}

#[test]
fn a_fake_hands_out_the_restore_request_and_keeps_the_commands_around_it() {
    let (backups, thread) = Backups::fake();
    let (store, worker) = Store::fake();
    let off = BackupSettings {
        interval: oh3_core::BackupInterval::Off,
        ..BackupSettings::default()
    };

    backups.send(BackupCommand::Now);
    backups.restore(PathBuf::from("picked.sqlite3"), store).unwrap();
    backups.send(BackupCommand::SetSettings(off.clone()));

    let Some((picked, handed)) = thread.take_restore() else {
        panic!("no restore request");
    };
    assert_eq!(picked, PathBuf::from("picked.sqlite3"));
    handed.send(StoreCommand::Delete(id(1)));
    assert_eq!(worker.commands(), [StoreCommand::Delete(id(1))]);
    assert!(thread.take_restore().is_none());
    assert_eq!(thread.commands(), [BackupCommand::Now, BackupCommand::SetSettings(off)]);
}

#[test]
fn a_fake_answers_a_restore_through_emit() {
    let (backups, thread) = Backups::fake();
    let (store, worker) = Store::fake();

    thread.emit(BackupEvent::Restored(RestoreOutcome::Refused {
        store,
        detail: "refused".to_owned(),
    }));

    let events = backups.try_events();
    let [BackupEvent::Restored(RestoreOutcome::Refused { store, detail })] = events.as_slice() else {
        panic!("{events:?}");
    };
    assert_eq!(detail, "refused");
    store.send(StoreCommand::Delete(id(1)));
    assert_eq!(worker.commands(), [StoreCommand::Delete(id(1))]);
}
