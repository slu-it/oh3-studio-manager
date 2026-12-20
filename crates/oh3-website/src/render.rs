//! The JSON and the HTML of one studio (ADR 0026, "The JSON" and "The page").

use std::collections::BTreeMap;

use jiff::civil::Date;
use oh3_core::DayBusy;

const TEMPLATE: &str = include_str!("../assets/page.html");
const STYLE: &str = include_str!("../assets/calendar.css");
const SCRIPT: &str = include_str!("../assets/calendar.js");

/// The studio's JSON, compact, in the order of ADR 0026: `busy` holds only days with a part, in date order.
pub(crate) fn render_json(first: Date, last: Date, days: &BTreeMap<Date, Vec<DayBusy>>) -> String {
    let (hours_from, hours_until) = crate::HOURS;
    let busy: Vec<String> = days
        .iter()
        .filter(|(_, parts)| !parts.is_empty())
        .map(|(day, parts)| {
            let parts: Vec<String> = parts
                .iter()
                .map(|part| format!(r#"["{}","{}"]"#, clock(part.from), clock(part.until)))
                .collect();
            format!(r#""{day}":[{}]"#, parts.join(","))
        })
        .collect();
    format!(
        r#"{{"version":1,"from":"{first}","until":"{last}","hours":[{hours_from},{hours_until}],"busy":{{{}}}}}"#,
        busy.join(",")
    )
}

/// `HH:MM` of minutes since midnight; 1440 is `24:00`.
fn clock(minutes: u16) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// The page: the template with the style and the script inlined and the JSON's file name filled in. The same
/// for every run of one build.
pub(crate) fn render_html(json_file: &str) -> String {
    // The name goes in first and the sources last, so that nothing inlined is searched for placeholders again.
    TEMPLATE
        .replace("@@JSON@@", &escape_attribute(json_file))
        .replace("@@STYLE@@", STYLE)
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
