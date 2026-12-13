//! Window tests: the settings file is written when the window is closed, stored settings are loaded at start and kept,
//! and a damaged file does not stop the app.
//! Needs `DISPLAY` (Xvfb) and `xdotool`; run with `.claude/scripts/verify.sh --ui`.
#![cfg(target_os = "linux")]
// Test helpers: a failed expect is a test failure with its message.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{WINDOW_DEADLINE, request_close, start_app, wait_for_exit, wait_for_window};

#[test]
#[ignore = "needs an X display; run via .claude/scripts/verify.sh --ui"]
fn closing_the_window_writes_the_settings_file_in_the_data_dir() {
    assert!(
        std::env::var_os("DISPLAY").is_some(),
        "DISPLAY is not set; use verify.sh --ui"
    );
    let home = tempfile::tempdir().unwrap();
    let data = home.path().join("data");
    let mut app = start_app(home.path(), Some(&data));
    let window = wait_for_window(&mut app).expect("the window comes up");

    request_close(window);
    assert_eq!(
        wait_for_exit(&mut app),
        Some(true),
        "clean exit within {WINDOW_DEADLINE:?}"
    );
    let settings = std::fs::read_to_string(data.join("settings.ron")).expect("settings.ron exists");
    // eframe writes its string map as RON: `"key": "value"` entries.
    assert!(settings.contains(r#""language": "system""#), "{settings}");
    assert!(settings.contains(r#""theme": "system""#), "{settings}");
    // egui's memory would be a second place for the theme; only the settings and the window geometry are kept.
    assert!(!settings.contains(r#""egui":"#), "{settings}");
    assert!(settings.contains(r#""window":"#), "{settings}");
}

#[test]
#[ignore = "needs an X display; run via .claude/scripts/verify.sh --ui"]
fn a_damaged_settings_file_still_gives_a_window_and_a_clean_exit() {
    assert!(
        std::env::var_os("DISPLAY").is_some(),
        "DISPLAY is not set; use verify.sh --ui"
    );
    let home = tempfile::tempdir().unwrap();
    let data = home.path().join("data");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("settings.ron"), "{ this is not (ron").unwrap();
    let mut app = start_app(home.path(), Some(&data));
    let window = wait_for_window(&mut app).expect("the window comes up despite the damaged file");

    request_close(window);

    assert_eq!(
        wait_for_exit(&mut app),
        Some(true),
        "clean exit within {WINDOW_DEADLINE:?}"
    );
    // The app saved fresh defaults over the garbage.
    let settings = std::fs::read_to_string(data.join("settings.ron")).unwrap();
    assert!(settings.contains(r#""language": "system""#), "{settings}");
    assert!(!settings.contains("this is not"), "{settings}");
}

#[test]
#[ignore = "needs an X display; run via .claude/scripts/verify.sh --ui"]
fn stored_settings_are_loaded_at_start_and_kept_on_close() {
    assert!(
        std::env::var_os("DISPLAY").is_some(),
        "DISPLAY is not set; use verify.sh --ui"
    );
    let home = tempfile::tempdir().unwrap();
    let data = home.path().join("data");
    std::fs::create_dir_all(&data).unwrap();
    // The format eframe writes: a RON map of string entries (see the first test).
    std::fs::write(
        data.join("settings.ron"),
        "{\n    \"language\": \"en\",\n    \"theme\": \"dark\",\n}",
    )
    .unwrap();
    let mut app = start_app(home.path(), Some(&data));
    let window = wait_for_window(&mut app).expect("the window comes up");

    request_close(window);

    assert_eq!(
        wait_for_exit(&mut app),
        Some(true),
        "clean exit within {WINDOW_DEADLINE:?}"
    );
    // The app saves what it loaded; had it started from the defaults, the file would say `system`.
    let settings = std::fs::read_to_string(data.join("settings.ron")).unwrap();
    assert!(settings.contains(r#""language": "en""#), "{settings}");
    assert!(settings.contains(r#""theme": "dark""#), "{settings}");
    // The seeded file has no window geometry: its presence proves the app rewrote the file, not that it left it alone.
    assert!(settings.contains(r#""window":"#), "{settings}");
}
