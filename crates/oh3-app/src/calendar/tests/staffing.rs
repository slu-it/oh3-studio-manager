//! The staffing marks on the day and week grid's blocks (ADR 0018): which blocks are marked, their bars, their hover text
//! and their names.

use super::drag::point;
use super::*;
use crate::staffing_colors::{self, ConflictKind};
use crate::style::BEHIND_OPACITY;
use crate::test_support::shapes;
use oh3_core::{BookingId, EntryLink, PeopleWorking};
use rstest::rstest;

/// Tuesday 15 December 2026, 11:30 in Berlin: Monday is yesterday.
pub(super) fn tuesday() -> Timestamp {
    "2026-12-15T10:30:00Z".parse().unwrap()
}

pub(super) const TUESDAY: Date = date(2026, 12, 15);

/// The Week of all studios with `entries`, one person working, and "Event" (type 1) needing one.
pub(super) fn staffed(entries: Vec<CalendarEntry>) -> Fixture {
    let mut fixture = Fixture::new().entries(entries);
    fixture.types[0].needs_person = true;
    fixture.people = PeopleWorking::new(1);
    fixture
}

/// Entry `n` of the type "Event" in `studio` on `day`.
pub(super) fn event(n: u128, studio: u128, day: Date, start: &str, end: &str, title: &str) -> CalendarEntry {
    entry(n, studio, day, start, end, title, Some(1))
}

/// Shooting in A from 10:00 to 12:00 and Portrait in B from 11:00 to 13:00 on `day`: they overlap from 11:00 to 12:00.
pub(super) fn overlapping(day: Date) -> Vec<CalendarEntry> {
    vec![
        event(1, 1, day, "10:00", "12:00", "Shooting"),
        event(2, 2, day, "11:00", "13:00", "Portrait"),
    ]
}

/// The bounds of every convex polygon painted filled with `color`, in the order painted.
pub(super) fn polygons(harness: &Harness<'static, Fixture>, color: Color32) -> Vec<Rect> {
    shapes(harness)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Path(path) if path.fill == color => Some(Rect::from_points(&path.points)),
            _ => None,
        })
        .collect()
}

pub(super) fn dark(harness: &Harness<'static, Fixture>) -> bool {
    harness.ctx.global_style().visuals.dark_mode
}

pub(super) fn amber(harness: &Harness<'static, Fixture>) -> Color32 {
    staffing_colors::fill(ConflictKind::BackToBack, dark(harness))
}

pub(super) fn red(harness: &Harness<'static, Fixture>) -> Color32 {
    staffing_colors::fill(ConflictKind::Overlap, dark(harness))
}

/// Whether the button `name` (without the suffix) is there with ", Personalkonflikt" at its end, or without it.
pub(super) fn marked(harness: &Harness<'static, Fixture>, name: &str) -> bool {
    let with = harness.query_all_by_label(&format!("{name}, Personalkonflikt")).count();
    let without = harness.query_all_by_label(name).count();
    assert_eq!(with + without, 1, "{name}: {with} marked, {without} not");
    with == 1
}

#[test]
fn both_entries_of_an_overlap_say_so_at_the_end_of_their_names_and_an_entry_needing_nobody_does_not() {
    let mut entries = overlapping(TODAY);
    entries.push(entry(3, 2, TODAY, "10:00", "11:00", "Frei", Some(2)));

    let harness = staffed(entries).harness("de");

    assert!(marked(&harness, "Shooting, 10:00–12:00, A, Event"));
    assert!(marked(&harness, "Portrait, 11:00–13:00, B, Event"));
    assert!(!marked(&harness, "Frei, 10:00–11:00, B, Blockiert"));
}

#[test]
fn the_name_says_staffing_conflict_in_english() {
    let harness = staffed(overlapping(TODAY)).harness("en");

    harness.get_by_label("Shooting, 10:00–12:00, A, Event, staffing conflict");
}

#[test]
fn until_the_number_of_people_working_is_known_nothing_is_marked() {
    let mut fixture = staffed(overlapping(TODAY));
    fixture.people = None;

    let harness = fixture.harness("de");

    assert!(!marked(&harness, "Shooting, 10:00–12:00, A, Event"));
    assert_eq!(polygons(&harness, red(&harness)), []);
}

