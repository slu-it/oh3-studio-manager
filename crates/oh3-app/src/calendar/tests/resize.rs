//! The day and week grid when its height changes under it: a resized window, rows coming or going above it.

use super::*;
use oh3_ui::style::MIN_HOUR_HEIGHT;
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

/// Scrolls the grid to its end, 24:00.
fn scroll_to_end(harness: &mut Harness<'static, Fixture>) {
    let header = rect_of(harness, Role::Label, "Mo 14.12.");
    wheel(harness, header.center() + egui::vec2(0.0, 60.0), 5000.0);
    harness.run();
}

#[test]
fn the_hour_at_the_top_stays_there_in_a_window_dragged_taller_at_the_end_of_the_day() {
    let mut harness = Fixture::new().harness("de");
    scroll_to_end(&mut harness);
    let before = top_hour(&harness);
    assert!(before > 9.5, "not scrolled: {before}");

    // The hours grow with the window, so the top hour's new offset lies past the last frame's end: each frame lags by
    // one, and only where it settles counts.
    for step in 1..=10u8 {
        harness.set_size(egui::vec2(SIZE.x, SIZE.y + 20.0 * f32::from(step)));
        harness.step();
    }
    harness.run();

    assert!(
        (top_hour(&harness) - before).abs() < 0.02,
        "{before} → {}",
        top_hour(&harness)
    );
}

#[test]
fn a_low_window_that_grows_at_the_end_of_the_day_shows_no_strip_below_it() {
    let mut harness = Fixture::new().harness_sized("de", egui::vec2(SIZE.x, 260.0));
    scroll_to_end(&mut harness);
    let before = harness.state().state.offset();

    harness.set_size(egui::vec2(SIZE.x, 290.0));
    harness.step();

    assert_eq!(harness.state().state.hour_height(), MIN_HOUR_HEIGHT);
    let moved = before - harness.state().state.offset();
    assert!((moved - 30.0).abs() < 0.5, "moved by {moved}");
}

#[test]
fn a_pinch_right_after_a_resize_keeps_the_hour_under_the_pointer() {
    let mut harness = Fixture::new().harness("de");
    let header = rect_of(&harness, Role::Label, "Mo 14.12.");
    let at = header.center() + egui::vec2(0.0, 250.0);
    harness.hover_at(at);
    harness.run();
    let hour_at_pointer = |harness: &Harness<'static, Fixture>| {
        let state = &harness.state().state;
        (state.offset() + at.y - header.bottom() - oh3_ui::style::DAY_EDGE) / state.hour_height()
    };

    harness.set_size(egui::vec2(SIZE.x, SIZE.y + 60.0));
    harness.step();
    let before = hour_at_pointer(&harness);
    harness.event(egui::Event::Zoom(1.25));
    harness.run();

    let after = hour_at_pointer(&harness);
    assert!((after - before).abs() < 0.05, "{before} → {after}");
}

#[test]
fn in_a_low_window_the_zoom_starts_from_the_hours_that_show() {
    let mut harness = Fixture::new().harness_sized("de", egui::vec2(SIZE.x, 290.0));
    assert_eq!(harness.state().state.hour_height(), MIN_HOUR_HEIGHT);

    click(&mut harness, "Verkleinern");
    assert_eq!(harness.state().state.span(), HourSpan::default(), "zoomed out unseen");

    click(&mut harness, "Vergrößern");
    let height = harness.state().state.hour_height();
    assert!(height > MIN_HOUR_HEIGHT + 2.0, "{height}");
}

#[test]
fn zooming_out_stops_where_an_hour_is_at_its_lowest() {
    let mut harness = Fixture::new().harness_sized("de", egui::vec2(SIZE.x, 440.0));
    assert!(harness.state().state.hour_height() > MIN_HOUR_HEIGHT);

    for _ in 0..4 {
        click(&mut harness, "Verkleinern");
    }

    let state = &harness.state().state;
    // The height before `Geometry` raises it to the lowest: only there does a zoom that went too far show.
    let hours = state.last_body_height - 2.0 * oh3_ui::style::DAY_EDGE;
    let height = state.span().hour_height(hours);
    assert!((height - MIN_HOUR_HEIGHT).abs() < 0.01, "{height}");
}

#[test]
fn a_zoom_before_the_first_frame_starts_from_the_stored_hours() {
    let mut state = State::new(CalendarMode::Week, HourSpan::default(), MonthWeeks::default(), TODAY);

    state.zoom(HourSpan::zoom_in);

    assert_eq!(state.span(), HourSpan::default().zoom_in());
}
