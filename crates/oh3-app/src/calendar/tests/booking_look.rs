//! What an entry shows of its booking in the calendar: the status as an icon and in the name, the paler look of a
//! requested one, and nothing at all of a cancelled one.

use super::drag::point;
use super::*;
use crate::calendar::block::{Look, TEXT_PADDING};
use egui::Stroke;
use oh3_core::TypePattern;
use oh3_core::{BookingId, BookingStatus, EntryLink};
use oh3_ui::style::STRIPE_WIDTH;
use oh3_ui::test_support::{booked, customer, filled_rects, press_and_move, shapes};
use oh3_ui::type_patterns;
use oh3_ui::{booking_status, studio_colors};
use rstest::rstest;

const fn link(n: u128) -> EntryLink {
    EntryLink::Booking(BookingId(uuid::Uuid::from_u128(n)))
}

/// Entry `n`, "Shooting" in studio A on Monday from `start` to `end`, of type `kind`, in the booking 5.
pub(super) fn in_booking(n: u128, start: &str, end: &str, kind: Option<u128>) -> CalendarEntry {
    CalendarEntry {
        link: link(5),
        ..entry(n, 1, TODAY, start, end, "Shooting", kind)
    }
}

/// The calendar in `mode` with `entries`, the booking 5 being Anna's and having `status`.
pub(super) fn calendar(mode: CalendarMode, status: BookingStatus, entries: Vec<CalendarEntry>) -> Fixture {
    Fixture {
        directory: Directory::of(
            vec![customer(1, "Anna", "", "")],
            vec![booked(5, 1, TODAY, status, "", "")],
        ),
        ..Fixture::new().mode(mode).entries(entries)
    }
}

/// The places the icon of `status` was painted at.
fn icons(harness: &Harness<'static, Fixture>, status: BookingStatus) -> Vec<(Rect, Color32)> {
    let found = painted(harness, booking_status::glyph(status));
    found.into_iter().map(|(rect, color, _)| (rect, color)).collect()
}

/// The button of the entry whose name starts with "Shooting, ": its name and its rect.
fn shooting(harness: &Harness<'static, Fixture>) -> (String, Rect) {
    let mut found = harness.query_all_by_label_contains("Shooting, ");
    let node = found.next().expect("no entry");
    (node.accesskit_node().label().unwrap_or_default(), node.rect())
}

fn look_of(harness: &Harness<'static, Fixture>, pattern: TypePattern, status: BookingStatus) -> Look {
    let visuals = harness.ctx.global_style().visuals.clone();
    Look::new(StudioColor::Blue, pattern, Some(status), &visuals)
}

#[rstest]
fn a_block_shows_its_bookings_status_at_its_top_right_and_says_it(
    #[values(
        (BookingStatus::Requested, "Buchung angefragt"),
        (BookingStatus::Confirmed, "Buchung bestätigt"),
        (BookingStatus::Editing, "Buchung in Nachbearbeitung"),
        (BookingStatus::Done, "Buchung abgeschlossen")
    )]
    (status, said): (BookingStatus, &str),
    #[values((None, "Shooting"), (Some(1), "Event"))] (kind, first_line): (Option<u128>, &str),
) {
    let entries = vec![in_booking(1, "10:00", "13:00", kind)];
    let harness = calendar(CalendarMode::Week, status, entries).harness("de");

    let (name, block) = shooting(&harness);
    assert!(name.ends_with(&format!(", {said}")), "{name}");
    let icons = icons(&harness, status);
    let [(icon, color)] = icons[..] else {
        panic!("{icons:?}")
    };
    let inside = block.shrink2(TEXT_PADDING);
    assert!((icon.right() - inside.right()).abs() < 0.5, "{icon:?} {inside:?}");
    assert!((icon.top() - inside.top()).abs() < 0.5, "{icon:?} {inside:?}");
    // One and a half times the small text's size, so it reads at a glance; the lines beside it, the first two, make room
    // for it.
    let large = icon_height(&harness, status, 1.5 * oh3_ui::style::SMALL);
    assert!((icon.height() - large).abs() < 0.5, "not {large}: {icon:?}");
    assert_eq!(color, look_of(&harness, TypePattern::Plain, status).mark);
    for text in [first_line, "Shooting", "10:00–13:00"] {
        let (rect, text_color, _) = painted_one(&harness, text);
        assert!(!rect.intersects(icon), "{text} {rect:?} under {icon:?}");
        assert_eq!(text_color, color);
    }
}

