//! Store tests for booking types, bookings, the watch and the counts, with a real database.

use super::tests::{events, raw, start};
use super::*;
use crate::test_support::name;
use jiff::Timestamp;
use oh3_core::{BookingDetails, RawDetails};
use rstest::rstest;
use std::sync::mpsc::Receiver;

fn range(start: &str, end: &str) -> TimeRange {
    let at = |text: &str| -> Timestamp { text.parse().unwrap() };
    TimeRange::new(at(start), at(end)).unwrap()
}

/// All of 2026: holds every booking of these tests.
pub(super) fn everything() -> TimeRange {
    range("2026-01-01T00:00:00Z", "2027-01-01T00:00:00Z")
}

/// A day of 2026-03 (UTC midnight to midnight), by its day of month.
fn day(of_march: u8) -> TimeRange {
    let start: Timestamp = format!("2026-03-{of_march:02}T00:00:00Z").parse().unwrap();
    TimeRange::new(start, start + jiff::SignedDuration::from_hours(24)).unwrap()
}

/// A booking of `studio` at `hour` o'clock (UTC) of `of_march`, one hour long, with `title` to tell it apart.
fn new_booking(studio: StudioId, kind: Option<BookingTypeId>, title: &str, of_march: u8, hour: u8) -> NewBooking {
    NewBooking {
        studio,
        kind,
        time: range(
            &format!("2026-03-{of_march:02}T{hour:02}:00:00Z"),
            &format!("2026-03-{of_march:02}T{:02}:00:00Z", hour + 1),
        ),
        details: BookingDetails::parse(&RawDetails {
            title: title.to_owned(),
            ..RawDetails::default()
        })
        .unwrap(),
    }
}

fn titles(bookings: &[Booking]) -> Vec<&str> {
    bookings.iter().map(|booking| booking.details.title()).collect()
}

fn type_names(types: &[BookingType]) -> Vec<&str> {
    types.iter().map(|kind| kind.name.as_str()).collect()
}

/// A database with one studio, the five seed types and the bookings A (day 30, 08:00, first type), B (day 30, 10:00,
/// first type), C (day 31, 10:00, no type) and D (day 2 of April, no type; outside every `day()` range).
struct Fixture {
    tmp: tempfile::TempDir,
    studio: Studio,
    types: Vec<BookingType>,
    bookings: Vec<Booking>,
}

impl Fixture {
    fn new() -> Fixture {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in(tmp.path()).unwrap();
        let studio = db.add_studio(&name("S"), StudioColor::Blue).unwrap();
        let types = db.booking_types().unwrap();
        let first = Some(types[0].id);
        let bookings = [
            new_booking(studio.id, first, "A", 30, 8),
            new_booking(studio.id, first, "B", 30, 10),
            new_booking(studio.id, None, "C", 31, 10),
        ]
        .iter()
        .map(|booking| db.add_booking(booking).unwrap())
        .collect();
        let later = NewBooking {
            time: range("2026-04-02T10:00:00Z", "2026-04-02T11:00:00Z"),
            ..new_booking(studio.id, None, "D", 30, 8)
        };
        let mut fixture = Fixture {
            tmp,
            studio,
            types,
            bookings,
        };
        fixture.bookings.push(db.add_booking(&later).unwrap());
        fixture
    }

    /// Starts the worker on the fixture's database and drains the start events.
    fn start(&self) -> (Store, Receiver<()>) {
        let (store, signals) = start(Database::open_in(self.tmp.path()).unwrap());
        events(&store, &signals, 2);
        (store, signals)
    }

    /// Starts the worker, watches `watch` and drains the answer.
    fn start_watching(&self, watch: Watch) -> (Store, Receiver<()>) {
        let (store, signals) = self.start();
        store.send(StoreCommand::Watch(watch));
        events(&store, &signals, 1);
        (store, signals)
    }
}

/// A watch of the calendar range only.
fn calendar(range: TimeRange) -> Watch {
    Watch {
        calendar: Some(range),
        sheet_day: None,
    }
}

