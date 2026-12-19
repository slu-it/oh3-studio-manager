//! The app's view of customers, bookings and the watched booking, on a fake store.

use super::*;
use crate::test_support::test_harness;
use egui_kittest::Harness;
use jiff::civil::date;
use oh3_core::{
    Booking, BookingId, BookingInfo, BookingStatus, BookingSummary, Customer, CustomerDetails, EntryDetails, EntryId,
    EntryLink, NewBooking, NewEntry, RawCustomer, RawDetails, TimeRange,
};
use oh3_ui::store::{Failure, FailureKind, FakeWorker, SaveId, StoreEvent, Watch};
use oh3_ui::test_support::{id, saved_entry};
use uuid::Uuid;

/// The app on the Studios page: the Overview's calendar would set the watch every frame.
fn app() -> (Harness<'static, OH3App>, FakeWorker) {
    let (store, worker) = Store::fake();
    let mut app = OH3App::with_store(store);
    app.navigation.go(oh3_core::Page::Studios);
    let mut harness = test_harness(app);
    harness.run();
    (harness, worker)
}

fn customer_id(n: u128) -> CustomerId {
    CustomerId(Uuid::from_u128(n))
}

fn booking_id(n: u128) -> BookingId {
    BookingId(Uuid::from_u128(n))
}

fn details(name: &str) -> CustomerDetails {
    CustomerDetails::parse(&RawCustomer {
        name: name.to_owned(),
        ..RawCustomer::default()
    })
    .unwrap()
}

fn customer(n: u128, name: &str) -> Customer {
    Customer {
        id: customer_id(n),
        details: details(name),
        archived: false,
    }
}

fn booking(n: u128, status: BookingStatus) -> BookingSummary {
    BookingSummary {
        booking: Booking {
            id: booking_id(n),
            customer: customer_id(1),
            day: date(2026, 3, 30),
            status,
            paid: false,
            details: BookingInfo::default(),
        },
        entries: Vec::new(),
    }
}

/// Entry `n` of booking 1, titled `title`, from `hour` o'clock (UTC) on 2026-03-30.
fn entry(n: u128, title: &str, hour: i64) -> CalendarEntry {
    let day: Timestamp = "2026-03-30T00:00:00Z".parse().unwrap();
    let start = day + jiff::SignedDuration::from_hours(hour);
    CalendarEntry {
        id: EntryId(Uuid::from_u128(n)),
        studio: id(1),
        kind: None,
        time: TimeRange::new(start, start + jiff::SignedDuration::from_hours(1)).unwrap(),
        link: EntryLink::Booking(booking_id(1)),
        details: EntryDetails::parse(&RawDetails {
            title: title.to_owned(),
            ..RawDetails::default()
        })
        .unwrap(),
    }
}

/// A watch of 2026-03-30 and of booking `booking`.
fn watch(booking: Option<u128>) -> Watch {
    Watch {
        calendar: Some(super::calendar_wiring::with_breaks(oh3_core::day_range(date(
            2026, 3, 30,
        )))),
        sheet_day: None,
        booking: booking.map(booking_id),
        customer: None,
    }
}

/// The app on the page of booking 1, so watching 2026-03-30 and the booking, which the worker answered with `entries` and
/// `booking_entries`. The commands so far are drained.
fn watching(entries: &[CalendarEntry], booking_entries: &[CalendarEntry]) -> (Harness<'static, OH3App>, FakeWorker) {
    let (mut harness, worker) = app();
    worker.emit(StoreEvent::Bookings(vec![booking(1, BookingStatus::Confirmed)]));
    harness.run();
    harness.state_mut().go(oh3_core::Page::Booking(booking_id(1)));
    harness.run();
    assert_eq!(harness.state().watch, watch(Some(1)), "setup");
    worker.emit(StoreEvent::Entries(watch(Some(1)), entries.to_vec()));
    worker.emit(StoreEvent::BookingEntries(booking_id(1), booking_entries.to_vec()));
    harness.run();
    worker.commands();
    assert_eq!(harness.state().entries, entries, "setup");
    assert_eq!(harness.state().booking_entries, booking_entries, "setup");
    (harness, worker)
}