#[rstest]
fn a_long_title_is_cut_before_the_icon_beside_it_and_not_below_it(
    #[values(CalendarMode::Week, CalendarMode::Month)] mode: CalendarMode,
) {
    // Narrow letters, so the cut lands within a few points of the room.
    let title = "Illi, Lili, Lilli, Ilil, Lill, Illi, Lili, Lilli, Ilil, Lill, Illi, Lili, Lilli";
    let long = |n, day, kind| CalendarEntry {
        link: link(5),
        ..entry(n, 1, day, "10:00", "13:00", title, kind)
    };
    let typed_day = date(2026, 12, 16);
    let entries = vec![long(1, TODAY, None), long(2, typed_day, Some(1))];
    let harness = calendar(mode, BookingStatus::Done, entries).harness("de");

    let mut icons = icons(&harness, BookingStatus::Done);
    let text = if mode == CalendarMode::Month {
        format!("10:00 {title}")
    } else {
        title.to_owned()
    };
    let mut texts = painted(&harness, &text);
    icons.sort_by(|a, b| a.0.left().total_cmp(&b.0.left()));
    texts.sort_by(|a, b| a.0.left().total_cmp(&b.0.left()));
    assert_eq!((icons.len(), texts.len()), (2, 2));
    for (day, ((icon, _), (text, ..))) in icons.iter().zip(&texts).enumerate() {
        // The title under the type's line begins where the icon ends.
        assert!(!text.intersects(icon.shrink(0.1)), "{text:?} under {icon:?}");
        if mode == CalendarMode::Week {
            // The block's icon is taller than a line of small text: the title under the type's line starts beside it too
            // and is cut before it, as the first line is.
            let gap = icon.left() - text.right();
            assert!((0.0..12.0).contains(&gap), "day {day}: {text:?} {icon:?}");
        }
    }
}

#[rstest]
#[case::on_its_own(EntryLink::Standalone(None))]
#[case::in_a_booking_still_to_come(link(9))]
fn an_entry_without_a_known_booking_has_no_icon_and_says_no_status(
    #[case] link: EntryLink,
    #[values(CalendarMode::Week, CalendarMode::Month)] mode: CalendarMode,
) {
    let alone = CalendarEntry {
        link,
        ..in_booking(1, "10:00", "13:00", None)
    };
    let harness = calendar(mode, BookingStatus::Confirmed, vec![alone]).harness("de");

    for status in BookingStatus::ALL {
        assert_eq!(icons(&harness, status), []);
    }
    assert_eq!(shooting(&harness).0, "Shooting, 10:00–13:00, A");
}

/// The first lines of the blocks of "Shooting", in studio A on Monday beside `others` entries of studio B: what is left of
/// the type or the title in the block's row.
fn cut_lines(harness: &Harness<'static, Fixture>, text: &str) -> Vec<String> {
    let rows = |shape| match shape {
        egui::Shape::Text(shape) if shape.galley.text() == text => Some(shape.galley.rows[0].text()),
        _ => None,
    };
    shapes(harness).into_iter().filter_map(rows).collect()
}

