//! Store tests for customers: saving, archiving and the question before it, with a real database.

use super::entry_tests::{ATTEMPT, everything};
use super::tests::{START, TODAY, answers, events, raw, start, until_now};
use super::*;
use crate::test_support::name;
use jiff::civil::date;
use oh3_core::{EntryDetails, EntryLink, RawCustomer};
use oh3_storage::StorageError;
use std::sync::mpsc::Receiver;

/// A customer's checked data with a name and an email (empty: none).
pub(super) fn details(name: &str, email: &str) -> CustomerDetails {
    CustomerDetails::parse(&RawCustomer {
        name: name.to_owned(),
        email: email.to_owned(),
        ..RawCustomer::default()
    })
    .unwrap()
}

/// The day of the fixture's entry.
const DAY: Date = date(2026, 3, 30);

/// A database with the customers Anna (with an email and an entry on [`DAY`]) and Bert (with nothing).
struct Fixture {
    tmp: tempfile::TempDir,
    anna: Customer,
    bert: Customer,
}

impl Fixture {
    fn new() -> Fixture {
        let tmp = tempfile::tempdir().unwrap();
        let db = Database::open_in(tmp.path()).unwrap();
        let studio = db.add_studio(&name("S"), StudioColor::Blue).unwrap().id;
        let anna = db.add_customer(&details("Anna", "anna@example.com")).unwrap();
        let bert = db.add_customer(&details("Bert", "")).unwrap();
        db.add_entry(
            &NewEntry {
                studio,
                kind: None,
                time: TimeRange::new(
                    "2026-03-30T10:00:00Z".parse().unwrap(),
                    "2026-03-30T11:00:00Z".parse().unwrap(),
                )
                .unwrap(),
                link: EntryLink::Standalone(Some(anna.id)),
                details: EntryDetails::default(),
            },
            TODAY,
        )
        .unwrap();
        Fixture { tmp, anna, bert }
    }

    /// Starts the worker and watches a range with an entry: entries sent without need show in what a command answers.
    fn start(&self) -> (Store, Receiver<()>) {
        let (store, signals) = start(Database::open_in(self.tmp.path()).unwrap());
        events(&store, &signals, START);
        let watch = Watch {
            calendar: Some(everything()),
            ..Watch::default()
        };
        assert_eq!(answers(&store, &signals, StoreCommand::Watch(watch)).len(), 1, "setup");
        (store, signals)
    }

    /// The customers as a second connection reads them.
    fn stored(&self) -> Vec<Customer> {
        Database::open_in(self.tmp.path()).unwrap().customers().unwrap()
    }
}

fn save(editing: Option<CustomerId>, customer: CustomerDetails) -> StoreCommand {
    StoreCommand::SaveCustomer {
        save: ATTEMPT,
        editing,
        customer: Box::new(customer),
    }
}

fn save_failed(error: StorageError) -> Failure {
    Failure::new(FailureKind::Save, error)
}

#[test]
fn a_new_customer_is_answered_with_its_id_then_only_the_customers_are_sent() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start();

    let received = answers(&store, &signals, save(None, details("Cleo", "cleo@example.com")));

    let stored = fixture.stored();
    let cleo = stored.iter().find(|customer| customer.details.name() == "Cleo");
    let cleo = cleo.expect("Cleo is stored").id;
    assert_eq!(
        received,
        vec![
            StoreEvent::Saved(ATTEMPT, Ok(SavedId::Customer(cleo))),
            StoreEvent::Customers(stored),
        ]
    );
}

#[test]
fn an_edited_customer_is_answered_with_the_same_id_and_has_the_new_values() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start();

    let received = answers(&store, &signals, save(Some(fixture.anna.id), details("Anne", "")));

    let anne = Customer {
        details: details("Anne", ""),
        ..fixture.anna.clone()
    };
    assert_eq!(
        received,
        vec![
            StoreEvent::Saved(ATTEMPT, Ok(SavedId::Customer(fixture.anna.id))),
            StoreEvent::Customers(vec![anne, fixture.bert.clone()]),
        ]
    );
}

#[test]
fn a_refused_customer_is_a_failed_answer_and_no_failure_for_the_banner() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start();

    let received = answers(&store, &signals, save(None, details("Cleo", "ANNA@example.com")));

    let error = StorageError::DuplicateCustomerEmail {
        email: "ANNA@example.com".to_owned(),
    };
    assert_eq!(
        received,
        vec![
            StoreEvent::Saved(ATTEMPT, Err(save_failed(error))),
            StoreEvent::Customers(vec![fixture.anna.clone(), fixture.bert.clone()]),
        ]
    );
}

