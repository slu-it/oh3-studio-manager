//! The iCalendar files (ADR 0026, amendments "subscribable calendars" and "entry types in the subscriptions"): one
//! event per entry with its type in the title, and the rest days as all-day events.

use std::collections::HashMap;

use jiff::civil::Date;
use jiff::{Timestamp, ToSpan};
use oh3_core::{RestDays, StudioEntry, TimeRange, day_range};

use crate::{COMBINED_STEM, StudioCalendar, file_stem};

const CRLF: &str = "\r\n";
const COMBINED_NAME: &str = "Alle Studios";
/// The title of the all-day event of a rest day (ADR 0028).
const REST_SUMMARY: &str = "Ruhetag";
const UID_HOST: &str = "oh3-studio-manager";
/// Octets a physical line may hold, without its CRLF.
const LINE_LIMIT: usize = 75;

/// A studio's own file (`studio-<uuid>.ics`): an all-day event per rest day of `first..=last` (ADR 0028), then one
/// event per entry, with its colour.
pub(crate) fn render_studio_ics(first: Date, last: Date, rest: RestDays, calendar: &StudioCalendar) -> String {
    let stem = file_stem(calendar.studio);
    let events = events(calendar, 0, &stem);
    let rest_days = rest_dates(first, last, rest);
    render(first, &stem, &calendar.name, Some(&calendar.color), &rest_days, &events)
}

/// `studios.ics`: each rest day of `first..=last` once, then every studio's events, named "Alle Studios", without a
/// colour.
pub(crate) fn render_combined_ics(first: Date, last: Date, rest: RestDays, calendars: &[StudioCalendar]) -> String {
    let mut all: Vec<Event> = Vec::new();
    for (index, calendar) in calendars.iter().enumerate() {
        let stem = format!("{COMBINED_STEM}-{}", calendar.studio.0.hyphenated());
        all.extend(events(calendar, index, &stem));
    }
    // Stable: events of one studio with the same start and end keep their order.
    all.sort_by_key(Event::order);
    let rest_days = rest_dates(first, last, rest);
    render(first, COMBINED_STEM, COMBINED_NAME, None, &rest_days, &all)
}

struct Event {
    range: TimeRange,
    /// The studio's position in the calendars.
    studio: usize,
    /// The `UID` before its `@`.
    uid: String,
    /// The escaped `SUMMARY` value.
    summary: String,
}

impl Event {
    /// Sorted by start, then the studio's position, then end.
    fn order(&self) -> (Timestamp, usize, Timestamp) {
        (self.range.start(), self.studio, self.range.end())
    }
}

/// One event per entry of `calendar`, sorted by start, then end (those with both the same keep their order). The `UID`s
/// are `<stem>-<start>-<end>`; the second of the same start and end gets `-2`, the third `-3`, and so on.
fn events(calendar: &StudioCalendar, studio: usize, stem: &str) -> Vec<Event> {
    let mut entries: Vec<&StudioEntry> = calendar.entries.iter().collect();
    entries.sort_by_key(|entry| (entry.time.start(), entry.time.end()));
    let name = escape_text(&calendar.name);
    let mut same: HashMap<TimeRange, usize> = HashMap::new();
    entries
        .into_iter()
        .map(|entry| {
            let count = same.entry(entry.time).or_default();
            *count += 1;
            let number = if *count > 1 { format!("-{count}") } else { String::new() };
            Event {
                range: entry.time,
                studio,
                uid: format!("{stem}-{}-{}{number}", utc(entry.time.start()), utc(entry.time.end())),
                summary: match &entry.kind {
                    Some(kind) => format!("{name}: {}", escape_text(kind.as_str())),
                    None => format!("{name} belegt"),
                },
            }
        })
        .collect()
}

/// The rest days of `first..=last` with `first` as today (ADR 0028), in date order.
fn rest_dates(first: Date, last: Date, rest: RestDays) -> Vec<Date> {
    first
        .series(1.day())
        .take_while(|&day| day <= last)
        .filter(|&day| rest.applies(day, first))
        .collect()
}

/// The file: its header, one all-day event per day of `rest_days` (`UID` from `stem`), then the `events`.
fn render(first: Date, stem: &str, name: &str, color: Option<&str>, rest_days: &[Date], events: &[Event]) -> String {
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
    for &day in rest_days {
        // Only the last date jiff knows has no next one; it gets no event.
        let Ok(next) = day.tomorrow() else {
            continue;
        };
        let (day, next) = (day.strftime("%Y%m%d"), next.strftime("%Y%m%d"));
        out.push_str(&fold("BEGIN:VEVENT"));
        out.push_str(&fold(&format!("UID:{stem}-rest-{day}@{UID_HOST}")));
        out.push_str(&fold(&format!("DTSTAMP:{stamp}")));
        out.push_str(&fold(&format!("DTSTART;VALUE=DATE:{day}")));
        out.push_str(&fold(&format!("DTEND;VALUE=DATE:{next}")));
        out.push_str(&fold(&format!("SUMMARY:{REST_SUMMARY}")));
        out.push_str(&fold("TRANSP:TRANSPARENT"));
        out.push_str(&fold("CLASS:PUBLIC"));
        out.push_str(&fold("END:VEVENT"));
    }
    for event in events {
        let start = utc(event.range.start());
        let end = utc(event.range.end());
        out.push_str(&fold("BEGIN:VEVENT"));
        out.push_str(&fold(&format!("UID:{}@{UID_HOST}", event.uid)));
        out.push_str(&fold(&format!("DTSTAMP:{stamp}")));
        out.push_str(&fold(&format!("DTSTART:{start}")));
        out.push_str(&fold(&format!("DTEND:{end}")));
        out.push_str(&fold(&format!("SUMMARY:{}", event.summary)));
        out.push_str(&fold("TRANSP:TRANSPARENT"));
        out.push_str(&fold("CLASS:PUBLIC"));
        out.push_str(&fold("END:VEVENT"));
    }
    out.push_str(&fold("END:VCALENDAR"));
    out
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