/// How many lanes Monday is split into: how narrow its blocks are, and what the first line shows there.
#[rstest]
#[case::wide(1, "Shooting", true)]
#[case::too_narrow_for_both(3, "S…", false)]
#[case::dots_alone(4, "…", true)]
#[case::dots_alone_in_a_narrower_one(5, "…", true)]
#[case::dots_alone_with_the_small_icon(6, "…", true)]
#[case::too_narrow_for_the_icon(8, "…", false)]
fn in_a_block_too_narrow_for_both_the_text_wins_over_the_icon_and_the_icon_over_dots(
    #[case] lanes: u128,
    #[case] left: &str,
    #[case] icon: bool,
) {
    let status = BookingStatus::Editing;
    let week = |link| {
        let mut entries = vec![CalendarEntry {
            link,
            ..in_booking(1, "10:00", "13:00", None)
        }];
        entries.extend((2..=lanes).map(|n| entry(n, 2, TODAY, "10:00", "13:00", "Other", None)));
        calendar(CalendarMode::Week, status, entries).harness("de")
    };
    // Without a known booking a block shows its text, however little is left of it.
    let unknown = week(link(9));
    assert_eq!(cut_lines(&unknown, "Shooting"), [left]);
    assert_eq!(icons(&unknown, status), []);

    let harness = week(link(5));

    let icons = icons(&harness, status);
    assert_eq!(icons.len(), usize::from(icon));
    let (name, block) = shooting(&harness);
    assert!(name.ends_with(", Buchung in Nachbearbeitung"));
    let alone = icon && left == "…";
    if alone {
        let icon = icons[0].0;
        assert!((icon.center().x - block.center().x).abs() < 0.5, "{icon:?} {block:?}");
        assert!(
            (icon.top() - block.top() - TEXT_PADDING.y).abs() < 0.5,
            "{icon:?} {block:?}"
        );
        assert!(block.x_range().contains(icon.left()) && block.x_range().contains(icon.right()));
    }
    let lines = if alone { vec![] } else { vec![left.to_owned()] };
    assert_eq!(cut_lines(&harness, "Shooting"), lines);
    // "10:00–13:00" is one of "Other" in each of the other lanes too.
    let times = painted(&harness, "10:00–13:00").into_iter();
    let own = times.filter(|(rect, ..)| block.contains(rect.left_top())).count();
    assert_eq!(own, usize::from(!alone), "the time");
}

/// Four entries of the type "Fotoshooting" side by side in the Week, in blocks about 27 points wide: "F…" measured on its own
/// fits a little earlier than egui leaves it when it cuts the name, and what is left decides.
#[rstest]
#[case::dots(880.0, 26.9, "…", true)]
#[case::dots_though_the_first_character_fits(886.0, 27.1, "…", true)]
#[case::dots_up_to_the_last_width(896.0, 27.4, "…", true)]
#[case::the_first_character(898.0, 27.5, "F…", false)]
fn the_icon_stands_for_a_type_of_which_egui_leaves_only_the_dots(
    #[case] window: f32,
    #[case] width: f32,
    #[case] left: &str,
    #[case] alone: bool,
) {
    let status = BookingStatus::Editing;
    let week = |link| {
        let side_by_side = (1..=4).map(|n| CalendarEntry {
            link,
            ..entry(n, 1, TODAY, "10:00", "13:00", "", Some(3))
        });
        let mut fixture = calendar(CalendarMode::Week, status, side_by_side.collect());
        fixture
            .types
            .push(oh3_ui::test_support::kind(3, "Fotoshooting", TypePattern::Plain));
        fixture.harness_sized("de", vec2(window, 700.0))
    };
    // Without a known booking a block shows its text, however little is left of it.
    let unknown = week(link(9));
    for block in unknown.get_all_by_label_contains("Fotoshooting") {
        assert!((block.rect().width() - width).abs() < 0.1, "setup: {:?}", block.rect());
    }
    assert_eq!(cut_lines(&unknown, "Fotoshooting"), [left; 4]);

    let harness = week(link(5));

    let shown = (icons(&harness, status).len(), cut_lines(&harness, "Fotoshooting"));
    let expected = if alone {
        (4, vec![])
    } else {
        (0, vec![left.to_owned(); 4])
    };
    assert_eq!(shown, expected);
}

/// The height of the icon of `status` at the font size `size`.
fn icon_height(harness: &Harness<'static, Fixture>, status: BookingStatus, size: f32) -> f32 {
    let font = egui::FontId::proportional(size);
    let glyph = booking_status::glyph(status).to_owned();
    harness
        .ctx
        .fonts_mut(|fonts| fonts.layout_no_wrap(glyph, font, Color32::WHITE).size().y)
}

/// The icon's size in a block.
#[derive(Debug, Clone, Copy, PartialEq)]
enum IconSize {
    /// One and a half times the small text's size.
    Large,
    /// Three quarters of the small text's size.
    Small,
}

