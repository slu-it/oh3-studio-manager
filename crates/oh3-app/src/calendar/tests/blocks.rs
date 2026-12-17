//! The entry blocks: where they go, how they look and what a click on one reports.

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
fn an_entry_is_a_button_in_its_days_column_from_its_start_to_its_end() {
    let wednesday = date(2026, 12, 16);
    let harness = Fixture::new()
        .entries(vec![entry(1, 1, wednesday, "10:00", "12:00", "Shooting", Some(1))])
        .harness("de");
    let column = rect_of(&harness, Role::Label, "Mi 16.12.");
    let state = &harness.state().state;

    let rect = block(&harness, "Shooting, 10:00–12:00, A, Event");

    assert!((rect.left() - column.left() - 1.0).abs() < 0.5, "{rect:?} {column:?}");
    assert!((rect.right() - column.right() + 1.0).abs() < 0.5, "{rect:?} {column:?}");
    assert!((rect.top() - y_of(column, state, 600.0) - 1.0).abs() < 0.5, "{rect:?}");
    assert!(
        (rect.bottom() - y_of(column, state, 720.0) + 1.0).abs() < 0.5,
        "{rect:?}"
    );
}

#[test]
fn two_overlapping_entries_sit_side_by_side_at_half_width() {
    let harness = Fixture::new()
        .entries(vec![
            entry(1, 1, TODAY, "10:00", "12:00", "First", None),
            entry(2, 2, TODAY, "11:00", "13:00", "Second", None),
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
fn an_entry_fill_is_its_studios_colour_with_round_corners() {
    let harness = Fixture::new()
        .entries(vec![
            entry(1, 1, TODAY, "10:00", "12:00", "First", None),
            entry(2, 2, TODAY, "13:00", "14:00", "Second", None),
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

/// A title wider than a day column of the week, of narrow letters so the cut lands within a few points of the width.
const LONG_TITLE: &str = "Illi, Lili, Lilli, Ilil, Lill, Illi, Lili, Lilli, Ilil, Lill, Illi, Lili, Lilli";

#[test]
fn a_blocks_lines_are_its_type_its_text_and_its_time_in_the_mark_colour() {
    let harness = Fixture::new()
        .entries(vec![entry(1, 1, TODAY, "10:00", "13:00", LONG_TITLE, Some(1))])
        .harness("de");
    let rect = block(&harness, &format!("{LONG_TITLE}, 10:00–13:00, A, Event"));
    let mark = contrast_mark(fill(StudioColor::Blue, dark(&harness)));

    // The title is wider than the column and truncated inside the padding.
    let lines = ["Event", LONG_TITLE, "10:00–13:00"].map(|text| painted_one(&harness, text));

    let inside = rect.shrink2(block::TEXT_PADDING);
    for (text, color, _) in &lines {
        assert!(inside.contains_rect(*text), "{text:?} outside {inside:?}");
        assert_eq!(*color, mark);
    }
    assert!(
        lines[0].0.bottom() <= lines[1].0.top() && lines[1].0.bottom() <= lines[2].0.top(),
        "{lines:?}"
    );
}

#[test]
fn an_untyped_block_shows_its_title_or_nothing() {
    let anna = entry(1, 1, TODAY, "10:00", "13:00", "Anna", None);
    let harness = Fixture::new()
        .entries(vec![anna, entry(2, 2, TODAY, "14:00", "17:00", "", Some(99))])
        .harness("en");

    painted_one(&harness, "Anna");
    // The unknown type 99 shows no type line; without a text the name says "Entry".
    block(&harness, "Entry, 14:00–17:00, B");
    assert_eq!(painted(&harness, "14:00–17:00").len(), 1);
}

/// Two entries of studio A without a title, at 10:00 for Anna and at 14:00 in a booking of Berta's, and who they are.
pub(super) fn for_customers(fixture: Fixture) -> Fixture {
    use crate::test_support::{booking, customer, customer_id};
    use oh3_core::{BookingId, EntryLink};
    let own = EntryLink::Standalone(Some(customer_id(1)));
    let booked = EntryLink::Booking(BookingId(uuid::Uuid::from_u128(5)));
    let untitled = |n, start, end, link| CalendarEntry {
        link,
        ..entry(n, 1, TODAY, start, end, "", None)
    };
    Fixture {
        entries: vec![
            untitled(1, "10:00", "13:00", own),
            untitled(2, "14:00", "17:00", booked),
        ],
        directory: Directory::of(
            vec![customer(1, "Anna", "", ""), customer(2, "Berta", "", "")],
            vec![booking(5, 2, TODAY)],
        ),
        ..fixture
    }
}

#[test]
fn a_block_without_a_title_shows_and_is_named_by_its_customer() {
    let harness = for_customers(Fixture::new()).harness("de");

    for (name, text) in [
        ("Anna, 10:00–13:00, A", "Anna"),
        ("Berta, 14:00–17:00, A, Buchung bestätigt", "Berta"),
    ] {
        assert!(
            block(&harness, name).contains_rect(painted_one(&harness, text).0),
            "{name}"
        );
    }
}

#[test]
fn a_short_block_shows_only_what_fits_inside_it() {
    let harness = Fixture::new()
        .entries(vec![entry(1, 1, TODAY, "10:00", "10:15", "Shooting", Some(1))])
        .harness("de");
    let rect = block(&harness, "Shooting, 10:00–10:15, A, Event");

    let (_, _, clip) = painted_one(&harness, "Event");

    assert!(rect.contains_rect(clip), "{clip:?} reaches out of {rect:?}");
    assert!(painted(&harness, "10:00–10:15").is_empty(), "the time does not fit");
}

// The block is an hour tall at a zoom that makes it `room` points taller than its padded title and time need: the
// time shows only when it fits above the bottom padding as well.
#[rstest::rstest]
#[case::fits(1.0, true)]
#[case::only_without_the_bottom_padding(-1.0, false)]
fn the_time_shows_only_when_it_fits_above_the_bottom_padding(#[case] room: f32, #[case] shown: bool) {
    let shooting = || vec![entry(1, 1, TODAY, "10:00", "11:00", "Shooting", None)];
    // Few hours in view: the blocks are tall enough for their time whatever room the toolbar and chips leave.
    let tall = Fixture::new().span(6.0).entries(shooting()).harness("de");
    let title = painted_one(&tall, "Shooting").0.height();
    let time = painted_one(&tall, "10:00–11:00").0.height();
    let body = tall.state().state.hour_height() * 6.0;
    let need = block::TEXT_PADDING.y + title + time + block::TEXT_PADDING.y;
    // The block is the hour less its inset at the top and the bottom.
    let hour_height = need + room + 2.0 * crate::style::BLOCK_INSET;

    let harness = Fixture::new()
        .span(body / hour_height)
        .entries(shooting())
        .harness("de");

    let rect = block(&harness, "Shooting, 10:00–11:00, A");
    assert!((rect.height() - need - room).abs() < 0.1, "{rect:?}, need {need}");
    assert_eq!(painted(&harness, "10:00–11:00").len(), usize::from(shown));
}

#[test]
fn an_entry_across_midnight_is_a_block_in_each_days_column_up_to_and_from_midnight() {
    let tuesday = date(2026, 12, 15);
    // The whole day in view, so both parts' buttons are on screen.
    let harness = Fixture::new()
        .span(24.0)
        .entries(vec![entry_between(
            1,
            1,
            (TODAY, "22:00"),
            (tuesday, "02:00"),
            "X",
            None,
        )])
        .harness("de");
    let monday = rect_of(&harness, Role::Label, "Mo 14.12.");
    let tuesday_column = rect_of(&harness, Role::Label, "Di 15.12.");
    let state = &harness.state().state;

    let evening = block(&harness, "X, 22:00–24:00, A");
    let night = block(&harness, "X, 00:00–02:00, A");

    let inset = crate::style::BLOCK_INSET;
    assert!(monday.x_range().contains(evening.center().x), "{evening:?}");
    assert!(
        (evening.top() - inset - y_of(monday, state, 22.0 * 60.0)).abs() < 0.5,
        "{evening:?}"
    );
    assert!(
        (evening.bottom() + inset - y_of(monday, state, 24.0 * 60.0)).abs() < 0.5,
        "{evening:?}"
    );
    assert!(tuesday_column.x_range().contains(night.center().x), "{night:?}");
    assert!(
        (night.top() - inset - y_of(monday, state, 0.0)).abs() < 0.5,
        "{night:?}"
    );
    assert!(
        (night.bottom() + inset - y_of(monday, state, 2.0 * 60.0)).abs() < 0.5,
        "{night:?}"
    );
}

#[test]
fn an_entry_from_the_week_before_shows_only_its_part_in_this_week() {
    let sunday_before = date(2026, 12, 13);
    let harness = Fixture::new()
        .span(24.0)
        .entries(vec![entry_between(
            1,
            1,
            (sunday_before, "22:00"),
            (TODAY, "02:00"),
            "X",
            None,
        )])
        .harness("de");

    let buttons: Vec<String> = harness
        .query_all_by_role(Role::Button)
        .filter_map(|node| node.accesskit_node().label())
        .filter(|label| label.starts_with("X,"))
        .collect();

    assert_eq!(buttons, ["X, 00:00–02:00, A"]);
}

/// Presses Tab until the button `label` has the keyboard focus, letting each scroll finish.
fn tab_to(harness: &mut Harness<'static, Fixture>, label: &str) {
    let mut presses = 0;
    while !harness
        .get_by_role_and_label(Role::Button, label)
        .accesskit_node()
        .is_focused()
    {
        assert!(presses < 30, "Tab never reached {label}");
        harness.key_press(egui::Key::Tab);
        harness.run_steps(10); // the scroll animates
        presses += 1;
    }
    harness.run();
}

#[rstest::rstest]
#[case::enter(|harness: &mut Harness<'static, Fixture>, label: &str| {
    tab_to(harness, label);
    harness.key_press(egui::Key::Enter);
})]
#[case::space(|harness: &mut Harness<'static, Fixture>, label: &str| {
    tab_to(harness, label);
    harness.key_press(egui::Key::Space);
})]
#[case::screen_reader(|harness: &mut Harness<'static, Fixture>, label: &str| {
    harness.get_by_role_and_label(Role::Button, label).click_accesskit();
})]
fn a_block_opens_its_entry_without_a_pointer(#[case] activate: fn(&mut Harness<'static, Fixture>, &str)) {
    let mut harness = Fixture::new()
        .entries(vec![
            entry(1, 1, TODAY, "10:00", "12:00", "Erster", None),
            entry(2, 1, TODAY, "14:00", "16:00", "Zweiter", None),
        ])
        .harness("de");

    activate(&mut harness, "Zweiter, 14:00–16:00, A");
    harness.run();

    let second = EntryId(uuid::Uuid::from_u128(2));
    assert_eq!(harness.state().actions, [CalendarAction::OpenEntry(second)]);
}

