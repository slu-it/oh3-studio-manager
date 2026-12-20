//! The exit, the drop, a thread that is gone, the fake (each also with a restore) and the real clock.

use super::tests::{
    DEADLINE, TEST_TICK, TestClock, Thread, backed_up_at_nine, data_folder, default_folder, file, files, set, started,
};
use super::*;
use crate::store::StoreCommand;
use crate::test_support::{id, name};
use oh3_core::{BackupInterval, StudioColor};
use oh3_storage::DATABASE_FILE_NAME;
use std::time::Instant;
use tempfile::TempDir;

#[test]
fn exit_writes_an_exit_backup_though_unchanged_and_closes_the_last_connection() {
    let (tmp, db) = data_folder();
    db.add_studio(&name("A"), StudioColor::Blue).unwrap();
    let thread = backed_up_at_nine(&tmp);
    let side_files = [format!("{DATABASE_FILE_NAME}-wal"), format!("{DATABASE_FILE_NAME}-shm")];
    assert!(
        side_files.iter().all(|side| files(tmp.path()).contains(side)),
        "the side files while the database is open"
    );
    // The app drops its `Store`, and with it the storage worker's connection, first.
    drop(db);
    thread.clock.set("09:05");

    let outcome = thread.backups.finish_with_exit(DEADLINE);

    let folder = default_folder(&tmp);
    assert_eq!(outcome, ExitOutcome::Done(folder.join(file("09:05", "exit"))));
    assert_eq!(files(&folder), set(&[file("09:00", "interval"), file("09:05", "exit")]));
    let data = files(tmp.path());
    assert!(side_files.iter().all(|side| !data.contains(side)), "{data:?}");
    // The notify closure, and with it the signal sender, is dropped when the thread ends.
    thread.signals.try_iter().for_each(drop);
    assert_eq!(thread.signals.try_recv(), Err(mpsc::TryRecvError::Disconnected));
}

#[test]
fn an_exit_backup_that_fails_says_why() {
    let (tmp, _db) = data_folder();
    let missing = tmp.path().join("gone");
    let mut thread = Thread::start(
        tmp.path(),
        BackupSettings {
            folder: Some(missing.clone()),
            ..BackupSettings::default()
        },
    );
    thread.until_now();

    let outcome = thread.backups.finish_with_exit(DEADLINE);

    assert_eq!(
        outcome,
        ExitOutcome::Failed(StorageError::BackupFolderMissing { path: missing }.to_string())
    );
}

