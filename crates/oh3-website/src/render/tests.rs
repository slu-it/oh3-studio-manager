use std::collections::BTreeMap;

use jiff::civil::{Date, Weekday, date};
use oh3_core::{DayBusy, RestDays, StudioId};
use rstest::rstest;
use uuid::Uuid;

use super::*;
use crate::file_stem;

fn busy(from: u16, until: u16) -> DayBusy {
    DayBusy { from, until }
}

fn days(rows: &[(Date, &[DayBusy])]) -> BTreeMap<Date, Vec<DayBusy>> {
    rows.iter().map(|&(day, parts)| (day, parts.to_vec())).collect()
}

/// Studio `n`, orange with black text, named `name`, with `days`.
fn calendar(n: u128, name: &str, days: BTreeMap<Date, Vec<DayBusy>>) -> StudioCalendar {
    StudioCalendar {
        studio: StudioId(Uuid::from_u128(n)),
        name: name.to_string(),
        color: "#ff9500".to_string(),
        text: "#000000".to_string(),
        days,
        entries: Vec::new(),
    }
}

fn json_of(calendars: &[StudioCalendar]) -> String {
    render_json(date(2026, 12, 20), date(2027, 12, 20), RestDays::NONE, calendars)
}

/// A studio's own file: its one studio, every item naming index 0.
fn own_json(days: &BTreeMap<Date, Vec<DayBusy>>) -> String {
    json_of(&[calendar(1, "Studio 1", days.clone())])
}

#[test]
fn the_json_of_no_busy_day_has_an_empty_busy_object() {
    let json = own_json(&BTreeMap::new());
    assert_eq!(
        json,
        r##"{"version":3,"from":"2026-12-20","until":"2027-12-20","hours":[10,22],"rest":[],"studios":[{"name":"Studio 1","color":"#ff9500","text":"#000000"}],"busy":{}}"##
    );
}

#[rstest]
#[case::none(&[], "[]")]
#[case::one(&[Weekday::Wednesday], "[2]")]
#[case::sunday_and_monday_ascending(&[Weekday::Sunday, Weekday::Monday], "[0,6]")]
fn the_json_names_the_rest_days_as_weekdays_from_monday(#[case] set: &[Weekday], #[case] written: &str) {
    let rest = set.iter().fold(RestDays::NONE, |rest, &day| rest.with(day, true));
    let json = render_json(date(2026, 12, 20), date(2027, 12, 20), rest, &[]);
    assert_eq!(
        json,
        format!(
            r#"{{"version":3,"from":"2026-12-20","until":"2027-12-20","hours":[10,22],"rest":{written},"studios":[],"busy":{{}}}}"#
        )
    );
}

#[test]
fn the_json_of_one_studio_lists_its_items_as_hours_and_minutes_and_index_0() {
    let map = days(&[(date(2026, 12, 21), &[busy(570, 750), busy(570, 750), busy(840, 1440)])]);
    let json = own_json(&map);
    assert_eq!(
        json,
        r##"{"version":3,"from":"2026-12-20","until":"2027-12-20","hours":[10,22],"rest":[],"studios":[{"name":"Studio 1","color":"#ff9500","text":"#000000"}],"busy":{"2026-12-21":[["09:30","12:30",0],["09:30","12:30",0],["14:00","24:00",0]]}}"##
    );
}

#[test]
fn the_json_lists_several_days_in_date_order() {
    let map = days(&[
        (date(2027, 1, 2), &[busy(0, 45)]),
        (date(2026, 12, 31), &[busy(1350, 1440)]),
        (date(2027, 1, 1), &[busy(0, 1440)]),
    ]);
    let json = own_json(&map);
    assert!(
        json.ends_with(
            r#""busy":{"2026-12-31":[["22:30","24:00",0]],"2027-01-01":[["00:00","24:00",0]],"2027-01-02":[["00:00","00:45",0]]}}"#
        ),
        "{json}"
    );
}

