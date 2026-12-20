use std::collections::BTreeMap;

use jiff::civil::{Date, date};
use oh3_core::{DayBusy, StudioId};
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

#[test]
fn the_json_of_no_busy_day_has_an_empty_busy_object() {
    let json = render_json(date(2026, 12, 20), date(2027, 12, 20), &BTreeMap::new());
    assert_eq!(
        json,
        r#"{"version":1,"from":"2026-12-20","until":"2027-12-20","hours":[7,23],"busy":{}}"#
    );
}

#[test]
fn the_json_of_one_day_lists_its_parts_as_hours_and_minutes() {
    let map = days(&[(date(2026, 12, 21), &[busy(570, 750), busy(840, 1440)])]);
    let json = render_json(date(2026, 12, 20), date(2027, 12, 20), &map);
    assert_eq!(
        json,
        r#"{"version":1,"from":"2026-12-20","until":"2027-12-20","hours":[7,23],"busy":{"2026-12-21":[["09:30","12:30"],["14:00","24:00"]]}}"#
    );
}

#[test]
fn the_json_lists_several_days_in_date_order() {
    let map = days(&[
        (date(2027, 1, 2), &[busy(0, 45)]),
        (date(2026, 12, 31), &[busy(1350, 1440)]),
        (date(2027, 1, 1), &[busy(0, 1440)]),
    ]);
    let json = render_json(date(2026, 12, 20), date(2027, 12, 20), &map);
    assert!(
        json.ends_with(
            r#""busy":{"2026-12-31":[["22:30","24:00"]],"2027-01-01":[["00:00","24:00"]],"2027-01-02":[["00:00","00:45"]]}}"#
        ),
        "{json}"
    );
}

#[test]
fn a_day_without_parts_is_left_out() {
    let map = days(&[(date(2026, 12, 21), &[]), (date(2026, 12, 22), &[busy(60, 120)])]);
    let json = render_json(date(2026, 12, 20), date(2027, 12, 20), &map);
    assert!(
        json.ends_with(r#""busy":{"2026-12-22":[["01:00","02:00"]]}}"#),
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
    let from_json = render_json(date(2026, 12, 20), date(2027, 12, 20), &map);
    let until_json = render_json(date(2026, 12, 20), date(2027, 12, 20), &single);
    if minutes < 1440 {
        assert!(from_json.contains(&format!(r#"[["{text}","24:00"]]"#)), "{from_json}");
    }
    if minutes > 0 {
        assert!(until_json.contains(&format!(r#"[["00:00","{text}"]]"#)), "{until_json}");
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
    assert_eq!(count(&html, include_str!("../../assets/calendar.js")), 1);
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
    assert_eq!(
        render_json(date(2026, 12, 20), date(2027, 12, 20), &map),
        render_json(date(2026, 12, 20), date(2027, 12, 20), &map)
    );
}

#[test]
fn inlining_cannot_end_the_script_or_style_element_early() {
    let js = include_str!("../../assets/calendar.js").to_ascii_lowercase();
    let css = include_str!("../../assets/calendar.css").to_ascii_lowercase();
    assert!(!js.contains("</script"));
    assert!(!js.contains("<!--"));
    assert!(!css.contains("</style"));
}

#[test]
fn the_json_name_is_escaped_for_the_attribute() {
    let html = render_html(r#"a"b<c&d.json"#);
    assert!(html.contains("a&quot;b&lt;c&amp;d.json"));
}