#[test]
fn yesterdays_blocks_are_not_marked_while_todays_hours_that_are_past_are() {
    let mut entries = overlapping(TODAY);
    entries.extend([
        event(3, 1, TUESDAY, "09:00", "10:00", "Früh"),
        event(4, 2, TUESDAY, "09:30", "10:30", "Später"),
    ]);
    let mut fixture = staffed(entries);
    fixture.now = tuesday();

    let harness = fixture.harness("de");

    assert!(!marked(&harness, "Shooting, 10:00–12:00, A, Event"));
    assert!(!marked(&harness, "Portrait, 11:00–13:00, B, Event"));
    assert!(marked(&harness, "Früh, 09:00–10:00, A, Event"));
    assert!(marked(&harness, "Später, 09:30–10:30, B, Event"));
    let tuesday = rect_of(&harness, Role::Label, "Di 15.12.").x_range();
    let bars = polygons(&harness, red(&harness));
    assert_eq!(bars.len(), 4, "{bars:?}");
    assert!(bars.iter().all(|bar| tuesday.contains(bar.center().x)), "{bars:?}");
}

#[test]
fn an_entry_across_midnight_is_marked_only_on_todays_part() {
    let entries = vec![
        entry_between(1, 1, (TODAY, "23:00"), (TUESDAY, "01:00"), "Nacht", Some(1)),
        entry_between(2, 2, (TODAY, "23:00"), (TUESDAY, "01:00"), "Auch", Some(1)),
    ];
    let mut fixture = staffed(entries).span(24.0);
    fixture.now = tuesday();

    let harness = fixture.harness("de");

    assert!(!marked(&harness, "Nacht, 23:00–24:00, A, Event"));
    assert!(marked(&harness, "Nacht, 00:00–01:00, A, Event"));
    let tuesday = rect_of(&harness, Role::Label, "Di 15.12.").x_range();
    let bars = polygons(&harness, red(&harness));
    assert_eq!(bars.len(), 4, "{bars:?}");
    assert!(bars.iter().all(|bar| tuesday.contains(bar.center().x)), "{bars:?}");
}

#[test]
fn a_studio_page_marks_an_entry_that_overlaps_another_studios() {
    let harness = staffed(overlapping(TODAY)).scope(Scope::Studio(id(1))).harness("de");

    assert!(marked(&harness, "Shooting, 10:00–12:00, A, Event"));
}

#[test]
fn the_overview_marks_an_entry_whose_partners_studio_the_filter_hides() {
    let mut harness = staffed(overlapping(TODAY)).harness("de");

    harness.get_by_role_and_label(Role::CheckBox, "B").click();
    harness.run();

    assert_eq!(
        harness.query_all_by_label_contains("Portrait").count(),
        0,
        "B is hidden"
    );
    assert!(marked(&harness, "Shooting, 10:00–12:00, A, Event"));
}

/// The Week of booking 5's page: Shooting is the booking's own (confirmed), Portrait from another studio overlaps it.
fn on_the_bookings_page() -> Fixture {
    let mut entries = overlapping(TODAY);
    entries[0].link = EntryLink::Booking(BookingId(uuid::Uuid::from_u128(5)));
    let mut fixture = staffed(entries).of_booking(5);
    fixture.directory = Directory::of(
        vec![crate::test_support::customer(1, "Anna", "", "")],
        vec![crate::test_support::booking(5, 1, TODAY)],
    );
    fixture
}

#[test]
fn on_a_bookings_page_the_entry_behind_is_marked_with_bars_mixed_with_the_panel() {
    let fixture = on_the_bookings_page();

    let harness = fixture.harness("de");

    assert!(marked(&harness, "Portrait, 11:00–13:00, B, Event"));
    let panel = harness.ctx.global_style().visuals.panel_fill;
    let behind = panel.lerp_to_gamma(red(&harness), BEHIND_OPACITY);
    let own = rect_of(
        &harness,
        Role::Button,
        "Shooting, 10:00–12:00, A, Event, Buchung bestätigt, Personalkonflikt",
    );
    let other = rect_of(
        &harness,
        Role::Button,
        "Portrait, 11:00–13:00, B, Event, Personalkonflikt",
    );
    let in_block = |bars: Vec<Rect>, block: Rect| bars.len() == 2 && bars.iter().all(|bar| block.contains_rect(*bar));
    assert!(
        in_block(polygons(&harness, red(&harness)), own),
        "the booking's own: full red"
    );
    assert!(in_block(polygons(&harness, behind), other), "the one behind: mixed");
    let tape = staffing_colors::stripe(ConflictKind::Overlap, dark(&harness));
    let mixed = panel.lerp_to_gamma(tape, BEHIND_OPACITY);
    let stripes_in = |color: Color32, block: Rect| {
        polygons(&harness, color)
            .iter()
            .filter(|s| block.contains_rect(**s))
            .count()
    };
    assert!(stripes_in(mixed, other) > 0, "the one behind: stripes mixed too");
    assert_eq!(stripes_in(tape, other), 0, "the one behind: no full-strength stripe");
    assert!(stripes_in(tape, own) > 0, "the booking's own: full strength");
}

