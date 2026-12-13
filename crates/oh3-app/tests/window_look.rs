//! Window test: the painted window shows the sidebar and the content area in different colours (what `App::ui`
//! draws). Needs `DISPLAY` (Xvfb); run with `.claude/scripts/verify.sh --ui`.
#![cfg(target_os = "linux")]
// Test helpers: a failed expect is a test failure with its message.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use std::time::Instant;

use common::{POLL, WINDOW_DEADLINE, start_app, try_pixels, wait_for_window};

#[test]
#[ignore = "needs an X display; run via .claude/scripts/verify.sh --ui"]
fn the_sidebar_and_the_content_area_are_painted_in_different_colours() {
    assert!(
        std::env::var_os("DISPLAY").is_some(),
        "DISPLAY is not set; use verify.sh --ui"
    );
    let home = tempfile::tempdir().unwrap();
    let data = home.path().join("data");
    let mut app = start_app(home.path(), Some(&data));
    let window = wait_for_window(&mut app).expect("the window comes up");
    // Near the bottom corners, away from rows, text and the page's content. The first frames may not be painted
    // yet, so poll until the two differ or the deadline passes.
    let start = Instant::now();
    let mut colours = None;
    while start.elapsed() < WINDOW_DEADLINE {
        colours = try_pixels(window, |w, h| vec![(20, h - 20), (w - 20, h - 20)]);
        if colours.as_ref().is_some_and(|c| c[0] != c[1]) {
            return;
        }
        std::thread::sleep(POLL);
    }
    panic!("sidebar and content area never differed in colour: {colours:?}");
}
