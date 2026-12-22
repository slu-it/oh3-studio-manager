//! Window tests: the database of an older schema is backed up before it is migrated, and closing the window writes the
//! exit backup and leaves no side files. The only tests that reach the eframe creator, where the database is opened.
//! Needs `DISPLAY` (Xvfb) and `xdotool`; run with `.claude/scripts/verify.sh --ui`.
#![cfg(target_os = "linux")]
// Test helpers: a failed expect is a test failure with its message.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;
#[path = "common/old_database.rs"]
mod old_database;

use common::{WINDOW_DEADLINE, request_close, start_app, wait_for_exit, wait_for_window};

/// The names in `folder`, sorted; none while it does not exist.
fn names_in(folder: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// Waits until a file in `folder` is named `…<suffix>` (a backup is first written under a temporary name), or the
/// deadline passes; returns the names then.
fn wait_for_name(folder: &std::path::Path, suffix: &str) -> Vec<String> {
    let started = std::time::Instant::now();
    while !names_in(folder).iter().any(|name| name.ends_with(suffix)) && started.elapsed() < WINDOW_DEADLINE {
        std::thread::sleep(common::POLL);
    }
    names_in(folder)
}

#[test]
#[ignore = "needs an X display; run via .claude/scripts/verify.sh --ui"]
fn an_older_database_is_backed_up_at_start_and_the_exit_backup_follows_on_close() {
    assert!(
        std::env::var_os("DISPLAY").is_some(),
        "DISPLAY is not set; use verify.sh --ui"
    );
    let home = tempfile::tempdir().unwrap();
    let data = home.path().join("data");
    let file = old_database::make_version_one(&data);
    assert_eq!(old_database::version_of(&file), 1, "setup");
    let backups = data.join("backups");

    let mut app = start_app(home.path(), Some(&data));
    let window = wait_for_window(&mut app).expect("the window comes up");

    // The window exists before eframe calls the creator, which opens the file with the backup: wait for it.
    let at_start = wait_for_name(&backups, "_pre-update.sqlite3");
    assert!(
        matches!(at_start.as_slice(), [only] if only.ends_with("_pre-update.sqlite3")),
        "{at_start:?}"
    );
    assert_eq!(old_database::studios_in(&backups.join(&at_start[0])), ["Alt"]);
    assert_eq!(
        old_database::version_of(&backups.join(&at_start[0])),
        1,
        "the backup is the old file"
    );

    request_close(window);

    assert_eq!(
        wait_for_exit(&mut app),
        Some(true),
        "clean exit within {WINDOW_DEADLINE:?}"
    );
    let after = wait_for_name(&backups, "_exit.sqlite3");
    let exits = after.iter().filter(|name| name.ends_with("_exit.sqlite3")).count();
    assert_eq!((after.len(), exits), (2, 1), "{after:?}");
    let exit = after.iter().find(|name| name.ends_with("_exit.sqlite3")).unwrap();
    assert_eq!(old_database::studios_in(&backups.join(exit)), ["Alt"]);
    let beside = names_in(&data);
    assert!(
        beside
            .iter()
            .all(|name| !name.ends_with("-wal") && !name.ends_with("-shm")),
        "side files beside the database: {beside:?}"
    );
    assert_eq!(old_database::version_of(&file), 4, "migrated");
}

#[test]
#[ignore = "needs an X display; run via .claude/scripts/verify.sh --ui"]
fn the_stored_backup_folder_is_used_for_the_backup_before_the_update_and_for_the_exit() {
    assert!(
        std::env::var_os("DISPLAY").is_some(),
        "DISPLAY is not set; use verify.sh --ui"
    );
    let home = tempfile::tempdir().unwrap();
    let data = home.path().join("data");
    old_database::make_version_one(&data);
    let picked = home.path().join("picked");
    std::fs::create_dir(&picked).unwrap();
    // The format eframe writes: a RON map of string entries (see `window_settings.rs`).
    std::fs::write(
        data.join("settings.ron"),
        format!(
            "{{\n    \"backup_folder\": \"{}\",\n    \"backup_interval\": \"off\",\n}}",
            picked.display()
        ),
    )
    .unwrap();

    let mut app = start_app(home.path(), Some(&data));
    let window = wait_for_window(&mut app).expect("the window comes up");
    let at_start = wait_for_name(&picked, "_pre-update.sqlite3");
    assert!(
        matches!(at_start.as_slice(), [only] if only.ends_with("_pre-update.sqlite3")),
        "{at_start:?}"
    );

    request_close(window);

    assert_eq!(
        wait_for_exit(&mut app),
        Some(true),
        "clean exit within {WINDOW_DEADLINE:?}"
    );
    let after = wait_for_name(&picked, "_exit.sqlite3");
    assert!(
        matches!(after.as_slice(), [_, exit] | [exit, _] if exit.ends_with("_exit.sqlite3")),
        "{after:?}"
    );
    assert!(!data.join("backups").exists(), "the default folder was not needed");
}