#[rstest]
#[case::add_type(
    |_: &Fixture| StoreCommand::AddType(TypeName::parse("Neu").unwrap(), true),
    &["Fotoshooting", "Mietstudio", "All-You-Can-Shoot", "Blockiert", "Event", "Neu"],
    &["A", "B", "C"],
)]
#[case::update_type(
    |f: &Fixture| StoreCommand::UpdateType(f.types[0].id, TypeName::parse("Shoot").unwrap(), true),
    &["Shoot", "Mietstudio", "All-You-Can-Shoot", "Blockiert", "Event"],
    &["A", "B", "C"],
)]
#[case::delete_type(
    |f: &Fixture| StoreCommand::DeleteType(f.types[4].id),
    &["Fotoshooting", "Mietstudio", "All-You-Can-Shoot", "Blockiert"],
    &["A", "B", "C"],
)]
#[case::reorder_types(
    |f: &Fixture| StoreCommand::ReorderTypes(f.types.iter().rev().map(|kind| kind.id).collect()),
    &["Event", "Blockiert", "All-You-Can-Shoot", "Mietstudio", "Fotoshooting"],
    &["A", "B", "C"],
)]
#[case::update_booking(
    |f: &Fixture| StoreCommand::UpdateBooking(f.bookings[0].id, Box::new(new_booking(f.studio.id, None, "A2", 31, 6))),
    &["Fotoshooting", "Mietstudio", "All-You-Can-Shoot", "Blockiert", "Event"],
    &["B", "A2", "C"],
)]
#[case::delete_booking(
    |f: &Fixture| StoreCommand::DeleteBooking(f.bookings[0].id),
    &["Fotoshooting", "Mietstudio", "All-You-Can-Shoot", "Blockiert", "Event"],
    &["B", "C"],
)]
fn each_new_command_is_executed_and_studios_types_and_watched_bookings_sent(
    #[case] command: fn(&Fixture) -> StoreCommand,
    #[case] expected_types: &[&str],
    #[case] expected_bookings: &[&str],
) {
    let fixture = Fixture::new();
    let watch = calendar(range("2026-03-30T00:00:00Z", "2026-04-01T00:00:00Z"));
    let (store, signals) = fixture.start_watching(watch);

    store.send(command(&fixture));

    let events = events(&store, &signals, 3);
    let [
        StoreEvent::Studios(studios),
        StoreEvent::BookingTypes(types),
        StoreEvent::Bookings(answered, bookings),
    ] = events.as_slice()
    else {
        panic!("expected studios, types and bookings, got {events:?}");
    };
    assert_eq!(studios, std::slice::from_ref(&fixture.studio));
    assert_eq!(type_names(types), expected_types);
    assert_eq!(*answered, watch);
    assert_eq!(titles(bookings), expected_bookings);
}

#[rstest]
#[case::unknown_type_deleted(
    |_: &Fixture| StoreCommand::DeleteType(BookingTypeId(uuid::Uuid::from_u128(77))),
    StorageError::BookingTypeNotFound { id: BookingTypeId(uuid::Uuid::from_u128(77)) },
)]
#[case::duplicate_type_name(
    |_: &Fixture| StoreCommand::AddType(TypeName::parse("event").unwrap(), false),
    StorageError::DuplicateTypeName { name: "event".to_owned() },
)]
#[case::unknown_booking_dragged(
    |f: &Fixture| StoreCommand::UpdateBooking(BookingId(uuid::Uuid::from_u128(79)), Box::new(new_booking(f.studio.id, None, "X", 30, 9))),
    StorageError::BookingNotFound { id: BookingId(uuid::Uuid::from_u128(79)) },
)]
#[case::unknown_booking_deleted(
    |_: &Fixture| StoreCommand::DeleteBooking(BookingId(uuid::Uuid::from_u128(78))),
    StorageError::BookingNotFound { id: BookingId(uuid::Uuid::from_u128(78)) },
)]
fn a_failing_new_command_sends_the_failure_then_the_unchanged_lists(
    #[case] command: fn(&Fixture) -> StoreCommand,
    #[case] error: StorageError,
) {
    let fixture = Fixture::new();
    let watch = calendar(everything());
    let (store, signals) = fixture.start_watching(watch);

    store.send(command(&fixture));

    assert_eq!(
        events(&store, &signals, 4),
        vec![
            StoreEvent::Failed(Failure::new(FailureKind::Save, error)),
            StoreEvent::Studios(vec![fixture.studio.clone()]),
            StoreEvent::BookingTypes(fixture.types.clone()),
            StoreEvent::Bookings(watch, fixture.bookings.clone()),
        ]
    );
}

const ATTEMPT: SaveId = SaveId(7);

