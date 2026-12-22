use jiff::Timestamp;
use jiff::civil::{Date, Weekday, date};
use oh3_core::{RestDays, StudioId, TimeRange, berlin};
use rstest::rstest;
use uuid::Uuid;

use super::*;

const FIRST: Date = date(2026, 12, 20);
const DAY: Date = date(2026, 12, 21);
const LAST: Date = date(2027, 12, 20);

/// Berlin wall-clock time `hh:mm` on `day`, `+n` meaning n days later.
fn at(day: Date, time: &str) -> Timestamp {
    let (extra, time) = match time.strip_prefix('+') {
        Some(rest) => (1, rest),
        None => (0, time),
    };
    let (hour, minute) = time.split_once(':').unwrap();
    let wall = day.checked_add(jiff::Span::new().days(extra)).unwrap().at(
        hour.parse().unwrap(),
        minute.parse().unwrap(),
        0,
        0,
    );
    berlin().to_timestamp(wall).unwrap()
}

fn range(day: Date, from: &str, to: &str) -> TimeRange {
    TimeRange::new(at(day, from), at(day, to)).unwrap()
}

fn id(n: u128) -> StudioId {
    StudioId(Uuid::from_u128(n))
}

fn studio(n: u128, name: &str, items: Vec<TimeRange>) -> StudioCalendar {
    StudioCalendar {
        studio: id(n),
        name: name.to_string(),
        color: "#ff9500".to_string(),
        text: "#000000".to_string(),
        days: std::collections::BTreeMap::new(),
        items,
    }
}

fn uuid(n: u128) -> String {
    Uuid::from_u128(n).hyphenated().to_string()
}

/// The content lines of `ics`, unfolded.
fn lines(ics: &str) -> Vec<String> {
    assert!(ics.ends_with("\r\n"), "{ics:?}");
    ics.strip_suffix("\r\n")
        .unwrap()
        .split("\r\n")
        .fold(Vec::<String>::new(), |mut lines, physical| {
            match physical.strip_prefix(' ') {
                Some(rest) => lines.last_mut().unwrap().push_str(rest),
                None => lines.push(physical.to_string()),
            }
            lines
        })
}

fn pairs(merged: &[TimeRange]) -> Vec<(String, String)> {
    merged.iter().map(|r| (utc(r.start()), utc(r.end()))).collect()
}

#[test]
fn utc_formats_winter_and_summer_instants() {
    let winter = at(DAY, "09:30");
    let summer = at(date(2027, 7, 1), "09:30");
    assert_eq!(utc(winter), "20261221T083000Z");
    assert_eq!(utc(summer), "20270701T073000Z");
}

#[test]
fn a_small_file_is_exactly_the_rule() {
    let calendar = studio(1, "Atelier", vec![range(DAY, "09:30", "12:30")]);
    let expected = format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//OH3 Studios//OH3 Studio Manager//DE\r\nCALSCALE:GREGORIAN\r\n\
         METHOD:PUBLISH\r\nNAME:Atelier\r\nX-WR-CALNAME:Atelier\r\nX-WR-TIMEZONE:Europe/Berlin\r\n\
         REFRESH-INTERVAL;VALUE=DURATION:PT5M\r\nX-PUBLISHED-TTL:PT5M\r\nX-APPLE-CALENDAR-COLOR:#ff9500\r\n\
         BEGIN:VEVENT\r\nUID:studio-{}-20261221T083000Z-20261221T1\r\n 13000Z@oh3-studio-manager\r\n\
         DTSTAMP:20261219T230000Z\r\nDTSTART:20261221T083000Z\r\nDTEND:20261221T113000Z\r\n\
         SUMMARY:Atelier belegt\r\nTRANSP:TRANSPARENT\r\nCLASS:PUBLIC\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
        uuid(1)
    );
    assert_eq!(render_studio_ics(FIRST, LAST, RestDays::NONE, &calendar), expected);
}

