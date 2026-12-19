//! Helpers the window tests share: start the app on a throwaway home, find its window, close it the way a window
//! manager does.
// Each test file uses a different part.
#![allow(dead_code)]
// Test helpers: a failed expect is a test failure with its message.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{ClientMessageEvent, ConnectionExt as _, EventMask};
use x11rb::rust_connection::RustConnection;

pub(crate) const WINDOW_DEADLINE: Duration = Duration::from_secs(30);
pub(crate) const POLL: Duration = Duration::from_millis(100);

/// Kills the app when the test ends, also when an assertion fails.
pub(crate) struct App(pub(crate) Child);

impl Drop for App {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Starts the app with a throwaway `home`; `data_dir_override` sets `OH3_DATA_DIR`, `None` removes it.
pub(crate) fn start_app(home: &Path, data_dir_override: Option<&Path>) -> App {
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

/// Polls `xdotool` until a window of `pid` with the app's title exists (returns its X id), or the deadline passes or
/// the app exits (`None`).
pub(crate) fn wait_for_window(app: &mut App) -> Option<u32> {
    let pid = app.0.id().to_string();
    let start = Instant::now();
    while start.elapsed() < WINDOW_DEADLINE {
        let found = Command::new("xdotool")
            // `--all`: xdotool ORs its conditions by default, which would match any process's window.
            .args(["search", "--all", "--pid", &pid, "--name", "^OH3 Studio Manager$"])
            .output()
            .expect("xdotool is installed (setup-display.sh)");
        let first_line = String::from_utf8_lossy(&found.stdout).lines().next().map(str::to_owned);
        if let (true, Some(id)) = (found.status.success(), first_line.and_then(|l| l.trim().parse().ok())) {
            return Some(id);
        }
        if app.0.try_wait().expect("query the app process").is_some() {
            return None;
        }
        std::thread::sleep(POLL);
    }
    None
}

/// Polls until `path` is a file, or the deadline passes; whether it is. The window exists before eframe calls the
/// creator, which opens the database: a file the creator makes is not there yet when the window is found.
pub(crate) fn wait_for_file(path: &Path) -> bool {
    let start = Instant::now();
    while !path.is_file() && start.elapsed() < WINDOW_DEADLINE {
        std::thread::sleep(POLL);
    }
    path.is_file()
}

/// Asks the window to close by sending `WM_DELETE_WINDOW`, as a window manager's close button does. (`xdotool` of
/// this version has no `windowclose`, and CI runs Xvfb without a window manager.)
pub(crate) fn request_close(window: u32) {
    let (conn, _) = RustConnection::connect(None).expect("connect to the X display");
    let atom = |name: &str| conn.intern_atom(false, name.as_bytes()).unwrap().reply().unwrap().atom;
    let event = ClientMessageEvent::new(32, window, atom("WM_PROTOCOLS"), [atom("WM_DELETE_WINDOW"), 0, 0, 0, 0]);
    conn.send_event(false, window, EventMask::NO_EVENT, event)
        .unwrap()
        .check()
        .expect("the X server accepts the close request");
}

/// Waits until the app exits by itself and returns whether it succeeded; `None` when the deadline passes first.
pub(crate) fn wait_for_exit(app: &mut App) -> Option<bool> {
    let start = Instant::now();
    while start.elapsed() < WINDOW_DEADLINE {
        if let Some(status) = app.0.try_wait().expect("query the app process") {
            return Some(status.success());
        }
        std::thread::sleep(POLL);
    }
    None
}

/// The window's own pixels, read through the Composite extension: the window is redirected to an off-screen pixmap,
/// so windows of other processes lying over it (tests and mutation runs share one display) do not matter. The
/// redirection lasts as long as this value (its connection) lives; create it as soon as the window exists, so the
/// app's first frames land in the pixmap.
pub(crate) struct WindowCapture {
    conn: RustConnection,
    window: u32,
}

impl WindowCapture {
    pub(crate) fn new(window: u32) -> Self {
        use x11rb::protocol::composite::{ConnectionExt as _, Redirect};
        let (conn, _) = RustConnection::connect(None).expect("connect to the X display");
        conn.composite_redirect_window(window, Redirect::MANUAL)
            .unwrap()
            .check()
            .expect("the X server supports the Composite extension");
        Self { conn, window }
    }

    /// Reads the pixels once and returns the colour `(r, g, b)` at each of `points` (window coordinates, given as a
    /// function of the window size). `None` while the window is not mapped yet or still tiny; callers poll until
    /// `Some`. Panics on a pixel format other than 24/32-bit BGRX (little endian).
    pub(crate) fn pixels(&self, points: impl Fn(u16, u16) -> Vec<(u16, u16)>) -> Option<Vec<(u8, u8, u8)>> {
        use x11rb::protocol::composite::ConnectionExt as _;
        use x11rb::protocol::xproto::{ImageFormat, MapState};
        let conn = &self.conn;
        let attributes = conn.get_window_attributes(self.window).ok()?.reply().ok()?;
        if attributes.map_state != MapState::VIEWABLE {
            return None;
        }
        let geometry = conn.get_geometry(self.window).ok()?.reply().ok()?;
        if geometry.width < 800 || geometry.height < 500 {
            return None;
        }
        // The pixmap holds the window's contents at the size it has now; name it afresh on every read.
        let pixmap = conn.generate_id().ok()?;
        conn.composite_name_window_pixmap(self.window, pixmap)
            .ok()?
            .check()
            .ok()?;
        let image = conn
            .get_image(ImageFormat::Z_PIXMAP, pixmap, 0, 0, geometry.width, geometry.height, !0)
            .ok()
            .and_then(|cookie| cookie.reply().ok());
        let _ = conn.free_pixmap(pixmap);
        let image = image?;
        assert!(
            matches!(image.depth, 24 | 32),
            "unexpected pixel depth {}; the test reads 24/32-bit BGRX",
            image.depth
        );
        let stride = image.data.len() / usize::from(geometry.height);
        Some(
            points(geometry.width, geometry.height)
                .into_iter()
                .map(|(x, y)| {
                    let at = usize::from(y) * stride + usize::from(x) * 4;
                    (image.data[at + 2], image.data[at + 1], image.data[at])
                })
                .collect(),
        )
    }
}

/// The window's width and height in pixels.
pub(crate) fn window_size(window: u32) -> (u16, u16) {
    let (conn, _) = RustConnection::connect(None).expect("connect to the X display");
    let geometry = conn.get_geometry(window).unwrap().reply().unwrap();
    (geometry.width, geometry.height)
}