#[rstest]
#[case::add(
    |f: &Fixture| (None, new_booking(f.studio.id, None, "N", 30, 20)),
    &["A", "B", "N", "C"],
)]
#[case::update(
    |f: &Fixture| (Some(f.bookings[0].id), new_booking(f.studio.id, None, "A2", 31, 6)),
    &["B", "A2", "C"],
)]
fn a_saved_booking_is_answered_with_its_attempt_before_the_lists(
    #[case] save: fn(&Fixture) -> (Option<BookingId>, NewBooking),
    #[case] expected_bookings: &[&str],
) {
    let fixture = Fixture::new();
    let watch = calendar(range("2026-03-30T00:00:00Z", "2026-04-01T00:00:00Z"));
    let (store, signals) = fixture.start_watching(watch);
    let (editing, booking) = save(&fixture);

    store.send(StoreCommand::SaveBooking {
        save: ATTEMPT,
        editing,
        booking: Box::new(booking),
    });

    let events = events(&store, &signals, 4);
    let [
        StoreEvent::BookingSaved(answered, result),
        StoreEvent::Studios(_),
        StoreEvent::BookingTypes(_),
        StoreEvent::Bookings(_, bookings),
    ] = events.as_slice()
    else {
        panic!("expected the answer, then studios, types and bookings, got {events:?}");
    };
    assert_eq!((*answered, result), (ATTEMPT, &Ok(())));
    assert_eq!(titles(bookings), expected_bookings);
}

#[test]
fn a_save_the_database_refuses_is_answered_as_failed_and_is_no_save_failure_for_the_banner() {
    let fixture = Fixture::new();
    let watch = calendar(everything());
    let (store, signals) = fixture.start_watching(watch);
    let gone = BookingId(uuid::Uuid::from_u128(80));

    store.send(StoreCommand::SaveBooking {
        save: ATTEMPT,
        editing: Some(gone),
        booking: Box::new(new_booking(fixture.studio.id, None, "X", 30, 9)),
    });

    let error = StorageError::BookingNotFound { id: gone };
    assert_eq!(
        events(&store, &signals, 4),
        vec![
            StoreEvent::BookingSaved(ATTEMPT, Err(Failure::new(FailureKind::Save, error))),
            StoreEvent::Studios(vec![fixture.studio.clone()]),
            StoreEvent::BookingTypes(fixture.types.clone()),
            StoreEvent::Bookings(watch, fixture.bookings.clone()),
        ]
    );
}

#[test]
fn a_command_without_a_watched_range_sends_no_bookings() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start();
    store.send(StoreCommand::DeleteBooking(fixture.bookings[0].id));
    assert_eq!(events(&store, &signals, 2).len(), 2, "studios and types");

    // The next answer is the count's: no bookings event came in between.
    store.send(StoreCommand::CountBookings(CountOf::Studio(fixture.studio.id)));

    assert_eq!(
        events(&store, &signals, 1),
        vec![StoreEvent::BookingCount(CountOf::Studio(fixture.studio.id), 3)]
    );
}

#[rstest]
#[case::only_the_calendar(calendar(day(30)), &["A", "B"])]
#[case::only_the_sheet_day(Watch { calendar: None, sheet_day: Some(day(31)) }, &["C"])]
#[case::both_overlapping_each_booking_once(
    Watch { calendar: Some(range("2026-03-30T00:00:00Z", "2026-04-01T00:00:00Z")), sheet_day: Some(day(30)) },
    &["A", "B", "C"],
)]
#[case::both_disjoint_merged_in_start_order(
    Watch { calendar: Some(day(31)), sheet_day: Some(day(30)) },
    &["A", "B", "C"],
)]
#[case::both_hitting_the_same_booking(
    Watch { calendar: Some(range("2026-03-30T10:30:00Z", "2026-03-30T12:00:00Z")), sheet_day: Some(range("2026-03-30T10:00:00Z", "2026-03-30T10:15:00Z")) },
    &["B"],
)]
fn a_watch_is_answered_with_the_bookings_of_its_ranges(#[case] watch: Watch, #[case] expected: &[&str]) {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start();

    store.send(StoreCommand::Watch(watch));

    let events = events(&store, &signals, 1);
    let [StoreEvent::Bookings(answered, bookings)] = events.as_slice() else {
        panic!("expected the bookings, got {events:?}");
    };
    assert_eq!(*answered, watch);
    assert_eq!(titles(bookings), expected);
}