#[rstest]
#[case::bound_entry_and_nobody_free(&[("09:30", "12:30"), ("09:30", "12:30")], &[("20261221T083000Z", "20261221T113000Z")])]
#[case::same_end_long_first(&[("10:00", "12:00"), ("11:00", "12:00")], &[("20261221T090000Z", "20261221T110000Z")])]
#[case::same_start_long_first(&[("10:00", "12:00"), ("10:00", "11:00")], &[("20261221T090000Z", "20261221T110000Z")])]
#[case::chain(&[("10:00", "11:00"), ("10:30", "12:00"), ("11:30", "13:00")], &[("20261221T090000Z", "20261221T120000Z")])]
#[case::touching_stays_two(&[("10:00", "12:00"), ("12:00", "14:00")], &[("20261221T090000Z", "20261221T110000Z"), ("20261221T110000Z", "20261221T130000Z")])]
#[case::identical(&[("10:00", "12:00"), ("10:00", "12:00")], &[("20261221T090000Z", "20261221T110000Z")])]
#[case::contained(&[("10:00", "14:00"), ("11:00", "12:00")], &[("20261221T090000Z", "20261221T130000Z")])]
#[case::unsorted_input(&[("13:00", "14:00"), ("10:00", "11:00")], &[("20261221T090000Z", "20261221T100000Z"), ("20261221T120000Z", "20261221T130000Z")])]
#[case::over_midnight(&[("22:30", "+00:15")], &[("20261221T213000Z", "20261221T231500Z")])]
fn merge_examples(#[case] items: &[(&str, &str)], #[case] expected: &[(&str, &str)]) {
    let items: Vec<TimeRange> = items
        .iter()
        .map(|&(from, to)| TimeRange::new(at(DAY, from), at(DAY, to)).unwrap())
        .collect();
    let expected: Vec<(String, String)> = expected.iter().map(|&(a, b)| (a.to_string(), b.to_string())).collect();
    assert_eq!(pairs(&merge(&items)), expected);
}

#[test]
fn merge_on_the_spring_forward_day_is_one_real_hour() {
    let day = date(2027, 3, 28);
    let item = TimeRange::new(at(day, "01:30"), at(day, "03:30")).unwrap();
    assert_eq!(
        pairs(&merge(&[item])),
        [("20270328T003000Z".to_string(), "20270328T013000Z".to_string())]
    );
}

#[test]
fn merge_of_nothing_is_nothing() {
    assert_eq!(merge(&[]), []);
}

#[rstest]
#[case::plain("Atelier", "Atelier")]
#[case::punctuation("a,b;c\\d", "a\\,b\\;c\\\\d")]
#[case::newline("a\nb", "a\\nb")]
#[case::crlf("a\r\nb", "a\\nb")]
#[case::lone_cr("a\rb", "ab")]
#[case::tab_and_del("a\tb\u{7f}c", "abc")]
#[case::umlaut("Größe", "Größe")]
fn escape_cases(#[case] input: &str, #[case] expected: &str) {
    assert_eq!(escape_text(input), expected);
}

#[test]
fn a_line_of_75_octets_stays_and_one_of_76_is_folded() {
    let exact = "a".repeat(75);
    assert_eq!(fold(&exact), format!("{exact}\r\n"));
    let long = "a".repeat(76);
    assert_eq!(fold(&long), format!("{}\r\n a\r\n", "a".repeat(75)));
}

#[test]
fn folding_never_splits_a_character_and_unfolds_to_the_original() {
    // 74 ASCII, then a 2-byte umlaut that would end at octet 76; then, after a fold, 4-byte emojis against the limit.
    let line = format!("{}ä{}{}", "a".repeat(74), "x".repeat(72), "😀".repeat(5));
    let folded = fold(&line);
    assert!(folded.ends_with("\r\n"));
    let physical: Vec<&str> = folded.strip_suffix("\r\n").unwrap().split("\r\n").collect();
    assert!(physical.len() >= 3, "{physical:?}");
    for (index, part) in physical.iter().enumerate() {
        assert!(part.len() <= 75, "{part:?} has {} octets", part.len());
        if index > 0 {
            assert!(part.starts_with(' '));
        }
    }
    assert_eq!(physical[0], "a".repeat(74), "the umlaut moves to the next line whole");
    assert_eq!(lines(&folded), [line]);
}

#[test]
fn a_continuation_line_holds_74_octets_after_its_space() {
    let line = "b".repeat(75 + 74 + 1);
    let folded = fold(&line);
    let physical: Vec<&str> = folded.strip_suffix("\r\n").unwrap().split("\r\n").collect();
    assert_eq!(physical.iter().map(|part| part.len()).collect::<Vec<_>>(), [75, 75, 2]);
}

