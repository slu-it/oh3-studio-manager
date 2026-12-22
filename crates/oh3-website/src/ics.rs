//! The iCalendar files (ADR 0026, amendment "subscribable calendars").

use jiff::civil::Date;
use jiff::{Timestamp, ToSpan};
use oh3_core::{RestDays, TimeRange, day_range};

use crate::{COMBINED_STEM, StudioCalendar, file_stem};

const CRLF: &str = "\r\n";
const COMBINED_NAME: &str = "Alle Studios";
/// The title of the all-day event of a rest day (ADR 0028).
const REST_SUMMARY: &str = "Ruhetag";
const UID_HOST: &str = "oh3-studio-manager";
/// Octets a physical line may hold, without its CRLF.
const LINE_LIMIT: usize = 75;

/// A studio's own file (`studio-<uuid>.ics`): an all-day event per rest day of `first..=last` (ADR 0028), then its
/// items merged into events, with its colour.
pub(crate) fn render_studio_ics(first: Date, last: Date, rest: RestDays, calendar: &StudioCalendar) -> String {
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
    let rest_days = rest_dates(first, last, rest);
    render(first, &stem, &calendar.name, Some(&calendar.color), &rest_days, &events)
}

/// `studios.ics`: each rest day of `first..=last` once, then every studio's events, named "Alle Studios", without a
/// colour.
pub(crate) fn render_combined_ics(first: Date, last: Date, rest: RestDays, calendars: &[StudioCalendar]) -> String {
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
    let rest_days = rest_dates(first, last, rest);
    render(first, COMBINED_STEM, COMBINED_NAME, None, &rest_days, &events)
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