#[test]
fn tabbing_to_a_block_above_the_view_scrolls_it_below_the_header_and_outlines_it() {
    let mut harness = Fixture::new()
        .entries(vec![entry(1, 1, TODAY, "07:00", "08:00", "Early", None)])
        .harness("de");
    let monday = rect_of(&harness, Role::Label, "Mo 14.12.");
    let at_nine = harness.state().state.offset();
    let label = "Early, 07:00–08:00, A";

    tab_to(&mut harness, label);

    let rect = block(&harness, label);
    let window = harness.ctx.content_rect();
    assert!(harness.state().state.offset() < at_nine, "not scrolled");
    assert!(
        rect.top() >= monday.bottom() - 0.5 && rect.bottom() <= window.bottom(),
        "{rect:?} under the header row or off screen"
    );
    let selection = harness.ctx.global_style().visuals.selection.stroke;
    let outlines: Vec<Rect> = crate::test_support::shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Rect(shape) if shape.stroke == selection => Some(shape.rect),
            _ => None,
        })
        .collect();
    let same = |outline: &Rect| (outline.min - rect.min).length() < 0.5 && (outline.max - rect.max).length() < 0.5;
    assert!(outlines.iter().any(same), "{outlines:?} around {rect:?}");
}

#[test]
fn tabbing_to_a_block_under_the_time_axis_scrolls_it_right_of_the_axis() {
    let mut studios = vec![coloured(1, "S1", StudioColor::Green)];
    studios.extend((2..=10).map(|n| coloured(n, &format!("S{n}"), StudioColor::Blue)));
    let mut harness = Fixture::new()
        .mode(CalendarMode::Day)
        .studios(studios)
        .entries(vec![entry(1, 1, TODAY, "10:00", "11:00", "Early", None)])
        .harness("de");
    let first = rect_of(&harness, Role::Label, "S1");
    // Sideways until S1's column is under the axis.
    super::wheel_with(
        &mut harness,
        first.center() + vec2(0.0, 200.0),
        100.0,
        egui::Modifiers::SHIFT,
    );
    let green = fill(StudioColor::Green, dark(&harness));
    let under = crate::test_support::filled_rects(&harness, green);
    assert!(under[0].left() < first.left(), "not under the axis: {under:?}");

    tab_to(&mut harness, "Early, 10:00–11:00, S1");

    // The painted block, right of the axis: where the first column started before the sideways scroll. (The header
    // cell moves with its column, so it is no measure.)
    let painted = crate::test_support::filled_rects(&harness, green);
    assert!(
        painted[0].left() >= first.left() - 0.5,
        "{painted:?} under the axis, which ends at {}",
        first.left()
    );
}