/// The block is half an hour tall at a zoom that makes it `room` points taller than the icon of size `of` under the top
/// padding needs: the large icon where it fits, else the small one, else none. (An hour is never lower than
/// `MIN_HOUR_HEIGHT`, which leaves an hour's block room for the small icon.)
#[rstest]
#[case::the_large_fits(IconSize::Large, 0.5, Some(IconSize::Large))]
#[case::only_the_small_fits(IconSize::Large, -0.5, Some(IconSize::Small))]
#[case::not_even_the_small(IconSize::Small, -0.5, None)]
fn a_block_too_low_for_the_icon_shows_it_smaller_or_leaves_it_out(
    #[case] of: IconSize,
    #[case] room: f32,
    #[case] shown: Option<IconSize>,
) {
    let status = BookingStatus::Editing;
    let week = |hours| {
        let entries = vec![in_booking(1, "10:00", "10:30", None)];
        let fixture = calendar(CalendarMode::Week, status, entries).span(hours);
        // Low enough that the day's 24 hours need not be taller than twice the icon.
        fixture.harness_sized("de", vec2(1000.0, 480.0))
    };
    let tall = week(6.0);
    let body = tall.state().state.hour_height() * 6.0;
    let height = |size| match size {
        IconSize::Large => icon_height(&tall, status, 1.5 * oh3_ui::style::SMALL),
        IconSize::Small => icon_height(&tall, status, 0.75 * oh3_ui::style::SMALL),
    };
    let hour_height = 2.0 * (height(of) + TEXT_PADDING.y + room + 2.0 * oh3_ui::style::BLOCK_INSET);

    let harness = week(body / hour_height);

    let lacking = harness.state().state.hour_height() - hour_height;
    assert!(lacking.abs() < 0.1, "setup: {lacking}");
    let found: Vec<f32> = icons(&harness, status).iter().map(|(icon, _)| icon.height()).collect();
    let expected: Vec<f32> = shown.map(height).into_iter().collect();
    assert_eq!(found.len(), expected.len(), "{found:?}");
    for (found, expected) in found.iter().zip(&expected) {
        assert!((found - expected).abs() < 0.5, "{found} for {expected}");
    }
    assert_eq!(painted(&harness, "Shooting").len(), 1);
}

#[rstest]
fn a_chip_shows_its_bookings_status_before_the_time_and_says_it(
    #[values(
        (BookingStatus::Requested, "Buchung angefragt"),
        (BookingStatus::Confirmed, "Buchung bestätigt"),
        (BookingStatus::Editing, "Buchung in Nachbearbeitung"),
        (BookingStatus::Done, "Buchung abgeschlossen")
    )]
    (status, said): (BookingStatus, &str),
) {
    let entries = vec![in_booking(1, "10:00", "13:00", Some(1))];
    let harness = calendar(CalendarMode::Month, status, entries).harness("de");

    let (name, chip) = shooting(&harness);
    assert_eq!(name, format!("Shooting, 10:00–13:00, A, Event, {said}"));
    let icons = icons(&harness, status);
    let [(icon, color)] = icons[..] else {
        panic!("{icons:?}")
    };
    let (text, text_color, _) = painted_one(&harness, "10:00 Shooting");
    assert!(
        (icon.left() - chip.left() - TEXT_PADDING.x).abs() < 0.5,
        "{icon:?} {chip:?}"
    );
    assert!((icon.center().y - chip.center().y).abs() < 1.0, "{icon:?} {chip:?}");
    assert!((text.left() - icon.right() - 4.0).abs() < 0.5, "{text:?} {icon:?}");
    // A chip is one line of small text: its icon keeps that size.
    assert!(
        (icon.height() - icon_height(&harness, status, oh3_ui::style::SMALL)).abs() < 0.5,
        "{icon:?}"
    );
    assert!(chip.contains_rect(text), "{text:?} out of {chip:?}");
    assert_eq!(elided(&harness, "10:00 Shooting"), [false], "cut though it fits");
    let mark = look_of(&harness, TypePattern::Plain, status).mark;
    assert_eq!((color, text_color), (mark, mark));
}

