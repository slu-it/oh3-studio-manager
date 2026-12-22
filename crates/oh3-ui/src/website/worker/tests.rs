use super::*;
use crate::store::FailureKind;
use crate::test_support::{id, kind, studio, type_id};
use jiff::Timestamp;
use jiff::civil::{Date, Weekday, date};
use oh3_core::{
    BreakLength, CalendarEntry, DayBusy, EntryDetails, EntryId, EntryLink, PeopleWorking, Planning, RestDays,
    StaffingRole, Studio, StudioColor, StudioId, TimeRange, TypePattern,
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

fn coloured(studio: Studio, color: StudioColor) -> Studio {
    Studio { color, ..studio }
}

/// Two studios (orange and blue), one person working with a break of 30 minutes, and one entry that binds the person
/// in the first studio from 10:00 to 12:00 on [`FIRST`]: the rule makes both studios busy.
fn data() -> PublicCalendarData {
    let mut binds = kind(1, "Shooting", TypePattern::Plain);
    binds.staffing = StaffingRole::Binds;
    PublicCalendarData {
        first: FIRST,
        last: LAST,
        studios: vec![
            coloured(studio(1, "Studio 1"), StudioColor::Orange),
            coloured(studio(2, "Studio 2"), StudioColor::Blue),
        ],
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
            ..Planning::default()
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
fn the_calendars_are_the_rules_items_per_studio_split_into_days_with_the_studios_colours() {
    let data = data();

    let calendars = calendars(&data);

    let ids: Vec<StudioId> = data.studios.iter().map(|studio| studio.id).collect();
    let rule = oh3_core::availability(
        &data.entries,
        &data.statuses,
        &data.types,
        &ids,
        data.planning,
        FIRST,
        LAST,
    );
    let expected: Vec<StudioCalendar> = rule
        .into_iter()
        .zip([("Studio 1", "#ff9500", "#000000"), ("Studio 2", "#007aff", "#ffffff")])
        .map(|((studio, items), (name, color, text))| StudioCalendar {
            studio,
            name: name.to_string(),
            color: color.to_string(),
            text: text.to_string(),
            days: oh3_core::item_days(&items, FIRST, LAST),
            items,
        })
        .collect();
    assert_eq!(calendars, expected);
    assert_eq!(
        calendars.iter().map(|calendar| calendar.studio).collect::<Vec<_>>(),
        vec![id(1), id(2)]
    );
    assert_eq!(
        calendars
            .iter()
            .map(|calendar| calendar.name.as_str())
            .collect::<Vec<_>>(),
        ["Studio 1", "Studio 2"]
    );
    assert!(
        calendars.iter().all(|calendar| calendar.days.contains_key(&FIRST)),
        "the bound person blocks both studios: {calendars:?}"
    );
}

#[test]
fn the_calendars_days_are_closed_on_rest_days_and_their_items_are_not() {
    let monday = date(2026, 12, 21);
    let mut data = data();
    data.last = monday;
    data.entries[0].time = TimeRange::new(
        "2026-12-21T10:00:00+01:00".parse().unwrap(),
        "2026-12-21T12:00:00+01:00".parse().unwrap(),
    )
    .unwrap();
    let open = calendars(&data);
    data.planning.rest_days = RestDays::NONE.with(Weekday::Monday, true);

    let closed = calendars(&data);

    for (closed, open) in closed.iter().zip(&open) {
        assert_eq!(closed.days[&monday], [DayBusy { from: 0, until: 1440 }]);
        assert!(!closed.items.is_empty(), "{closed:?}");
        assert_eq!(closed.items, open.items);
    }
    assert_eq!(closed.len(), 2);
}

#[test]
fn an_answer_with_data_writes_the_studios_files_and_the_combined_ones_and_is_done_at_the_clocks_time() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("website");

    let event = generate(&folder, Ok(data()), false, &clock());

    assert_eq!(
        event,
        WebsiteEvent::Done {
            at: clock()(),
            written: Written {
                studios: 2,
                changed: 9,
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
                format!("{}.ics", file_stem(studio)),
            ]
        })
        .chain(["studios.json", "studios.html", "studios.ics"].map(String::from))
        .collect();
    assert_eq!(files(&folder), expected);
    // The names and colours reach the files: a studio's own and the combined one.
    let own = std::fs::read_to_string(folder.join(format!("{}.json", file_stem(id(2))))).unwrap();
    assert!(
        own.contains(r##""studios":[{"name":"Studio 2","color":"#007aff","text":"#ffffff"}]"##),
        "{own}"
    );
    let all = std::fs::read_to_string(folder.join("studios.json")).unwrap();
    assert!(
        all.contains(
            r##""studios":[{"name":"Studio 1","color":"#ff9500","text":"#000000"},{"name":"Studio 2","color":"#007aff","text":"#ffffff"}]"##
        ),
        "{all}"
    );
}

#[test]
fn the_written_files_name_the_rest_days_of_the_planning() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("website");
    let mut data = data();
    data.last = date(2026, 12, 21);
    data.planning.rest_days = RestDays::NONE.with(Weekday::Monday, true);

    generate(&folder, Ok(data), false, &clock());

    let all = std::fs::read_to_string(folder.join("studios.json")).unwrap();
    assert!(all.contains(r#""rest":[0]"#), "{all}");
    let ics = std::fs::read_to_string(folder.join("studios.ics")).unwrap();
    assert!(
        ics.contains("DTSTART;VALUE=DATE:20261221\r\nDTEND;VALUE=DATE:20261222\r\nSUMMARY:Ruhetag\r\n"),
        "{ics}"
    );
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
    let error = write_calendars(&folder, FIRST, LAST, RestDays::NONE, &calendars(&data())).unwrap_err();

    let event = generate(&folder, Ok(data()), manual, &clock());

    assert_eq!(
        event,
        WebsiteEvent::Failed {
            detail: error.to_string(),
            manual
        }
    );
}