#[test]
fn the_uid_line_is_folded() {
    let ics = render_studio_ics(
        FIRST,
        LAST,
        RestDays::NONE,
        &studio(1, "A", vec![range(DAY, "10:00", "11:00")]),
    );
    let uid = ics.split("\r\n").position(|line| line.starts_with("UID:")).unwrap();
    let all: Vec<&str> = ics.split("\r\n").collect();
    assert_eq!(all[uid].len(), 75);
    assert!(all[uid + 1].starts_with(' '));
}

#[test]
fn name_and_summary_are_escaped_everywhere() {
    let ics = render_studio_ics(
        FIRST,
        LAST,
        RestDays::NONE,
        &studio(1, "A,B;C\\D\nE", vec![range(DAY, "10:00", "11:00")]),
    );
    let lines = lines(&ics);
    for expected in [
        "NAME:A\\,B\\;C\\\\D\\nE",
        "X-WR-CALNAME:A\\,B\\;C\\\\D\\nE",
        "SUMMARY:A\\,B\\;C\\\\D\\nE belegt",
    ] {
        assert!(lines.iter().any(|line| line == expected), "{expected} in {lines:?}");
    }
}

#[test]
fn every_line_ends_in_crlf_and_no_bare_newline_or_return_remains() {
    let ics = render_studio_ics(
        FIRST,
        LAST,
        RestDays::NONE,
        &studio(
            1,
            "a\r\nb\rc\nd",
            vec![range(DAY, "10:00", "11:00"), range(DAY, "12:00", "13:00")],
        ),
    );
    assert!(ics.ends_with("END:VCALENDAR\r\n"));
    assert_eq!(ics.matches('\n').count(), ics.matches("\r\n").count());
    assert_eq!(ics.matches('\r').count(), ics.matches("\r\n").count());
}

#[test]
fn an_empty_calendar_is_the_header_and_the_end() {
    let ics = render_studio_ics(FIRST, LAST, RestDays::NONE, &studio(1, "Atelier", vec![]));
    let lines = lines(&ics);
    assert_eq!(lines.last().unwrap(), "END:VCALENDAR");
    assert_eq!(lines[lines.len() - 2], "X-APPLE-CALENDAR-COLOR:#ff9500");
    assert!(!ics.contains("VEVENT"));
    let combined = lines_of_combined(&[]);
    assert_eq!(combined.last().unwrap(), "END:VCALENDAR");
    assert_eq!(combined[combined.len() - 2], "X-PUBLISHED-TTL:PT5M");
}

fn lines_of_combined(calendars: &[StudioCalendar]) -> Vec<String> {
    lines(&render_combined_ics(FIRST, LAST, RestDays::NONE, calendars))
}

#[test]
fn a_studios_events_are_sorted_by_start_then_end() {
    let items = vec![range(DAY, "14:00", "15:00"), range(DAY, "10:00", "11:00")];
    let lines = lines(&render_studio_ics(FIRST, LAST, RestDays::NONE, &studio(1, "A", items)));
    let starts: Vec<&String> = lines.iter().filter(|line| line.starts_with("DTSTART:")).collect();
    assert_eq!(starts, ["DTSTART:20261221T090000Z", "DTSTART:20261221T130000Z"]);
}

#[test]
fn the_combined_file_has_its_own_name_no_colour_and_every_studios_events_in_order() {
    let item = range(DAY, "09:30", "12:30");
    let calendars = [
        studio(1, "Eins", vec![item]),
        studio(2, "Zwei", vec![item]),
        studio(3, "Drei", vec![item, range(DAY, "08:00", "09:00")]),
    ];
    let ics = render_combined_ics(FIRST, LAST, RestDays::NONE, &calendars);
    let lines = lines(&ics);
    assert!(lines.contains(&"NAME:Alle Studios".to_string()));
    assert!(lines.contains(&"X-WR-CALNAME:Alle Studios".to_string()));
    assert!(!ics.contains("X-APPLE-CALENDAR-COLOR"));
    let summaries: Vec<&String> = lines.iter().filter(|line| line.starts_with("SUMMARY:")).collect();
    assert_eq!(
        summaries,
        [
            "SUMMARY:Drei belegt",
            "SUMMARY:Eins belegt",
            "SUMMARY:Zwei belegt",
            "SUMMARY:Drei belegt"
        ]
    );
    let uids: Vec<&String> = lines.iter().filter(|line| line.starts_with("UID:")).collect();
    assert_eq!(
        uids[1],
        &format!(
            "UID:studios-{}-20261221T083000Z-20261221T113000Z@oh3-studio-manager",
            uuid(1)
        )
    );
    let own = lines_of(&calendars[0]);
    assert!(uids.iter().all(|uid| !own.contains(uid)));
}