#[test]
fn exit_gives_up_after_the_timeout_while_a_backup_hangs() {
    let (tmp, _db) = data_folder();
    let (gate, gated) = mpsc::channel::<()>();
    let mut thread = Thread::start_with_write(
        tmp.path(),
        BackupSettings::default(),
        Box::new(move |source, target, kind, now| {
            // Hangs: the test never lets it go. At most for the deadline, so that a handle which waits for the thread
            // after all fails this test (or another one that waits for an event) instead of hanging the run.
            let _ = gated.recv_timeout(DEADLINE);
            source.write(target, kind, now)
        }),
    );
    thread.until_now();
    thread.backups.send(BackupCommand::Now);
    assert_eq!(thread.signals.recv_timeout(DEADLINE), Ok(()), "notify of Running");
    let timeout = Duration::from_millis(50);
    let started = Instant::now();

    let outcome = thread.backups.finish_with_exit(timeout);

    assert_eq!(outcome, ExitOutcome::TimedOut);
    assert!(
        started.elapsed() < timeout + Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
    // Never let go: the thread hangs until the deadline or the end of the process.
    std::mem::forget(gate);
}

#[test]
fn dropping_without_exit_ends_the_thread_and_writes_no_exit_backup() {
    let (tmp, _db) = data_folder();
    let thread = started(&tmp);

    drop(thread.backups);

    // The notify closure, and with it the signal sender, is dropped when the thread ends.
    thread.signals.try_iter().for_each(drop);
    assert_eq!(thread.signals.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    assert_eq!(files(&default_folder(&tmp)), set(&[]));
}

/// Polls until the thread's end shows (a panicked thread drops its channel ends a moment after the panic), within the
/// deadline.
fn gone_within_deadline(backups: &Backups) -> bool {
    let deadline = Instant::now() + DEADLINE;
    while Instant::now() < deadline {
        backups.try_events();
        if backups.gone() {
            return true;
        }
        std::thread::yield_now();
    }
    false
}

#[test]
fn a_thread_that_panicked_is_gone_and_so_is_its_exit() {
    let (tmp, _db) = data_folder();
    let thread = Thread::start_with_write(
        tmp.path(),
        BackupSettings::default(),
        Box::new(|_, _, _, _| panic!("the write panics")),
    );
    assert!(!thread.backups.gone());

    thread.backups.send(BackupCommand::Now);

    assert!(gone_within_deadline(&thread.backups));
    assert_eq!(thread.backups.finish_with_exit(DEADLINE), ExitOutcome::Gone);
}

#[test]
fn an_exit_backup_that_panics_is_gone() {
    let (tmp, _db) = data_folder();
    let mut thread = Thread::start_with_write(
        tmp.path(),
        BackupSettings::default(),
        Box::new(|_, _, _, _| panic!("the write panics")),
    );
    thread.until_now();

    assert_eq!(thread.backups.finish_with_exit(DEADLINE), ExitOutcome::Gone);
}

/// A thread whose spawn failed.
fn never_started(tmp: &TempDir) -> Backups {
    let (_, clock) = TestClock::at("08:00");
    let setup = worker::Setup {
        data_dir: tmp.path().to_path_buf(),
        settings: BackupSettings::default(),
        clock,
        tick: TEST_TICK,
        write: Box::new(BackupSource::write),
    };
    Backups::launch(setup, || {}, |_| Err(io::Error::other("no threads left")))
}

#[test]
fn a_thread_that_cannot_start_is_a_failure_and_gone() {
    let (tmp, _db) = data_folder();
    let backups = never_started(&tmp);

    assert_eq!(
        backups.try_events(),
        vec![BackupEvent::Failed {
            kind: None,
            detail: "no threads left".to_owned()
        }]
    );
    assert!(backups.gone());
}

#[test]
fn a_command_for_a_thread_that_never_started_makes_it_gone() {
    let (tmp, _db) = data_folder();
    let backups = never_started(&tmp);

    backups.send(BackupCommand::Now);

    assert!(backups.gone());
}

#[test]
fn the_exit_of_a_thread_that_never_started_is_gone() {
    let (tmp, _db) = data_folder();

    assert_eq!(never_started(&tmp).finish_with_exit(DEADLINE), ExitOutcome::Gone);
}

#[test]
fn the_thread_is_named_oh3_backup() {
    let (tmp, _db) = data_folder();
    let (thread_name, thread_names) = mpsc::channel();

    let _backups = Backups::start(tmp.path().to_path_buf(), BackupSettings::default(), move || {
        let _ = thread_name.send(std::thread::current().name().map(str::to_owned));
    });

    assert_eq!(thread_names.recv_timeout(DEADLINE), Ok(Some("oh3-backup".to_owned())));
}

#[test]
fn the_real_clock_is_now_in_berlin() {
    let before = Timestamp::now();

    let now = berlin_now();

    assert_eq!(now.time_zone(), oh3_core::berlin());
    assert!(
        before <= now.timestamp() && now.timestamp() <= Timestamp::now(),
        "{now}"
    );
}

#[test]
fn fake_events_arrive_via_try_events() {
    let (backups, thread) = Backups::fake();
    let failed = || BackupEvent::Failed {
        kind: Some(BackupKind::Manual),
        detail: "x".to_owned(),
    };

    thread.emit(BackupEvent::Skipped);
    thread.emit(failed());

    assert_eq!(backups.try_events(), vec![BackupEvent::Skipped, failed()]);
    assert_eq!(backups.try_events(), vec![]);
}

#[test]
fn fake_sees_the_commands_sent() {
    let (backups, thread) = Backups::fake();
    let settings = BackupSettings {
        interval: BackupInterval::Off,
        ..BackupSettings::default()
    };

    backups.send(BackupCommand::Now);
    backups.send(BackupCommand::SetSettings(settings.clone()));

    assert_eq!(
        thread.commands(),
        vec![BackupCommand::Now, BackupCommand::SetSettings(settings)]
    );
    assert_eq!(thread.commands(), vec![]);
}

#[test]
fn a_fake_answers_the_exit_at_once_as_written() {
    let (backups, _thread) = Backups::fake();
    let started = Instant::now();

    let outcome = backups.finish_with_exit(DEADLINE);

    assert_eq!(outcome, ExitOutcome::Done(PathBuf::from(FakeBackupThread::EXIT_FILE)));
    assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
}

#[test]
fn the_exit_of_a_fake_whose_thread_was_dropped_is_gone() {
    let (backups, thread) = Backups::fake();
    drop(thread);

    assert_eq!(backups.finish_with_exit(DEADLINE), ExitOutcome::Gone);
}

#[test]
fn a_fake_is_gone_when_its_thread_is_dropped() {
    let (backups, thread) = Backups::fake();
    backups.try_events();
    assert!(!backups.gone());

    drop(thread);

    backups.try_events();
    assert!(backups.gone());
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
        reopened: false,
    }));

    let events = backups.try_events();
    let [BackupEvent::Restored(RestoreOutcome::Refused { store, detail, .. })] = events.as_slice() else {
        panic!("{events:?}");
    };
    assert_eq!(detail, "refused");
    store.send(StoreCommand::Delete(id(1)));
    assert_eq!(worker.commands(), [StoreCommand::Delete(id(1))]);
}
