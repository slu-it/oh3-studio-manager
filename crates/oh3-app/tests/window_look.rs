//! Window tests of the painted window: the sidebar and the content area are painted in different colours (what
//! `App::ui` draws), and the window opens 1200 by 800. Needs `DISPLAY` (Xvfb); run with `.claude/scripts/verify.sh --ui`.
#![cfg(target_os = "linux")]
// Test helpers: a failed expect is a test failure with its message.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use std::time::Instant;

use common::{POLL, WINDOW_DEADLINE, WindowCapture, start_app, wait_for_window, window_size};

#[test]
#[ignore = "needs an X display; run via .claude/scripts/verify.sh --ui"]
fn the_sidebar_and_the_content_area_are_painted_in_different_colours_and_the_unpaid_panel_in_the_sidebars() {
    assert!(
        std::env::var_os("DISPLAY").is_some(),
        "DISPLAY is not set; use verify.sh --ui"
    );
    let home = tempfile::tempdir().unwrap();
    let data = home.path().join("data");
    let mut app = start_app(home.path(), Some(&data));
    let window = wait_for_window(&mut app).expect("the window comes up");
    let capture = WindowCapture::new(window);
    // Near the bottom corners, away from rows, text and the page's content: the sidebar at the left; the Overview's
    // panel of unpaid bookings at the right, open on the first start and 280 pt wide (`style::SIDEBAR_WIDTH`, the scale
    // factor of the Xvfb display is 1); between them the content area, sampled in its bottom and right margins
    // (`style::CONTENT_MARGIN`, 20 and 24 pt), left of the panel. The first frames may not be painted yet, so poll until
    // the colours are as expected or the deadline passes.
    let start = Instant::now();
    let mut colours = None;
    while start.elapsed() < WINDOW_DEADLINE {
        colours = capture.pixels(|w, h| vec![(20, h - 20), (w - 280 - 12, h - 10), (w - 20, h - 20)]);
        if colours.as_ref().is_some_and(|c| c[0] != c[1] && c[2] == c[0]) {
            return;
        }
        std::thread::sleep(POLL);
    }
    panic!("sidebar, content area and panel never were two colours, the panel the sidebar's: {colours:?}");
}

#[test]
#[ignore = "needs an X display; run via .claude/scripts/verify.sh --ui"]
fn the_window_opens_1200_by_800() {
    assert!(
        std::env::var_os("DISPLAY").is_some(),
        "DISPLAY is not set; use verify.sh --ui"
    );
    let home = tempfile::tempdir().unwrap();
    let data = home.path().join("data");
    let mut app = start_app(home.path(), Some(&data));
    let window = wait_for_window(&mut app).expect("the window comes up");

    // The scale factor of the Xvfb display is 1, so points are pixels. The size is set at creation, but the window
    // may be mapped a moment before the X server applies it: poll.
    let start = Instant::now();
    while window_size(window) != (1200, 800) && start.elapsed() < WINDOW_DEADLINE {
        std::thread::sleep(POLL);
    }
    assert_eq!(window_size(window), (1200, 800));
}