#[rstest]
#[case::a_character_is_left(308.0, "1…")]
#[case::only_dots_are_left(233.0, "…")]
fn a_chip_too_narrow_for_the_icon_and_a_character_shows_the_text_alone(#[case] window: f32, #[case] left: &str) {
    let entries = vec![in_booking(1, "10:00", "13:00", None)];
    let fixture = calendar(CalendarMode::Month, BookingStatus::Editing, entries);
    let harness = fixture.harness_sized("de", vec2(window, 700.0));

    assert_eq!(icons(&harness, BookingStatus::Editing), []);
    assert_eq!(cut_lines(&harness, "10:00 Shooting"), [left]);
}

/// The outlines painted in `color`: their rects and widths.
fn outlines(harness: &Harness<'static, Fixture>, color: Color32) -> Vec<(Rect, f32)> {
    let outline = |shape| match shape {
        egui::Shape::Rect(rect) if rect.stroke.color == color => Some((rect.rect, rect.stroke.width)),
        _ => None,
    };
    shapes(harness).into_iter().filter_map(outline).collect()
}

#[rstest]
fn an_entry_of_a_requested_booking_is_drawn_paler_with_an_outline_over_its_stripes(
    #[values(CalendarMode::Week, CalendarMode::Month)] mode: CalendarMode,
) {
    let status = BookingStatus::Requested;
    let harness = calendar(mode, status, vec![in_booking(1, "10:00", "13:00", Some(2))]).harness("de");

    let (_, rect) = shooting(&harness);
    let visuals = harness.ctx.global_style().visuals.clone();
    let full = studio_colors::fill(StudioColor::Blue, visuals.dark_mode);
    let pale = visuals.panel_fill.lerp_to_gamma(full, 0.45);
    assert_eq!(filled_rects(&harness, pale), [rect]);
    assert_eq!(outlines(&harness, full), [(rect, 1.5)]);
    let stripe = type_patterns::color(pale, visuals.strong_text_color());
    let shapes = shapes(&harness);
    let last_stripe = shapes.iter().rposition(|shape| {
        matches!(shape, egui::Shape::LineSegment { stroke, .. } if stroke.color == stripe && stroke.width == STRIPE_WIDTH)
    });
    let outline = shapes
        .iter()
        .position(|shape| matches!(shape, egui::Shape::Rect(rect) if rect.stroke.color == full));
    assert!(last_stripe.is_some(), "no stripes");
    assert!(last_stripe < outline, "the stripes cover the outline");
}

#[test]
fn an_entry_of_a_cancelled_booking_has_dashes_all_around_inside_its_edge_on_the_bookings_page() {
    let mut fixture = calendar(
        CalendarMode::Day,
        BookingStatus::Cancelled,
        vec![in_booking(1, "10:00", "13:00", None)],
    );
    fixture.booking = Some(BookingId(uuid::Uuid::from_u128(5)));
    let harness = fixture.harness("de");

    let (_, rect) = shooting(&harness);
    let visuals = harness.ctx.global_style().visuals.clone();
    let full = studio_colors::fill(StudioColor::Blue, visuals.dark_mode);
    assert_eq!(
        filled_rects(&harness, visuals.panel_fill.lerp_to_gamma(full, 0.6)),
        [rect]
    );
    assert_eq!(outlines(&harness, full), [], "a whole outline");
    let dashes: Vec<[Pos2; 2]> = shapes(&harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::LineSegment { points, stroke } if stroke == Stroke::new(1.5, full) => Some(points),
            _ => None,
        })
        .collect();
    // The middle of the outline, half its width inside the edge.
    let middle = rect.shrink(0.75);
    let on = |a: f32, b: f32| (a - b).abs() < 0.01;
    for (side, at) in [("left", middle.left()), ("right", middle.right())] {
        let length: f32 = dashes
            .iter()
            .filter(|[a, b]| on(a.x, at) && on(b.x, at))
            .map(|[a, b]| a.distance(*b))
            .sum();
        let share = length / middle.height();
        assert!((0.4..0.75).contains(&share), "{side}: {share}");
    }
    for (side, at) in [("top", middle.top()), ("bottom", middle.bottom())] {
        let length: f32 = dashes
            .iter()
            .filter(|[a, b]| on(a.y, at) && on(b.y, at))
            .map(|[a, b]| a.distance(*b))
            .sum();
        let share = length / middle.width();
        assert!((0.4..0.75).contains(&share), "{side}: {share}");
    }
    assert!(
        dashes.iter().flatten().all(|point| rect.contains(*point)),
        "{dashes:?} out of {rect:?}"
    );
}

