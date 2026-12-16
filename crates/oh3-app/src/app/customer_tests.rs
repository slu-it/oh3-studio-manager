//! The app and the delete dialog of a customer: what it asks the worker, what it sends and how it follows the answers,
//! on a fake store and a fixed clock.

use super::*;
use crate::store::{Failure, FailureKind, FakeWorker, StoreEvent};
use crate::test_support::{click_sidebar, customer, customer_id, test_harness};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use jiff::civil::date;

/// 23:30 UTC on 14 December 2026: already the 15th in Berlin.
fn late() -> Timestamp {
    "2026-12-14T23:30:00Z".parse().unwrap()
}

/// The app on the Customers page with Anna (1) on a clock that is past midnight in Berlin.
fn app() -> (Harness<'static, OH3App>, FakeWorker) {
    rust_i18n::set_locale("de");
    let (store, worker) = Store::fake();
    let mut harness = test_harness(OH3App::with_store(store).with_clock(late));
    worker.emit(StoreEvent::Customers(vec![customer(1, "Anna Weber", "", "")]));
    harness.run();
    click_sidebar(&mut harness, "Kunden");
    worker.commands();
    (harness, worker)
}

fn click(harness: &mut Harness<'static, OH3App>, label: &str) {
    harness.get_by_role_and_label(Role::Button, label).click();
    harness.run();
}

fn has(harness: &Harness<'static, OH3App>, text: &str) -> bool {
    harness.query_by_label(text).is_some()
}

#[test]
fn the_trash_asks_the_worker_what_the_customer_has_from_todays_berlin_date_on() {
    let (mut harness, worker) = app();

    click(&mut harness, "Anna Weber löschen");

    assert_eq!(
        worker.commands(),
        [StoreCommand::CheckCustomer(customer_id(1), date(2026, 12, 15))]
    );
    assert!(has(&harness, "Kunde löschen?"));
}

#[test]
fn deleting_archives_the_customer_with_berlin_today_and_the_clocks_now() {
    let (mut harness, worker) = app();
    click(&mut harness, "Anna Weber löschen");
    worker.commands();
    worker.emit(StoreEvent::CustomerUpcoming(
        customer_id(1),
        Upcoming {
            bookings: 0,
            entries: 0,
        },
    ));
    harness.run();

    click(&mut harness, "Löschen");

    assert_eq!(
        worker.commands(),
        [StoreCommand::ArchiveCustomer(
            customer_id(1),
            date(2026, 12, 15),
            late()
        )]
    );
    assert!(!has(&harness, "Kunde löschen?"), "closed");
}

#[test]
fn upcoming_items_block_the_dialog_and_name_what_the_worker_counted() {
    let (mut harness, worker) = app();
    click(&mut harness, "Anna Weber löschen");

    worker.emit(StoreEvent::CustomerUpcoming(
        customer_id(1),
        Upcoming {
            bookings: 1,
            entries: 2,
        },
    ));
    harness.run();

    assert!(has(&harness, "„Anna Weber“ hat ab heute noch 1 Buchung und 2 Termine."));
}

#[test]
fn an_answer_from_before_the_dialog_opened_is_forgotten_when_it_opens() {
    let (mut harness, worker) = app();
    worker.emit(StoreEvent::CustomerUpcoming(
        customer_id(1),
        Upcoming {
            bookings: 1,
            entries: 0,
        },
    ));
    harness.run();

    click(&mut harness, "Anna Weber löschen");

    assert!(
        !has(&harness, "Kunde kann nicht gelöscht werden"),
        "the old answer decided"
    );
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Löschen")
            .accesskit_node()
            .is_disabled(),
        "Delete enabled before the answer"
    );
}

#[test]
fn a_failed_read_stops_the_dialog_from_waiting_and_shows_in_the_banner_too() {
    let (mut harness, worker) = app();
    click(&mut harness, "Anna Weber löschen");

    worker.emit(StoreEvent::Failed(Failure::new(FailureKind::Load, "disk")));
    harness.run();

    assert!(has(
        &harness,
        "Konnte nicht geprüft werden, ob der Kunde noch Buchungen hat."
    ));
    assert!(has(&harness, "Die Daten konnten nicht geladen werden."), "banner");
}

#[test]
fn a_failed_change_is_no_failed_check_and_shows_in_the_banner() {
    let (mut harness, worker) = app();
    click(&mut harness, "Anna Weber löschen");

    worker.emit(StoreEvent::Failed(Failure::new(FailureKind::Save, "has upcoming")));
    harness.run();

    assert!(!has(
        &harness,
        "Konnte nicht geprüft werden, ob der Kunde noch Buchungen hat."
    ));
    assert!(has(&harness, "Die Änderung konnte nicht gespeichert werden."), "banner");
}
