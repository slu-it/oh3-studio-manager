//! The JSON and the HTML of a calendar (ADR 0026, "The JSON", "The page" and the amendments).

use std::collections::BTreeMap;
use std::fmt::Write;

use jiff::civil::Date;
use oh3_core::{DayBusy, RestDays};

use crate::StudioCalendar;

const TEMPLATE: &str = include_str!("../assets/page.html");
const STYLE: &str = include_str!("../assets/calendar.css");
const LABELS: &str = include_str!("../assets/labels.js");
const LAYOUT: &str = include_str!("../assets/layout.js");
const SCRIPT: &str = include_str!("../assets/calendar.js");

/// A calendar's JSON (ADR 0026, amendment "entries, lanes and colours"), compact, version 3: `studios` holds each
/// calendar's name, colour and text colour in the order given; `busy` holds only days with an item, in date order, each
/// item `["HH:MM","HH:MM",index]` with the index of its calendar, sorted by start, then index (a calendar's parts of a
/// day keep their order). `rest` lists the selected rest days as weekdays, 0 for Monday (ADR 0028), before `studios`.
/// A studio's own file is the calendar alone: its one studio, index 0 everywhere.
pub(crate) fn render_json(first: Date, last: Date, rest: RestDays, calendars: &[StudioCalendar]) -> String {
    let studios: Vec<String> = calendars
        .iter()
        .map(|calendar| {
            format!(
                r#"{{"name":{},"color":{},"text":{}}}"#,
                json_string(&calendar.name),
                json_string(&calendar.color),
                json_string(&calendar.text)
            )
        })
        .collect();
    let (hours_from, hours_until) = crate::HOURS;
    let rest: Vec<String> = rest.iter().map(|day| day.to_monday_zero_offset().to_string()).collect();
    let busy: Vec<String> = items_by_day(calendars)
        .iter()
        .map(|(day, items)| {
            let items: Vec<String> = items
                .iter()
                .map(|&(index, part)| format!(r#"["{}","{}",{index}]"#, clock(part.from), clock(part.until)))
                .collect();
            format!(r#""{day}":[{}]"#, items.join(","))
        })
        .collect();
    format!(
        r#"{{"version":3,"from":"{first}","until":"{last}","hours":[{hours_from},{hours_until}],"rest":[{}],"studios":[{}],"busy":{{{}}}}}"#,
        rest.join(","),
        studios.join(","),
        busy.join(",")
    )
}

/// The items of all `calendars` per day as (calendar index, part), each day's sorted by start, then index (stable: a
/// calendar's parts keep their order); days without an item are left out.
fn items_by_day(calendars: &[StudioCalendar]) -> BTreeMap<Date, Vec<(usize, DayBusy)>> {
    let mut days: BTreeMap<Date, Vec<(usize, DayBusy)>> = BTreeMap::new();
    for (index, calendar) in calendars.iter().enumerate() {
        for (day, parts) in calendar.days.iter().filter(|(_, parts)| !parts.is_empty()) {
            days.entry(*day)
                .or_default()
                .extend(parts.iter().map(|&part| (index, part)));
        }
    }
    for items in days.values_mut() {
        items.sort_by_key(|&(index, part)| (part.from, index));
    }
    days
}

/// `text` as a JSON string: `"` and `\` escaped, the control characters (below U+0020) as `\u00XX`, everything else as
/// it is (UTF-8).
fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            control if control < ' ' => {
                // Writing into a String cannot fail.
                let _ = write!(out, "\\u{:04x}", u32::from(control));
            }
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

/// `HH:MM` of minutes since midnight; 1440 is `24:00`.
fn clock(minutes: u16) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// The page: the template with the style and the three scripts (labels, layout, calendar: each uses the ones before)
/// inlined and the JSON's file name filled in. The same for every run of one build.
pub(crate) fn render_html(json_file: &str) -> String {
    // The name goes in first and the sources last, so that nothing inlined is searched for placeholders again.
    TEMPLATE
        .replace("@@JSON@@", &escape_attribute(json_file))
        .replace("@@STYLE@@", STYLE)
        .replace("@@LABELS@@", LABELS)
        .replace("@@LAYOUT@@", LAYOUT)
        .replace("@@SCRIPT@@", SCRIPT)
}

fn escape_attribute(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests;
