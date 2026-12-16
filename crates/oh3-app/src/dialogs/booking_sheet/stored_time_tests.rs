//! A booking the sheet cannot represent keeps its stored time while the user leaves the time alone.

use rstest::rstest;

use super::flow_tests::*;
use super::tests::*;
use super::*;
use crate::store::StoreCommand;
use crate::test_support::{click_button, save_is_disabled};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use oh3_core::{Booking, BookingDetails, at};

/// A booking of studio A titled "Shooting" from `start` to `end`, minutes after midnight of [`DAY`] (may pass 24:00).
fn timed(n: u128, start: i64, end: i64) -> Booking {
    let midnight = at(DAY, Quarter::from_hm(0, 0).unwrap());
    Booking {
        time: TimeRange::new(
            midnight + jiff::SignedDuration::from_mins(start),
            midnight + jiff::SignedDuration::from_mins(end),
        )
        .unwrap(),
        ..titled(n, 1, "Shooting", "")
    }
}

#[rstest]
#[case::off_the_grid(10 * 60 + 7, 11 * 60 + 52)]
#[case::across_midnight(22 * 60, 26 * 60)]
#[case::shorter_than_a_quarter(10 * 60 + 5, 10 * 60 + 10)]
fn a_title_only_edit_keeps_the_stored_time_the_sheet_cannot_show(#[case] start: i64, #[case] end: i64) {
    let stored = timed(7, start, end);
    let mut harness = edit_sheet(&stored, Vec::new());
    type_into(&mut harness, "Titel", " neu");

    click_button(&mut harness, "Speichern");

    let expected = oh3_core::NewBooking {
        studio: stored.studio,
        kind: None,
        time: stored.time,
        details: BookingDetails::parse(&raw("Shooting neu", "")).unwrap(),
    };
    assert_eq!(
        sent(&harness),
        [StoreCommand::UpdateBooking(stored.id, Box::new(expected))]
    );
}

#[test]
fn changing_the_time_of_an_off_grid_booking_sends_the_times_of_the_sheet() {
    let stored = timed(7, 10 * 60 + 7, 11 * 60 + 52);
    let mut harness = edit_sheet(&stored, Vec::new());
    pick(&mut harness, "Ende", "12:00");

    click_button(&mut harness, "Speichern");

    let mut expected = BookingDraft::from_booking(&stored);
    expected.end = quarter(12, 0);
    assert_eq!(
        sent(&harness),
        [StoreCommand::UpdateBooking(stored.id, checked(&expected))]
    );
}

#[test]
fn the_overlap_warning_of_an_untouched_time_uses_the_stored_time() {
    let stored = timed(7, 10 * 60 + 7, 11 * 60 + 52);
    let other = Booking {
        time: TimeRange::new(
            stored.time.start() + jiff::SignedDuration::from_mins(100),
            stored.time.end() + jiff::SignedDuration::from_mins(40),
        )
        .unwrap(),
        ..titled(8, 1, "Spaeter", "")
    };
    let harness = edit_sheet(&stored, vec![other]);

    harness.get_by_label("Überschneidet sich mit:");
}

#[test]
fn picking_another_date_for_a_booking_shorter_than_a_quarter_shows_the_time_error() {
    let stored = timed(7, 10 * 60 + 5, 10 * 60 + 10);
    let mut harness = edit_sheet(&stored, Vec::new());
    assert!(!has_text(&harness, "Das Ende muss nach dem Beginn liegen"), "setup");

    point_at(&mut harness, Role::Button, "Datum, Montag, 14. Dezember 2026");
    point_at(&mut harness, Role::Button, "Dienstag, 15. Dezember 2026");

    harness.get_by_role_and_label(Role::Label, "Das Ende muss nach dem Beginn liegen");
    assert!(save_is_disabled(&harness));
}

#[test]
fn a_time_changed_and_changed_back_keeps_the_stored_time_and_sends_nothing() {
    let stored = timed(7, 10 * 60 + 7, 11 * 60 + 52);
    let mut harness = edit_sheet(&stored, Vec::new());
    pick(&mut harness, "Ende", "12:00");
    pick(&mut harness, "Ende", "11:45");

    click_button(&mut harness, "Speichern");

    assert_eq!(sent(&harness), []);
    assert!(!is_open(&harness));
}
