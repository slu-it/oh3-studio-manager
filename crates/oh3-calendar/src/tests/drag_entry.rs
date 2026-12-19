//! Dragging an entry in the day and week grid to another time or day, or one of its edges.

use super::*;
use oh3_ui::test_support::cursor;
use oh3_ui::test_support::{drag, filled_rects, pointer_button, press_and_move};

fn entry_id(n: u128) -> EntryId {
    EntryId(uuid::Uuid::from_u128(n))
}

/// The fill of studio A's blocks.
fn blue<S>(harness: &Harness<'static, S>) -> Color32 {
    oh3_ui::studio_colors::fill(StudioColor::Blue, harness.ctx.global_style().visuals.dark_mode)
}

#[test]
fn a_drop_into_the_spring_forward_gap_sends_nothing_and_the_entry_stays() {
    // Sunday 29 March 2026: 02:00 to 03:00 does not exist.
    let sunday = date(2026, 3, 29);
    let stored = entry(7, 2, sunday, "10:00", "11:00", "Shooting", None);
    let mut fixture = Fixture::new().mode(CalendarMode::Day).entries(vec![stored]);
    fixture.state.view.go_to(sunday);
    let mut harness = fixture.harness("de");
    wheel(&mut harness, pos2(400.0, 400.0), -300.0);
    let (from, into, below) = (
        point(&harness, "B", "10:30"),
        point(&harness, "B", "02:30"),
        point(&harness, "B", "04:30"),
    );
    assert!(into.y > rect_of(&harness, Role::Label, "B").bottom(), "not in view");

    press_and_move(&mut harness, from, into);
    assert_eq!(painted(&harness, "02:00–03:00").len(), 1, "no preview there");
    pointer_button(&mut harness, into, false);

    assert_eq!(harness.state().actions, []);

    // An hour that exists does report.
    drag(&mut harness, from, below);

    assert_eq!(
        harness.state().actions,
        [CalendarAction::Reschedule {
            id: entry_id(7),
            time: range(sunday, "04:00", "05:00")
        }]
    );
}

#[test]
fn while_moving_the_entry_is_shown_at_its_new_place_over_the_others_and_faded_at_its_old_one() {
    let mut harness = Fixture::new()
        .entries(vec![
            entry(1, 1, TODAY, "10:00", "12:00", "Moved", None),
            entry(2, 1, TODAY, "10:00", "12:00", "Beside", None),
            entry(3, 2, TODAY, "14:00", "16:00", "Below", None),
        ])
        .harness("de");
    let dark = harness.ctx.global_style().visuals.dark_mode;
    let blue = blue(&harness);
    let before = rect_of(&harness, Role::Button, "Moved, 10:00–12:00, A");
    let grab = before.center();
    let hour = harness.state().state.hour_height();

    press_and_move(&mut harness, grab, grab + vec2(0.0, 4.0 * hour));

    assert_eq!(rect_of(&harness, Role::Button, "Moved, 10:00–12:00, A"), before);
    let faded: Vec<Rect> = filled_rects(&harness, blue.gamma_multiply(oh3_ui::style::FADED_OPACITY));
    assert_eq!(faded, [before], "the old place");
    let column = rect_of(&harness, Role::Label, "Mo 14.12.");
    let there = Rect::from_x_y_ranges(
        column.x_range(),
        point(&harness, "Mo 14.12.", "14:00").y..=point(&harness, "Mo 14.12.", "16:00").y,
    )
    .shrink(oh3_ui::style::BLOCK_INSET);
    let near = |a: Rect, b: Rect| a.min.distance(b.min) < 0.5 && a.max.distance(b.max) < 0.5;
    assert!(
        filled_rects(&harness, blue).iter().any(|&rect| near(rect, there)),
        "{:?}, none at {there:?}",
        filled_rects(&harness, blue)
    );
    // Painted after the block it covers, with its time in the colour readable on the fill.
    let order = |fill: Color32, rect: Rect| {
        oh3_ui::test_support::shapes(&harness)
            .iter()
            .position(|shape| matches!(shape, egui::Shape::Rect(drawn) if drawn.fill == fill && near(drawn.rect, rect)))
    };
    let below = rect_of(&harness, Role::Button, "Below, 14:00–16:00, B");
    let orange = oh3_ui::studio_colors::fill(StudioColor::Orange, dark);
    assert!(order(orange, below) < order(blue, there), "under the other block");
    let times = painted(&harness, "14:00–16:00");
    assert_eq!(times.len(), 2, "{times:?}");
    assert!(times[1].0.left() < column.left() + 10.0, "{times:?}");
    assert_eq!(times[1].1, oh3_ui::studio_colors::contrast_mark(blue));
}

