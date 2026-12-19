//! The staffing marks' bars against the text of the blocks (ADR 0018): the inset, the lines that drop out and the clipping.

use super::staffing::{event, on_the_bookings_page, overlapping, staffed};
use super::*;
use oh3_ui::test_support::shapes;
use rstest::rstest;

/// The painted text exactly `text` inside `block`.
fn text_in(harness: &Harness<'static, Fixture>, block: Rect, text: &str) -> Rect {
    let found: Vec<Rect> = shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => {
                Some(shape.galley.rect.translate(shape.pos.to_vec2()))
            }
            _ => None,
        })
        .filter(|rect| block.contains_rect(*rect))
        .collect();
    assert_eq!(found.len(), 1, "{text:?} in {block:?}: {found:?}");
    found[0]
}

#[test]
fn a_top_bar_moves_the_first_line_below_it() {
    // Shooting starts in Pause's break: a top bar, no side bars.
    let entries = vec![
        event(1, 1, TODAY, "10:00", "12:00", "Shooting"),
        event(3, 2, TODAY, "09:00", "10:00", "Pause"),
    ];
    let harness = staffed(entries).harness("de");
    let block = rect_of(
        &harness,
        Role::Button,
        "Shooting, 10:00–12:00, A, Event, Personalkonflikt",
    );

    let first = text_in(&harness, block, "Event");

    // The bar's 6 pt, then the padding.
    assert_eq!((first.top() - block.top(), first.left() - block.left()), (8.0, 4.0));
}

const LONG: &str = "Ein sehr, sehr langer Titel, der nirgends hinpasst und abgeschnitten wird";

#[test]
fn side_bars_keep_the_text_6_pt_further_from_both_sides() {
    let mut entries = overlapping(TODAY);
    entries[0].details = oh3_core::EntryDetails::parse(&oh3_core::RawDetails {
        title: LONG.to_owned(),
        ..oh3_core::RawDetails::default()
    })
    .unwrap();
    let harness = staffed(entries).harness("de");
    let block = rect_of(
        &harness,
        Role::Button,
        &format!("{LONG}, 10:00–12:00, A, Event, Personalkonflikt"),
    );

    let (kind, title) = (text_in(&harness, block, "Event"), text_in(&harness, block, LONG));

    // 6 pt of bar, then the padding; the cut title ends as far from the right side.
    assert_eq!(kind.left() - block.left(), 10.0);
    assert!(
        (block.right() - title.right() - 10.0).abs() < 1.0,
        "{title:?} in {block:?}"
    );
}

#[test]
fn the_status_icon_keeps_6_pt_from_the_right_side_bar() {
    let harness = on_the_bookings_page().harness("de");
    let own = rect_of(
        &harness,
        Role::Button,
        "Shooting, 10:00–12:00, A, Event, Buchung bestätigt, Personalkonflikt",
    );

    let icon = text_in(
        &harness,
        own,
        oh3_ui::booking_status::glyph(oh3_core::BookingStatus::Confirmed),
    );

    assert!((own.right() - icon.right() - 10.0).abs() < 0.5, "{icon:?} in {own:?}");
}

/// Shooting from 10:00 to 11:30 in a 13-hour grid, where the block is high enough for its time line (57.6 pt) except
/// that the bottom bar takes 6 pt; Q ends the day for A at `q` (from 11:30 it leaves no break).
#[rstest]
#[case::a_bottom_bar_ends_the_text_6_pt_sooner("11:30", "Shooting, 10:00–11:30, A, Event, Personalkonflikt", false)]
#[case::without_one_the_same_block_has_its_time_line("13:00", "Shooting, 10:00–11:30, A, Event", true)]
fn the_time_line_drops_out_where_a_bottom_bar_takes_its_room(
    #[case] q: &str,
    #[case] label: &str,
    #[case] shown: bool,
) {
    let entries = vec![
        event(1, 1, TODAY, "10:00", "11:30", "Shooting"),
        event(3, 2, TODAY, q, "14:00", "Q"),
    ];
    let harness = staffed(entries).span(13.0).harness("de");
    let block = rect_of(&harness, Role::Button, label);

    let times = shapes(&harness)
        .into_iter()
        .filter(|shape| matches!(shape, egui::Shape::Text(text) if text.galley.text() == "10:00–11:30"))
        .count();

    assert!((block.height() - 57.6).abs() < 0.5, "setup: {block:?}");
    assert_eq!(times, usize::from(shown));
}

