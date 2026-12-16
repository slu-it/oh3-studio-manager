//! Berlin wall-clock time on the quarter-hour grid. The studio's calendar always runs in Europe/Berlin, whatever zone
//! the computer is set to (ADR 0013). No clock reads: "now" and "today" are always parameters.

use std::sync::LazyLock;

use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

/// Minutes from midnight to midnight on the wall clock, the minute of 24:00.
pub(super) const DAY_MINUTES: u16 = 1440;

static BERLIN: LazyLock<TimeZone> = LazyLock::new(|| {
    // The tzdb is compiled into the binary (jiff feature `tzdb-bundle-always`) and contains Europe/Berlin, so this
    // lookup reads no file and cannot fail; `berlin_is_the_bundled_berlin_zone` checks it.
    #[allow(clippy::expect_used)]
    TimeZone::get("Europe/Berlin").expect("the bundled tzdb contains Europe/Berlin")
});

/// The Europe/Berlin zone from jiff's bundled tzdb, the same rules on every OS.
pub(crate) fn berlin() -> &'static TimeZone {
    &BERLIN
}

/// A time of day on the 15-minute grid: quarter 0 is 00:00, 95 is 23:45, and 96 is 24:00, the midnight that ends a
/// day (valid only as an end).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Quarter(u8);

impl Quarter {
    /// 24:00, the midnight that ends the day.
    pub const END_OF_DAY: Quarter = Quarter(96);

    /// Quarter `n`, if it is 0 to 96.
    pub fn new(n: u8) -> Option<Quarter> {
        (n <= Quarter::END_OF_DAY.0).then_some(Quarter(n))
    }

    /// The quarter at `hour:minute`; `None` unless `minute` is 0, 15, 30 or 45 and the time is 24:00 at the latest.
    pub fn from_hm(hour: u8, minute: u8) -> Option<Quarter> {
        if !minute.is_multiple_of(15) || minute >= 60 {
            return None;
        }
        Quarter::new(hour.checked_mul(4)? + minute / 15)
    }

    /// The quarter's number, 0 to 96.
    pub fn index(self) -> u8 {
        self.0
    }

    /// The hour, 0 to 24.
    pub fn hour(self) -> u8 {
        self.0 / 4
    }

    /// The minute, 0, 15, 30 or 45.
    pub fn minute(self) -> u8 {
        self.0 % 4 * 15
    }

    /// Minutes since midnight, 0 to 1440.
    pub fn minutes(self) -> u16 {
        u16::from(self.0) * 15
    }

    /// Every quarter a booking can start at: 00:00 to 23:45.
    pub fn all_starts() -> impl Iterator<Item = Quarter> {
        (0..Quarter::END_OF_DAY.0).map(Quarter)
    }

    /// Every quarter a booking can end at: 00:15 to 24:00.
    pub fn all_ends() -> impl Iterator<Item = Quarter> {
        (1..=Quarter::END_OF_DAY.0).map(Quarter)
    }
}

/// `HH:MM`, the end of the day as `24:00`.
impl std::fmt::Display for Quarter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:02}:{:02}", self.hour(), self.minute())
    }
}

/// A half-open span of time `[start, end)` with `end` after `start`. The one exception is `days_range` at the
/// outermost days (-9999-01-01, 9999-12-31), where it can be empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TimeRange {
    start: Timestamp,
    end: Timestamp,
}

impl TimeRange {
    /// The span from `start` to `end`, if `end` is after `start`.
    pub fn new(start: Timestamp, end: Timestamp) -> Option<TimeRange> {
        (end > start).then_some(TimeRange { start, end })
    }

    /// The first instant in the range.
    pub fn start(&self) -> Timestamp {
        self.start
    }

    /// The first instant after the range.
    pub fn end(&self) -> Timestamp {
        self.end
    }

    /// Whether the two ranges share an instant; ranges that only touch (one ends where the other starts) do not.
    pub fn overlaps(&self, other: &TimeRange) -> bool {
        self.start < other.end && other.start < self.end
    }

    /// Whether `ts` lies in the range: the start does, the end does not.
    pub fn contains(&self, ts: Timestamp) -> bool {
        self.start <= ts && ts < self.end
    }
}

/// `date` from Berlin midnight to the next Berlin midnight: 23 hours on the spring-forward day, 25 on the fall-back
/// day. The outermost days jiff knows (-9999-01-01, 9999-12-31) have no Berlin midnight; their range is empty, at the
/// first or last instant.
pub fn day_range(date: Date) -> TimeRange {
    days_range(date, date)
}

/// From Berlin midnight of `first` to the Berlin midnight after `last` (`last` not before `first`). At -9999-01-01 and
/// 9999-12-31 jiff's range ends and the times saturate, so the range can be empty (start equals end), unlike what
/// `TimeRange::new` allows.
pub(super) fn days_range(first: Date, last: Date) -> TimeRange {
    TimeRange {
        start: wall_clock(first, 0),
        end: wall_clock(last, DAY_MINUTES),
    }
}

/// The instant the Berlin wall clock shows `q` on `date`; quarter 96 is the next day's midnight. A time that does not
/// exist (02:00–03:00 on the spring-forward day) is read one hour later, a time that happens twice (02:00–03:00 on the
/// fall-back day) as the earlier one: jiff's "compatible" rule.
pub fn at(date: Date, q: Quarter) -> Timestamp {
    wall_clock(date, q.minutes())
}

/// The Berlin wall-clock date of `ts` and its minutes since midnight (seconds dropped). In the hour the fall-back day
/// repeats, both instants read the same minutes.
pub fn local(ts: Timestamp) -> (Date, u16) {
    let wall = berlin().to_datetime(ts);
    let minutes = u16::from(wall.hour().unsigned_abs()) * 60 + u16::from(wall.minute().unsigned_abs());
    (wall.date(), minutes)
}

/// The quarter nearest to `minutes` since midnight (a half rounds up), 00:00 to 24:00; NaN is 00:00.
pub fn snap(minutes: f32) -> Quarter {
    quarter_of((minutes / 15.0).round())
}

/// The quarter at or before `minutes` since midnight, 00:00 to 24:00; NaN is 00:00.
pub fn floor_quarter(minutes: f32) -> Quarter {
    quarter_of((minutes / 15.0).floor())
}

/// The quarter `quarters` (a whole number) names, clamped to 0 to 96.
// The cast saturates: negative numbers and NaN become 0, anything above 255 becomes 255.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn quarter_of(quarters: f32) -> Quarter {
    Quarter((quarters as u8).min(Quarter::END_OF_DAY.0))
}

/// The instant the Berlin wall clock shows `minutes` after midnight of `date` (1440 is the next day's midnight). Past
/// the ends of jiff's instants (the first two and the last civil day) it saturates to the first or last instant.
fn wall_clock(date: Date, minutes: u16) -> Timestamp {
    let beyond = if date.year().is_negative() {
        Timestamp::MIN
    } else {
        Timestamp::MAX
    };
    date.to_datetime(Time::midnight())
        .checked_add(SignedDuration::from_mins(i64::from(minutes)))
        .and_then(|wall| berlin().to_timestamp(wall))
        .unwrap_or(beyond)
}

#[cfg(test)]
mod tests;
