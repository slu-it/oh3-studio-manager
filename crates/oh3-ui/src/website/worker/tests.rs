use super::*;
use crate::store::FailureKind;
use crate::test_support::{id, kind, type_id};
use jiff::Timestamp;
use jiff::civil::{Date, date};
use oh3_core::{
    BreakLength, CalendarEntry, EntryDetails, EntryId, EntryLink, PeopleWorking, Planning, StaffingRole, TimeRange,
    TypePattern,
};
use oh3_website::{Written, file_stem, write_calendars};
use rstest::rstest;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

const FIRST: Date = date(2026, 12, 19);
const LAST: Date = date(2026, 12, 20);

/// `hh:mm` on [`FIRST`] in Berlin (winter time, +01:00).
fn at(time: &str) -> Timestamp {
    format!("2026-12-19T{time}:00+01:00").parse().unwrap()
}

/// A clock that always says 08:00 on [`FIRST`].
fn clock() -> Clock {
    Arc::new(|| at("08:00").to_zoned_datetime(oh3_core::berlin().clone()))
}

/// Two studios, one person working with a break of 30 minutes, and one entry that binds the person in the first
/// studio from 10:00 to 12:00 on [`FIRST`]: the rule makes both studios busy.
fn data() -> PublicCalendarData {
    let mut binds = kind(1, "Shooting", TypePattern::Plain);
    binds.staffing = StaffingRole::Binds;
    PublicCalendarData {
        first: FIRST,
        last: LAST,
        studios: vec![id(1), id(2)],
        types: vec![binds],
        entries: vec![CalendarEntry {
            id: EntryId(uuid::Uuid::from_u128(1)),
            studio: id(1),
            kind: Some(type_id(1)),
            time: TimeRange::new(at("10:00"), at("12:00")).unwrap(),
            link: EntryLink::Standalone(None),
            details: EntryDetails::default(),
        }],
        statuses: HashMap::new(),
        planning: Planning {
            people: PeopleWorking::new(1).unwrap(),
            break_length: BreakLength::new(30).unwrap(),
        },
    }
}

/// The names of the files in `folder`.
fn files(folder: &Path) -> BTreeSet<String> {
    std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect()
}

#[test]
fn the_calendars_are_the_rules_busy_spans_per_studio_split_into_days() {
    let data = data();

    let calendars = calendars(&data);

    let rule = oh3_core::availability(
        &data.entries,
        &data.statuses,
        &data.types,
        &data.studios,
        data.planning,
        FIRST,
        LAST,
    );
    let expected: Vec<StudioCalendar> = rule
        .into_iter()
        .map(|(studio, spans)| StudioCalendar {
            studio,
            days: oh3_core::busy_days(&spans, FIRST, LAST),
        })
        .collect();
    assert_eq!(calendars, expected);
    assert_eq!(
        calendars.iter().map(|calendar| calendar.studio).collect::<Vec<_>>(),
        vec![id(1), id(2)]
    );
    assert!(
        calendars.iter().all(|calendar| calendar.days.contains_key(&FIRST)),
        "the bound person blocks both studios: {calendars:?}"
    );
}

#[test]
fn an_answer_with_data_writes_the_files_and_is_done_at_the_clocks_time() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("website");

    let event = generate(&folder, Ok(data()), false, &clock());

    assert_eq!(
        event,
        WebsiteEvent::Done {
            at: clock()(),
            written: Written {
                studios: 2,
                changed: 4,
                removed: 0
            }
        }
    );
    let expected: BTreeSet<String> = [id(1), id(2)]
        .into_iter()
        .flat_map(|studio| {
            [
                format!("{}.json", file_stem(studio)),
                format!("{}.html", file_stem(studio)),
            ]
        })
        .collect();
    assert_eq!(files(&folder), expected);
}

#[rstest]
#[case::by_itself(false)]
#[case::manual(true)]
fn a_failed_read_is_a_failure(#[case] manual: bool) {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("website");

    let event = generate(
        &folder,
        Err(Failure::new(FailureKind::Load, "database is locked")),
        manual,
        &clock(),
    );

    assert_eq!(
        event,
        WebsiteEvent::Failed {
            detail: "database is locked".to_owned(),
            manual
        }
    );
    assert!(!folder.exists());
}

#[rstest]
#[case::by_itself(false)]
#[case::manual(true)]
fn a_failed_write_is_a_failure_with_the_write_errors_text(#[case] manual: bool) {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("missing").join("website");
    let error = write_calendars(&folder, FIRST, LAST, &calendars(&data())).unwrap_err();

    let event = generate(&folder, Ok(data()), manual, &clock());

    assert_eq!(
        event,
        WebsiteEvent::Failed {
            detail: error.to_string(),
            manual
        }
    );
}
