//! Tests of the entry draft: new drafts, drafts of stored entries, and checking them.

use jiff::Timestamp;
use jiff::civil::{Date, date};
use rstest::rstest;
use uuid::Uuid;

use super::*;
use crate::{BookingId, CustomerId, EntryId, FieldError};

fn q(n: u8) -> Quarter {
    Quarter::new(n).unwrap()
}

fn studio() -> StudioId {
    StudioId(Uuid::from_u128(1))
}

fn kind() -> EntryTypeId {
    EntryTypeId(Uuid::from_u128(2))
}

fn booking() -> EntryLink {
    EntryLink::Booking(BookingId(Uuid::from_u128(4)))
}

#[rstest]
#[case::ten_o_clock(40, 44)]
#[case::eleven_pm(92, 96)]
#[case::half_past_eleven_pm(94, 96)]
#[case::last_start(95, 96)]
#[case::end_of_day(96, 96)]
fn new_drafts_last_an_hour_up_to_midnight(#[case] start: u8, #[case] end: u8) {
    let draft = EntryDraft::new_at(Some(studio()), date(2026, 12, 13), q(start));

    assert_eq!(
        draft,
        EntryDraft {
            studio: Some(studio()),
            kind: None,
            date: date(2026, 12, 13),
            start: q(start),
            end: q(end),
            link: EntryLink::Standalone(None),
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

fn entry(start: i64, end: i64) -> CalendarEntry {
    let raw = RawDetails {
        title: "Portrait".to_owned(),
        note: "Backdrop".to_owned(),
    };
    CalendarEntry {
        id: EntryId(Uuid::from_u128(3)),
        studio: studio(),
        kind: Some(kind()),
        time: TimeRange::new(ts(start), ts(end)).unwrap(),
        link: booking(),
        details: EntryDetails::parse(&raw).unwrap(),
    }
}

#[rstest]
#[case::on_the_grid(JUNE_1 + 10 * 3600, JUNE_1 + 12 * 3600, 40, 48)]
#[case::off_the_grid_floors(JUNE_1 + 10 * 3600 + 7 * 60, JUNE_1 + 11 * 3600 + 52 * 60, 40, 47)]
#[case::seconds_floor(JUNE_1 + 10 * 3600 + 30, JUNE_1 + 10 * 3600 + 15 * 60 + 59, 40, 41)]
#[case::ending_at_midnight(JUNE_1 + 23 * 3600, JUNE_2, 92, 96)]
fn drafts_of_entries_take_their_berlin_day_and_quarters(
    #[case] start: i64,
    #[case] end: i64,
    #[case] start_q: u8,
    #[case] end_q: u8,
) {
    let draft = EntryDraft::from_entry(&entry(start, end));

    assert_eq!(
        draft,
        EntryDraft {
            studio: Some(studio()),
            kind: Some(kind()),
            date: date(2026, 6, 1),
            start: q(start_q),
            end: q(end_q),
            link: booking(),
            details: RawDetails {
                title: "Portrait".to_owned(),
                note: "Backdrop".to_owned(),
            },
        }
    );
}

#[rstest]
#[case::no_customer(EntryLink::Standalone(None))]
#[case::a_customer(EntryLink::Standalone(Some(CustomerId(Uuid::from_u128(5)))))]
#[case::a_booking(booking())]
fn an_edited_entry_keeps_its_link(#[case] link: EntryLink) {
    let stored = CalendarEntry {
        link,
        ..entry(JUNE_1 + 10 * 3600, JUNE_1 + 12 * 3600)
    };

    let saved = EntryDraft::from_entry(&stored).validate().unwrap();

    assert_eq!(saved.link, link);
}

fn draft(day: Date, start: u8, end: u8) -> EntryDraft {
    EntryDraft {
        studio: Some(studio()),
        kind: Some(kind()),
        date: day,
        start: q(start),
        end: q(end),
        link: booking(),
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
fn valid_drafts_become_entries_at_their_berlin_times(
    #[case] day: Date,
    #[case] start: u8,
    #[case] end: u8,
    #[case] start_second: i64,
    #[case] end_second: i64,
) {
    let checked = draft(day, start, end).validate();

    assert_eq!(
        checked,
        Ok(NewEntry {
            studio: studio(),
            kind: Some(kind()),
            time: TimeRange::new(ts(start_second), ts(end_second)).unwrap(),
            link: booking(),
            details: EntryDetails::parse(&RawDetails {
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
    bad.details.title = "a".repeat(101);

    assert!(bad.validate().is_err());
    assert_eq!(
        bad.time(),
        Ok(TimeRange::new(ts(JUNE_1 + 10 * 3600), ts(JUNE_1 + 12 * 3600)).unwrap())
    );
}

// Known: the second 02:xx hour of the fall-back day is read as the first on saving, an hour earlier.
#[test]
fn an_entry_in_the_repeated_hour_moves_to_the_first_one_when_saved_unchanged() {
    // 2026-10-25 02:15+01:00 to 02:45+01:00, the second 02:xx hour.
    let stored = entry(1_792_890_900, 1_792_892_700);

    let saved = EntryDraft::from_entry(&stored).validate().unwrap();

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
    let without = EntryDraft {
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
    let mut bad = EntryDraft {
        studio: None,
        ..draft(date(2026, 6, 1), 48, 40)
    };
    bad.details.title = "a".repeat(101);

    assert_eq!(
        bad.validate(),
        Err(DraftErrors {
            studio: Some(StudioError::NoStudio),
            time: Some(TimeError::EndNotAfterStart),
            details: DetailErrors {
                title: Some(FieldError::TooLong { max: 100 }),
                ..DetailErrors::default()
            },
        })
    );
}