#[test]
fn a_focused_block_lets_the_wheel_scroll_it_out_of_view() {
    // Late in the day: in view at the 09:00 offset, out of it near midnight.
    let mut harness = Fixture::new()
        .entries(vec![entry(1, 1, TODAY, "22:00", "23:00", "Late", None)])
        .harness("de");
    tab_to(&mut harness, "Late, 22:00–23:00, A");
    let before = harness.state().state.offset();
    let monday = rect_of(&harness, Role::Label, "Mo 14.12.");

    wheel(&mut harness, monday.center() + vec2(0.0, 200.0), -600.0);

    let after = harness.state().state.offset();
    assert!(
        after < before - 300.0,
        "the focused block held the scroll: {before} → {after}"
    );
}

// Until patterns are drawn (ADR 0015), every pattern but plain paints the stripes.
#[rstest::rstest]
#[case::stripes(TypePattern::Stripes)]
#[case::dots(TypePattern::Dots)]
fn a_type_with_a_pattern_paints_stripes_clipped_inside_the_rounded_block(#[case] pattern: TypePattern) {
    let mut fixture = Fixture::new().entries(vec![entry(1, 1, TODAY, "10:00", "12:00", "Closed", Some(2))]);
    fixture.types[1].pattern = pattern;
    let harness = fixture.harness("de");
    let rect = block(&harness, "Closed, 10:00–12:00, A, Blockiert");
    let blue = fill(StudioColor::Blue, dark(&harness));
    let stripe = crate::type_patterns::stripe_color(blue, contrast_mark(blue));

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
    let inside = crate::type_patterns::stripe_clip(rect, BLOCK_CORNER, STRIPE_WIDTH);
    for clip in clips {
        assert!(inside.contains_rect(clip), "{clip:?} outside {inside:?}");
    }
}

