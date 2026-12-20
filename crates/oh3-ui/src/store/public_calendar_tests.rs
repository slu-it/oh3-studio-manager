//! Store tests for the public calendars' read (ADR 0026), with a real database.

use super::booking_tests::new_booking;
use super::tests::{START, TODAY, answers, events, raw, start};
use super::*;
use crate::test_support::{name, type_fields};
use jiff::civil::date;
use oh3_core::{EntryDetails, EntryLink, RawDetails, TypePattern};
use rstest::rstest;
use std::collections::HashMap;
use std::time::Duration;

/// An entry from `start` to `end` (UTC, RFC 3339), titled `title`, linked as `link`.
fn entry(studio: StudioId, title: &str, start: &str, end: &str, link: EntryLink) -> NewEntry {
    NewEntry {
        studio,
        kind: None,
        time: TimeRange::new(start.parse().unwrap(), end.parse().unwrap()).unwrap(),
        link,
        details: EntryDetails::parse(&RawDetails {
            title: title.to_owned(),
            ..RawDetails::default()
        })
        .unwrap(),
    }
}

fn titles(entries: &[CalendarEntry]) -> Vec<String> {
    let mut titles: Vec<String> = entries.iter().map(|entry| entry.details.title().to_owned()).collect();
    titles.sort();
    titles
}

/// What the worker answered to `PublicCalendar { today: TODAY }`, which must be the only event.
fn the_answer(store: &Store, signals: &std::sync::mpsc::Receiver<()>) -> Result<PublicCalendarData, Failure> {
    let received = answers(store, signals, StoreCommand::PublicCalendar { today: TODAY });
    let [StoreEvent::PublicCalendar(answer)] = received.as_slice() else {
        panic!("expected the one answer, got {received:?}");
    };
    answer.clone()
}

/// A database with two studios, and entries around the widened range of `public_days(TODAY)`
/// (2026-03-29T21:00Z to 2027-03-30T23:00Z).
struct Fixture {
    tmp: tempfile::TempDir,
    studios: Vec<Studio>,
    booked: [BookingId; 3],
}

impl Fixture {
    fn new() -> Fixture {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in(tmp.path()).unwrap();
        let studios = vec![
            db.add_studio(&name("B"), StudioColor::Blue).unwrap(),
            db.add_studio(&name("A"), StudioColor::Red).unwrap(),
        ];
        db.add_entry_type(&type_fields("Extra", TypePattern::Plain, false))
            .unwrap();
        let customer = db.add_customer(&super::customer_tests::details("Kunde", "")).unwrap();
        let studio = studios[0].id;
        let booked = [
            BookingStatus::Confirmed,
            BookingStatus::Requested,
            BookingStatus::Cancelled,
        ]
        .map(|status| {
            let booking = NewBooking {
                day: date(2026, 4, 1),
                ..new_booking(customer.id, status)
            };
            db.add_booking(&booking).unwrap().id
        });
        let [confirmed, requested, cancelled] = booked;
        let on_booking = |title: &str, hour: u8, booking| {
            let (start, end) = (
                format!("2026-04-01T{hour:02}:00:00Z"),
                format!("2026-04-01T{:02}:00:00Z", hour + 1),
            );
            entry(studio, title, &start, &end, EntryLink::Booking(booking))
        };
        for new in [
            // Before the widened start by 30 minutes.
            entry(
                studio,
                "before",
                "2026-03-29T20:00:00Z",
                "2026-03-29T20:30:00Z",
                EntryLink::Standalone(None),
            ),
            // Inside the widening only: ends before Berlin midnight of the first day.
            entry(
                studio,
                "widened start",
                "2026-03-29T21:10:00Z",
                "2026-03-29T21:40:00Z",
                EntryLink::Standalone(None),
            ),
            on_booking("confirmed", 8, confirmed),
            on_booking("requested", 9, requested),
            on_booking("cancelled", 10, cancelled),
            entry(
                studio,
                "alone",
                "2026-04-02T08:00:00Z",
                "2026-04-02T09:00:00Z",
                EntryLink::Standalone(None),
            ),
            // Inside the widening only: starts after the midnight that ends the last day.
            entry(
                studio,
                "widened end",
                "2027-03-30T22:10:00Z",
                "2027-03-30T22:40:00Z",
                EntryLink::Standalone(None),
            ),
            // After the widened end by 1 hour.
            entry(
                studio,
                "after",
                "2027-03-31T00:00:00Z",
                "2027-03-31T01:00:00Z",
                EntryLink::Standalone(None),
            ),
        ] {
            db.add_entry(&new, TODAY).unwrap();
        }
        Fixture { tmp, studios, booked }
    }

    fn start(&self) -> (Store, std::sync::mpsc::Receiver<()>) {
        let (store, signals) = start(Database::open_in(self.tmp.path()).unwrap());
        events(&store, &signals, START);
        (store, signals)
    }
}

