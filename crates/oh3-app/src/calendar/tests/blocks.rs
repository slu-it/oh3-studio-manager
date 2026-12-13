//! The booking blocks: where they go, how they look and what a click on one reports.

use super::grid::y_of;
use super::*;
use crate::studio_colors::{contrast_mark, fill};
use crate::style::{BLOCK_CORNER, STRIPE_WIDTH};

/// The block's button named `label`.
fn block(harness: &Harness<'static, Fixture>, label: &str) -> Rect {
    rect_of(harness, Role::Button, label)
}

fn dark(harness: &Harness<'static, Fixture>) -> bool {
    harness.ctx.global_style().visuals.dark_mode
}

#[test]
fn a_booking_is_a_button_in_its_days_column_from_its_start_to_its_end() {
    let wednesday = date(2026, 12, 16);
    let harness = Fixture::new()
        .bookings(vec![booking(1, 1, wednesday, "10:00", "12:00", "Shooting", Some(1))])
        .harness("de");
    let column = rect_of(&harness, Role::Label, "Mi 16.12.");
    let state = &harness.state().state;

    let rect = block(&harness, "Shooting, 10:00–12:00, A, Event");

    assert!((rect.left() - column.left() - 1.0).abs() < 0.5, "{rect:?} {column:?}");
    assert!((rect.right() - column.right() + 1.0).abs() < 0.5, "{rect:?} {column:?}");
    assert!(
        (rect.top() - y_of(&harness, column, state, 600.0) - 1.0).abs() < 0.5,
        "{rect:?}"
    );
    assert!(
        (rect.bottom() - y_of(&harness, column, state, 720.0) + 1.0).abs() < 0.5,
        "{rect:?}"
    );
}

#[test]
fn two_overlapping_bookings_sit_side_by_side_at_half_width() {
    let harness = Fixture::new()
        .bookings(vec![
            booking(1, 1, TODAY, "10:00", "12:00", "First", None),
            booking(2, 2, TODAY, "11:00", "13:00", "Second", None),
        ])
        .harness("de");
    let column = rect_of(&harness, Role::Label, "Mo 14.12.");

    let first = block(&harness, "First, 10:00–12:00, A");
    let second = block(&harness, "Second, 11:00–13:00, B");

    let half = column.width() / 2.0;
    assert!((first.left() - column.left() - 1.0).abs() < 0.5, "{first:?}");
    assert!((second.left() - column.left() - half - 1.0).abs() < 0.5, "{second:?}");
    assert!((first.width() - (half - 2.0)).abs() < 0.5 && (second.width() - (half - 2.0)).abs() < 0.5);
}

#[test]
fn a_bookings_fill_is_its_studios_colour_with_round_corners() {
    let harness = Fixture::new()
        .bookings(vec![
            booking(1, 1, TODAY, "10:00", "12:00", "First", None),
            booking(2, 2, TODAY, "13:00", "14:00", "Second", None),
        ])
        .harness("de");

    let blue = crate::test_support::filled(&harness, fill(StudioColor::Blue, dark(&harness)));
    let orange = crate::test_support::filled(&harness, fill(StudioColor::Orange, dark(&harness)));

    assert_eq!(
        blue,
        [(block(&harness, "First, 10:00–12:00, A"), egui::CornerRadius::same(4))]
    );
    assert_eq!(
        orange,
        [(block(&harness, "Second, 13:00–14:00, B"), egui::CornerRadius::same(4))]
    );
}

#[test]
fn a_blocks_lines_are_its_type_its_text_and_its_time_in_the_mark_colour() {
    let harness = Fixture::new()
        .bookings(vec![booking(1, 1, TODAY, "10:00", "13:00", "Shooting", Some(1))])
        .harness("de");
    let rect = block(&harness, "Shooting, 10:00–13:00, A, Event");
    let mark = contrast_mark(fill(StudioColor::Blue, dark(&harness)));

    let lines = ["Event", "Shooting", "10:00–13:00"].map(|text| painted_one(&harness, text));

    for (text, color, _) in &lines {
        assert!(rect.contains_rect(*text), "{text:?} outside {rect:?}");
        assert_eq!(*color, mark);
    }
    assert!(
        lines[0].0.bottom() <= lines[1].0.top() && lines[1].0.bottom() <= lines[2].0.top(),
        "{lines:?}"
    );
}

#[test]
fn an_untyped_untitled_block_shows_the_customer_or_nothing() {
    let mut anna = booking(1, 1, TODAY, "10:00", "13:00", "", None);
    anna.details = BookingDetails::parse(&RawDetails {
        customer_name: "Anna".to_owned(),
        ..RawDetails::default()
    })
    .unwrap();
    let harness = Fixture::new()
        .bookings(vec![anna, booking(2, 2, TODAY, "14:00", "17:00", "", Some(99))])
        .harness("en");

    painted_one(&harness, "Anna");
    // The unknown type 99 shows no type line; without a text the name says "Booking".
    block(&harness, "Booking, 14:00–17:00, B");
    assert_eq!(painted(&harness, "14:00–17:00").len(), 1);
}