#[test]
fn a_requested_bookings_entry_keeps_its_look_at_the_place_it_is_dragged_to() {
    let status = BookingStatus::Requested;
    let entries = vec![in_booking(1, "10:00", "12:00", None)];
    let mut harness = calendar(CalendarMode::Week, status, entries).harness("de");
    let full = studio_colors::fill(StudioColor::Blue, harness.ctx.global_style().visuals.dark_mode);
    let (from, to) = (
        point(&harness, "Mo 14.12.", "11:00"),
        point(&harness, "Mo 14.12.", "15:00"),
    );

    press_and_move(&mut harness, from, to);

    let preview = outlines(&harness, full);
    assert_eq!(preview.len(), 1, "{preview:?}");
    assert!(preview[0].0.contains(to), "{preview:?} not at {to:?}");
}

#[rstest]
fn a_cancelled_bookings_entries_are_in_no_calendar(
    #[values(CalendarMode::Day, CalendarMode::Week, CalendarMode::Month)] mode: CalendarMode,
    #[values(Scope::Combined, Scope::Studio(id(1)))] scope: Scope,
) {
    // The list of entries still has it: the worker's next one, which leaves it out, is yet to come.
    let other = entry(2, 1, TODAY, "14:00", "15:00", "Other", None);
    let entries = vec![in_booking(1, "10:00", "13:00", None), other];
    let harness = calendar(mode, BookingStatus::Cancelled, entries)
        .scope(scope)
        .harness("de");

    harness.get_by_role_and_label(Role::Button, "Other, 14:00–15:00, A");
    assert_eq!(harness.query_all_by_label_contains("Shooting").count(), 0);
    if mode == CalendarMode::Month {
        harness.get_by_role_and_label(Role::Button, "Montag, 14. Dezember 2026, 1 Eintrag");
    }
}

#[rstest]
#[case::its_own_page(5, 1)]
#[case::another_bookings_page(6, 0)]
fn a_cancelled_bookings_entries_are_in_the_calendar_of_its_own_page_only(#[case] page: u128, #[case] shown: usize) {
    let entries = vec![in_booking(1, "10:00", "13:00", None)];
    for mode in [CalendarMode::Day, CalendarMode::Month] {
        let mut fixture = calendar(mode, BookingStatus::Cancelled, entries.clone());
        fixture.booking = Some(BookingId(uuid::Uuid::from_u128(page)));
        let harness = fixture.harness("de");

        let found = harness.query_all_by_label_contains("Shooting, 10:00–13:00, A, Buchung storniert");
        assert_eq!(found.count(), shown, "{mode:?}");
    }
}

#[rstest]
#[case::cancelled_elsewhere(None, false)]
#[case::on_the_bookings_page(Some(5), true)]
fn a_booking_cancelled_during_a_drag_ends_it(#[case] page: Option<u128>, #[case] drops: bool) {
    let entries = vec![in_booking(1, "10:00", "12:00", None)];
    let mut fixture = calendar(CalendarMode::Week, BookingStatus::Confirmed, entries);
    fixture.booking = page.map(|n| BookingId(uuid::Uuid::from_u128(n)));
    let mut harness = fixture.harness("de");
    let (from, to) = (
        point(&harness, "Mo 14.12.", "11:00"),
        point(&harness, "Mo 14.12.", "15:00"),
    );
    press_and_move(&mut harness, from, to);
    assert_eq!(painted(&harness, "14:00–16:00").len(), 1, "setup: no preview");

    let cancelled = booked(5, 1, TODAY, BookingStatus::Cancelled, "", "");
    harness.state_mut().directory.replace_bookings(vec![cancelled]);
    harness.run();

    assert_eq!(
        painted(&harness, "14:00–16:00").len(),
        usize::from(drops),
        "the preview"
    );
    oh3_ui::test_support::pointer_button(&mut harness, to, false);
    assert_eq!(
        harness.state().actions.len(),
        usize::from(drops),
        "{:?}",
        harness.state().actions
    );
}
