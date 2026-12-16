//! The app's view of booking types, bookings, the watch and counts, on a fake store.

use super::*;
use crate::store::{CountOf, StoreEvent, Watch};
use crate::test_support::{id, test_harness};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use jiff::Timestamp;
use oh3_core::{Booking, BookingDetails, BookingId, BookingType, BookingTypeId, TimeRange, TypeName};

/// The app on the Studios page: the Overview's calendar would set the watch every frame.
fn app() -> (Harness<'static, OH3App>, crate::store::FakeWorker) {
    let (store, worker) = Store::fake();
    let mut app = OH3App::with_store(store);
    app.navigation.go(oh3_core::Page::Studios);
    let mut harness = test_harness(app);
    harness.run();
    (harness, worker)
}

fn kind(n: u128, text: &str) -> BookingType {
    BookingType {
        id: BookingTypeId(uuid::Uuid::from_u128(n)),
        name: TypeName::parse(text).unwrap(),
        striped: false,
    }
}

fn booking(n: u128) -> Booking {
    let start: Timestamp = "2026-03-30T10:00:00Z".parse().unwrap();
    Booking {
        id: BookingId(uuid::Uuid::from_u128(n)),
        studio: id(1),
        kind: None,
        time: TimeRange::new(start, start + jiff::SignedDuration::from_hours(1)).unwrap(),
        details: BookingDetails::default(),
    }
}

/// A watch of the calendar over `hours` hours of 2026-03-30.
fn watch_of(hours: i64) -> Watch {
    let start: Timestamp = "2026-03-30T00:00:00Z".parse().unwrap();
    Watch {
        calendar: TimeRange::new(start, start + jiff::SignedDuration::from_hours(hours)),
        sheet_day: None,
    }
}

#[test]
fn booking_types_from_the_store_replace_the_list() {
    let (mut harness, worker) = app();
    worker.emit(StoreEvent::BookingTypes(vec![kind(1, "A"), kind(2, "B")]));
    harness.run();

    worker.emit(StoreEvent::BookingTypes(vec![kind(2, "B")]));
    harness.run();

    assert_eq!(harness.state().booking_types(), [kind(2, "B")]);
}

#[test]
fn bookings_answering_the_current_watch_replace_the_bookings() {
    let (mut harness, worker) = app();
    harness.state_mut().watch(watch_of(24));
    worker.emit(StoreEvent::Bookings(watch_of(24), vec![booking(1)]));
    harness.run();

    worker.emit(StoreEvent::Bookings(watch_of(24), vec![booking(2), booking(3)]));
    harness.run();

    assert_eq!(harness.state().bookings(), [booking(2), booking(3)]);
}

#[test]
fn bookings_answering_an_earlier_watch_are_dropped() {
    let (mut harness, worker) = app();
    harness.state_mut().watch(watch_of(24));
    harness.state_mut().watch(watch_of(48));
    worker.emit(StoreEvent::Bookings(watch_of(48), vec![booking(1)]));
    harness.run();

    worker.emit(StoreEvent::Bookings(watch_of(24), vec![booking(2)]));
    harness.run();

    assert_eq!(harness.state().bookings(), [booking(1)]);
}

#[test]
fn a_changed_watch_is_sent_once_and_clears_the_bookings() {
    let (mut harness, worker) = app();
    harness.state_mut().watch(Watch::default());
    assert_eq!(worker.commands(), [], "the initial watch is already the current one");
    harness.state_mut().watch(watch_of(24));
    worker.emit(StoreEvent::Bookings(watch_of(24), vec![booking(1)]));
    harness.run();
    assert_eq!(harness.state().bookings(), [booking(1)]);

    harness.state_mut().watch(watch_of(24));
    assert_eq!(
        harness.state().bookings(),
        [booking(1)],
        "the same watch changes nothing"
    );
    harness.state_mut().watch(watch_of(48));

    assert_eq!(
        worker.commands(),
        [StoreCommand::Watch(watch_of(24)), StoreCommand::Watch(watch_of(48))]
    );
    assert_eq!(
        harness.state().bookings(),
        [],
        "nothing is confirmed for the new range yet"
    );
}

#[test]
fn a_change_of_only_the_sheets_day_keeps_the_bookings_until_the_answer_replaces_them() {
    let (mut harness, worker) = app();
    harness.state_mut().watch(watch_of(24));
    worker.emit(StoreEvent::Bookings(watch_of(24), vec![booking(1)]));
    harness.run();
    let with_sheet = Watch {
        sheet_day: watch_of(24).calendar,
        ..watch_of(24)
    };

    harness.state_mut().watch(with_sheet);

    assert_eq!(harness.state().bookings(), [booking(1)], "the calendar went blank");
    assert_eq!(
        worker.commands(),
        [StoreCommand::Watch(watch_of(24)), StoreCommand::Watch(with_sheet)]
    );
    worker.emit(StoreEvent::Bookings(with_sheet, vec![booking(1), booking(2)]));
    harness.run();
    assert_eq!(harness.state().bookings(), [booking(1), booking(2)]);
}

#[test]
fn a_booking_count_from_the_store_is_kept() {
    let (mut harness, worker) = app();
    assert_eq!(harness.state().booking_count(), None);

    worker.emit(StoreEvent::BookingCount(CountOf::Studio(id(1)), 4));
    harness.run();
    worker.emit(StoreEvent::BookingCount(CountOf::Studio(id(2)), 7));
    harness.run();

    assert_eq!(harness.state().booking_count(), Some((CountOf::Studio(id(2)), 7)));
}

#[test]
fn opening_a_delete_dialog_forgets_the_last_count_until_its_own_arrives() {
    use crate::test_support::{click, click_content, harness_with, studio};
    let (mut harness, worker) = harness_with("de", vec![studio(1, "A")]);
    worker.emit(StoreEvent::BookingCount(CountOf::Studio(id(1)), 5));
    harness.run();
    click(&mut harness, "Studios");

    click_content(&mut harness, "A löschen");

    assert!(harness.query_by_label_contains("Termine werden mit gelöscht").is_none());
    assert_eq!(worker.commands(), [StoreCommand::CountBookings(CountOf::Studio(id(1)))]);
    worker.emit(StoreEvent::BookingCount(CountOf::Studio(id(1)), 6));
    harness.run();
    harness.get_by_label("Seine 6 Termine werden mit gelöscht.");
}