#[test]
fn a_short_block_shows_only_what_fits_inside_it() {
    let harness = Fixture::new()
        .bookings(vec![booking(1, 1, TODAY, "10:00", "10:15", "Shooting", Some(1))])
        .harness("de");
    let rect = block(&harness, "Shooting, 10:00–10:15, A, Event");

    let (_, _, clip) = painted_one(&harness, "Event");

    assert!(rect.contains_rect(clip), "{clip:?} reaches out of {rect:?}");
    assert!(painted(&harness, "10:00–10:15").is_empty(), "the time does not fit");
}

#[test]
fn a_striped_type_paints_stripes_clipped_inside_the_rounded_block() {
    let harness = Fixture::new()
        .bookings(vec![booking(1, 1, TODAY, "10:00", "12:00", "Closed", Some(2))])
        .harness("de");
    let rect = block(&harness, "Closed, 10:00–12:00, A, Blockiert");
    let blue = fill(StudioColor::Blue, dark(&harness));
    let stripe = block::stripe_color(blue, contrast_mark(blue));

    let clips: Vec<Rect> = harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { stroke, .. } if stroke.color == stripe && stroke.width == STRIPE_WIDTH => {
                Some(clipped.clip_rect)
            }
            _ => None,
        })
        .collect();

    assert!(clips.len() > 3, "{clips:?}");
    let inside = block::stripe_clip(rect, BLOCK_CORNER, STRIPE_WIDTH);
    for clip in clips {
        assert!(inside.contains_rect(clip), "{clip:?} outside {inside:?}");
    }
}

#[test]
fn an_unstriped_type_paints_no_stripes() {
    let harness = Fixture::new()
        .bookings(vec![booking(1, 1, TODAY, "10:00", "12:00", "Shooting", Some(1))])
        .harness("de");

    let segments = crate::test_support::shapes(&harness)
        .into_iter()
        .filter(|shape| matches!(shape, egui::Shape::LineSegment { stroke, .. } if stroke.width == STRIPE_WIDTH))
        .count();

    assert_eq!(segments, 0);
}

#[test]
fn a_booking_of_an_unknown_studio_is_not_drawn() {
    let harness = Fixture::new()
        .bookings(vec![
            booking(1, 1, TODAY, "10:00", "12:00", "Known", None),
            booking(2, 9, TODAY, "10:00", "12:00", "Unknown", None),
        ])
        .harness("de");

    // Alone in its column: the unknown studio's booking takes no lane either.
    let column = rect_of(&harness, Role::Label, "Mo 14.12.");
    assert!((block(&harness, "Known, 10:00–12:00, A").width() - (column.width() - 2.0)).abs() < 0.5);
    assert!(harness.query_by_label_contains("Unknown").is_none());
}

#[test]
fn a_studio_shows_only_its_own_bookings() {
    let harness = Fixture::new()
        .scope(Scope::Studio(id(2)))
        .bookings(vec![
            booking(1, 1, TODAY, "10:00", "12:00", "Of A", None),
            booking(2, 2, TODAY, "10:00", "12:00", "Of B", None),
        ])
        .harness("de");

    block(&harness, "Of B, 10:00–12:00, B");
    assert!(harness.query_by_label_contains("Of A").is_none());
}

#[test]
fn the_combined_day_puts_a_booking_in_its_studios_column() {
    let harness = Fixture::new()
        .mode(CalendarMode::Day)
        .bookings(vec![
            booking(1, 1, TODAY, "10:00", "12:00", "Of A", None),
            booking(2, 2, TODAY, "10:00", "12:00", "Of B", None),
            booking(3, 2, date(2026, 12, 15), "10:00", "12:00", "Tomorrow", None),
        ])
        .harness("de");
    let column = rect_of(&harness, Role::Label, "B");

    let rect = block(&harness, "Of B, 10:00–12:00, B");

    assert!((rect.left() - column.left() - 1.0).abs() < 0.5 && (rect.right() - column.right() + 1.0).abs() < 0.5);
    assert!(harness.query_by_label_contains("Tomorrow").is_none());
}

#[test]
fn clicking_a_block_reports_open_booking() {
    let mut harness = Fixture::new()
        .bookings(vec![booking(7, 1, TODAY, "10:00", "12:00", "Shooting", None)])
        .harness("de");

    click(&mut harness, "Shooting, 10:00–12:00, A");

    assert_eq!(
        harness.state().actions,
        [CalendarAction::OpenBooking(BookingId(uuid::Uuid::from_u128(7)))]
    );
}