#[test]
fn customers_from_the_store_replace_the_list_and_are_found_by_id() {
    let (mut harness, worker) = app();
    worker.emit(StoreEvent::Customers(vec![customer(1, "Anna"), customer(2, "Bert")]));
    harness.run();
    assert_eq!(
        harness.state().directory.customer(customer_id(1)),
        Some(&customer(1, "Anna"))
    );

    worker.emit(StoreEvent::Customers(vec![customer(2, "Berta"), customer(3, "Cleo")]));
    harness.run();

    let directory = &harness.state().directory;
    assert_eq!(directory.customers(), [customer(2, "Berta"), customer(3, "Cleo")]);
    assert_eq!(directory.customer(customer_id(1)), None, "no longer in the list");
    assert_eq!(directory.customer(customer_id(2)), Some(&customer(2, "Berta")));
    assert_eq!(directory.customer(customer_id(3)), Some(&customer(3, "Cleo")));
}

#[test]
fn every_customer_list_from_the_store_is_a_new_generation_even_when_equal() {
    let (mut harness, worker) = app();
    let list = vec![customer(1, "Anna")];
    let mut generations = vec![harness.state().directory.customers_generation()];

    for _ in 0..2 {
        worker.emit(StoreEvent::Customers(list.clone()));
        harness.run();
        generations.push(harness.state().directory.customers_generation());
    }

    assert_eq!(generations, [0, 1, 2]);
}

#[test]
fn bookings_from_the_store_replace_the_list_and_are_found_by_id() {
    use BookingStatus::{Cancelled, Confirmed, Editing};
    let (mut harness, worker) = app();
    worker.emit(StoreEvent::Bookings(vec![booking(1, Confirmed), booking(2, Confirmed)]));
    harness.run();
    assert_eq!(
        harness.state().directory.booking(booking_id(1)),
        Some(&booking(1, Confirmed))
    );

    worker.emit(StoreEvent::Bookings(vec![booking(2, Editing), booking(3, Cancelled)]));
    harness.run();

    let directory = &harness.state().directory;
    assert_eq!(directory.bookings(), [booking(2, Editing), booking(3, Cancelled)]);
    assert_eq!(directory.booking(booking_id(1)), None, "no longer in the list");
    assert_eq!(directory.booking(booking_id(2)), Some(&booking(2, Editing)));
    assert_eq!(directory.booking(booking_id(3)), Some(&booking(3, Cancelled)));
}

/// The table works its rows out again when the generation is another than the one it saw: none may come twice.
#[test]
fn a_booking_or_status_shown_before_its_list_is_a_generation_of_its_own_and_so_is_the_list() {
    let list = || vec![booking(1, BookingStatus::Confirmed)];
    let mut directory = Directory::of(Vec::new(), list());
    let mut generations = vec![directory.bookings_generation()];

    directory.set_booking(booking(1, BookingStatus::Editing).booking);
    generations.push(directory.bookings_generation());
    directory.set_bookings(list());
    generations.push(directory.bookings_generation());
    directory.set_status(booking_id(1), BookingStatus::Done);
    generations.push(directory.bookings_generation());
    directory.set_bookings(list());
    generations.push(directory.bookings_generation());
    directory.set_paid(booking_id(1), true);
    generations.push(directory.bookings_generation());

    assert_eq!(generations, [1, 2, 3, 4, 5, 6]);
}

#[test]
fn a_booking_set_that_the_list_lacks_is_found_by_id_without_entries_until_the_next_list_replaces_it() {
    use BookingStatus::{Confirmed, Editing};
    let mut directory = Directory::of(Vec::new(), vec![booking(1, Confirmed)]);
    let generation = directory.bookings_generation();

    directory.set_booking(booking(2, Editing).booking);

    assert_eq!(directory.booking(booking_id(2)), Some(&booking(2, Editing)));
    assert_eq!(
        directory.booking(booking_id(1)),
        Some(&booking(1, Confirmed)),
        "the others keep their place"
    );
    assert_eq!(directory.bookings(), [booking(1, Confirmed), booking(2, Editing)]);
    assert_eq!(directory.bookings_generation(), generation + 1);

    let mut with_entry = booking(2, Editing);
    with_entry.entries.push(oh3_core::BookedEntry {
        id: EntryId(Uuid::from_u128(1)),
        studio: id(1),
        time: TimeRange::new(
            "2026-03-30T08:00:00Z".parse().unwrap(),
            "2026-03-30T09:00:00Z".parse().unwrap(),
        )
        .unwrap(),
    });
    directory.set_bookings(vec![with_entry.clone(), booking(1, Confirmed)]);

    assert_eq!(directory.bookings(), [with_entry.clone(), booking(1, Confirmed)]);
    assert_eq!(directory.booking(booking_id(2)), Some(&with_entry));
}

