//! The busy spans split into Berlin days, as wall-clock minutes (ADR 0026, "Range and days").

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::{Date, DateTime};

use crate::{TimeRange, berlin, day_range, local};

/// Minutes from midnight to midnight on the wall clock, the minute of 24:00.
const DAY_MINUTES: u16 = 1440;

/// One busy part of a Berlin day: wall-clock minutes since midnight, `from < until <= 1440` (1440 is 24:00).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DayBusy {
    pub from: u16,
    pub until: u16,
}

/// `spans` (sorted, apart) split into Berlin days `first..=last`: per day with anything busy its parts, sorted, merged
/// (touching joined). Days with nothing busy are absent.
///
/// A part is written in wall-clock minutes, a minute it covers only in part as a whole one; a part to the day's end
/// ends at 1440. Over the spring-forward gap a part keeps its wall times (01:30–03:30). A part over the fall-back change
/// covers both readings of the repeated hour and is written from the smallest wall minute it covers to the largest
/// (02:30 +02:00 → 02:15 +01:00 is 02:00–03:00).
pub fn busy_days(spans: &[TimeRange], first: Date, last: Date) -> BTreeMap<Date, Vec<DayBusy>> {
    let mut days: BTreeMap<Date, Vec<DayBusy>> = BTreeMap::new();
    for span in spans {
        let mut day = local(span.start()).0.max(first);
        while day <= last {
            let whole = day_range(day);
            if whole.start() >= span.end() {
                break;
            }
            if let Some(part) = TimeRange::new(span.start().max(whole.start()), span.end().min(whole.end())) {
                days.entry(day).or_default().push(wall_minutes(part, whole.end()));
            }
            let Ok(next) = day.tomorrow() else {
                break;
            };
            day = next;
        }
    }
    for parts in days.values_mut() {
        parts.sort_unstable();
        parts.dedup_by(|later, earlier| {
            let joins = later.from <= earlier.until;
            if joins {
                earlier.until = earlier.until.max(later.until);
            }
            joins
        });
    }
    days
}

/// The wall-clock minutes `part` covers on its day, which ends at `midnight`: from the minute of its start to the minute
/// after its end (1440 at `midnight`), widened by the readings of a clock change within it.
fn wall_minutes(part: TimeRange, midnight: Timestamp) -> DayBusy {
    let mut from = minute_of(berlin().to_datetime(part.start()));
    let mut until = if part.end() == midnight {
        DAY_MINUTES
    } else {
        minute_after(berlin().to_datetime(part.end()))
    };
    let change = berlin()
        .following(part.start())
        .next()
        .map(|transition| transition.timestamp())
        .filter(|&at| at <= part.end());
    if let Some(at) = change {
        // The wall clock just before the change, read with the offset of the part's start: no change lies between.
        until = until.max(minute_of(berlin().to_offset(part.start()).to_datetime(at)));
        if at < part.end() {
            from = from.min(minute_of(berlin().to_datetime(at)));
        }
    }
    DayBusy { from, until }
}

/// The minutes since midnight of `wall`, seconds dropped.
fn minute_of(wall: DateTime) -> u16 {
    u16::from(wall.hour().unsigned_abs()) * 60 + u16::from(wall.minute().unsigned_abs())
}

/// The minutes since midnight of the first whole minute at or after `wall`.
fn minute_after(wall: DateTime) -> u16 {
    minute_of(wall) + u16::from(wall.second() != 0 || wall.subsec_nanosecond() != 0)
}
