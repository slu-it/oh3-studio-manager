//! The iCalendar files (ADR 0026, amendment "subscribable calendars").

use jiff::Timestamp;
use jiff::civil::Date;
use oh3_core::{TimeRange, day_range};

use crate::{COMBINED_STEM, StudioCalendar, file_stem};

const CRLF: &str = "\r\n";
const COMBINED_NAME: &str = "Alle Studios";
const UID_HOST: &str = "oh3-studio-manager";
/// Octets a physical line may hold, without its CRLF.
const LINE_LIMIT: usize = 75;

/// A studio's own file (`studio-<uuid>.ics`): its items merged into events, with its colour.
pub(crate) fn render_studio_ics(first: Date, calendar: &StudioCalendar) -> String {
    let stem = file_stem(calendar.studio);
    let events: Vec<Event> = merge(&calendar.items)
        .into_iter()
        .map(|range| Event {
            range,
            studio: 0,
            name: &calendar.name,
            uid_stem: stem.clone(),
        })
        .collect();
    render(first, &calendar.name, Some(&calendar.color), &events)
}

/// `studios.ics`: every studio's events, named "Alle Studios", without a colour.
pub(crate) fn render_combined_ics(first: Date, calendars: &[StudioCalendar]) -> String {
    let mut events: Vec<Event> = Vec::new();
    for (index, calendar) in calendars.iter().enumerate() {
        let uid_stem = format!("{COMBINED_STEM}-{}", calendar.studio.0.hyphenated());
        events.extend(merge(&calendar.items).into_iter().map(|range| Event {
            range,
            studio: index,
            name: &calendar.name,
            uid_stem: uid_stem.clone(),
        }));
    }
    events.sort_by_key(Event::order);
    render(first, COMBINED_NAME, None, &events)
}

struct Event<'a> {
    range: TimeRange,
    /// The studio's position in the calendars.
    studio: usize,
    name: &'a str,
    uid_stem: String,
}

impl Event<'_> {
    /// Sorted by start, then the studio's position, then end.
    fn order(&self) -> (Timestamp, usize, Timestamp) {
        (self.range.start(), self.studio, self.range.end())
    }
}

fn render(first: Date, name: &str, color: Option<&str>, events: &[Event]) -> String {
    let mut out = String::new();
    let name = escape_text(name);
    for line in [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        "PRODID:-//OH3 Studios//OH3 Studio Manager//DE",
        "CALSCALE:GREGORIAN",
        "METHOD:PUBLISH",
    ] {
        out.push_str(&fold(line));
    }
    out.push_str(&fold(&format!("NAME:{name}")));
    out.push_str(&fold(&format!("X-WR-CALNAME:{name}")));
    for line in [
        "X-WR-TIMEZONE:Europe/Berlin",
        "REFRESH-INTERVAL;VALUE=DURATION:PT5M",
        "X-PUBLISHED-TTL:PT5M",
    ] {
        out.push_str(&fold(line));
    }
    if let Some(color) = color {
        out.push_str(&fold(&format!("X-APPLE-CALENDAR-COLOR:{color}")));
    }
    let stamp = utc(day_range(first).start());
    for event in events {
        let start = utc(event.range.start());
        let end = utc(event.range.end());
        out.push_str(&fold("BEGIN:VEVENT"));
        out.push_str(&fold(&format!("UID:{}-{start}-{end}@{UID_HOST}", event.uid_stem)));
        out.push_str(&fold(&format!("DTSTAMP:{stamp}")));
        out.push_str(&fold(&format!("DTSTART:{start}")));
        out.push_str(&fold(&format!("DTEND:{end}")));
        out.push_str(&fold(&format!("SUMMARY:{} belegt", escape_text(event.name))));
        out.push_str(&fold("TRANSP:TRANSPARENT"));
        out.push_str(&fold("CLASS:PUBLIC"));
        out.push_str(&fold("END:VEVENT"));
    }
    out.push_str(&fold("END:VCALENDAR"));
    out
}

/// The items as events: those sharing an instant become one from the earliest start to the latest end (chains too);
/// items that only touch stay apart. Sorted by start, then end (callers need not sort).
fn merge(items: &[TimeRange]) -> Vec<TimeRange> {
    let mut sorted = items.to_vec();
    sorted.sort_by_key(|range| (range.start(), range.end()));
    let mut merged: Vec<TimeRange> = Vec::new();
    for range in sorted {
        match merged.last_mut() {
            Some(last) if range.start() < last.end() => {
                // Sorted by start, so `range` starts inside `last`; the range is non-empty by construction.
                if let Some(joined) = TimeRange::new(last.start(), last.end().max(range.end())) {
                    *last = joined;
                }
            }
            _ => merged.push(range),
        }
    }
    merged
}

/// A TEXT value (RFC 5545, 3.3.11): `\`, `;` and `,` escaped, a newline as `\n`, other control characters dropped
/// (a `\r` too, so `\r\n` is one newline). `char::is_control` also drops U+0080 to U+009F, on purpose.
fn escape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            other if other.is_control() => {}
            other => out.push(other),
        }
    }
    out
}

/// `line` plus CRLF, folded (RFC 5545, 3.1) into physical lines of at most 75 octets: CRLF and a space, which counts,
/// between them; never inside a character.
fn fold(line: &str) -> String {
    let mut out = String::with_capacity(line.len() + 2);
    let mut octets = 0;
    for character in line.chars() {
        let size = character.len_utf8();
        if octets + size > LINE_LIMIT {
            out.push_str(CRLF);
            out.push(' ');
            octets = 1;
        }
        out.push(character);
        octets += size;
    }
    out.push_str(CRLF);
    out
}

/// `YYYYMMDDTHHMMSSZ` in UTC.
fn utc(instant: Timestamp) -> String {
    instant.strftime("%Y%m%dT%H%M%SZ").to_string()
}

#[cfg(test)]
mod tests;