#[test]
fn set_paid_changes_the_flag_of_a_known_booking_only() {
    let mut directory = Directory::of(Vec::new(), vec![booking(1, BookingStatus::Confirmed)]);
    let generation = directory.bookings_generation();

    directory.set_paid(booking_id(2), true);
    assert!(!directory.booking(booking_id(1)).unwrap().booking.paid);
    assert_eq!(directory.bookings_generation(), generation);

    directory.set_paid(booking_id(1), true);
    assert!(directory.booking(booking_id(1)).unwrap().booking.paid);
    directory.set_paid(booking_id(1), false);
    assert!(!directory.booking(booking_id(1)).unwrap().booking.paid);
}

/// On the day the clock goes back 02:30 comes twice: at 00:30 and at 01:30 UTC.
#[test]
fn a_booking_changed_without_its_day_leaves_its_entries_times() {
    let mut summary = booking(1, BookingStatus::Confirmed);
    summary.booking.day = date(2026, 10, 25);
    let second: Timestamp = "2026-10-25T01:30:00Z".parse().unwrap();
    summary.entries.push(oh3_core::BookedEntry {
        id: EntryId(Uuid::from_u128(1)),
        studio: id(1),
        time: TimeRange::new(second, second + jiff::SignedDuration::from_hours(1)).unwrap(),
    });
    let mut directory = Directory::of(Vec::new(), vec![summary.clone()]);

    summary.booking.status = BookingStatus::Editing;
    directory.set_booking(summary.booking.clone());

    assert_eq!(directory.bookings(), [summary]);
}

#[test]
fn what_a_checked_customer_still_has_is_kept_with_whom_it_is_about() {
    let (mut harness, worker) = app();
    let first = Upcoming {
        bookings: 1,
        entries: 2,
    };
    let second = Upcoming {
        bookings: 0,
        entries: 3,
    };

    worker.emit(StoreEvent::CustomerUpcoming(customer_id(1), first));
    worker.emit(StoreEvent::CustomerUpcoming(customer_id(2), second));
    harness.run();

    assert_eq!(harness.state().customer_upcoming, Some((customer_id(2), second)));
}

#[test]
fn entries_of_the_watched_booking_replace_the_booking_entries_and_leave_the_entries() {
    let (mut harness, worker) = watching(&[entry(1, "A", 10)], &[entry(1, "A", 10)]);

    worker.emit(StoreEvent::BookingEntries(booking_id(1), vec![entry(2, "B", 11)]));
    harness.run();

    assert_eq!(harness.state().booking_entries, [entry(2, "B", 11)]);
    assert_eq!(harness.state().entries, [entry(1, "A", 10)]);
}

#[test]
fn entries_of_another_booking_than_the_watched_one_are_dropped() {
    let (mut harness, worker) = watching(&[], &[entry(1, "A", 10)]);

    worker.emit(StoreEvent::BookingEntries(booking_id(2), vec![entry(2, "B", 11)]));
    harness.run();

    assert_eq!(harness.state().booking_entries, [entry(1, "A", 10)]);
}

#[test]
fn another_booking_clears_the_booking_entries_and_keeps_the_calendars() {
    let (mut harness, worker) = watching(&[entry(1, "A", 10)], &[entry(1, "A", 10)]);

    harness.state_mut().watch(watch(Some(2)));

    assert_eq!(worker.commands(), [StoreCommand::Watch(watch(Some(2)))]);
    assert_eq!(harness.state().booking_entries, [], "another booking's entries");
    assert_eq!(harness.state().entries, [entry(1, "A", 10)], "the calendar went blank");
}

#[test]
fn another_calendar_range_clears_the_entries_and_keeps_the_bookings() {
    let (mut harness, _worker) = watching(&[entry(1, "A", 10)], &[entry(1, "A", 10)]);

    harness.state_mut().watch(Watch {
        calendar: Some(super::calendar_wiring::with_breaks(oh3_core::day_range(date(
            2026, 3, 31,
        )))),
        ..watch(Some(1))
    });

    assert_eq!(harness.state().entries, []);
    assert_eq!(harness.state().booking_entries, [entry(1, "A", 10)]);
}

