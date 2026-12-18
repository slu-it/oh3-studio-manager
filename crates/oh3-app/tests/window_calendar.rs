//! Window test of the calendar: an entry today from 10:00 to 12:00 is painted in its studio's colour on the Overview,
//! in both themes. Needs `DISPLAY` (Xvfb) and `xdotool`; run with `.claude/scripts/verify.sh --ui`.
#![cfg(target_os = "linux")]
// Test helpers: a failed expect is a test failure with its message.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use std::time::Instant;

use common::{POLL, WINDOW_DEADLINE, WindowCapture, start_app, wait_for_window};
use jiff::Timestamp;
use oh3_core::{EntryDetails, NewEntry, Quarter, StudioColor, StudioName, TimeRange, at, local};
use oh3_storage::Database;

/// An x in the single studio column of the combined Day view at 1200 × 800, right of the block's text: the content area
/// ends at 1200 − 280 (the panel of unpaid bookings, open on the first start) − 24 (the page's margin) = 896.
const COLUMN_X: u16 = 800;

/// Pixels of a two-hour block at the default zoom: 14 hours fill a body about 390 pt tall (window 800 less the page's
/// margins, title, toolbar and header row; beside the open panel of unpaid bookings the toolbar takes three rows,
/// `docs/features/calendar.md`), so about 56 (measured 56 in both themes); the bounds leave room for the now line and
/// rounding.
const BLOCK_PIXELS: std::ops::RangeInclusive<usize> = 40..=80;

#[rstest::rstest]
// Green's fill per theme, as `studio_colors::fill` has it.
#[case::dark("dark", (0x30, 0xD1, 0x58))]
#[case::light("light", (0x34, 0xC7, 0x59))]
#[ignore = "needs an X display; run via .claude/scripts/verify.sh --ui"]
fn an_entry_today_is_painted_in_its_studios_colour_on_the_overview(#[case] theme: &str, #[case] green: (u8, u8, u8)) {
    assert!(
        std::env::var_os("DISPLAY").is_some(),
        "DISPLAY is not set; use verify.sh --ui"
    );
    let home = tempfile::tempdir().unwrap();
    let data = home.path().join("data");
    std::fs::create_dir_all(&data).unwrap();
    let db = Database::open_in(&data).unwrap();
    let studio = db
        .add_studio(&StudioName::parse("A").unwrap(), StudioColor::Green)
        .unwrap();
    // Today on the Berlin wall clock, as the app reads it.
    let today = local(Timestamp::now()).0;
    let quarter = |hour| Quarter::from_hm(hour, 0).unwrap();
    db.add_entry(
        &NewEntry {
            studio: studio.id,
            kind: None,
            time: TimeRange::new(at(today, quarter(10)), at(today, quarter(12))).unwrap(),
            link: oh3_core::EntryLink::Standalone(None),
            details: EntryDetails::default(),
        },
        today,
    )
    .unwrap();
    drop(db);
    // The Day view: the one studio's column spans the content area left of the panel. The format eframe writes
    // (`window_settings.rs`).
    std::fs::write(
        data.join("settings.ron"),
        format!("{{\n    \"theme\": \"{theme}\",\n    \"overview_mode\": \"day\",\n}}"),
    )
    .unwrap();
    let mut app = start_app(home.path(), Some(&data));
    let window = wait_for_window(&mut app).expect("the window comes up");
    let capture = WindowCapture::new(window);

    // The entries arrive from the storage worker a few frames after the window: poll.
    let start = Instant::now();
    let mut found = 0;
    while start.elapsed() < WINDOW_DEADLINE {
        if let Some(column) = capture.pixels(|_, height| (0..height).map(|y| (COLUMN_X, y)).collect()) {
            found = column.iter().filter(|&&pixel| close(pixel, green)).count();
            if BLOCK_PIXELS.contains(&found) {
                return;
            }
        }
        std::thread::sleep(POLL);
    }
    panic!("{found} pixels of the studio's colour in the column, not {BLOCK_PIXELS:?}");
}

/// Whether two colours differ by at most 2 per channel (the renderer's rounding).
fn close(a: (u8, u8, u8), b: (u8, u8, u8)) -> bool {
    a.0.abs_diff(b.0) <= 2 && a.1.abs_diff(b.1) <= 2 && a.2.abs_diff(b.2) <= 2
}
