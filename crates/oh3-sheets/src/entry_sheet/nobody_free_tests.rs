//! The staffing warning for a draft that needs somebody free (ADR 0023): when the box shows and its "Nobody free" lines.

use super::logic::{Shares, partners};
use super::staffing_tests::{World, draft_of, staffed};
use super::tests::{DAY, entry};
use oh3_core::{BookingId, BookingStatus, EntryConflicts, EntryDraft, EntryId, EntryLink};
use oh3_ui::test_support::booked;
use rstest::rstest;

/// Shooting (11:00 to 12:30, a type that binds, in studio A): with the break of 15 minutes it keeps the one person
/// working busy until 12:45, so nobody is free for a draft from 12:00 to 13:00.
fn busy() -> World {
    World::new(vec![staffed(10, 1, ("11:00", "12:30"), "Shooting")])
}

#[rstest]
#[case::a_type_that_needs_somebody_free(Some(3))]
#[case::no_type(None)]
#[case::a_type_that_is_not_there(Some(9))]
fn a_draft_needing_somebody_free_gets_the_line_of_the_one_keeping_everybody_busy(#[case] kind: Option<u128>) {
    let lines = busy().lines(None, &draft_of(kind), None);

    assert_eq!(lines, ["Niemand frei: 11:00–12:30 Shooting, A"]);
}

#[test]
fn the_line_is_english_in_english() {
    let mut world = busy();
    world.locale = "en";

    assert_eq!(
        world.lines(None, &draft_of(Some(3)), None),
        ["Nobody free: 11:00–12:30 Shooting, A"]
    );
}

#[test]
fn a_draft_of_a_marker_type_has_no_box_while_one_of_a_type_that_binds_still_overlaps() {
    let world = busy();

    assert_eq!(world.lines(None, &draft_of(Some(2)), None), Vec::<String>::new());
    assert_eq!(
        world.lines(None, &draft_of(Some(1)), None),
        ["Überschneidung: 11:00–12:30 Shooting, A"]
    );
}

#[test]
fn a_draft_of_the_booking_of_the_one_keeping_somebody_busy_is_not_warned() {
    let link = EntryLink::Booking(BookingId(uuid::Uuid::from_u128(5)));
    let mut shooting = staffed(10, 1, ("11:00", "12:30"), "Shooting");
    shooting.link = link;
    let mut world = World::new(vec![shooting]);
    world
        .directory
        .replace_bookings(vec![booked(5, 1, DAY, BookingStatus::Confirmed, "", "")]);
    let draft = EntryDraft {
        link,
        ..draft_of(Some(3))
    };

    assert_eq!(world.lines(None, &draft, None), Vec::<String>::new());
}

#[test]
fn with_a_second_person_working_nobody_is_warned_of_not_having_somebody_free() {
    let mut world = busy();
    world.planning = Some(crate::tests::working(2));

    assert_eq!(world.lines(None, &draft_of(Some(3)), None), Vec::<String>::new());
}

#[test]
fn a_watched_entry_among_the_entries_is_no_partner_of_a_draft() {
    // Miete (type 3) is watched: it keeps nobody busy, so a binding draft overlapping it has no line.
    let mut miete = entry(10, 1, "12:30", "13:30", "Miete");
    miete.kind = Some(oh3_ui::test_support::type_id(3));
    let world = World::new(vec![miete]);

    assert_eq!(world.lines(None, &draft_of(Some(1)), None), Vec::<String>::new());
}

#[test]
fn the_partners_come_overlaps_first_then_those_keeping_everybody_busy_then_the_short_breaks() {
    let entries = [
        staffed(21, 1, ("13:00", "14:00"), "B"),
        staffed(20, 1, ("12:00", "13:00"), "A"),
        staffed(22, 1, ("11:00", "12:00"), "C"),
        staffed(23, 1, ("10:00", "11:00"), "D"),
    ];
    let id = |n: u128| EntryId(uuid::Uuid::from_u128(n));
    let conflicts = EntryConflicts {
        overlap_partners: vec![id(23)],
        no_one_free_partners: vec![id(22), id(20)],
        ends_too_close: vec![id(21)],
        ..EntryConflicts::default()
    };

    let found: Vec<_> = partners(&conflicts, &entries)
        .iter()
        .map(|(entry, shares)| (entry.id, *shares))
        .collect();

    assert_eq!(
        found,
        [
            (id(23), Shares::Overlap),
            (id(22), Shares::NoOneFree),
            (id(20), Shares::NoOneFree),
            (id(21), Shares::TooClose),
        ]
    );
}
