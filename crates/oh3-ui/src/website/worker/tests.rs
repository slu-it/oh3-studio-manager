use super::*;
use crate::store::FailureKind;
use crate::test_support::{id, kind, studio, type_id};
use jiff::Timestamp;
use jiff::civil::{Date, Weekday, date};
use oh3_core::{
    BookingId, BookingStatus, BreakLength, CalendarEntry, CustomerId, DayBusy, EntryDetails, EntryId, EntryLink,
    PeopleWorking, Planning, RawDetails, RestDays, StaffingRole, Studio, StudioColor, StudioEntry, StudioId, TimeRange,
    TypeName, TypePattern,
};
use oh3_website::{Written, file_stem, write_calendars};
use rstest::rstest;
use std::collections::{BTreeMap, BTreeSet, HashMap};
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
    // The entry's own time and type, while the days keep the break before it and after it and block the second studio.
    let shooting = StudioEntry {
        time: TimeRange::new(at("10:00"), at("12:00")).unwrap(),
        kind: Some(TypeName::parse("Shooting").unwrap()),
    };
    let expected: Vec<StudioCalendar> = rule
        .into_iter()
        .zip([("Studio 1", "#ff9500", "#000000"), ("Studio 2", "#007aff", "#ffffff")])
        .zip([vec![shooting.clone()], vec![]])
        .map(|(((studio, items), (name, color, text)), entries)| StudioCalendar {
            studio,
            name: name.to_string(),
            color: color.to_string(),
            text: text.to_string(),
            days: oh3_core::item_days(&items, FIRST, LAST),
            entries,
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
    // Its own item and the "nobody free" one in the first studio, the latter alone in the second.
    let block = DayBusy { from: 570, until: 750 };
    let parts: Vec<&[DayBusy]> = calendars
        .iter()
        .map(|calendar| calendar.days[&FIRST].as_slice())
        .collect();
    assert_eq!(parts, [&[block, block][..], &[block][..]]);
}

#[test]
fn the_calendars_days_are_closed_on_rest_days_and_their_entries_are_not() {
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
        assert_eq!(closed.entries, open.entries);
    }
    assert!(!closed[0].entries.is_empty(), "{closed:?}");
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

/// The contents of every file in `folder`, by name.
fn contents(folder: &Path) -> BTreeMap<String, String> {
    files(folder)
        .into_iter()
        .map(|name| {
            let text = std::fs::read_to_string(folder.join(&name)).unwrap();
            (name, text)
        })
        .collect()
}

#[test]
fn a_renamed_type_changes_the_ics_files_and_no_other_file() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("website");
    let mut data = data();
    let second = CalendarEntry {
        id: EntryId(uuid::Uuid::from_u128(2)),
        studio: id(2),
        ..data.entries[0].clone()
    };
    data.entries.push(second);
    generate(&folder, Ok(data.clone()), false, &clock());
    let before = contents(&folder);
    data.types[0].name = TypeName::parse("Portrait").unwrap();

    generate(&folder, Ok(data), false, &clock());

    let changed: Vec<String> = contents(&folder)
        .into_iter()
        .filter(|(name, text)| before[name] != *text)
        .map(|(name, _)| name)
        .collect();
    let mut ics: Vec<String> = [id(1), id(2)]
        .map(|studio| format!("{}.ics", file_stem(studio)))
        .into_iter()
        .chain(["studios.ics".to_owned()])
        .collect();
    ics.sort();
    assert_eq!(changed, ics);
}

#[test]
fn no_file_names_an_entry_its_booking_its_title_its_note_or_its_customer() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("website");
    let entry_id = "01890a5d-ac96-774b-bcce-b302099a8057";
    let customer_id = "01890a5d-ac96-7a3c-9e1f-5c7d2b4a6e90";
    let mut data = data();
    data.entries[0].id = EntryId(entry_id.parse().unwrap());
    data.entries[0].link = EntryLink::Standalone(Some(CustomerId(customer_id.parse().unwrap())));
    data.entries[0].details = EntryDetails::parse(&RawDetails {
        title: "Geheimtitel".to_owned(),
        note: "Geheimnotiz".to_owned(),
    })
    .unwrap();
    // A second entry, part of a confirmed booking, in the other studio with a type of its own.
    let booking_id = "01890a5d-ac96-7d10-8b4f-2a6c9e3f7b15";
    let booking = BookingId(booking_id.parse().unwrap());
    data.types.push(kind(2, "Mietstudio", TypePattern::Plain));
    data.entries.push(CalendarEntry {
        id: EntryId(uuid::Uuid::from_u128(2)),
        studio: id(2),
        kind: Some(type_id(2)),
        link: EntryLink::Booking(booking),
        ..data.entries[0].clone()
    });
    data.statuses.insert(booking, BookingStatus::Confirmed);

    generate(&folder, Ok(data), false, &clock());

    let written = contents(&folder);
    for summary in ["SUMMARY:Studio 1: Shooting\r\n", "SUMMARY:Studio 2: Mietstudio\r\n"] {
        assert!(
            written["studios.ics"].contains(summary),
            "{summary:?} is missing from studios.ics"
        );
    }
    let hidden = [
        "Geheimtitel",
        "Geheimnotiz",
        entry_id,
        customer_id,
        &entry_id.replace('-', ""),
        &customer_id.replace('-', ""),
        booking_id,
        &booking_id.replace('-', ""),
    ];
    for (name, text) in &written {
        for secret in hidden {
            assert!(!text.contains(secret), "{secret} in {name}");
        }
    }
}
