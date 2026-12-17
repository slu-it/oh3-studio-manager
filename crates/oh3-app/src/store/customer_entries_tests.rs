//! Store tests for the watched customer's entries, with a real database.

use super::entry_tests::everything;
use super::tests::{START, TODAY, answers, events, raw, start};
use super::*;
use crate::test_support::name;
use oh3_core::{EntryDetails, EntryLink, RawDetails};
use rstest::rstest;
use std::sync::mpsc::Receiver;

/// A database with the customers Anna and Bert, a booking of Anna's, and the entries "Spaet" and "Frueh" of Anna's
/// (listed here in the order they were added), Berts "Berts", an entry of nobody and Anna's booking's "Teil".
struct Fixture {
    tmp: tempfile::TempDir,
    studio: StudioId,
    anna: CustomerId,
    bert: CustomerId,
    booking: BookingId,
    late: EntryId,
}

impl Fixture {
    fn new() -> Fixture {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in(tmp.path()).unwrap();
        let studio = db.add_studio(&name("S"), StudioColor::Blue).unwrap().id;
        let anna = db.add_customer(&super::customer_tests::details("Anna", "")).unwrap().id;
        let bert = db.add_customer(&super::customer_tests::details("Bert", "")).unwrap().id;
        let booking = db
            .add_booking(&super::booking_tests::new_booking(
                anna,
                oh3_core::BookingStatus::Confirmed,
            ))
            .unwrap()
            .id;
        let add = |title: &str, hour: u8, link: EntryLink| {
            let start: Timestamp = format!("2026-03-30T{hour:02}:00:00Z").parse().unwrap();
            let entry = NewEntry {
                studio,
                kind: None,
                time: TimeRange::new(start, start + jiff::SignedDuration::from_hours(1)).unwrap(),
                link,
                details: EntryDetails::parse(&RawDetails {
                    title: title.to_owned(),
                    ..RawDetails::default()
                })
                .unwrap(),
            };
            db.add_entry(&entry, TODAY).unwrap().id
        };
        let late = add("Spaet", 12, EntryLink::Standalone(Some(anna)));
        add("Frueh", 9, EntryLink::Standalone(Some(anna)));
        add("Berts", 10, EntryLink::Standalone(Some(bert)));
        add("Niemands", 10, EntryLink::Standalone(None));
        add("Teil", 11, EntryLink::Booking(booking));
        Fixture {
            tmp,
            studio,
            anna,
            bert,
            booking,
            late,
        }
    }

    /// Starts the worker, watches `watch` and drains what it answers.
    fn start_watching(&self, watch: Watch) -> (Store, Receiver<()>) {
        let (store, signals) = start(Database::open_in(self.tmp.path()).unwrap());
        events(&store, &signals, START);
        answers(&store, &signals, StoreCommand::Watch(watch));
        (store, signals)
    }
}

/// A watch of nothing but the entries of `customer`.
fn watching(customer: CustomerId) -> Watch {
    Watch {
        customer: Some(customer),
        ..Watch::default()
    }
}

fn outline(received: &[StoreEvent]) -> Vec<String> {
    let titles = |entries: &[CalendarEntry]| {
        let titles: Vec<&str> = entries.iter().map(|entry| entry.details.title()).collect();
        titles.join(", ")
    };
    let line = |event: &StoreEvent| match event {
        StoreEvent::CustomerEntries(_, entries) => format!("customer entries: {}", titles(entries)),
        StoreEvent::Entries(_, entries) => format!("entries: {}", titles(entries)),
        StoreEvent::Saved(_, Ok(_)) => "saved".to_owned(),
        StoreEvent::Studios(studios) => format!("studios: {}", studios.len()),
        StoreEvent::Customers(customers) => format!("customers: {}", customers.len()),
        StoreEvent::Bookings(bookings) => format!("bookings: {}", bookings.len()),
        StoreEvent::Failed(failure) => format!("failed: {:?} {}", failure.kind, failure.detail),
        other => format!("{other:?}"),
    };
    received.iter().map(line).collect()
}

