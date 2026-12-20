//! The JSON and the HTML of one studio (ADR 0026, "The JSON" and "The page").

use std::collections::BTreeMap;
use std::fmt::Write;

use jiff::civil::Date;

use crate::Piece;

const TEMPLATE: &str = include_str!("../assets/page.html");
const STYLE: &str = include_str!("../assets/calendar.css");
const LABELS: &str = include_str!("../assets/labels.js");
const SCRIPT: &str = include_str!("../assets/calendar.js");

/// A calendar's JSON, compact, in the order of ADR 0026: `busy` holds only days with a piece, in date order; each
/// piece names its studios by their index into `names`.
pub(crate) fn render_json(first: Date, last: Date, names: &[String], days: &BTreeMap<Date, Vec<Piece>>) -> String {
    let names: Vec<String> = names.iter().map(|name| json_string(name)).collect();
    let (hours_from, hours_until) = crate::HOURS;
    let busy: Vec<String> = days
        .iter()
        .filter(|(_, pieces)| !pieces.is_empty())
        .map(|(day, pieces)| {
            let pieces: Vec<String> = pieces
                .iter()
                .map(|piece| {
                    let studios: Vec<String> = piece.studios.iter().map(usize::to_string).collect();
                    format!(
                        r#"["{}","{}",[{}]]"#,
                        clock(piece.from),
                        clock(piece.until),
                        studios.join(",")
                    )
                })
                .collect();
            format!(r#""{day}":[{}]"#, pieces.join(","))
        })
        .collect();
    format!(
        r#"{{"version":2,"from":"{first}","until":"{last}","hours":[{hours_from},{hours_until}],"studios":[{}],"busy":{{{}}}}}"#,
        names.join(","),
        busy.join(",")
    )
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

/// The page: the template with the style and the two scripts (labels first) inlined and the JSON's file name filled
/// in. The same
/// for every run of one build.
pub(crate) fn render_html(json_file: &str) -> String {
    // The name goes in first and the sources last, so that nothing inlined is searched for placeholders again.
    TEMPLATE
        .replace("@@JSON@@", &escape_attribute(json_file))
        .replace("@@STYLE@@", STYLE)
        .replace("@@LABELS@@", LABELS)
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