fn lines_of(calendar: &StudioCalendar) -> Vec<String> {
    lines(&render_studio_ics(FIRST, LAST, RestDays::NONE, calendar))
}

#[test]
fn the_combined_file_orders_same_start_by_studio_position() {
    let calendars = [
        studio(9, "Neun", vec![range(DAY, "10:00", "12:00")]),
        studio(1, "Eins", vec![range(DAY, "10:00", "11:00")]),
    ];
    let lines = lines_of_combined(&calendars);
    let summaries: Vec<&String> = lines.iter().filter(|line| line.starts_with("SUMMARY:")).collect();
    assert_eq!(summaries, ["SUMMARY:Neun belegt", "SUMMARY:Eins belegt"]);
}

#[test]
fn studios_never_merge_in_the_combined_file() {
    let calendars = [
        studio(1, "Eins", vec![range(DAY, "10:00", "12:00")]),
        studio(2, "Zwei", vec![range(DAY, "11:00", "13:00")]),
    ];
    let lines = lines_of_combined(&calendars);
    assert_eq!(lines.iter().filter(|line| *line == "BEGIN:VEVENT").count(), 2);
}

#[rstest]
#[case(date(2026, 12, 20), "DTSTAMP:20261219T230000Z")]
#[case(date(2027, 7, 1), "DTSTAMP:20270630T220000Z")]
fn dtstamp_is_berlin_midnight_of_the_first_day_in_utc(#[case] first: Date, #[case] expected: &str) {
    let calendar = studio(1, "A", vec![range(DAY, "10:00", "11:00"), range(DAY, "12:00", "13:00")]);
    let lines = lines(&render_studio_ics(first, LAST, RestDays::NONE, &calendar));
    let stamps: Vec<&String> = lines.iter().filter(|line| line.starts_with("DTSTAMP:")).collect();
    assert_eq!(stamps, [expected, expected]);
}

#[test]
fn an_empty_name_and_a_long_name_are_written() {
    let item = vec![range(DAY, "10:00", "11:00")];
    let lines_empty = lines_of(&studio(1, "", item.clone()));
    assert!(lines_empty.contains(&"NAME:".to_string()));
    assert!(lines_empty.contains(&"SUMMARY: belegt".to_string()));
    let long = "ä".repeat(200);
    let ics = render_studio_ics(FIRST, LAST, RestDays::NONE, &studio(1, &long, item));
    assert!(ics.split("\r\n").all(|line| line.len() <= 75));
    assert!(lines(&ics).contains(&format!("NAME:{long}")));
}

/// 2026-12-28 is a Monday.
const MONDAY: Date = date(2026, 12, 28);

fn set(days: &[Weekday]) -> RestDays {
    days.iter().fold(RestDays::NONE, |rest, &day| rest.with(day, true))
}

fn mondays() -> RestDays {
    set(&[Weekday::Monday])
}

/// The lines of the all-day event of the file `stem` on `day`, the next day `next`, both `YYYYMMDD`, with `stamp` of
/// the range's first day.
fn rest_event(stem: &str, stamp: &str, day: &str, next: &str) -> Vec<String> {
    vec![
        "BEGIN:VEVENT".to_string(),
        format!("UID:{stem}-rest-{day}@oh3-studio-manager"),
        format!("DTSTAMP:{stamp}"),
        format!("DTSTART;VALUE=DATE:{day}"),
        format!("DTEND;VALUE=DATE:{next}"),
        "SUMMARY:Ruhetag".to_string(),
        "TRANSP:TRANSPARENT".to_string(),
        "CLASS:PUBLIC".to_string(),
        "END:VEVENT".to_string(),
    ]
}