#[test]
fn the_answer_holds_the_days_the_studios_the_types_the_planning_and_the_statuses() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start();

    let data = the_answer(&store, &signals).unwrap();

    assert_eq!((data.first, data.last), (TODAY, date(2027, 3, 30)));
    // The user's order, with the names ("B" before "A": the order they were added in, not alphabetical).
    assert_eq!(data.studios, fixture.studios);
    let names: Vec<&str> = data.studios.iter().map(|studio| studio.name.as_str()).collect();
    assert_eq!(names, ["B", "A"]);
    let stored = Database::open_in(fixture.tmp.path()).unwrap();
    assert_eq!(data.types, stored.entry_types().unwrap());
    assert!(data.types.len() > 1);
    assert_eq!(data.planning, stored.planning().unwrap());
    let [confirmed, requested, _] = fixture.booked;
    // The cancelled booking's entry is not read, so its status is not asked for either.
    let statuses: HashMap<BookingId, BookingStatus> = [
        (confirmed, BookingStatus::Confirmed),
        (requested, BookingStatus::Requested),
    ]
    .into();
    assert_eq!(data.statuses, statuses);
}

#[test]
fn the_entries_are_those_of_the_widened_range_without_the_cancelled_bookings() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start();

    let data = the_answer(&store, &signals).unwrap();

    assert_eq!(
        titles(&data.entries),
        ["alone", "confirmed", "requested", "widened end", "widened start"]
    );
}

#[test]
fn a_booking_without_entries_in_the_range_has_no_status() {
    let fixture = Fixture::new();
    let db = Database::open_in(fixture.tmp.path()).unwrap();
    // Two more bookings with an entry each: one inside the range, one after it.
    let customer = db.bookings().unwrap()[0].booking.customer;
    let outside = db
        .add_booking(&NewBooking {
            day: date(2027, 6, 1),
            ..new_booking(customer, BookingStatus::Done)
        })
        .unwrap();
    db.add_entry(
        &entry(
            fixture.studios[0].id,
            "later",
            "2027-06-01T08:00:00Z",
            "2027-06-01T09:00:00Z",
            EntryLink::Booking(outside.id),
        ),
        TODAY,
    )
    .unwrap();
    drop(db);
    let (store, signals) = fixture.start();

    let data = the_answer(&store, &signals).unwrap();

    let [confirmed, requested, _] = fixture.booked;
    let statuses: HashMap<BookingId, BookingStatus> = [
        (confirmed, BookingStatus::Confirmed),
        (requested, BookingStatus::Requested),
    ]
    .into();
    assert_eq!(data.statuses, statuses);
}

/// Drops `table` after the start.
fn broken(fixture: &Fixture, table: &str) -> (Store, std::sync::mpsc::Receiver<()>) {
    let started = fixture.start();
    raw(&fixture.tmp)
        .execute_batch(&format!("PRAGMA foreign_keys = OFF; DROP TABLE {table}"))
        .unwrap();
    started
}

fn assert_load_failure(answer: Result<PublicCalendarData, Failure>) {
    let failure = answer.unwrap_err();
    assert_eq!(failure.kind, FailureKind::Load);
    assert_ne!(failure.detail, "");
}

#[rstest]
#[case::studios("studios")]
#[case::types("entry_types")]
#[case::planning("planning")]
fn a_read_that_fails_is_answered_with_a_load_failure_and_nothing_else(#[case] table: &str) {
    let fixture = Fixture::new();
    let (store, signals) = broken(&fixture, table);

    assert_load_failure(the_answer(&store, &signals));
}

#[test]
fn a_booking_that_cannot_be_read_is_answered_with_a_load_failure_and_nothing_else() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start();
    // `entries_in` still reads: the status is no cancelled one. Only `bookings()` refuses it.
    let raw = raw(&fixture.tmp);
    raw.execute_batch("PRAGMA ignore_check_constraints = ON;").unwrap();
    raw.execute(
        "UPDATE bookings SET status = 'bogus' WHERE id = ?1",
        [fixture.booked[0].0],
    )
    .unwrap();

    assert_load_failure(the_answer(&store, &signals));
}

#[test]
fn an_entry_that_cannot_be_read_is_answered_with_a_load_failure_and_nothing_else() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start();
    // `bookings()` and the counts read only the ids and times of entries; `entries_in` checks each row, and refuses one
    // whose title is too long.
    let raw = raw(&fixture.tmp);
    raw.execute_batch("PRAGMA ignore_check_constraints = ON;").unwrap();
    raw.execute(
        "UPDATE calendar_entries SET title = ?1 WHERE title = 'alone'",
        ["x".repeat(101)],
    )
    .unwrap();

    assert_load_failure(the_answer(&store, &signals));
}

#[test]
fn the_exit_read_waits_for_the_answer_past_the_events_before_it() {
    let fixture = Fixture::new();
    let (store, _signals) = start(Database::open_in(fixture.tmp.path()).unwrap());
    // The lists the worker sends at start are not taken in: they come before the answer.
    store.send(StoreCommand::PublicCalendar { today: TODAY });

    let answer = store.wait_public_calendar(Instant::now() + Duration::from_secs(10));

    let Some(Ok(data)) = answer else {
        panic!("expected the data, got {answer:?}");
    };
    assert_eq!(data.studios, fixture.studios);
}

#[test]
fn the_exit_read_gives_up_at_its_deadline() {
    let (store, _worker) = Store::fake();
    let deadline = Instant::now() + Duration::from_millis(50);

    assert_eq!(store.wait_public_calendar(deadline), None);
    assert!(Instant::now() >= deadline);
}

#[test]
fn the_exit_read_of_a_gone_worker_ends_at_once() {
    let (store, worker) = Store::fake();
    worker.emit(StoreEvent::Studios(Vec::new()));
    drop(worker);
    let started = Instant::now();

    assert_eq!(store.wait_public_calendar(started + Duration::from_secs(10)), None);
    assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());
}