#[test]
fn an_unstriped_type_paints_no_stripes() {
    let harness = Fixture::new()
        .entries(vec![entry(1, 1, TODAY, "10:00", "12:00", "Shooting", Some(1))])
        .harness("de");

    let segments = crate::test_support::shapes(&harness)
        .into_iter()
        .filter(|shape| matches!(shape, egui::Shape::LineSegment { stroke, .. } if stroke.width == STRIPE_WIDTH))
        .count();

    assert_eq!(segments, 0);
}

#[test]
fn an_entry_of_an_unknown_studio_is_not_drawn() {
    let harness = Fixture::new()
        .entries(vec![
            entry(1, 1, TODAY, "10:00", "12:00", "Known", None),
            entry(2, 9, TODAY, "10:00", "12:00", "Unknown", None),
        ])
        .harness("de");

    // Alone in its column: the unknown studio's entry takes no lane either.
    let column = rect_of(&harness, Role::Label, "Mo 14.12.");
    assert!((block(&harness, "Known, 10:00–12:00, A").width() - (column.width() - 2.0)).abs() < 0.5);
    assert!(harness.query_by_label_contains("Unknown").is_none());
}

#[test]
fn a_studio_shows_only_its_own_entries() {
    let harness = Fixture::new()
        .scope(Scope::Studio(id(2)))
        .entries(vec![
            entry(1, 1, TODAY, "10:00", "12:00", "Of A", None),
            entry(2, 2, TODAY, "10:00", "12:00", "Of B", None),
        ])
        .harness("de");

    block(&harness, "Of B, 10:00–12:00, B");
    assert!(harness.query_by_label_contains("Of A").is_none());
}

