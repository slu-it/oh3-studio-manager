//! The day and week grid when its height changes under it: a resized window, rows coming or going above it.

use super::*;
use crate::style::MIN_HOUR_HEIGHT;
use rstest::rstest;

/// The hour at the grid's top edge, from its scroll offset.
fn top_hour(harness: &Harness<'static, Fixture>) -> f32 {
    let state = &harness.state().state;
    state.offset() / state.hour_height()
}

#[rstest]
#[case::taller(SIZE.y + 300.0)]
#[case::lower(SIZE.y - 200.0)]
#[case::so_low_that_an_hour_is_at_its_minimum(350.0)]
fn the_hour_at_the_top_stays_there_when_the_window_height_changes(#[case] height: f32) {
    let mut harness = Fixture::new().harness("de");
    assert!((top_hour(&harness) - 9.0).abs() < 0.01, "{}", top_hour(&harness));
    let before = harness.state().state.hour_height();

    harness.set_size(egui::vec2(SIZE.x, height));
    harness.run();

    assert!((harness.state().state.hour_height() - before).abs() > 1.0, "no change");
    assert!((top_hour(&harness) - 9.0).abs() < 0.01, "{}", top_hour(&harness));
}

#[test]
fn the_hour_at_the_top_stays_there_in_every_frame_of_a_window_dragged_lower() {
    let mut harness = Fixture::new().harness("de");

    for step in 1..=10u8 {
        harness.set_size(egui::vec2(SIZE.x, SIZE.y - 20.0 * f32::from(step)));
        harness.step();
        assert!(
            (top_hour(&harness) - 9.0).abs() < 0.01,
            "step {step}: {}",
            top_hour(&harness)
        );
    }
}

#[test]
fn in_a_low_window_the_hour_labels_keep_apart() {
    let harness = Fixture::new().harness_sized("de", egui::vec2(800.0, 260.0));

    assert_eq!(harness.state().state.hour_height(), MIN_HOUR_HEIGHT);
    let (nine, ten) = (painted_one(&harness, "09:00").0, painted_one(&harness, "10:00").0);
    assert!(nine.bottom() <= ten.top(), "{nine:?} overlaps {ten:?}");
}