/// The events of `lines`, each with its `BEGIN` and `END` line.
fn events_of(lines: &[String]) -> Vec<Vec<String>> {
    let mut events: Vec<Vec<String>> = Vec::new();
    let mut inside = false;
    for line in lines {
        if line == "BEGIN:VEVENT" {
            events.push(Vec::new());
            inside = true;
        }
        if inside {
            events.last_mut().unwrap().push(line.clone());
        }
        if line == "END:VEVENT" {
            inside = false;
        }
    }
    events
}

#[test]
fn a_rest_day_is_one_all_day_event() {
    let ics = render_studio_ics(MONDAY, MONDAY, mondays(), &studio(1, "Atelier", vec![]));

    let stem = format!("studio-{}", uuid(1));
    assert_eq!(
        events_of(&lines(&ics)),
        [rest_event(&stem, "20261227T230000Z", "20261228", "20261229")]
    );
}

#[test]
fn the_rest_day_at_the_years_end_ends_on_the_first_of_january() {
    let last_day = date(2026, 12, 31);
    let ics = render_studio_ics(last_day, last_day, set(&[Weekday::Thursday]), &studio(1, "A", vec![]));

    let stem = format!("studio-{}", uuid(1));
    assert_eq!(
        events_of(&lines(&ics)),
        [rest_event(&stem, "20261230T230000Z", "20261231", "20270101")]
    );
}

#[test]
fn the_first_and_the_last_day_of_the_range_have_an_event() {
    let last = date(2027, 1, 4);
    let ics = render_studio_ics(MONDAY, last, mondays(), &studio(1, "A", vec![]));

    let stem = format!("studio-{}", uuid(1));
    assert_eq!(
        events_of(&lines(&ics)),
        [
            rest_event(&stem, "20261227T230000Z", "20261228", "20261229"),
            rest_event(&stem, "20261227T230000Z", "20270104", "20270105"),
        ]
    );
}

#[test]
fn the_rest_days_come_in_date_order_before_the_timed_events_which_stay() {
    let day = date(2026, 12, 28);
    let calendar = studio(1, "Eins", vec![range(day, "10:00", "11:00")]);
    let ics = render_studio_ics(
        DAY,
        date(2027, 1, 3),
        set(&[Weekday::Sunday, Weekday::Monday]),
        &calendar,
    );

    let starts: Vec<String> = lines(&ics)
        .into_iter()
        .filter(|line| line.starts_with("DTSTART") || line.starts_with("SUMMARY:"))
        .collect();
    assert_eq!(
        starts,
        [
            "DTSTART;VALUE=DATE:20261221",
            "SUMMARY:Ruhetag",
            "DTSTART;VALUE=DATE:20261227",
            "SUMMARY:Ruhetag",
            "DTSTART;VALUE=DATE:20261228",
            "SUMMARY:Ruhetag",
            "DTSTART;VALUE=DATE:20270103",
            "SUMMARY:Ruhetag",
            "DTSTART:20261228T090000Z",
            "SUMMARY:Eins belegt",
        ]
    );
}

#[rstest]
#[case::two_studios(&["Eins", "Zwei"])]
#[case::no_studio(&[])]
fn the_combined_file_has_each_rest_day_once(#[case] names: &[&str]) {
    let calendars: Vec<StudioCalendar> = (1..)
        .zip(names)
        .map(|(n, name)| studio(n, name, vec![range(MONDAY, "10:00", "11:00")]))
        .collect();

    let ics = render_combined_ics(MONDAY, MONDAY, mondays(), &calendars);

    let events = events_of(&lines(&ics));
    assert_eq!(
        events[0],
        rest_event("studios", "20261227T230000Z", "20261228", "20261229")
    );
    assert_eq!(events.len(), 1 + names.len(), "{events:?}");
}

#[test]
fn two_renders_give_the_same_bytes() {
    let calendars = [studio(1, "A", vec![range(DAY, "10:00", "11:00")])];
    assert_eq!(
        render_studio_ics(FIRST, LAST, RestDays::NONE, &calendars[0]),
        render_studio_ics(FIRST, LAST, RestDays::NONE, &calendars[0])
    );
    assert_eq!(
        render_combined_ics(FIRST, LAST, RestDays::NONE, &calendars),
        render_combined_ics(FIRST, LAST, RestDays::NONE, &calendars)
    );
}
