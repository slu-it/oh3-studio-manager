//! Dragging in the day and week grid: a range on empty space, an entry to another time or day, its edges; in the
//! calendar alone (what it reports and paints) and in the app (the sheet, the command, the new place at once).

use super::*;
use oh3_ui::test_support::{drag, move_to, pointer_button, press_and_move, quarter};

pub(super) fn new_range(studio: Option<u128>, date: Date, start: &str, end: &str) -> CalendarAction {
    CalendarAction::NewRange {
        studio: studio.map(id),
        date,
        start: quarter(start),
        end: quarter(end),
    }
}

#[rstest::rstest]
#[case::combined_week(CalendarMode::Week, Scope::Combined, "Mi 16.12.", None, date(2026, 12, 16))]
#[case::a_studios_week(CalendarMode::Week, Scope::Studio(id(2)), "Mi 16.12.", Some(2), date(2026, 12, 16))]
#[case::combined_day(CalendarMode::Day, Scope::Combined, "B", Some(2), TODAY)]
fn a_drag_on_empty_space_reports_its_range_in_the_column_pressed(
    #[case] mode: CalendarMode,
    #[case] scope: Scope,
    #[case] header: &str,
    #[case] studio: Option<u128>,
    #[case] day: Date,
) {
    let mut harness = Fixture::new().mode(mode).scope(scope).harness("de");
    let (from, to) = (point(&harness, header, "12:05"), point(&harness, header, "10:20"));

    // Sideways into another column: the range stays where it was pressed.
    drag(&mut harness, from, to - vec2(120.0, 0.0));

    assert_eq!(harness.state().actions, [new_range(studio, day, "10:15", "12:15")]);
}

#[test]
fn a_press_that_moves_less_than_the_threshold_stays_a_click() {
    let mut harness = Fixture::new().harness("de");
    let from = point(&harness, "Mi 16.12.", "12:14");

    // Over the quarter's edge, but under egui's 6 points: the quarter pressed counts, as it does for a drag.
    let to = from + vec2(0.0, 4.0);
    harness.hover_at(from);
    harness.run();
    button(&mut harness, from, true);
    harness.hover_at(to);
    harness.step();
    button(&mut harness, to, false);
    harness.run();

    assert_eq!(
        harness.state().actions,
        [CalendarAction::NewAt {
            studio: None,
            date: date(2026, 12, 16),
            start: quarter("12:00")
        }]
    );
}

#[rstest::rstest]
#[case::empty_space("Mi 16.12.", CalendarAction::NewAt { studio: None, date: date(2026, 12, 16), start: quarter("11:00") })]
#[case::an_entry("Mo 14.12.", CalendarAction::OpenEntry(EntryId(uuid::Uuid::from_u128(7))))]
fn a_press_of_the_mouse_that_stays_put_is_a_click_however_long_it_lasts(
    #[case] header: &str,
    #[case] expected: CalendarAction,
) {
    let mut harness = Fixture::new()
        .entries(vec![entry(7, 1, TODAY, "10:00", "12:00", "Shooting", None)])
        .harness("de");
    let pos = point(&harness, header, "11:05");
    harness.hover_at(pos);
    harness.run();
    button(&mut harness, pos, true);
    let pressed = harness.ctx.input(|input| input.time);
    while harness.ctx.input(|input| input.time) < pressed + 1.2 {
        harness.step();
        assert!(!dragging(&harness), "a drag");
    }
    button(&mut harness, pos, false);
    harness.run();

    assert_eq!(harness.state().actions, [expected]);
}

#[test]
fn a_drag_with_the_secondary_button_selects_nothing() {
    let mut harness = Fixture::new().harness("de");
    let (from, to) = (
        point(&harness, "Mi 16.12.", "12:00"),
        point(&harness, "Mi 16.12.", "14:00"),
    );
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };

    harness.hover_at(from);
    harness.run();
    harness.event(button(from, true));
    harness.run();
    move_to(&mut harness, to);
    assert_eq!(painted(&harness, "12:00–14:15").len(), 0, "a preview");
    harness.event(button(to, false));
    harness.run();

    assert_eq!(harness.state().actions, []);
}