#[test]
fn a_block_has_its_bars_inside_its_edges_each_with_its_tape_stripes_painted_before_its_text() {
    // Shooting starts in Pause's break while Portrait runs: it starts too close and overlaps.
    let entries = vec![
        event(1, 1, TODAY, "10:00", "12:00", "Shooting"),
        event(2, 2, TODAY, "11:00", "13:00", "Portrait"),
        event(3, 2, TODAY, "09:00", "10:00", "Pause"),
    ];
    let harness = staffed(entries).span(24.0).harness("de");
    let block = rect_of(
        &harness,
        Role::Button,
        "Shooting, 10:00–12:00, A, Event, Personalkonflikt",
    );

    let ambers = polygons(&harness, amber(&harness));
    let reds = polygons(&harness, red(&harness));

    let top = Rect::from_min_max(block.min, pos2(block.right(), block.top() + 6.0));
    assert!(ambers.contains(&top), "{ambers:?} has no {top:?}");
    let left = reds
        .iter()
        .find(|bar| (bar.left() - block.left()).abs() < 0.01)
        .expect("a red bar at the left edge");
    assert_eq!((left.width(), left.bottom()), (6.0, block.bottom()), "{left:?}");
    // From the 11:00 line, where Portrait starts and the overlap with it.
    let eleven = point(&harness, "Mo 14.12.", "11:00").y;
    assert!(
        (left.top() - eleven).abs() < 0.01,
        "{left:?} starts off the 11:00 line at {eleven}"
    );
    // The amber bar's stripes: black or white, in the bar and on it, 4 pt along its length.
    let tape = staffing_colors::stripe(ConflictKind::BackToBack, dark(&harness));
    let on_top: Vec<Rect> = polygons(&harness, tape)
        .into_iter()
        .filter(|stripe| top.contains_rect(*stripe))
        .collect();
    assert!(on_top.len() >= 5, "{on_top:?}");
    assert!(
        on_top.iter().any(|stripe| (stripe.width() - 10.0).abs() < 0.01),
        "{on_top:?}"
    );
    let order = |found: &dyn Fn(&egui::Shape) -> bool| shapes(&harness).iter().position(found).unwrap();
    let bar = order(&|shape| matches!(shape, egui::Shape::Path(path) if path.fill == amber(&harness)));
    let first_stripe = order(
        &|shape| matches!(shape, egui::Shape::Path(path) if path.fill == tape && top.contains_rect(Rect::from_points(&path.points))),
    );
    let text = order(&|shape| matches!(shape, egui::Shape::Text(text) if text.galley.text() == "Shooting"));
    assert!(
        bar < first_stripe && first_stripe < text,
        "bar {bar}, stripe {first_stripe}, text {text}"
    );
}

#[test]
fn hovering_a_marked_block_names_its_partners_overlaps_first_and_then_how_many_more() {
    // X overlaps O1 and O2, starts in P's break and ends where Q starts.
    let entries = vec![
        event(1, 1, TODAY, "10:00", "12:00", "X"),
        event(2, 2, TODAY, "11:00", "11:30", "O2"),
        event(3, 2, TODAY, "10:00", "10:30", "O1"),
        event(4, 2, TODAY, "09:00", "10:00", "P"),
        event(5, 2, TODAY, "12:00", "13:00", "Q"),
    ];
    let mut harness = staffed(entries).span(24.0).harness("de");
    let block = rect_of(&harness, Role::Button, "X, 10:00–12:00, A, Event, Personalkonflikt");

    harness.hover_at(block.center());
    harness.run_steps(8); // a tooltip waits until the pointer rests

    let text = [
        "Überschneidung mit „O1“ (B, 10:00–10:30)",
        "Überschneidung mit „O2“ (B, 11:00–11:30)",
        "Keine 15 Minuten Pause nach „P“ (B, bis 10:00)",
        "+1 weitere",
    ]
    .join("\n");
    assert_eq!(painted(&harness, &text).len(), 1, "no tooltip {text:?}");
}