/// 2026-03-31 08:00:00 UTC, by the app's clock.
fn now() -> Timestamp {
    "2026-03-31T08:00:00Z".parse().unwrap()
}

#[test]
fn an_archived_customer_is_sent_flagged_and_archived_as_of_the_commands_time() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start();

    // The day after Anna's entry: nothing of hers is upcoming any more.
    let received = answers(
        &store,
        &signals,
        StoreCommand::ArchiveCustomer(fixture.anna.id, date(2026, 3, 31), now()),
    );

    let anna = Customer {
        archived: true,
        ..fixture.anna.clone()
    };
    assert_eq!(received, vec![StoreEvent::Customers(vec![anna, fixture.bert.clone()])]);
    let archived_at: i64 = raw(&fixture.tmp)
        .query_row("SELECT archived_at FROM customers WHERE name = 'Anna'", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(archived_at, now().as_second());
}

#[test]
fn a_customer_with_an_entry_today_is_not_archived_and_the_failure_says_so() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start();

    let received = answers(
        &store,
        &signals,
        StoreCommand::ArchiveCustomer(fixture.anna.id, DAY, now()),
    );

    let error = StorageError::CustomerHasUpcoming {
        bookings: 0,
        entries: 1,
    };
    assert_eq!(
        received,
        vec![
            StoreEvent::Failed(save_failed(error)),
            StoreEvent::Customers(vec![fixture.anna.clone(), fixture.bert.clone()]),
        ]
    );
}

#[rstest::rstest]
#[case::with_an_entry_today(DAY, 1)]
#[case::the_day_after(date(2026, 3, 31), 0)]
fn checking_a_customer_is_answered_with_what_is_upcoming_and_sends_no_list(#[case] today: Date, #[case] entries: u64) {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start();

    let received = answers(&store, &signals, StoreCommand::CheckCustomer(fixture.anna.id, today));

    assert_eq!(
        received,
        vec![StoreEvent::CustomerUpcoming(
            fixture.anna.id,
            Upcoming { bookings: 0, entries }
        )]
    );
}

#[test]
fn a_check_that_cannot_be_read_is_a_load_failure() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start();
    raw(&fixture.tmp).execute("DROP TABLE calendar_entries", []).unwrap();

    store.send(StoreCommand::CheckCustomer(fixture.anna.id, DAY));

    let received = events(&store, &signals, 1);
    let [StoreEvent::Failed(failure)] = received.as_slice() else {
        panic!("expected one failure, got {received:?}");
    };
    assert_eq!(failure.kind, FailureKind::Load);
    assert!(
        failure.detail.contains("no such table: calendar_entries"),
        "{failure:?}"
    );
}

/// Gives Bert an email no customer may have; the table does not check it, so only reading the list fails.
fn break_bert(fixture: &Fixture) -> Failure {
    raw(&fixture.tmp)
        .execute("UPDATE customers SET email = 'x' WHERE name = 'Bert'", [])
        .unwrap();
    let error = Database::open_in(fixture.tmp.path()).unwrap().customers().unwrap_err();
    assert!(matches!(error, StorageError::InvalidCustomer { .. }), "setup: {error}");
    Failure::new(FailureKind::Load, error)
}

#[test]
fn customers_that_cannot_be_read_at_start_are_a_load_failure_in_their_place() {
    let fixture = Fixture::new();
    let failure = break_bert(&fixture);

    let (store, signals) = start(Database::open_in(fixture.tmp.path()).unwrap());

    let received = until_now(&store, &signals);
    let [
        StoreEvent::Studios(_),
        StoreEvent::EntryTypes(_),
        StoreEvent::Failed(sent),
        StoreEvent::Bookings(_),
        StoreEvent::PeopleWorking(_),
    ] = received.as_slice()
    else {
        panic!("expected the failure in place of the customers, got {received:?}");
    };
    assert_eq!(*sent, failure);
}

#[test]
fn customers_that_cannot_be_read_after_a_command_are_a_load_failure_in_their_place() {
    let fixture = Fixture::new();
    let (store, signals) = fixture.start();
    let failure = break_bert(&fixture);

    // Archiving reads no other customer, so the command itself works.
    let received = answers(
        &store,
        &signals,
        StoreCommand::ArchiveCustomer(fixture.anna.id, date(2026, 3, 31), now()),
    );

    assert_eq!(received, vec![StoreEvent::Failed(failure)]);
}