#[test]
fn a_watched_customer_is_answered_with_their_own_entries_and_their_bookings_by_start() {
    let fixture = Fixture::new();
    let (store, signals) = start(Database::open_in(fixture.tmp.path()).unwrap());
    events(&store, &signals, START);

    let received = answers(&store, &signals, StoreCommand::Watch(watching(fixture.anna)));

    assert_eq!(
        received,
        [StoreEvent::CustomerEntries(
            fixture.anna,
            Database::open_in(fixture.tmp.path())
                .unwrap()
                .entries_of_customer(fixture.anna)
                .unwrap()
        )]
    );
    assert_eq!(outline(&received), ["customer entries: Frueh, Teil, Spaet"]);
}

#[rstest]
#[case::another_customer(|f: &Fixture| watching(f.bert), &["customer entries: Berts"])]
#[case::no_customer_any_more(|_: &Fixture| Watch::default(), &[])]
#[case::the_same_customer(|f: &Fixture| watching(f.anna), &[])]
#[case::the_same_customer_and_a_range(
    |f: &Fixture| Watch { calendar: Some(everything()), ..watching(f.anna) },
    &["entries: Frueh, Berts, Niemands, Teil, Spaet"],
)]
fn a_watch_is_answered_with_the_customers_entries_only_when_the_customer_changed(
    #[case] after: fn(&Fixture) -> Watch,
    #[case] expected: &[&str],
) {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start_watching(watching(fixture.anna));

    let received = answers(&store, &signals, StoreCommand::Watch(after(&fixture)));

    assert_eq!(outline(&received), expected);
}

#[rstest]
#[case::an_entry_is_deleted(
    |f: &Fixture| StoreCommand::DeleteEntry(f.late),
    &["bookings: 1", "customer entries: Frueh, Teil"],
)]
#[case::a_studio_is_deleted(
    |f: &Fixture| StoreCommand::Delete(f.studio),
    &["studios: 0", "bookings: 1", "customer entries: "],
)]
#[case::an_entry_is_linked(
    |f: &Fixture| StoreCommand::LinkEntry(f.late, f.booking, TODAY),
    &["bookings: 1", "customer entries: Frueh, Teil, Spaet"],
)]
fn what_changes_entries_sends_the_watched_customers_too(
    #[case] command: fn(&Fixture) -> StoreCommand,
    #[case] expected: &[&str],
) {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start_watching(watching(fixture.anna));

    let received = answers(&store, &signals, command(&fixture));

    assert_eq!(outline(&received), expected);
}

#[test]
fn cancelling_a_booking_of_the_watched_customer_drops_its_entries_and_confirming_it_brings_them_back() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start_watching(watching(fixture.anna));
    let status = |status| StoreCommand::SaveBooking {
        save: SaveId(1),
        editing: Some(fixture.booking),
        booking: Box::new(super::booking_tests::new_booking(fixture.anna, status)),
        today: TODAY,
    };

    let cancelled = answers(&store, &signals, status(oh3_core::BookingStatus::Cancelled));
    let confirmed = answers(&store, &signals, status(oh3_core::BookingStatus::Confirmed));

    let last = |received: &[StoreEvent]| {
        outline(received)
            .into_iter()
            .rfind(|line| line.starts_with("customer entries"))
    };
    assert_eq!(last(&cancelled).as_deref(), Some("customer entries: Frueh, Spaet"));
    assert_eq!(
        last(&confirmed).as_deref(),
        Some("customer entries: Frueh, Teil, Spaet")
    );
}

#[test]
fn a_command_that_leaves_entries_alone_sends_no_customer_entries() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start_watching(watching(fixture.anna));
    let save = StoreCommand::SaveCustomer {
        save: SaveId(1),
        editing: Some(fixture.anna),
        customer: Box::new(super::customer_tests::details("Anna Neu", "")),
    };

    let received = answers(&store, &signals, save);

    assert_eq!(outline(&received), ["saved", "customers: 2"]);
}

#[test]
fn customer_entries_that_cannot_be_read_are_a_load_failure_in_their_place() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start_watching(watching(fixture.bert));
    let changed = raw(&fixture.tmp)
        .execute(
            "UPDATE calendar_entries SET title = ?2 WHERE id = ?1",
            rusqlite::params![fixture.late.0, "x".repeat(101)],
        )
        .unwrap();
    assert_eq!(changed, 1, "setup");
    let error = Database::open_in(fixture.tmp.path())
        .unwrap()
        .entries_of_customer(fixture.anna)
        .unwrap_err();

    let opened = answers(&store, &signals, StoreCommand::Watch(watching(fixture.anna)));

    assert_eq!(outline(&opened), [format!("failed: Load {error}")]);
}
