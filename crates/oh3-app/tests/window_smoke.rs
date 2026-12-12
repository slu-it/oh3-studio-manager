//! Window test: starts the real binary on an X display and checks the startup wiring end to end.
//! Needs `DISPLAY` (Xvfb) and `xdotool`; run with `.claude/scripts/verify.sh --ui`.
#![cfg(target_os = "linux")]
// Test helpers: a failed expect is a test failure with its message.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const WINDOW_DEADLINE: Duration = Duration::from_secs(30);
const POLL: Duration = Duration::from_millis(100);

/// Kills the app when the test ends, also when an assertion fails.
struct App(Child);

impl Drop for App {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Starts the app with a throwaway `home`; `data_dir_override` sets `OH3_DATA_DIR`, `None` removes it.
fn start_app(home: &Path, data_dir_override: Option<&Path>) -> App {
    let mut command = Command::new(env!("CARGO_BIN_EXE_oh3-studio-manager"));
    match data_dir_override {
        Some(dir) => command.env(oh3_storage::DATA_DIR_ENV, dir),
        None => command.env_remove(oh3_storage::DATA_DIR_ENV),
    };
    let child = command
        // The sandbox advertises a Wayland socket without a compositor; winit would pick it over X11.
        .env_remove("WAYLAND_DISPLAY")
        .env("HOME", home)
        .env("XDG_DATA_HOME", home.join("data"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_CACHE_HOME", home.join("cache"))
        .env("LIBGL_ALWAYS_SOFTWARE", "1")
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("start the app binary");
    App(child)
}

/// Polls `xdotool` until a window of `pid` with the app's title exists, or the deadline passes.
fn wait_for_window(app: &mut App) -> bool {
    let pid = app.0.id().to_string();
    let start = Instant::now();
    while start.elapsed() < WINDOW_DEADLINE {
        let found = Command::new("xdotool")
            // `--all`: xdotool ORs its conditions by default, which would match any process's window.
            .args(["search", "--all", "--pid", &pid, "--name", "^OH3 Studio Manager$"])
            .output()
            .expect("xdotool is installed (setup-display.sh)");
        if found.status.success() && !found.stdout.is_empty() {
            return true;
        }
        if app.0.try_wait().expect("query the app process").is_some() {
            return false;
        }
        std::thread::sleep(POLL);
    }
    false
}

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
        wait_for_window(&mut app),
        "no window: the app exited or {WINDOW_DEADLINE:?} passed"
    );

    assert!(
        app.0.try_wait().unwrap().is_none(),
        "app exited after showing its window"
    );
    let db = home.path().join("data/oh3-studio-manager/oh3-studio-manager.sqlite3");
    assert!(db.is_file(), "database not created at {}", db.display());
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
        wait_for_window(&mut app),
        "no window: the app exited or {WINDOW_DEADLINE:?} passed"
    );

    let db = dev_data.join(oh3_storage::DATABASE_FILE_NAME);
    assert!(db.is_file(), "database not created at {}", db.display());
    let default_dir = home.path().join("data/oh3-studio-manager");
    assert!(!default_dir.exists(), "the default data dir was created as well");
}
