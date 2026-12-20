//! Window test: the real app on a data folder with a studio writes the studio's public calendar files into
//! `website/` (ADR 0026). The only test that reaches the eframe creator's wiring of the website thread.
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

/// Waits until `folder` holds a `studio-….html` and a `studio-….json`, or the deadline passes; returns the names then.
fn wait_for_calendars(folder: &std::path::Path) -> Vec<String> {
    let started = std::time::Instant::now();
    let done = |names: &[String]| {
        let has = |suffix: &str| {
            names
                .iter()
                .any(|name| name.starts_with("studio-") && name.ends_with(suffix))
        };
        has(".html") && has(".json")
    };
    while !done(&names_in(folder)) && started.elapsed() < WINDOW_DEADLINE {
        std::thread::sleep(common::POLL);
    }
    names_in(folder)
}

#[test]
#[ignore = "needs an X display; run via .claude/scripts/verify.sh --ui"]
fn the_app_writes_the_calendar_files_of_a_studio_at_start() {
    assert!(
        std::env::var_os("DISPLAY").is_some(),
        "DISPLAY is not set; use verify.sh --ui"
    );
    let home = tempfile::tempdir().unwrap();
    let data = home.path().join("data");
    // The studio "Alt" is in it; the app migrates the file at start.
    old_database::make_version_one(&data);
    let website = data.join("website");

    let mut app = start_app(home.path(), Some(&data));
    let window = wait_for_window(&mut app).expect("the window comes up");

    // The window exists before eframe calls the creator, which starts the thread; the files follow its first read.
    let names = wait_for_calendars(&website);
    let count = |suffix: &str| {
        names
            .iter()
            .filter(|name| name.starts_with("studio-") && name.ends_with(suffix))
            .count()
    };
    assert_eq!((count(".html"), count(".json")), (1, 1), "{names:?}");

    request_close(window);
    assert_eq!(
        wait_for_exit(&mut app),
        Some(true),
        "clean exit within {WINDOW_DEADLINE:?}"
    );
}
