//! What the calendar shows: day, week or month around an anchor date, and how to move between them.

use jiff::ToSpan;
use jiff::civil::Date;

use super::time::{TimeRange, days_range};

/// The studio's core hours, `(first hour, end hour)`: 10:00 to 22:00. The day and week views shade the rest.
pub const CORE_HOURS: (u8, u8) = (10, 22);

/// The hour at the top of the day and week views when they open.
pub const DEFAULT_TOP_HOUR: u8 = 9;

/// How much the calendar shows at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CalendarMode {
    Day,
    #[default]
    Week,
    Month,
}

impl CalendarMode {
    /// Every mode, smallest first.
    pub const ALL: [CalendarMode; 3] = [CalendarMode::Day, CalendarMode::Week, CalendarMode::Month];

    /// The key the settings file stores. It must never change for a released mode.
    pub fn key(self) -> &'static str {
        match self {
            CalendarMode::Day => "day",
            CalendarMode::Week => "week",
            CalendarMode::Month => "month",
        }
    }

    /// The mode with this exact key (case-sensitive); the inverse of [`CalendarMode::key`].
    pub fn from_key(key: &str) -> Option<CalendarMode> {
        CalendarMode::ALL.into_iter().find(|mode| mode.key() == key)
    }
}

/// The calendar's mode and the date it shows: the day, the week containing it, or the month containing it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CalendarView {
    pub mode: CalendarMode,
    pub anchor: Date,
}

impl CalendarView {
    /// `mode` around `today`.
    pub fn new(mode: CalendarMode, today: Date) -> CalendarView {
        CalendarView { mode, anchor: today }
    }

    /// One day, week or month back. A month keeps the anchor's day where the month has it, else takes its last day.
    pub fn prev(&mut self) {
        self.step(-1);
    }

    /// One day, week or month ahead. A month keeps the anchor's day where the month has it, else takes its last day:
    /// 31 January goes to 28 (or 29) February.
    pub fn next(&mut self) {
        self.step(1);
    }

    /// Moves `direction` (1 or -1) days, weeks or months; stays where the date would leave jiff's range.
    fn step(&mut self, direction: i64) {
        let moved = match self.mode {
            CalendarMode::Day => self.anchor.checked_add(direction.days()),
            CalendarMode::Week => self.anchor.checked_add(direction.weeks()),
            // Months move from the 1st: adding months to a clamped day would drift (31 Jan, 28 Feb, 28 Mar).
            CalendarMode::Month => self
                .anchor
                .first_of_month()
                .checked_add(direction.months())
                .and_then(|month| {
                    Date::new(
                        month.year(),
                        month.month(),
                        self.anchor.day().min(month.days_in_month()),
                    )
                }),
        };
        if let Ok(anchor) = moved {
            self.anchor = anchor;
        }
    }

    /// Shows `date`, in the same mode.
    pub fn go_to(&mut self, date: Date) {
        self.anchor = date;
    }

    /// Shows `today`, in the same mode.
    pub fn today(&mut self, today: Date) {
        self.anchor = today;
    }

    /// Switches to `mode`, keeping the anchor date.
    pub fn set_mode(&mut self, mode: CalendarMode) {
        self.mode = mode;
    }

    /// The days on screen: the anchor; Monday to Sunday of its week; or six weeks from the Monday on or before the
    /// 1st of its month. Days after 9999-12-31 are left out.
    pub fn days(&self) -> Vec<Date> {
        let (first, count) = self.first_and_count();
        std::iter::successors(Some(first), |day| day.tomorrow().ok())
            .take(count)
            .collect()
    }

    /// From Berlin midnight of the first day on screen to the Berlin midnight after the last.
    pub fn range(&self) -> TimeRange {
        let days = self.days();
        let first = days.first().copied().unwrap_or(self.anchor);
        let last = days.last().copied().unwrap_or(self.anchor);
        days_range(first, last)
    }

    /// The anchor's `(year, month)`, to dim the other months' days in the month view.
    pub fn month(&self) -> (i16, i8) {
        (self.anchor.year(), self.anchor.month())
    }

    fn first_and_count(self) -> (Date, usize) {
        match self.mode {
            CalendarMode::Day => (self.anchor, 1),
            CalendarMode::Week => (monday_of(self.anchor), 7),
            CalendarMode::Month => (monday_of(self.anchor.first_of_month()), 42),
        }
    }
}

/// The ISO 8601 `(year, week)` of `date`: weeks start on Monday, week 1 contains the year's first Thursday.
pub fn iso_week(date: Date) -> (i16, i8) {
    let week = date.iso_week_date();
    (week.year(), week.week())
}

/// The Monday on or before `date`. jiff's first date, -9999-01-01, is a Monday, so the subtraction cannot fail.
fn monday_of(date: Date) -> Date {
    date.checked_sub(i64::from(date.weekday().to_monday_zero_offset()).days())
        .unwrap_or(date)
}

#[cfg(test)]
mod tests;
