//! Tests of the booking draft: new drafts, drafts of stored bookings, and checking them.

use jiff::Timestamp;
use jiff::civil::{Date, date};
use rstest::rstest;
use uuid::Uuid;

use super::*;
use crate::{BookingId, FieldError};

fn q(n: u8) -> Quarter {
    Quarter::new(n).unwrap()
}

fn studio() -> StudioId {
    StudioId(Uuid::from_u128(1))
}

fn kind() -> BookingTypeId {
    BookingTypeId(Uuid::from_u128(2))
}

#[rstest]
#[case::ten_o_clock(40, 44)]
#[case::eleven_pm(92, 96)]
#[case::half_past_eleven_pm(94, 96)]
#[case::last_start(95, 96)]
#[case::end_of_day(96, 96)]
fn new_drafts_last_an_hour_up_to_midnight(#[case] start: u8, #[case] end: u8) {
    let draft = BookingDraft::new_at(Some(studio()), date(2026, 12, 13), q(start));

    assert_eq!(
        draft,
        BookingDraft {
            studio: Some(studio()),
            kind: None,
            date: date(2026, 12, 13),
            start: q(start),
            end: q(end),
            details: RawDetails::default(),
        }
    );
}

fn ts(second: i64) -> Timestamp {
    Timestamp::from_second(second).unwrap()
}

// Seconds measured with Python's zoneinfo.
const JUNE_1: i64 = 1_780_264_800; // 2026-06-01 00:00+02:00
const JUNE_2: i64 = 1_780_351_200; // 2026-06-02 00:00+02:00

fn booking(start: i64, end: i64) -> Booking {
    let raw = RawDetails {
        title: "Portrait".to_owned(),
        people: "4".to_owned(),
        ..RawDetails::default()
    };
    Booking {
        id: BookingId(Uuid::from_u128(3)),
        studio: studio(),
        kind: Some(kind()),
        time: TimeRange::new(ts(start), ts(end)).unwrap(),
        details: BookingDetails::parse(&raw).unwrap(),
    }
}

#[rstest]
#[case::on_the_grid(JUNE_1 + 10 * 3600, JUNE_1 + 12 * 3600, 40, 48)]
#[case::off_the_grid_floors(JUNE_1 + 10 * 3600 + 7 * 60, JUNE_1 + 11 * 3600 + 52 * 60, 40, 47)]
#[case::seconds_floor(JUNE_1 + 10 * 3600 + 30, JUNE_1 + 10 * 3600 + 15 * 60 + 59, 40, 41)]
#[case::ending_at_midnight(JUNE_1 + 23 * 3600, JUNE_2, 92, 96)]
fn drafts_of_bookings_take_their_berlin_day_and_quarters(
    #[case] start: i64,
    #[case] end: i64,
    #[case] start_q: u8,
    #[case] end_q: u8,
) {
    let draft = BookingDraft::from_booking(&booking(start, end));

    assert_eq!(
        draft,
        BookingDraft {
            studio: Some(studio()),
            kind: Some(kind()),
            date: date(2026, 6, 1),
            start: q(start_q),
            end: q(end_q),
            details: RawDetails {
                title: "Portrait".to_owned(),
                people: "4".to_owned(),
                ..RawDetails::default()
            },
        }
    );
}

fn draft(day: Date, start: u8, end: u8) -> BookingDraft {
    BookingDraft {
        studio: Some(studio()),
        kind: Some(kind()),
        date: day,
        start: q(start),
        end: q(end),
        details: RawDetails {
            title: " Portrait ".to_owned(),
            ..RawDetails::default()
        },
    }
}

#[rstest]
#[case::morning(date(2026, 6, 1), 40, 48, JUNE_1 + 10 * 3600, JUNE_1 + 12 * 3600)]
#[case::to_midnight(date(2026, 6, 1), 92, 96, JUNE_1 + 23 * 3600, JUNE_2)]
// 01:45+01:00 to 02:15, which does not exist and is read as 03:15+02:00: half an hour. Seconds measured with Python.
#[case::over_the_spring_gap(date(2026, 3, 29), 7, 9, 1_774_745_100, 1_774_746_900)]
fn valid_drafts_become_bookings_at_their_berlin_times(
    #[case] day: Date,
    #[case] start: u8,
    #[case] end: u8,
    #[case] start_second: i64,
    #[case] end_second: i64,
) {
    let checked = draft(day, start, end).validate();

    assert_eq!(
        checked,
        Ok(NewBooking {
            studio: studio(),
            kind: Some(kind()),
            time: TimeRange::new(ts(start_second), ts(end_second)).unwrap(),
            details: BookingDetails::parse(&RawDetails {
                title: "Portrait".to_owned(),
                ..RawDetails::default()
            })
            .unwrap(),
        })
    );
}

#[test]
fn the_time_of_a_draft_is_known_while_its_details_are_not_valid() {
    let mut bad = draft(date(2026, 6, 1), 40, 48);
    bad.details.customer_email = "no-at-sign".to_owned();

    assert!(bad.validate().is_err());
    assert_eq!(
        bad.time(),
        Ok(TimeRange::new(ts(JUNE_1 + 10 * 3600), ts(JUNE_1 + 12 * 3600)).unwrap())
    );
}

// Known: the second 02:xx hour of the fall-back day is read as the first on saving, an hour earlier.
#[test]
fn a_booking_in_the_repeated_hour_moves_to_the_first_one_when_saved_unchanged() {
    // 2026-10-25 02:15+01:00 to 02:45+01:00, the second 02:xx hour.
    let stored = booking(1_792_890_900, 1_792_892_700);

    let saved = BookingDraft::from_booking(&stored).validate().unwrap();

    // 02:15+02:00 to 02:45+02:00, the first one.
    assert_eq!(
        saved.time,
        TimeRange::new(ts(1_792_887_300), ts(1_792_889_100)).unwrap()
    );
}

#[rstest]
#[case::end_at_start(date(2026, 6, 1), 40, 40, TimeError::EndNotAfterStart)]
#[case::end_before_start(date(2026, 6, 1), 48, 40, TimeError::EndNotAfterStart)]
// 02:00 does not exist on 2026-03-29 and is read as 03:00+02:00: the same instant as the end.
#[case::the_spring_gap(date(2026, 3, 29), 8, 12, TimeError::EndNotAfterStart)]
#[case::start_at_midnight_end(date(2026, 6, 1), 96, 96, TimeError::StartAtMidnightEnd)]
fn drafts_with_a_bad_time_are_refused(#[case] day: Date, #[case] start: u8, #[case] end: u8, #[case] error: TimeError) {
    assert_eq!(
        draft(day, start, end).validate(),
        Err(DraftErrors {
            time: Some(error),
            ..DraftErrors::default()
        })
    );
}

#[test]
fn drafts_without_a_studio_are_refused() {
    let without = BookingDraft {
        studio: None,
        ..draft(date(2026, 6, 1), 40, 48)
    };

    assert_eq!(
        without.validate(),
        Err(DraftErrors {
            studio: Some(StudioError::NoStudio),
            ..DraftErrors::default()
        })
    );
}

#[test]
fn drafts_report_every_problem_at_once() {
    let mut bad = BookingDraft {
        studio: None,
        ..draft(date(2026, 6, 1), 48, 40)
    };
    bad.details.people = "0".to_owned();

    assert_eq!(
        bad.validate(),
        Err(DraftErrors {
            studio: Some(StudioError::NoStudio),
            time: Some(TimeError::EndNotAfterStart),
            details: DetailErrors {
                people: Some(FieldError::InvalidPeople),
                ..DetailErrors::default()
            },
        })
    );
}