#[rstest]
#[case::with_a_bottom_bar_the_small_icon(
    "10:45",
    "Shooting, 10:00–10:45, A, Event, Buchung bestätigt, Personalkonflikt",
    11.0
)]
#[case::without_one_the_large_icon("13:00", "Shooting, 10:00–10:45, A, Event, Buchung bestätigt", 22.0)]
fn a_bottom_bar_takes_the_height_the_large_status_icon_needs(#[case] q: &str, #[case] label: &str, #[case] high: f32) {
    // A 28.6 pt block: 26.6 pt of height for the icon, 20.6 with the bar; the large icon is 22 pt high, the small 11.
    let mut entries = vec![
        event(1, 1, TODAY, "10:00", "10:45", "Shooting"),
        event(2, 2, TODAY, q, "14:00", "Portrait"),
    ];
    entries[0].link = EntryLink::Booking(BookingId(uuid::Uuid::from_u128(5)));
    let mut fixture = staffed(entries).of_booking(5);
    fixture.directory = Directory::of(
        vec![oh3_ui::test_support::customer(1, "Anna", "", "")],
        vec![oh3_ui::test_support::booking(5, 1, TODAY)],
    );
    let harness = fixture.harness("de");
    let block = rect_of(&harness, Role::Button, label);

    let icon = text_in(
        &harness,
        block,
        oh3_ui::booking_status::glyph(oh3_core::BookingStatus::Confirmed),
    );

    assert!((block.height() - 28.6).abs() < 0.5, "setup: {block:?}");
    assert!((icon.height() - high).abs() < 0.5, "{icon:?}");
}

/// The clip rects of the texts exactly `text` that start inside `block`.
fn clips_in(harness: &Harness<'static, Fixture>, block: Rect, text: &str) -> Vec<Rect> {
    painted(harness, text)
        .into_iter()
        .filter(|(rect, _, _)| block.contains(rect.left_top()))
        .map(|(_, _, clip)| clip)
        .collect()
}

#[test]
fn a_title_that_starts_above_a_bottom_bar_is_cut_off_at_the_bar() {
    // A 28.6 pt block with a bottom bar: the title starts 15 pt down, 5 pt above the bar's top.
    let entries = vec![
        event(1, 1, TODAY, "10:00", "10:45", "Shooting"),
        event(2, 2, TODAY, "10:45", "12:00", "Portrait"),
    ];
    let harness = staffed(entries).harness("de");
    let block = rect_of(
        &harness,
        Role::Button,
        "Shooting, 10:00–10:45, A, Event, Personalkonflikt",
    );

    let clips = clips_in(&harness, block, "Shooting");

    assert_eq!(clips.len(), 1, "{clips:?}");
    assert!(
        clips[0].bottom() <= block.bottom() - 6.0 + 0.01,
        "{:?} in {block:?}",
        clips[0]
    );
}

#[test]
fn in_a_block_too_narrow_for_its_side_bars_the_text_is_clipped_between_them() {
    // Seven entries at once in one studio: each block is about 18 pt wide.
    let entries = (1..=7)
        .map(|n| event(n, 1, TODAY, "10:00", "12:00", &format!("T{n}")))
        .collect();
    let harness = staffed(entries).harness("de");
    let block = rect_of(&harness, Role::Button, "T1, 10:00–12:00, A, Event, Personalkonflikt");
    assert!(block.width() < 20.0, "setup: {block:?}");

    let clips = clips_in(&harness, block, "Event");

    assert_eq!(clips.len(), 1, "{clips:?}");
    assert!(
        clips[0].left() >= block.left() + 6.0 - 0.01 && clips[0].right() <= block.right() - 6.0 + 0.01,
        "{:?} in {block:?}",
        clips[0]
    );
}