#[test]
fn a_day_without_parts_is_left_out() {
    let map = days(&[(date(2026, 12, 21), &[]), (date(2026, 12, 22), &[busy(60, 120)])]);
    let json = own_json(&map);
    assert!(
        json.ends_with(r#""busy":{"2026-12-22":[["01:00","02:00",0]]}}"#),
        "{json}"
    );
}

#[rstest]
#[case::midnight(0, "00:00")]
#[case::one_minute(1, "00:01")]
#[case::single_digits(425, "07:05")]
#[case::end_of_day(1440, "24:00")]
fn minutes_are_written_as_hh_mm(#[case] minutes: u16, #[case] text: &str) {
    let map = days(&[(date(2026, 12, 21), &[busy(minutes.min(1439), 1440)])]);
    let single = days(&[(date(2026, 12, 21), &[busy(0, minutes.max(1))])]);
    let from_json = own_json(&map);
    let until_json = own_json(&single);
    if minutes < 1440 {
        assert!(from_json.contains(&format!(r#"[["{text}","24:00",0]]"#)), "{from_json}");
    }
    if minutes > 0 {
        assert!(
            until_json.contains(&format!(r#"[["00:00","{text}",0]]"#)),
            "{until_json}"
        );
    }
}

#[test]
fn the_file_stem_is_studio_and_the_lowercase_hyphenated_uuid() {
    let studio = StudioId(Uuid::from_u128(0x0193_b3c4_8f5e_7a3b_9c4d_1234_5678_9abc));
    assert_eq!(file_stem(studio), "studio-0193b3c4-8f5e-7a3b-9c4d-123456789abc");
}

fn count(haystack: &str, needle: &str) -> usize {
    haystack.matches(needle).count()
}

#[test]
fn the_html_inlines_the_css_and_the_js_once_and_names_the_json() {
    let html = render_html("studio-abc.json");
    assert_eq!(count(&html, include_str!("../../assets/calendar.css")), 1);
    assert_eq!(count(&html, include_str!("../../assets/labels.js")), 1);
    assert_eq!(count(&html, include_str!("../../assets/layout.js")), 1);
    assert_eq!(count(&html, include_str!("../../assets/calendar.js")), 1);
    let labels = html.find(include_str!("../../assets/labels.js")).unwrap();
    let layout = html.find(include_str!("../../assets/layout.js")).unwrap();
    let calendar = html.find(include_str!("../../assets/calendar.js")).unwrap();
    assert!(
        labels < layout && layout < calendar,
        "the labels and the layout come first: the calendar's script uses them"
    );
    assert_eq!(count(&html, "studio-abc.json"), 1);
    assert!(html.starts_with("<!DOCTYPE html>"), "{}", &html[..html.len().min(40)]);
}

#[test]
fn the_html_has_no_placeholder_left() {
    let html = render_html("studio-abc.json");
    assert!(!html.contains("@@"), "a placeholder is left");
}

#[test]
fn the_same_input_gives_the_same_bytes() {
    assert_eq!(render_html("studio-abc.json"), render_html("studio-abc.json"));
    let map = days(&[(date(2026, 12, 21), &[busy(570, 750)])]);
    assert_eq!(own_json(&map), own_json(&map));
}

#[test]
fn inlining_cannot_end_the_script_or_style_element_early() {
    let css = include_str!("../../assets/calendar.css").to_ascii_lowercase();
    for js in [
        include_str!("../../assets/calendar.js"),
        include_str!("../../assets/labels.js"),
        include_str!("../../assets/layout.js"),
    ] {
        let js = js.to_ascii_lowercase();
        assert!(!js.contains("</script"));
        assert!(!js.contains("<!--"));
    }
    assert!(!css.contains("</style"));
}

#[test]
fn the_json_name_is_escaped_for_the_attribute() {
    let html = render_html(r#"a"b<c&d.json"#);
    assert!(html.contains("a&quot;b&lt;c&amp;d.json"));
}

#[test]
fn the_combined_json_lists_the_studios_in_order_and_each_days_items_by_start_then_studio_index() {
    let day = date(2026, 12, 21);
    let first = calendar(1, "Studio 1", days(&[(day, &[busy(570, 750), busy(600, 660)])]));
    let second = StudioCalendar {
        color: "#007aff".to_string(),
        text: "#ffffff".to_string(),
        ..calendar(2, "Studio 2", days(&[(day, &[busy(540, 600), busy(570, 600)])]))
    };
    let json = json_of(&[first, second]);
    assert_eq!(
        json,
        r##"{"version":3,"from":"2026-12-20","until":"2027-12-20","hours":[10,22],"rest":[],"studios":[{"name":"Studio 1","color":"#ff9500","text":"#000000"},{"name":"Studio 2","color":"#007aff","text":"#ffffff"}],"busy":{"2026-12-21":[["09:00","10:00",1],["09:30","12:30",0],["09:30","10:00",1],["10:00","11:00",0]]}}"##
    );
}

#[test]
fn the_combined_json_has_a_day_any_studio_has_items_on() {
    let first = calendar(1, "Studio 1", days(&[(date(2026, 12, 21), &[busy(60, 120)])]));
    let second = calendar(2, "Studio 2", days(&[(date(2026, 12, 22), &[busy(60, 120)])]));
    let json = json_of(&[first, second]);
    assert!(
        json.ends_with(r#""busy":{"2026-12-21":[["01:00","02:00",0]],"2026-12-22":[["01:00","02:00",1]]}}"#),
        "{json}"
    );
}

/// The JSON of studios named `names`, all orange, without items.
fn names_json(names: &[&str]) -> String {
    let calendars: Vec<StudioCalendar> = (1..)
        .zip(names)
        .map(|(n, name)| calendar(n, name, BTreeMap::new()))
        .collect();
    json_of(&calendars)
}

/// The `studios` entry of a studio whose name is written as `written`.
fn studio_json(written: &str) -> String {
    format!(r##"{{"name":{written},"color":"#ff9500","text":"#000000"}}"##)
}

#[test]
fn no_studios_give_an_empty_studios_list() {
    assert!(
        names_json(&[]).contains(r#""studios":[],"busy":{}"#),
        "{}",
        names_json(&[])
    );
}

#[rstest]
#[case::quote(r#"Studio "A""#, r#""Studio \"A\"""#)]
#[case::backslash(r"back\slash", r#""back\\slash""#)]
#[case::backslash_before_quote(r#"a\"b"#, r#""a\\\"b""#)]
#[case::closing_script("</script>", r#""</script>""#)]
#[case::umlaut_and_ampersand("Müller & Söhne", r#""Müller & Söhne""#)]
#[case::emoji("Studio 📸", r#""Studio 📸""#)]
#[case::newline("a\nb", r#""a\u000ab""#)]
#[case::tab_and_carriage_return("a\tb\rc", r#""a\u0009b\u000dc""#)]
#[case::lowest_control("a\u{1}b", r#""a\u0001b""#)]
#[case::highest_control("a\u{1f}b", r#""a\u001fb""#)]
#[case::space_is_no_control("a b", r#""a b""#)]
#[case::delete_is_no_json_control("a\u{7f}b", "\"a\u{7f}b\"")]
fn a_name_is_written_as_an_escaped_json_string(#[case] name: &str, #[case] written: &str) {
    let json = names_json(&[name]);
    let expected = format!(r#""studios":[{}],"busy""#, studio_json(written));
    assert!(json.contains(&expected), "{json}");
}

#[test]
fn a_name_of_a_hundred_characters_is_written_whole() {
    let name = "x".repeat(100);
    let expected = format!(r#""studios":[{}],"busy""#, studio_json(&format!(r#""{name}""#)));
    assert!(names_json(&[&name]).contains(&expected));
}

#[test]
fn a_hostile_name_leaves_no_raw_quote_inside_the_string() {
    let json = names_json(&[r#"Studio "A""#, r#"x" ,"y"#]);
    let expected = format!(
        r#""studios":[{},{}],"busy""#,
        studio_json(r#""Studio \"A\"""#),
        studio_json(r#""x\" ,\"y""#)
    );
    assert!(json.contains(&expected), "{json}");
}