/// The directory with the customer of booking 5 and that booking in `status`.
fn directory_with_booking(status: oh3_core::BookingStatus) -> Directory {
    Directory::of(
        vec![crate::test_support::customer(1, "Anna", "", "")],
        vec![crate::test_support::booked(5, 1, TODAY, status, "", "")],
    )
}

#[rstest]
#[case::the_partner_moves_away(|fixture: &mut Fixture| {
    fixture.entries[1] = event(2, 2, TODAY, "14:00", "15:00", "Portrait");
})]
#[case::a_second_person_works(|fixture: &mut Fixture| fixture.people = PeopleWorking::new(2))]
#[case::the_type_needs_nobody_any_more(|fixture: &mut Fixture| fixture.types[0].needs_person = false)]
#[case::the_booking_of_an_entry_is_cancelled(|fixture: &mut Fixture| {
    fixture.directory = directory_with_booking(oh3_core::BookingStatus::Cancelled);
})]
fn the_marks_follow_what_they_are_worked_out_from(#[case] change: fn(&mut Fixture)) {
    let mut entries = overlapping(TODAY);
    entries[0].link = EntryLink::Booking(BookingId(uuid::Uuid::from_u128(5)));
    let mut fixture = staffed(entries);
    fixture.directory = directory_with_booking(oh3_core::BookingStatus::Confirmed);
    let mut harness = fixture.harness("de");
    let marked_blocks =
        |harness: &Harness<'static, Fixture>| harness.query_all_by_label_contains("Personalkonflikt").count();
    assert_eq!(marked_blocks(&harness), 2, "setup");

    change(harness.state_mut());
    harness.run();

    assert_eq!(marked_blocks(&harness), 0);
}

#[test]
fn a_cancelled_bookings_entries_neither_mark_nor_are_marked_on_its_own_page() {
    let booking = |n: u128| EntryLink::Booking(BookingId(uuid::Uuid::from_u128(n)));
    let mut entries = vec![
        event(1, 1, TODAY, "10:00", "12:00", "Shooting"),
        event(2, 2, TODAY, "12:00", "13:00", "Portrait"),
    ];
    entries[0].link = booking(5);
    entries[1].link = booking(6);
    let mut fixture = staffed(entries).of_booking(5);
    fixture.directory = Directory::of(
        vec![crate::test_support::customer(1, "Anna", "", "")],
        vec![
            crate::test_support::booked(5, 1, TODAY, oh3_core::BookingStatus::Cancelled, "", ""),
            crate::test_support::booked(6, 1, TODAY, oh3_core::BookingStatus::Confirmed, "", ""),
        ],
    );

    let harness = fixture.harness("de");

    assert!(!marked(&harness, "Shooting, 10:00–12:00, A, Event, Buchung storniert"));
    assert!(!marked(&harness, "Portrait, 12:00–13:00, B, Event, Buchung bestätigt"));
    assert_eq!(polygons(&harness, amber(&harness)), []);
}

#[test]
fn todays_part_without_bars_has_no_conflict_in_its_name_and_no_hover_text() {
    // Lang overlaps Kurz yesterday only; its part today holds no bar.
    let entries = vec![
        entry_between(1, 1, (TODAY, "20:00"), (TUESDAY, "01:00"), "Lang", Some(1)),
        event(2, 2, TODAY, "21:00", "22:00", "Kurz"),
    ];
    let mut fixture = staffed(entries).span(24.0);
    fixture.now = tuesday();
    let mut harness = fixture.harness("de");
    assert!(!marked(&harness, "Lang, 00:00–01:00, A, Event"));

    let today = rect_of(&harness, Role::Button, "Lang, 00:00–01:00, A, Event");
    harness.hover_at(today.center());
    harness.run_steps(8); // a tooltip waits until the pointer rests

    let tooltips = shapes(&harness)
        .into_iter()
        .filter(|shape| matches!(shape, egui::Shape::Text(text) if text.galley.text().starts_with("Überschneidung")))
        .count();
    assert_eq!(tooltips, 0);
}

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
        crate::booking_status::glyph(oh3_core::BookingStatus::Confirmed),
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
        vec![crate::test_support::customer(1, "Anna", "", "")],
        vec![crate::test_support::booking(5, 1, TODAY)],
    );
    let harness = fixture.harness("de");
    let block = rect_of(&harness, Role::Button, label);

    let icon = text_in(
        &harness,
        block,
        crate::booking_status::glyph(oh3_core::BookingStatus::Confirmed),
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
