//! Window test: starts the real binary on an X display and checks the startup wiring end to end.
//! Needs `DISPLAY` (Xvfb) and `xdotool`; run with `.claude/scripts/verify.sh --ui`.
#![cfg(target_os = "linux")]
// Test helpers: a failed expect is a test failure with its message.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{WINDOW_DEADLINE, start_app, wait_for_file, wait_for_window};

#[test]
#[ignore = "needs an X display; run via .claude/scripts/verify.sh --ui"]
fn window_opens_and_database_is_created_in_the_data_dir() {
    assert!(
        std::env::var_os("DISPLAY").is_some(),
        "DISPLAY is not set; use verify.sh --ui"
    );
    let home = tempfile::tempdir().unwrap();
    let mut app = start_app(home.path(), None);

    assert!(
        wait_for_window(&mut app).is_some(),
        "no window: the app exited or {WINDOW_DEADLINE:?} passed"
    );

    assert!(
        app.0.try_wait().unwrap().is_none(),
        "app exited after showing its window"
    );
    let db = home.path().join("data/oh3-studio-manager/oh3-studio-manager.sqlite3");
    assert!(wait_for_file(&db), "database not created at {}", db.display());
}

#[test]
#[ignore = "needs an X display; run via .claude/scripts/verify.sh --ui"]
fn data_dir_override_replaces_the_data_dir() {
    assert!(
        std::env::var_os("DISPLAY").is_some(),
        "DISPLAY is not set; use verify.sh --ui"
    );
    let home = tempfile::tempdir().unwrap();
    let dev_data = home.path().join("dev-data");
    let mut app = start_app(home.path(), Some(&dev_data));

    assert!(
        wait_for_window(&mut app).is_some(),
        "no window: the app exited or {WINDOW_DEADLINE:?} passed"
    );

    let db = dev_data.join(oh3_storage::DATABASE_FILE_NAME);
    assert!(wait_for_file(&db), "database not created at {}", db.display());
    let default_dir = home.path().join("data/oh3-studio-manager");
    assert!(!default_dir.exists(), "the default data dir was created as well");
}
