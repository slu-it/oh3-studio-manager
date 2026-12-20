//! The app's end and start with the backup thread: the exit backup, no thread without a database, the stored folder and
//! the wake-up (ADR 0024).

use super::*;
use oh3_core::BackupInterval;
use oh3_ui::settings::BackupSettings;

/// How many studios the exit test adds right before the drop.
const WRITES: usize = 300;

fn files_in(folder: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn dropping_the_app_writes_the_exit_backup_after_the_last_write_and_leaves_no_side_files() {
    let tmp = tempfile::tempdir().unwrap();
    let db = oh3_storage::Database::open_in(tmp.path()).unwrap();
    let app = OH3App::new(
        Startup::Ready(db),
        Settings::default(),
        BackupSettings::default(),
        None,
        Language::German,
        || {},
    );
    assert!(app.backups.is_some(), "setup: a ready app has a backup thread");
    let mut app = app;
    // Many writes, so that the worker is still at them when the app is dropped: a backup that did not wait for it would
    // miss the last ones.
    for n in 0..WRITES {
        let studio = oh3_ui::test_support::name(&format!("Late {n:03}"));
        assert!(app.send(StoreCommand::Add(studio, oh3_core::StudioColor::Blue)));
    }

    drop(app);

    let backups = files_in(&tmp.path().join(oh3_storage::BACKUP_DIR_NAME));
    let [exit] = backups.as_slice() else {
        panic!("one exit backup expected, found {backups:?}");
    };
    assert!(exit.ends_with("_exit.sqlite3"), "{exit}");
    let exit = tmp.path().join(oh3_storage::BACKUP_DIR_NAME).join(exit);
    let studios = crate::test_support::old_database::studios_in(&exit);
    assert_eq!(studios.len(), WRITES, "every write is in it");
    assert_eq!(studios.last().map(String::as_str), Some("Late 299"));
    let beside = files_in(tmp.path());
    assert!(
        beside.contains(&oh3_storage::DATABASE_FILE_NAME.to_owned()),
        "{beside:?}"
    );
    assert!(
        beside
            .iter()
            .all(|name| !name.ends_with("-wal") && !name.ends_with("-shm")),
        "no -wal or -shm beside the database: {beside:?}"
    );
}

#[test]
fn an_app_without_a_database_starts_no_backups() {
    let app = OH3App::new(
        Startup::Failed(oh3_storage::StorageError::NoDataDir),
        Settings::default(),
        BackupSettings::default(),
        None,
        Language::German,
        || {},
    );

    assert!(app.backups.is_none());
}

#[test]
fn the_backup_thread_starts_with_the_stored_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let picked = tmp.path().join("picked");
    std::fs::create_dir(&picked).unwrap();
    let data = tmp.path().join("data");
    let db = oh3_storage::Database::open_in(&data).unwrap();
    let app = OH3App::new(
        Startup::Ready(db),
        Settings::default(),
        BackupSettings {
            folder: Some(picked.clone()),
            interval: BackupInterval::Off,
        },
        None,
        Language::German,
        || {},
    );

    drop(app);

    let in_picked = files_in(&picked);
    assert!(
        matches!(in_picked.as_slice(), [exit] if exit.ends_with("_exit.sqlite3")),
        "{in_picked:?}"
    );
    assert!(!data.join(oh3_storage::BACKUP_DIR_NAME).exists());
}

#[test]
fn the_backup_thread_wakes_the_window_through_the_notify_it_was_given() {
    let tmp = tempfile::tempdir().unwrap();
    let db = oh3_storage::Database::open_in(tmp.path()).unwrap();
    let (woken, wakes) = std::sync::mpsc::channel();
    let mut app = OH3App::new(
        Startup::Ready(db),
        Settings::default(),
        BackupSettings::default(),
        None,
        Language::German,
        move || {
            // The test may have ended.
            let _ = woken.send(std::thread::current().name().map(str::to_owned));
        },
    );

    app.backup_now();

    // The storage worker wakes the window too; only a call from the thread `oh3-backup` counts.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let mut callers = Vec::new();
    while !callers.contains(&Some("oh3-backup".to_owned())) {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        let caller = wakes
            .recv_timeout(left)
            .unwrap_or_else(|_| panic!("the backup thread never called notify; callers: {callers:?}"));
        callers.push(caller);
    }
}