#[test]
fn entries_asked_for_before_the_booking_changed_are_taken() {
    let (mut harness, worker) = app();
    harness.state_mut().watch(watch(None));
    // The booking's page opens before the answer. The ranges are the same, so the worker sends no second one.
    harness.state_mut().watch(watch(Some(1)));

    worker.emit(StoreEvent::Entries(watch(None), vec![entry(1, "A", 10)]));
    harness.run();

    assert_eq!(harness.state().entries, [entry(1, "A", 10)]);
}

/// What makes `entry` the values of another one.
fn values(of: &CalendarEntry) -> Box<NewEntry> {
    Box::new(NewEntry {
        studio: of.studio,
        kind: of.kind,
        time: of.time,
        link: of.link,
        details: of.details.clone(),
    })
}

const SAVE: SaveId = SaveId(1);

/// The entry sheet's save of entry 1 with the values of `edited`.
fn save_of(edited: &CalendarEntry) -> StoreCommand {
    StoreCommand::SaveEntry {
        save: SAVE,
        editing: Some(edited.id),
        entry: values(edited),
        today: date(2026, 3, 30),
    }
}

#[test]
fn an_edit_saved_in_the_sheet_shows_at_once_in_both_lists_in_start_order() {
    let both = [entry(1, "A", 10), entry(2, "B", 11)];
    let (mut harness, _worker) = watching(&both, &both);
    let edited = entry(1, "A2", 12);

    harness.state_mut().send_from_dialogs(save_of(&edited));

    let shown = [entry(2, "B", 11), edited];
    assert_eq!(harness.state().entries, shown);
    assert_eq!(harness.state().booking_entries, shown);
}

#[rstest::rstest]
#[case::in_both(&[entry(1, "A", 10), entry(2, "B", 11)])]
// A cancelled booking's entry is in no calendar; it must not get into one by being put back.
#[case::only_in_the_booking(&[entry(3, "C", 9)])]
fn a_refused_edit_is_put_back_where_it_was(#[case] entries: &[CalendarEntry]) {
    let of_booking = [entry(1, "A", 10), entry(2, "B", 11)];
    let (mut harness, worker) = watching(entries, &of_booking);
    harness.state_mut().send_from_dialogs(save_of(&entry(1, "A2", 12)));
    assert_ne!(harness.state().booking_entries, of_booking, "setup: shown at once");

    worker.emit(StoreEvent::Saved(
        SAVE,
        Err(Failure::new(FailureKind::Save, "database is locked")),
    ));
    harness.run();

    assert_eq!(harness.state().booking_entries, of_booking);
    assert_eq!(harness.state().entries, entries);
}

#[test]
fn a_confirmed_edit_stays_in_both_lists_until_they_come() {
    let both = [entry(1, "A", 10)];
    let (mut harness, worker) = watching(&both, &both);
    harness.state_mut().send_from_dialogs(save_of(&entry(1, "A2", 12)));

    worker.emit(StoreEvent::Saved(SAVE, Ok(saved_entry())));
    harness.run();

    assert_eq!(harness.state().entries, [entry(1, "A2", 12)]);
    assert_eq!(harness.state().booking_entries, [entry(1, "A2", 12)]);
}

#[rstest::rstest]
#[case::customer(|save: SaveId| StoreCommand::SaveCustomer { save, editing: None, customer: Box::new(details("Anna")) })]
#[case::booking(|save: SaveId| StoreCommand::SaveBooking {
    save,
    editing: None,
    booking: Box::new(NewBooking {
        customer: customer_id(1),
        day: date(2026, 3, 30),
        status: BookingStatus::Confirmed,
        paid: false,
        details: BookingInfo::default(),
    }),
    today: date(2026, 3, 30),
})]
fn a_save_that_cannot_be_queued_fails_at_once(#[case] command: fn(SaveId) -> StoreCommand) {
    let (mut harness, worker) = app();
    let save = harness.state_mut().dialogs.open_waiting_customer(0.0);
    drop(worker);

    // No frame runs: the command itself is answered, not only the next frame's look at the worker.
    harness.state_mut().send_from_dialogs(command(save));

    let failure = harness.state().dialogs.customer_sheet_failure().cloned();
    assert_eq!(
        failure,
        Some(Failure::new(FailureKind::Save, "the storage worker is not running"))
    );
}
