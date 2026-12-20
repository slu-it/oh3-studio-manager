//! The saves still waiting when a restore is refused (ADR 0024, Restore): a store that was reopened never answers them;
//! the store handed over, given back unused, still does.

use super::restore_tests::{FILE, app};
use super::*;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use jiff::civil::date;
use oh3_core::{Booking, BookingId, BookingInfo, BookingStatus, BookingSummary, CustomerId};
use oh3_ui::backup::{BackupEvent, FakeBackupThread, RestoreOutcome};
use oh3_ui::store::{FailureKind, FakeWorker, SavedId, StoreEvent};
use rstest::rstest;
use std::path::PathBuf;

fn booking_id() -> BookingId {
    BookingId(uuid::Uuid::from_u128(1))
}

fn status(harness: &Harness<'static, OH3App>) -> BookingStatus {
    harness.state().directory.booking(booking_id()).unwrap().booking.status
}

/// An app that shows one confirmed booking, whose status was picked as cancelled (the save waits), and whose restore
/// is handed over. Also the store handed over.
fn picked_then_restoring() -> (Harness<'static, OH3App>, FakeWorker, FakeBackupThread, Store) {
    let (mut harness, worker, thread) = app();
    worker.emit(StoreEvent::Bookings(vec![BookingSummary {
        booking: Booking {
            id: booking_id(),
            customer: CustomerId(uuid::Uuid::from_u128(1)),
            day: date(2026, 3, 30),
            status: BookingStatus::Confirmed,
            paid: false,
            details: BookingInfo::default(),
        },
        entries: Vec::new(),
    }]));
    harness.run();
    harness.state_mut().change_booking(crate::pages::BookingChange::Status(
        booking_id(),
        BookingStatus::Cancelled,
    ));
    assert_eq!(
        status(&harness),
        BookingStatus::Cancelled,
        "setup: the pick shows at once"
    );
    harness.state_mut().start_restore(PathBuf::from(FILE));
    let (_, handed_over) = thread.take_restore().unwrap();
    (harness, worker, thread, handed_over)
}

#[test]
fn a_sheet_save_waiting_for_a_reopened_store_fails_with_the_restore_named() {
    let (mut harness, _worker, thread) = app();
    let waiting = harness.state_mut().dialogs_mut().open_waiting_customer(0.0);
    harness.run();
    // Not reachable in practice: the pick waits until no sheet is open, and a sheet waiting for its save is open.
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
        reopened: true,
    }));
    harness.run();

    assert_eq!(harness.state_mut().dialogs_mut().pending_saves().next(), None);
    let failure = harness.state_mut().dialogs_mut().customer_sheet_failure().cloned();
    assert_eq!(
        failure,
        Some(Failure::new(
            FailureKind::Save,
            "the restore replaced the storage worker; check whether it was saved"
        ))
    );
}

#[rstest]
#[case::refused_after_a_failed_backup(|store| RestoreOutcome::Refused { store, detail: "the backup folder is missing".to_owned(), reopened: true })]
#[case::failed_not_put_back(|store| RestoreOutcome::Failed { store, detail: "the backup folder is missing".to_owned(), put_back: false })]
#[case::failed_put_back(|store| RestoreOutcome::Failed { store, detail: "the backup folder is missing".to_owned(), put_back: true })]
fn a_quick_save_is_dropped_when_the_store_was_reopened_and_keeps_the_value_picked(
    #[case] outcome: fn(Store) -> RestoreOutcome,
) {
    let (mut harness, _worker, thread, _handed_over) = picked_then_restoring();

    let (new_store, _new_worker) = Store::fake();
    thread.emit(BackupEvent::Restored(outcome(new_store)));
    harness.run();

    assert!(harness.state().quick_saves.is_empty());
    assert_eq!(
        status(&harness),
        BookingStatus::Cancelled,
        "its write finished with the old store"
    );
    let banner = harness.state().last_error.clone().unwrap();
    assert_eq!(banner.kind, FailureKind::Restore);
    assert!(banner.detail.starts_with("the backup folder is missing"), "{banner:?}");
    harness.get_by_label_contains("the backup folder is missing");
}

#[test]
fn a_quick_save_waits_on_when_the_store_handed_over_comes_back_and_is_answered_as_usual() {
    let (mut harness, worker, thread, handed_over) = picked_then_restoring();
    let save = harness.state().quick_saves[0].save;

    thread.emit(BackupEvent::Restored(RestoreOutcome::Refused {
        store: handed_over,
        detail: "not a backup".to_owned(),
        reopened: false,
    }));
    harness.run();

    assert_eq!(harness.state().quick_saves.len(), 1, "still waiting");
    assert_eq!(status(&harness), BookingStatus::Cancelled);
    worker.emit(StoreEvent::Saved(save, Ok(SavedId::Booking(booking_id()))));
    harness.run();
    assert!(harness.state().quick_saves.is_empty());
    assert_eq!(status(&harness), BookingStatus::Cancelled);
    assert_eq!(
        harness.state().last_error,
        Some(Failure::new(FailureKind::Restore, "not a backup"))
    );
}
