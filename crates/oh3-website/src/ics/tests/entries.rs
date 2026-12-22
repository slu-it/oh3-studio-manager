//! The timed events (ADR 0026, amendment "entry types in the subscriptions"): one per entry, never merged, with the
//! type in the title, numbered UIDs and their order.

use super::*;

#[test]
fn the_type_name_is_escaped_in_the_summary() {
    let calendar = typed(1, "A", vec![entry(range(DAY, "10:00", "11:00"), Some("a,b;c\\d"))]);
    assert!(lines_of(&calendar).contains(&"SUMMARY:A: a\\,b\\;c\\\\d".to_string()));
}

#[test]
fn a_long_type_name_folds_and_unfolds_to_the_original() {
    let long = "ü".repeat(50);
    let calendar = typed(1, "A", vec![entry(range(DAY, "10:00", "11:00"), Some(&long))]);

    let ics = render_studio_ics(FIRST, LAST, RestDays::NONE, &calendar);

    assert!(ics.split("\r\n").all(|line| line.len() <= 75), "{ics}");
    assert!(lines(&ics).contains(&format!("SUMMARY:A: {long}")), "{ics}");
}

/// The `DTSTART:` and `DTEND:` lines of `lines`, joined per event.
fn times(lines: &[String]) -> Vec<String> {
    events_of(lines)
        .iter()
        .map(|event| {
            let value = |key: &str| {
                let line = event.iter().find_map(|line| line.strip_prefix(key)).unwrap();
                line[9..13].to_string()
            };
            format!("{}-{}", value("DTSTART:"), value("DTEND:"))
        })
        .collect()
}

#[rstest]
#[case::overlapping(&[("10:00", "12:00"), ("11:00", "13:00")], &["0900-1100", "1000-1200"])]
#[case::contained(&[("10:00", "14:00"), ("11:00", "12:00")], &["0900-1300", "1000-1100"])]
#[case::touching(&[("10:00", "12:00"), ("12:00", "14:00")], &["0900-1100", "1100-1300"])]
#[case::identical(&[("10:00", "12:00"), ("10:00", "12:00")], &["0900-1100", "0900-1100"])]
fn entries_are_never_merged(#[case] entries: &[(&str, &str)], #[case] expected: &[&str]) {
    let items = entries.iter().map(|&(from, to)| range(DAY, from, to)).collect();
    assert_eq!(times(&lines_of(&studio(1, "A", items))), expected);
}

/// The part of each `UID:` line before the `@`, without the file's `stem`.
fn uids(lines: &[String], stem: &str) -> Vec<String> {
    lines
        .iter()
        .filter_map(|line| line.strip_prefix(&format!("UID:{stem}-")))
        .map(|rest| rest.strip_suffix("@oh3-studio-manager").unwrap().to_string())
        .collect()
}

const TEN_TO_TWELVE: &str = "20261221T090000Z-20261221T110000Z";

#[test]
fn entries_with_the_same_start_and_end_are_numbered_from_the_second_on() {
    let item = range(DAY, "10:00", "12:00");
    let calendar = studio(1, "A", vec![item, item, item, range(DAY, "10:00", "13:00")]);

    let found = uids(&lines_of(&calendar), &format!("studio-{}", uuid(1)));

    assert_eq!(
        found,
        [
            TEN_TO_TWELVE.to_string(),
            format!("{TEN_TO_TWELVE}-2"),
            format!("{TEN_TO_TWELVE}-3"),
            "20261221T090000Z-20261221T120000Z".to_string(),
        ]
    );
}

#[test]
fn the_combined_file_numbers_each_studio_on_its_own() {
    let item = range(DAY, "10:00", "12:00");
    let calendars = [studio(1, "Eins", vec![item, item]), studio(2, "Zwei", vec![item])];

    let lines = lines_of_combined(&calendars);

    assert_eq!(
        uids(&lines, "studios"),
        [
            format!("{}-{TEN_TO_TWELVE}", uuid(1)),
            format!("{}-{TEN_TO_TWELVE}-2", uuid(1)),
            format!("{}-{TEN_TO_TWELVE}", uuid(2)),
        ]
    );
}

/// The `SUMMARY:` values of `lines`.
fn summaries(lines: &[String]) -> Vec<&str> {
    lines.iter().filter_map(|line| line.strip_prefix("SUMMARY:")).collect()
}

#[test]
fn a_studios_events_are_sorted_by_start_then_end_and_keep_the_given_order_for_the_same_time() {
    let calendar = typed(
        1,
        "A",
        vec![
            entry(range(DAY, "10:00", "12:00"), Some("Zuerst")),
            entry(range(DAY, "10:00", "12:00"), Some("Danach")),
            entry(range(DAY, "10:00", "11:00"), Some("Kurz")),
            entry(range(DAY, "09:00", "14:00"), Some("Früh")),
        ],
    );

    assert_eq!(
        summaries(&lines_of(&calendar)),
        ["A: Früh", "A: Kurz", "A: Zuerst", "A: Danach"]
    );
}

#[test]
fn the_combined_file_is_sorted_by_start_then_studio_then_end() {
    let calendars = [
        typed(
            9,
            "Neun",
            vec![
                entry(range(DAY, "10:00", "13:00"), Some("Lang")),
                entry(range(DAY, "11:00", "12:00"), Some("Spät")),
            ],
        ),
        typed(
            1,
            "Eins",
            vec![
                entry(range(DAY, "10:00", "11:00"), Some("Kurz")),
                entry(range(DAY, "09:00", "10:00"), Some("Früh")),
            ],
        ),
    ];

    assert_eq!(
        summaries(&lines_of_combined(&calendars)),
        ["Eins: Früh", "Neun: Lang", "Eins: Kurz", "Neun: Spät"]
    );
}

#[rstest]
#[case::over_midnight(DAY, "22:30", "+00:15", "20261221T213000Z", "20261221T231500Z")]
#[case::spring_forward(date(2027, 3, 28), "01:30", "03:30", "20270328T003000Z", "20270328T013000Z")]
fn an_entry_across_midnight_or_the_clock_change_is_one_event_in_utc(
    #[case] day: Date,
    #[case] from: &str,
    #[case] to: &str,
    #[case] start: &str,
    #[case] end: &str,
) {
    let lines = lines_of(&studio(1, "A", vec![range(day, from, to)]));

    let events = events_of(&lines);
    assert_eq!(events.len(), 1, "{events:?}");
    let times: Vec<&String> = events[0].iter().filter(|line| line.starts_with("DT")).collect();
    assert_eq!(times[1..], [&format!("DTSTART:{start}"), &format!("DTEND:{end}")]);
}
