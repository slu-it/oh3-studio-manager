//! Tests of the number of people working and of the staffing conflicts between entries.

use jiff::Timestamp;
use jiff::civil::{Date, date};
use rstest::rstest;
use uuid::Uuid;

use super::*;
use crate::{EntryDetails, EntryLink, EntryTypeId, Quarter, StudioId, TypeName, TypePattern, at};

const DAY: Date = date(2026, 6, 1);

/// The instant the Berlin wall clock shows `hm` ("HH:MM", any minute) on `day`.
fn wall(day: Date, hm: &str) -> Timestamp {
    let (hour, minute) = hm.split_once(':').unwrap();
    let minutes: i64 = hour.parse::<i64>().unwrap() * 60 + minute.parse::<i64>().unwrap();
    at(day, Quarter::new(0).unwrap())
        .checked_add(jiff::SignedDuration::from_mins(minutes))
        .unwrap()
}

fn id(n: u128) -> EntryId {
    EntryId(Uuid::from_u128(n))
}

/// Entry `n` from `start` to `end` on [`DAY`].
fn busy(n: u128, start: &str, end: &str) -> Busy {
    Busy {
        id: id(n),
        time: TimeRange::new(wall(DAY, start), wall(DAY, end)).unwrap(),
    }
}

fn entry_type(n: u128, needs_person: bool) -> EntryType {
    EntryType {
        id: EntryTypeId(Uuid::from_u128(n)),
        name: TypeName::parse("Typ").unwrap(),
        pattern: TypePattern::Plain,
        needs_person,
    }
}

/// Entry `n` of type `kind` in studio `studio`, 10:00 to 11:00 on [`DAY`].
fn calendar_entry(n: u128, kind: Option<u128>) -> CalendarEntry {
    CalendarEntry {
        id: id(n),
        studio: StudioId(Uuid::from_u128(1)),
        kind: kind.map(|k| EntryTypeId(Uuid::from_u128(k))),
        time: busy(n, "10:00", "11:00").time,
        link: EntryLink::Standalone(None),
        details: EntryDetails::default(),
    }
}

#[rstest]
#[case::zero(0, None)]
#[case::one(1, Some(1))]
#[case::nine(9, Some(9))]
#[case::ten(10, None)]
#[case::most(255, None)]
fn people_working_are_one_to_nine(#[case] n: u8, #[case] expected: Option<u8>) {
    assert_eq!(PeopleWorking::new(n).map(PeopleWorking::get), expected);
}

#[rstest]
#[case::fewer_than_the_fewest(PeopleWorking::MIN.fewer(), None)]
#[case::more_than_the_most(PeopleWorking::MAX.more(), None)]
#[case::fewer_than_two(PeopleWorking(2).fewer(), Some(1))]
#[case::more_than_eight(PeopleWorking(8).more(), Some(9))]
fn people_working_step_by_one_within_one_to_nine(#[case] stepped: Option<PeopleWorking>, #[case] expected: Option<u8>) {
    assert_eq!(stepped.map(PeopleWorking::get), expected);
}

#[test]
fn one_person_works_by_default() {
    assert_eq!(PeopleWorking::default().get(), 1);
}

const FLAGGED: u128 = 1;
const UNFLAGGED: u128 = 2;
const UNKNOWN: u128 = 3;

#[rstest]
#[case::flagged(Some(FLAGGED), true)]
#[case::unflagged(Some(UNFLAGGED), false)]
#[case::unknown_type(Some(UNKNOWN), false)]
#[case::no_type(None, false)]
fn only_entries_of_a_type_that_needs_a_person_keep_one_busy(#[case] kind: Option<u128>, #[case] kept: bool) {
    let types = [entry_type(FLAGGED, true), entry_type(UNFLAGGED, false)];
    let entries = [calendar_entry(7, kind), calendar_entry(8, Some(FLAGGED))];

    let expected: Vec<Busy> = entries
        .iter()
        .filter(|entry| kept || entry.id == id(8))
        .map(|entry| Busy {
            id: entry.id,
            time: entry.time,
        })
        .collect();
    assert_eq!(busy_entries(&entries, &types), expected);
}