#[test]
fn a_moving_entry_of_a_striped_type_keeps_its_stripes() {
    let lines = |harness: &Harness<'static, Fixture>| {
        oh3_ui::test_support::shapes(harness)
            .iter()
            .filter(|shape| matches!(shape, egui::Shape::LineSegment { points: [a, b], .. } if (a.x - b.x).abs() > 1.0 && (a.y - b.y).abs() > 1.0))
            .count()
    };
    let mut harness = Fixture::new()
        .entries(vec![entry(1, 1, TODAY, "10:00", "12:00", "Zu", Some(2))])
        .harness("de");
    let before = lines(&harness);
    assert!(before > 0, "no stripes at all");
    let from = point(&harness, "Mo 14.12.", "11:00");

    let to = point(&harness, "Mo 14.12.", "15:00");
    press_and_move(&mut harness, from, to);

    assert_eq!(lines(&harness), 2 * before, "the old place and the new one");
}

#[test]
fn a_press_on_a_thin_block_that_leaves_it_by_less_than_the_threshold_is_a_click() {
    // 24 hours in the body: a quarter hour is about 6 points tall, so the pointer is outside before it moved 6.
    let mut harness = Fixture::new()
        .span(24.0)
        .entries(vec![entry(7, 1, TODAY, "12:00", "12:15", "Kurz", None)])
        .harness("de");
    let block = rect_of(&harness, Role::Button, "Kurz, 12:00–12:15, A");
    let to = pos2(block.center().x, block.bottom() + 2.0);
    let from = to - vec2(0.0, 5.0);
    assert!(block.contains(from), "{from:?} not in {block:?}");

    harness.hover_at(from);
    harness.run();
    button(&mut harness, from, true);
    harness.hover_at(to);
    harness.step();
    assert_eq!(filled_rects(&harness, blue(&harness)), [block], "a preview");
    button(&mut harness, to, false);
    harness.run();

    assert_eq!(harness.state().actions, [CalendarAction::OpenEntry(entry_id(7))]);
}

#[test]
fn the_cursor_is_a_vertical_resize_only_over_the_edges_of_an_entry_that_can_be_dragged() {
    let across = entry_between(
        2,
        1,
        (date(2026, 12, 16), "20:00"),
        (date(2026, 12, 17), "02:00"),
        "Nacht",
        None,
    );
    let mut harness = Fixture::new()
        .entries(vec![entry(1, 1, TODAY, "10:00", "12:00", "Tag", None), across])
        .harness("de");
    let mut over = |label: &str, at: fn(Rect) -> Pos2| {
        let pos = at(rect_of(&harness, Role::Button, label));
        harness.hover_at(pos);
        harness.run();
        cursor(&harness)
    };
    let top = |rect: Rect| rect.center_top() + vec2(0.0, 2.0);
    let bottom = |rect: Rect| rect.center_bottom() - vec2(0.0, 2.0);

    assert_eq!(over("Tag, 10:00–12:00, A", top), egui::CursorIcon::ResizeVertical);
    assert_eq!(
        over("Tag, 10:00–12:00, A", |rect| rect.center()),
        egui::CursorIcon::Default
    );
    assert_eq!(over("Tag, 10:00–12:00, A", bottom), egui::CursorIcon::ResizeVertical);
    assert_eq!(over("Nacht, 20:00–24:00, A", top), egui::CursorIcon::Default);
}

#[rstest::rstest]
#[case::moving("11:00", egui::CursorIcon::Grabbing)]
#[case::the_start("10:03", egui::CursorIcon::ResizeVertical)]
#[case::the_end("11:57", egui::CursorIcon::ResizeVertical)]
#[case::selecting("13:00", egui::CursorIcon::Default)]
fn the_cursor_tells_what_a_drag_does_wherever_it_goes(#[case] press: &str, #[case] expected: egui::CursorIcon) {
    let mut harness = Fixture::new()
        .entries(vec![entry(1, 1, TODAY, "10:00", "12:00", "Tag", None)])
        .harness("de");
    let (from, to) = (
        point(&harness, "Mo 14.12.", press),
        point(&harness, "Mi 16.12.", "16:00"),
    );

    press_and_move(&mut harness, from, to);

    assert_eq!(cursor(&harness), expected);
}