#[test]
fn a_booking_read_through_both_ranges_arrives_once_whatever_the_read_order() {
    let fixture = Fixture::new();
    let db = Database::open_in(fixture.tmp.path()).unwrap();
    // X and Y start together; ordered by id, X first.
    let mut pair: Vec<Booking> = ["P", "Q"]
        .iter()
        .map(|title| {
            db.add_booking(&new_booking(fixture.studio.id, None, title, 29, 12))
                .unwrap()
        })
        .collect();
    pair.sort_by_key(|booking| booking.id);
    let (x, mut y) = (pair[0].clone(), pair[1].clone());
    // Y now also reaches into the calendar range, which sits after X's end; X does not.
    y.time = range("2026-03-29T12:00:00Z", "2026-03-29T14:00:00Z");
    db.update_booking(
        y.id,
        &NewBooking {
            studio: y.studio,
            kind: y.kind,
            time: y.time,
            details: y.details.clone(),
        },
    )
    .unwrap();
    drop(db);
    let (store, signals) = fixture.start();
    // The calendar range reads only Y, the sheet day X and Y: unsorted, [Y, X, Y].
    let watch = Watch {
        calendar: Some(range("2026-03-29T13:30:00Z", "2026-03-29T14:00:00Z")),
        sheet_day: Some(range("2026-03-29T12:00:00Z", "2026-03-29T12:30:00Z")),
    };

    store.send(StoreCommand::Watch(watch));

    let events = events(&store, &signals, 1);
    let [StoreEvent::Bookings(_, bookings)] = events.as_slice() else {
        panic!("expected the bookings, got {events:?}");
    };
    assert_eq!(bookings, &[x, y]);
}

#[test]
fn an_empty_watch_is_answered_with_no_bookings_without_a_query() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start();
    // A query would fail without the table.
    raw(&fixture.tmp).execute("DROP TABLE bookings", []).unwrap();

    store.send(StoreCommand::Watch(Watch::default()));

    assert_eq!(
        events(&store, &signals, 1),
        vec![StoreEvent::Bookings(Watch::default(), vec![])]
    );
}

#[test]
fn bookings_that_cannot_be_read_are_a_load_failure_instead_of_the_bookings() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start();
    raw(&fixture.tmp).execute("DROP TABLE bookings", []).unwrap();

    store.send(StoreCommand::Watch(calendar(everything())));

    let events = events(&store, &signals, 1);
    let [StoreEvent::Failed(failure)] = events.as_slice() else {
        panic!("expected one failure, got {events:?}");
    };
    assert_eq!(failure.kind, FailureKind::Load);
    assert!(failure.detail.contains("no such table: bookings"), "{failure:?}");
}

#[test]
fn deleting_a_studio_removes_its_bookings_from_the_next_bookings() {
    let fixture = Fixture::new();
    let watch = calendar(everything());
    let (store, signals) = fixture.start_watching(watch);

    store.send(StoreCommand::Delete(fixture.studio.id));

    assert_eq!(
        events(&store, &signals, 3),
        vec![
            StoreEvent::Studios(vec![]),
            StoreEvent::BookingTypes(fixture.types.clone()),
            StoreEvent::Bookings(watch, vec![]),
        ]
    );
}

#[test]
fn a_changed_watch_replaces_the_one_later_commands_use() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start_watching(calendar(day(30)));
    let second = calendar(day(31));
    store.send(StoreCommand::Watch(second));
    events(&store, &signals, 1);

    store.send(StoreCommand::DeleteBooking(fixture.bookings[2].id));

    let events = events(&store, &signals, 3);
    assert_eq!(events[2], StoreEvent::Bookings(second, vec![]));
}

#[rstest]
#[case::studio(|f: &Fixture| CountOf::Studio(f.studio.id), 4)]
#[case::type_of_two_bookings(|f: &Fixture| CountOf::Type(f.types[0].id), 2)]
#[case::type_without_bookings(|f: &Fixture| CountOf::Type(f.types[1].id), 0)]
fn counting_bookings_answers_with_the_count(#[case] of: fn(&Fixture) -> CountOf, #[case] expected: u64) {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start();

    store.send(StoreCommand::CountBookings(of(&fixture)));

    assert_eq!(
        events(&store, &signals, 1),
        vec![StoreEvent::BookingCount(of(&fixture), expected)]
    );
}

#[test]
fn a_count_that_cannot_be_read_is_a_load_failure() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start();
    raw(&fixture.tmp).execute("DROP TABLE bookings", []).unwrap();

    store.send(StoreCommand::CountBookings(CountOf::Studio(fixture.studio.id)));

    let events = events(&store, &signals, 1);
    let [StoreEvent::Failed(failure)] = events.as_slice() else {
        panic!("expected one failure, got {events:?}");
    };
    assert_eq!(failure.kind, FailureKind::Load);
    assert!(failure.detail.contains("no such table: bookings"), "{failure:?}");
}
