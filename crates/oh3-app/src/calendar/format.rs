//! The calendar's labels, in the current language: the toolbar's range, the column headers, the hours and an entry's
//! time. Written out from the `calendar.*` keys, no locale library; 24 hours, British English.

use jiff::civil::{Date, Weekday};
use oh3_core::{CalendarMode, CalendarView, iso_week};
use rust_i18n::t;

/// The toolbar's label for what `view` shows: the day written out, the week with its ISO number, or the month.
pub(crate) fn range_label(view: CalendarView) -> String {
    match view.mode {
        CalendarMode::Day => day_label(view.anchor),
        CalendarMode::Week => {
            let days = view.days();
            let first = days.first().copied().unwrap_or(view.anchor);
            let last = days.last().copied().unwrap_or(view.anchor);
            week_label(first, last)
        }
        CalendarMode::Month => t!(
            "calendar.month_label",
            month = month_long(view.anchor.month()),
            year = view.anchor.year()
        )
        .into_owned(),
    }
}

/// "Montag, 14. Dezember 2026" / "Monday 14 December 2026".
pub(crate) fn day_label(date: Date) -> String {
    t!(
        "calendar.day_long",
        weekday = weekday_long(date.weekday()),
        day = date.day(),
        month = month_long(date.month()),
        year = date.year()
    )
    .into_owned()
}

/// The week from `first` to `last` with the ISO week of `first`: "KW 51 · 14.–20. Dez. 2026" / "Week 51 · 14–20 Dec
/// 2026"; the month is written at both ends when they differ, the year once at the end (also across the year end).
pub(crate) fn week_label(first: Date, last: Date) -> String {
    let week = iso_week(first).1;
    let label = if first.month() == last.month() {
        t!(
            "calendar.week_one_month",
            week = week,
            first = first.day(),
            last = last.day(),
            month = month_short(last.month()),
            year = last.year()
        )
    } else {
        t!(
            "calendar.week_two_months",
            week = week,
            first = first.day(),
            first_month = month_short(first.month()),
            last = last.day(),
            last_month = month_short(last.month()),
            year = last.year()
        )
    };
    label.into_owned()
}

/// A day column's header: "Mo 14.12." / "Mon 14 Dec".
pub(crate) fn day_header(date: Date) -> String {
    t!(
        "calendar.day_header",
        weekday = weekday_short(date.weekday()),
        day = date.day(),
        month = date.month(),
        month_name = month_short(date.month())
    )
    .into_owned()
}

/// A day in a table's column: "Mi., 16.12.2026" / "Wed 16 Dec 2026".
pub(crate) fn table_day(date: Date) -> String {
    t!(
        "calendar.day_table",
        weekday = weekday_short(date.weekday()),
        day = date.day(),
        month = date.month(),
        month_name = month_short(date.month()),
        year = date.year()
    )
    .into_owned()
}

/// The hour on the time axis: "09:00".
pub(crate) fn hour_label(hour: u8) -> String {
    format!("{hour:02}:00")
}

/// An entry's time from `start` to `end` minutes since midnight: "10:00–12:00"; the end of the day is "24:00".
pub(crate) fn time_span(start: u16, end: u16) -> String {
    format!("{}–{}", clock(start), clock(end))
}

/// `HH:MM` of `minutes` since midnight.
pub(crate) fn clock(minutes: u16) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// The weekdays in the order of the calendar's columns, Monday first.
pub(crate) const WEEKDAYS: [Weekday; 7] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
    Weekday::Saturday,
    Weekday::Sunday,
];

/// The weekday's name: "Montag" / "Monday".
pub(crate) fn weekday_long(weekday: Weekday) -> String {
    // Literal keys, so the locale file's keys can be found by searching the code.
    let name = match weekday {
        Weekday::Monday => t!("calendar.weekday.mon"),
        Weekday::Tuesday => t!("calendar.weekday.tue"),
        Weekday::Wednesday => t!("calendar.weekday.wed"),
        Weekday::Thursday => t!("calendar.weekday.thu"),
        Weekday::Friday => t!("calendar.weekday.fri"),
        Weekday::Saturday => t!("calendar.weekday.sat"),
        Weekday::Sunday => t!("calendar.weekday.sun"),
    };
    name.into_owned()
}

/// The weekday's short name: "Mo" / "Mon".
pub(crate) fn weekday_short(weekday: Weekday) -> String {
    let name = match weekday {
        Weekday::Monday => t!("calendar.weekday_short.mon"),
        Weekday::Tuesday => t!("calendar.weekday_short.tue"),
        Weekday::Wednesday => t!("calendar.weekday_short.wed"),
        Weekday::Thursday => t!("calendar.weekday_short.thu"),
        Weekday::Friday => t!("calendar.weekday_short.fri"),
        Weekday::Saturday => t!("calendar.weekday_short.sat"),
        Weekday::Sunday => t!("calendar.weekday_short.sun"),
    };
    name.into_owned()
}

/// The name of month `month` (1 to 12): "Dezember" / "December". jiff's dates have no other months.
pub(crate) fn month_long(month: i8) -> String {
    let name = match month {
        1 => t!("calendar.month.jan"),
        2 => t!("calendar.month.feb"),
        3 => t!("calendar.month.mar"),
        4 => t!("calendar.month.apr"),
        5 => t!("calendar.month.may"),
        6 => t!("calendar.month.jun"),
        7 => t!("calendar.month.jul"),
        8 => t!("calendar.month.aug"),
        9 => t!("calendar.month.sep"),
        10 => t!("calendar.month.oct"),
        11 => t!("calendar.month.nov"),
        _ => t!("calendar.month.dec"),
    };
    name.into_owned()
}

/// The short name of month `month` (1 to 12): "Dez." / "Dec".
pub(crate) fn month_short(month: i8) -> String {
    let name = match month {
        1 => t!("calendar.month_short.jan"),
        2 => t!("calendar.month_short.feb"),
        3 => t!("calendar.month_short.mar"),
        4 => t!("calendar.month_short.apr"),
        5 => t!("calendar.month_short.may"),
        6 => t!("calendar.month_short.jun"),
        7 => t!("calendar.month_short.jul"),
        8 => t!("calendar.month_short.aug"),
        9 => t!("calendar.month_short.sep"),
        10 => t!("calendar.month_short.oct"),
        11 => t!("calendar.month_short.nov"),
        _ => t!("calendar.month_short.dec"),
    };
    name.into_owned()
}

#[cfg(test)]
mod tests;
