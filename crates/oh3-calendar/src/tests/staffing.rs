//! The staffing marks on the day and week grid's blocks (ADR 0018): which blocks are marked, their bars, their hover text
//! and their names.

use super::*;
use crate::style::BEHIND_OPACITY;
use oh3_core::{BookingId, BreakLength, EntryLink, PeopleWorking, Planning, StaffingRole};
use oh3_ui::staffing_colors::{self, ConflictKind};
use oh3_ui::test_support::shapes;
use rstest::rstest;

/// Tuesday 15 December 2026, 11:30 in Berlin: Monday is yesterday.
pub(super) fn tuesday() -> Timestamp {
    "2026-12-15T10:30:00Z".parse().unwrap()
}

pub(super) const TUESDAY: Date = date(2026, 12, 15);

/// The Week of all studios with `entries`, one person working with a break of 15 minutes, and "Event" (type 1) binding
/// one.
pub(super) fn staffed(entries: Vec<CalendarEntry>) -> Fixture {
    let mut fixture = Fixture::new().entries(entries);
    fixture.types[0].staffing = StaffingRole::Binds;
    fixture.planning = Some(planning(1, 15));
    fixture
}

/// `people` working and a break of `minutes`.
pub(super) fn planning(people: u8, minutes: u8) -> Planning {
    Planning {
        people: PeopleWorking::new(people).unwrap(),
        break_length: BreakLength::new(minutes).unwrap(),
        ..Planning::default()
    }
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
    let mut fixture = staffed(entries);
    fixture.types[1].staffing = StaffingRole::Marker;

    let harness = fixture.harness("de");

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
    fixture.planning = None;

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
pub(super) fn on_the_bookings_page() -> Fixture {
    let mut entries = overlapping(TODAY);
    entries[0].link = EntryLink::Booking(BookingId(uuid::Uuid::from_u128(5)));
    let mut fixture = staffed(entries).of_booking(5);
    fixture.directory = Directory::of(
        vec![oh3_ui::test_support::customer(1, "Anna", "", "")],
        vec![oh3_ui::test_support::booking(5, 1, TODAY)],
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
        vec![oh3_ui::test_support::customer(1, "Anna", "", "")],
        vec![oh3_ui::test_support::booked(5, 1, TODAY, status, "", "")],
    )
}

#[rstest]
#[case::the_partner_moves_away(|fixture: &mut Fixture| {
    fixture.entries[1] = event(2, 2, TODAY, "14:00", "15:00", "Portrait");
})]
#[case::a_second_person_works(|fixture: &mut Fixture| fixture.planning = Some(planning(2, 15)))]
#[case::the_type_binds_nobody_any_more(|fixture: &mut Fixture| fixture.types[0].staffing = StaffingRole::NeedsFree)]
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
        vec![oh3_ui::test_support::customer(1, "Anna", "", "")],
        vec![
            oh3_ui::test_support::booked(5, 1, TODAY, oh3_core::BookingStatus::Cancelled, "", ""),
            oh3_ui::test_support::booked(6, 1, TODAY, oh3_core::BookingStatus::Confirmed, "", ""),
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

fn booking_link(n: u128) -> EntryLink {
    EntryLink::Booking(BookingId(uuid::Uuid::from_u128(n)))
}

/// Shooting in A from 10:00 to 12:00 in booking 5 and Portrait in B from 12:00 in booking `second`, both bookings
/// confirmed.
fn back_to_back_in_bookings(second: u128) -> Fixture {
    let mut entries = vec![
        event(1, 1, TODAY, "10:00", "12:00", "Shooting"),
        event(2, 2, TODAY, "12:00", "13:00", "Portrait"),
    ];
    entries[0].link = booking_link(5);
    entries[1].link = booking_link(second);
    let mut fixture = staffed(entries);
    fixture.directory = Directory::of(
        vec![oh3_ui::test_support::customer(1, "Anna", "", "")],
        vec![
            oh3_ui::test_support::booked(5, 1, TODAY, oh3_core::BookingStatus::Confirmed, "", ""),
            oh3_ui::test_support::booked(6, 1, TODAY, oh3_core::BookingStatus::Confirmed, "", ""),
        ],
    );
    fixture
}

/// Whether Shooting and Portrait of [`back_to_back_in_bookings`] are marked.
fn back_to_back_marked(harness: &Harness<'static, Fixture>) -> [bool; 2] {
    [
        marked(harness, "Shooting, 10:00–12:00, A, Event, Buchung bestätigt"),
        marked(harness, "Portrait, 12:00–13:00, B, Event, Buchung bestätigt"),
    ]
}

/// One booking's entries follow each other without a break, two bookings' need one.
#[rstest]
#[case::one_booking(5, false)]
#[case::two_bookings(6, true)]
fn entries_of_one_booking_back_to_back_are_not_marked(#[case] second: u128, #[case] marks: bool) {
    let harness = back_to_back_in_bookings(second).harness("de");

    assert_eq!(back_to_back_marked(&harness), [marks, marks]);
    assert_eq!(polygons(&harness, amber(&harness)).len(), if marks { 2 } else { 0 });
}

#[test]
fn moving_an_entry_into_the_other_ones_booking_takes_the_kept_marks_away() {
    let mut harness = back_to_back_in_bookings(6).harness("de");
    assert_eq!(back_to_back_marked(&harness), [true, true], "setup");

    harness.state_mut().entries[1].link = booking_link(5);
    harness.run();

    assert_eq!(back_to_back_marked(&harness), [false, false]);
}

/// Shooting in A from 10:00 to 11:00 and Portrait in B from 11:15: a quarter of an hour apart (the grid's step).
fn a_quarter_apart() -> Vec<CalendarEntry> {
    vec![
        event(1, 1, TODAY, "10:00", "11:00", "Shooting"),
        event(2, 2, TODAY, "11:15", "12:30", "Portrait"),
    ]
}

/// Whether Shooting and Portrait of [`a_quarter_apart`] say so at the end of their names, and their amber bars.
fn a_quarter_apart_marks(harness: &Harness<'static, Fixture>) -> ([bool; 2], usize) {
    (
        [
            marked(harness, "Shooting, 10:00–11:00, A, Event"),
            marked(harness, "Portrait, 11:15–12:30, B, Event"),
        ],
        polygons(harness, amber(harness)).len(),
    )
}

#[rstest]
#[case::a_quarter_of_an_hour(15, ([false, false], 0))]
#[case::half_an_hour(30, ([true, true], 2))]
fn an_entry_starting_within_the_break_the_calendar_is_given_is_marked_back_to_back(
    #[case] minutes: u8,
    #[case] expected: ([bool; 2], usize),
) {
    let mut fixture = staffed(a_quarter_apart());
    fixture.planning = Some(planning(1, minutes));

    let harness = fixture.harness("de");

    assert_eq!(a_quarter_apart_marks(&harness), expected);
}

#[test]
fn a_longer_break_alone_marks_the_start_it_now_cuts() {
    let mut harness = staffed(a_quarter_apart()).harness("de");
    assert_eq!(a_quarter_apart_marks(&harness), ([false, false], 0), "setup");

    harness.state_mut().planning = Some(planning(1, 30));
    harness.run();

    assert_eq!(a_quarter_apart_marks(&harness), ([true, true], 2));
}

#[test]
fn the_hover_text_says_the_minutes_of_the_break_the_calendar_is_given() {
    let entries = vec![
        event(1, 1, TODAY, "10:00", "12:00", "X"),
        event(4, 2, TODAY, "09:00", "09:30", "P"),
    ];
    let mut fixture = staffed(entries);
    fixture.planning = Some(planning(1, 45));
    let mut harness = fixture.span(24.0).harness("de");
    let block = rect_of(&harness, Role::Button, "X, 10:00–12:00, A, Event, Personalkonflikt");

    harness.hover_at(block.center());
    harness.run_steps(8); // a tooltip waits until the pointer rests

    let text = "Keine 45 Minuten Pause nach „P“ (B, bis 09:30)";
    assert_eq!(painted(&harness, text).len(), 1, "no tooltip {text:?}");
}