#[test]
fn the_combined_day_puts_an_entry_in_its_studios_column() {
    let harness = Fixture::new()
        .mode(CalendarMode::Day)
        .entries(vec![
            entry(1, 1, TODAY, "10:00", "12:00", "Of A", None),
            entry(2, 2, TODAY, "10:00", "12:00", "Of B", None),
            entry(3, 2, date(2026, 12, 15), "10:00", "12:00", "Tomorrow", None),
        ])
        .harness("de");
    let column = rect_of(&harness, Role::Label, "B");

    let rect = block(&harness, "Of B, 10:00–12:00, B");

    assert!((rect.left() - column.left() - 1.0).abs() < 0.5 && (rect.right() - column.right() + 1.0).abs() < 0.5);
    assert!(harness.query_by_label_contains("Tomorrow").is_none());
}

#[test]
fn clicking_a_block_reports_open_entry() {
    let mut harness = Fixture::new()
        .entries(vec![entry(7, 1, TODAY, "10:00", "12:00", "Shooting", None)])
        .harness("de");

    click(&mut harness, "Shooting, 10:00–12:00, A");

    assert_eq!(
        harness.state().actions,
        [CalendarAction::OpenEntry(EntryId(uuid::Uuid::from_u128(7)))]
    );
}

// The mark is at the end of the name, so a line too short for both says whose it is before it says that they are deleted.
#[rstest::rstest]
#[case::a_block(CalendarMode::Week, "", "Maximiliane von Hohenstein")]
#[case::a_chip(CalendarMode::Month, "10:00 ", "10:00 Maximiliane von Hohenstein")]
fn a_deleted_customer_is_marked_and_the_mark_is_cut_first(
    #[case] mode: CalendarMode,
    #[case] before: &str,
    #[case] whole: &str,
) {
    let name = "Maximiliane von Hohenstein";
    let mut gone = crate::test_support::customer(1, name, "", "");
    gone.archived = true;
    let own = CalendarEntry {
        link: oh3_core::EntryLink::Standalone(Some(gone.id)),
        ..entry(1, 1, TODAY, "10:00", "12:00", "", None)
    };
    let fixture = Fixture {
        directory: Directory::of_customers(vec![gone]),
        ..Fixture::new().mode(mode).entries(vec![own])
    };

    let harness = fixture.harness("de");

    harness.get_by_label(&format!("{name} (gelöscht), 10:00–12:00, A"));
    let marked = format!("{whole} (gelöscht)");
    let shown: Vec<String> = crate::test_support::shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) if text.galley.text() == marked => Some(text.galley.rows[0].text()),
            _ => None,
        })
        .collect();
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert!(
        shown[0].starts_with(&format!("{before}Maxim")) && shown[0].ends_with('…'),
        "{shown:?}"
    );
}