#[test]
fn the_selection_is_shown_with_its_time_at_the_columns_full_width_while_dragging() {
    let mut harness = Fixture::new().harness("de");
    let (from, to) = (
        point(&harness, "Mi 16.12.", "10:00"),
        point(&harness, "Mi 16.12.", "11:50"),
    );

    press_and_move(&mut harness, from, to);

    let (text, ..) = painted_one(&harness, "10:00–12:00");
    let column = rect_of(&harness, Role::Label, "Mi 16.12.");
    assert!(column.x_range().contains(text.center().x), "{text:?} not in {column:?}");
    let tint = oh3_ui::style::selection_fill(&harness.ctx.global_style().visuals);
    let expected = Rect::from_x_y_ranges(
        column.x_range(),
        point(&harness, "Mi 16.12.", "10:00").y..=point(&harness, "Mi 16.12.", "12:00").y,
    )
    .shrink(oh3_ui::style::BLOCK_INSET);
    let found = oh3_ui::test_support::filled_rects(&harness, tint);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].min.distance(expected.min) < 0.5 && found[0].max.distance(expected.max) < 0.5,
        "{found:?}, not {expected:?}"
    );

    pointer_button(&mut harness, to, false);

    assert_eq!(painted(&harness, "10:00–12:00").len(), 0, "still shown after the drop");
}

#[test]
fn the_time_of_a_selection_is_on_a_tag_around_it_that_the_body_s_bottom_pushes_up() {
    let mut harness = Fixture::new().harness("de");
    let tag_around = |harness: &Harness<'static, Fixture>, time: &str| {
        let accent = harness.ctx.global_style().visuals.hyperlink_color;
        let (text, _, body) = painted_one(harness, time);
        let tags = oh3_ui::test_support::filled_rects(harness, accent);
        assert_eq!(tags.len(), 1, "{tags:?}");
        let around = text.expand2(crate::block::TEXT_PADDING);
        assert!((tags[0].min - around.min).length() < 1.0, "{tags:?} around {text}");
        assert!((tags[0].max - around.max).length() < 1.0, "{tags:?} around {text}");
        (tags[0], body)
    };
    let (from, to) = (
        point(&harness, "Di 15.12.", "14:00"),
        point(&harness, "Di 15.12.", "15:00"),
    );
    press_and_move(&mut harness, from, to);
    let (tag, body) = tag_around(&harness, "14:00–15:15");
    assert!((tag.top() - from.y).abs() < 2.0, "{tag} starts at {from}");
    pointer_button(&mut harness, to, false);

    // From a quarter of which less shows than the tag is tall.
    let from = pos2(from.x, point(&harness, "Di 15.12.", "23:05").y);
    assert!(body.bottom() - from.y < tag.height(), "{from} is too far up in {body}");
    press_and_move(&mut harness, from, from + vec2(0.0, 40.0));

    let (tag, body) = tag_around(&harness, "23:00–24:00");
    assert!((tag.bottom() - body.bottom()).abs() < 1.0, "{tag} in {body}");
}

#[test]
fn the_time_of_a_selection_that_starts_above_the_body_stays_in_view() {
    let mut harness = Fixture::new().harness("de");
    let column = rect_of(&harness, Role::Label, "Mi 16.12.");
    let from = point(&harness, "Mi 16.12.", "12:00");

    press_and_move(&mut harness, from, pos2(from.x, column.bottom() - 100.0));

    let drawn: Vec<_> = oh3_ui::test_support::shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) if text.galley.text().ends_with("–12:15") => {
                Some(text.galley.rect.translate(text.pos.to_vec2()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(drawn.len(), 1, "{drawn:?}");
    assert!(drawn[0].top() >= column.bottom(), "{drawn:?} under {column:?}");
}
