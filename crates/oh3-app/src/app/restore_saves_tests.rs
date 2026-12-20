//! The saves still waiting when a restore is refused: they fail, as for a gone worker (ADR 0024, Restore).

use super::restore_tests::{FILE, app};
use super::*;
use egui_kittest::Harness;
use jiff::civil::date;
use oh3_ui::backup::{BackupEvent, RestoreOutcome};
use oh3_ui::store::StoreEvent;
use std::path::PathBuf;

#[test]
fn a_save_still_waiting_when_the_restore_is_refused_fails_instead_of_waiting_for_good() {
    let (mut harness, _worker, thread) = app();
    let waiting = harness.state_mut().dialogs_mut().open_waiting_customer(0.0);
    harness.run();
    harness.state_mut().start_restore(PathBuf::from(FILE));
    let _taken = thread.take_restore();
    assert_eq!(
        harness.state_mut().dialogs_mut().pending_saves().collect::<Vec<_>>(),
        [waiting],
        "setup: the sheet waits for the old store"
    );

    // The new store's worker lives on: only the answer to the old store's save is missing.
    let (new_store, _new_worker) = Store::fake();
    thread.emit(BackupEvent::Restored(RestoreOutcome::Refused {
        store: new_store,
        detail: "x".to_owned(),
    }));
    harness.run();

    assert_eq!(harness.state_mut().dialogs_mut().pending_saves().next(), None);
    let failure = harness.state_mut().dialogs_mut().customer_sheet_failure().cloned();
    assert_eq!(failure, Some(store_events::gone()));
}

#[test]
fn a_quick_save_still_waiting_when_the_restore_is_refused_gives_its_value_back() {
    use oh3_core::{Booking, BookingId, BookingInfo, BookingStatus, BookingSummary, CustomerId};
    let id = BookingId(uuid::Uuid::from_u128(1));
    let (mut harness, worker, thread) = app();
    worker.emit(StoreEvent::Bookings(vec![BookingSummary {
        booking: Booking {
            id,
            customer: CustomerId(uuid::Uuid::from_u128(1)),
            day: date(2026, 3, 30),
            status: BookingStatus::Confirmed,
            paid: false,
            details: BookingInfo::default(),
        },
        entries: Vec::new(),
    }]));
    harness.run();
    let status = |harness: &Harness<'static, OH3App>| harness.state().directory.booking(id).unwrap().booking.status;
    harness
        .state_mut()
        .change_booking(crate::pages::BookingChange::Status(id, BookingStatus::Cancelled));
    assert_eq!(
        status(&harness),
        BookingStatus::Cancelled,
        "setup: the pick shows at once"
    );
    harness.state_mut().start_restore(PathBuf::from(FILE));
    let _taken = thread.take_restore();

    let (new_store, _new_worker) = Store::fake();
    thread.emit(BackupEvent::Restored(RestoreOutcome::Refused {
        store: new_store,
        detail: "x".to_owned(),
    }));
    harness.run();

    assert_eq!(status(&harness), BookingStatus::Confirmed);
    assert!(harness.state().quick_saves.is_empty());
}
