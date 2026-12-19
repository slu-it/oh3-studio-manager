//! The app's side of a customer's page: the watch of their entries, the answers it keeps and the page closing when the
//! customer is deleted, on a fake store.

use super::*;
use crate::test_support::test_harness;
use egui_kittest::Harness;
use oh3_core::{EntryDetails, EntryLink, Page, TimeRange};
use oh3_ui::store::{FakeWorker, StoreEvent};
use oh3_ui::test_support::{customer, customer_id, entry_id, id};

/// The app on the page of customer 1, Anna, who is in the list with Bert (2); the commands so far are drained.
fn app() -> (Harness<'static, OH3App>, FakeWorker) {
    let (store, worker) = Store::fake();
    let mut harness = test_harness(OH3App::with_store(store));
    worker.emit(StoreEvent::Customers(vec![
        customer(1, "Anna", "", ""),
        customer(2, "Bert", "", ""),
    ]));
    harness.run();
    harness.state_mut().go(Page::Customer(customer_id(1)));
    harness.run();
    worker.commands();
    (harness, worker)
}

fn watches(worker: &FakeWorker) -> Vec<Option<oh3_core::CustomerId>> {
    worker
        .commands()
        .into_iter()
        .filter_map(|command| match command {
            StoreCommand::Watch(watch) => Some(watch.customer),
            _ => None,
        })
        .collect()
}

/// Entry `n` of customer `customer` on 2026-03-30.
fn entry(n: u128, customer: u128) -> CalendarEntry {
    let start: Timestamp = "2026-03-30T10:00:00Z".parse().unwrap();
    CalendarEntry {
        id: entry_id(n),
        studio: id(1),
        kind: None,
        time: TimeRange::new(start, start + jiff::SignedDuration::from_hours(1)).unwrap(),
        link: EntryLink::Standalone(Some(customer_id(customer))),
        details: EntryDetails::default(),
    }
}

#[test]
fn the_open_customers_page_watches_their_entries_and_every_other_page_stops() {
    let (store, worker) = Store::fake();
    let mut harness = test_harness(OH3App::with_store(store));
    worker.emit(StoreEvent::Customers(vec![customer(1, "Anna", "", "")]));
    harness.run();
    worker.commands();

    harness.state_mut().go(Page::Customer(customer_id(1)));
    harness.run();
    let opened = watches(&worker);
    harness.state_mut().go(Page::Customers);
    harness.run();
    let left = watches(&worker);

    assert_eq!(opened, [Some(customer_id(1))]);
    assert_eq!(left, [None]);
    assert_eq!(harness.state().watch.customer, None);
}

#[test]
fn the_answer_for_the_watched_customer_is_kept_and_another_ones_is_dropped() {
    let (mut harness, worker) = app();

    worker.emit(StoreEvent::CustomerEntries(customer_id(2), vec![entry(1, 2)]));
    harness.run();
    let stale = harness.state().customer_entries.clone();
    worker.emit(StoreEvent::CustomerEntries(customer_id(1), vec![entry(2, 1)]));
    harness.run();

    assert_eq!(stale, None);
    assert_eq!(
        harness.state().customer_entries,
        Some((customer_id(1), vec![entry(2, 1)]))
    );
}

#[test]
fn another_customer_clears_the_entries_until_their_answer_comes() {
    let (mut harness, worker) = app();
    worker.emit(StoreEvent::CustomerEntries(customer_id(1), vec![entry(1, 1)]));
    harness.run();
    assert!(harness.state().customer_entries.is_some(), "setup");

    harness.state_mut().go(Page::Customer(customer_id(2)));
    harness.run();

    assert_eq!(harness.state().customer_entries, None);
    assert_eq!(watches(&worker), [Some(customer_id(2))]);
}

#[test]
fn leaving_the_page_clears_the_entries() {
    let (mut harness, worker) = app();
    worker.emit(StoreEvent::CustomerEntries(customer_id(1), vec![entry(1, 1)]));
    harness.run();

    harness.state_mut().go(Page::Customers);
    harness.run();

    assert_eq!(harness.state().customer_entries, None);
}

#[test]
fn a_late_answer_after_leaving_the_page_is_dropped() {
    let (mut harness, worker) = app();
    harness.state_mut().go(Page::Customers);
    harness.run();

    worker.emit(StoreEvent::CustomerEntries(customer_id(1), vec![entry(1, 1)]));
    harness.run();

    assert_eq!(harness.state().customer_entries, None);
}

#[test]
fn a_customer_deleted_while_their_page_is_open_opens_the_customers_page() {
    let (mut harness, worker) = app();
    let mut gone = customer(1, "Anna", "", "");
    gone.archived = true;

    worker.emit(StoreEvent::Customers(vec![gone, customer(2, "Bert", "", "")]));
    harness.run();

    assert_eq!(harness.state().navigation.page(), Page::Customers);
}

#[test]
fn the_customers_list_keeps_an_open_customer_on_their_page() {
    let (mut harness, worker) = app();

    worker.emit(StoreEvent::Customers(vec![customer(1, "Anna Neu", "", "")]));
    harness.run();

    assert_eq!(harness.state().navigation.page(), Page::Customer(customer_id(1)));
}
