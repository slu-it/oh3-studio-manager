//! The warning that nobody is free on the day and week grid's blocks (ADR 0023): which blocks get the red side bars of
//! an overlap, their hover line and their name.

use super::staffing::{event, planning, polygons, red, staffed};
use super::*;
use crate::style::BLOCK_INSET;
use oh3_core::TypePattern;
use oh3_core::{BookingId, EntryLink, StaffingRole};
use oh3_ui::test_support::{booking, customer, kind};

const MONDAY: &str = "Mo 14.12.";
const MIET: &str = "Miet, 10:30–12:00, B, Mietstudio";

/// One person, a break of 30 minutes: Shooting in A (a type that binds) from 10:00 to 11:00 keeps her busy until 11:30.
/// Miet in B from 10:30 to 12:00 has the type "Mietstudio", which needs somebody free.
pub(super) fn rented() -> Fixture {
    rented_between("10:30", "12:00")
}

/// [`rented`] with Miet from `start` to `end`.
pub(super) fn rented_between(start: &str, end: &str) -> Fixture {
    let mut fixture = staffed(vec![
        event(1, 1, TODAY, "10:00", "11:00", "Shooting"),
        entry(2, 2, TODAY, start, end, "Miet", Some(3)),
    ]);
    fixture.planning = Some(planning(1, 30));
    fixture.types.push(kind(3, "Mietstudio", TypePattern::Plain));
    fixture
}

/// The names of the blocks with the end ", Personalkonflikt".
fn marked_names(harness: &Harness<'static, Fixture>) -> Vec<String> {
    harness
        .query_all_by_label_contains("Personalkonflikt")
        .map(|node| node.accesskit_node().label().unwrap_or_default())
        .collect()
}

#[test]
fn a_block_needing_somebody_free_has_red_side_bars_over_the_time_everybody_is_busy() {
    let harness = rented().harness("de");

    let block = rect_of(&harness, Role::Button, &format!("{MIET}, Personalkonflikt"));

    // Busy until 11:30 (the shooting's end and the 30-minute break): from 10:30, where Miet starts, to 11:30.
    let from = point(&harness, MONDAY, "10:30").y + BLOCK_INSET;
    let to = point(&harness, MONDAY, "11:30").y;
    let bars = polygons(&harness, red(&harness));
    assert_eq!(bars.len(), 2, "{bars:?}");
    for bar in &bars {
        assert!(block.contains_rect(*bar), "{bar:?} not in {block:?}");
        assert!(
            (bar.top() - from).abs() < 0.5 && (bar.bottom() - to).abs() < 0.5,
            "{bar:?}"
        );
        assert!((bar.width() - 6.0).abs() < 0.01, "{bar:?}");
    }
    assert!(bars.iter().any(|bar| (bar.left() - block.left()).abs() < 0.01));
    assert!(bars.iter().any(|bar| (bar.right() - block.right()).abs() < 0.01));
    // The shooting that keeps her busy has no conflict itself.
    assert_eq!(marked_names(&harness), [format!("{MIET}, Personalkonflikt")]);
}

#[test]
fn hovering_the_block_says_who_keeps_everybody_busy() {
    let mut harness = rented().harness("de");
    let block = rect_of(&harness, Role::Button, &format!("{MIET}, Personalkonflikt"));

    harness.hover_at(block.center());
    harness.run_steps(8); // a tooltip waits until the pointer rests

    let text = "Niemand frei: „Shooting“ (A, 10:00–11:00)";
    assert_eq!(painted(&harness, text).len(), 1, "no tooltip {text:?}");
}

#[test]
fn the_hover_line_is_english_in_english() {
    let mut harness = rented().harness("en");
    let block = rect_of(&harness, Role::Button, &format!("{MIET}, staffing conflict"));

    harness.hover_at(block.center());
    harness.run_steps(8);

    let text = "Nobody free: \"Shooting\" (A, 10:00–11:00)";
    assert_eq!(painted(&harness, text).len(), 1, "no tooltip {text:?}");
}

#[test]
fn a_block_of_a_marker_type_has_no_bars_and_does_not_count() {
    let mut fixture = rented();
    fixture.types[2].staffing = StaffingRole::Marker;

    let harness = fixture.harness("de");

    assert_eq!(marked_names(&harness), Vec::<String>::new());
    assert_eq!(polygons(&harness, red(&harness)), []);
}

#[test]
fn a_block_without_a_type_has_the_bars_too() {
    let mut fixture = rented();
    fixture.entries[1].kind = None;

    let harness = fixture.harness("de");

    assert_eq!(marked_names(&harness), ["Miet, 10:30–12:00, B, Personalkonflikt"]);
    assert_eq!(polygons(&harness, red(&harness)).len(), 2);
}

#[test]
fn a_second_person_working_leaves_nobody_warned() {
    let mut fixture = rented();
    fixture.planning = Some(planning(2, 30));

    let harness = fixture.harness("de");

    assert_eq!(marked_names(&harness), Vec::<String>::new());
}

#[test]
fn a_block_of_the_booking_of_the_one_who_is_busy_has_no_bars() {
    let link = EntryLink::Booking(BookingId(uuid::Uuid::from_u128(5)));
    let mut fixture = rented();
    fixture.entries[0].link = link;
    fixture.entries[1].link = link;
    fixture.directory = Directory::of(vec![customer(1, "Anna", "", "")], vec![booking(5, 1, TODAY)]);

    let harness = fixture.harness("de");

    assert_eq!(marked_names(&harness), Vec::<String>::new());
}

#[test]
fn the_entries_of_a_cancelled_booking_neither_keep_somebody_busy_nor_are_warned() {
    let link = EntryLink::Booking(BookingId(uuid::Uuid::from_u128(5)));
    let directory = |status| {
        Directory::of(
            vec![customer(1, "Anna", "", "")],
            vec![oh3_ui::test_support::booked(5, 1, TODAY, status, "", "")],
        )
    };
    // The shooting of a cancelled booking keeps nobody busy; the Miet of another booking is not warned by it.
    let mut fixture = rented();
    fixture.entries[0].link = link;
    fixture.directory = directory(oh3_core::BookingStatus::Cancelled);
    let harness = fixture.harness("de");
    assert_eq!(
        marked_names(&harness),
        Vec::<String>::new(),
        "the busy one is cancelled"
    );

    // The Miet of a cancelled booking is drawn on that booking's page, and not warned there.
    let mut fixture = rented().of_booking(5);
    fixture.entries[1].link = link;
    fixture.directory = directory(oh3_core::BookingStatus::Cancelled);
    let harness = fixture.harness("de");
    assert_eq!(
        marked_names(&harness),
        Vec::<String>::new(),
        "the warned one is cancelled"
    );
}

#[test]
fn a_watched_entry_added_in_a_later_frame_is_warned_though_the_bound_ones_are_the_same() {
    let mut fixture = rented();
    let miet = fixture.entries.pop().unwrap();
    let mut harness = fixture.harness("de");
    assert_eq!(marked_names(&harness), Vec::<String>::new(), "setup: nobody is warned");

    harness.state_mut().entries.push(miet);
    harness.run();

    assert_eq!(marked_names(&harness), [format!("{MIET}, Personalkonflikt")]);
}
