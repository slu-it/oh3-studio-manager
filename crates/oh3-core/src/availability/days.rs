//! The items split into Berlin days, as wall-clock minutes (ADR 0026, "Range and days").

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::{Date, DateTime};

use crate::{RestDays, TimeRange, berlin, day_range, local};

/// Minutes from midnight to midnight on the wall clock, the minute of 24:00.
const DAY_MINUTES: u16 = 1440;

/// One part of an item on a Berlin day: wall-clock minutes since midnight, `from < until <= 1440` (1440 is 24:00).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DayBusy {
    pub from: u16,
    pub until: u16,
}

/// `items` split into Berlin days `first..=last`, not merged: every item gives one part per day it touches; the parts of
/// a day are sorted by start, then until (equal, overlapping and touching parts stay apart). Days with no part are
/// absent.
///
/// A part is written in wall-clock minutes, a minute it covers only in part as a whole one; a part to the day's end
/// ends at 1440. Over the spring-forward gap a part keeps its wall times (01:30–03:30). A part over the fall-back change
/// covers both readings of the repeated hour and is written from the smallest wall minute it covers to the largest
/// (02:30 +02:00 → 02:15 +01:00 is 02:00–03:00).
pub fn item_days(items: &[TimeRange], first: Date, last: Date) -> BTreeMap<Date, Vec<DayBusy>> {
    let mut days: BTreeMap<Date, Vec<DayBusy>> = BTreeMap::new();
    for item in items {
        let mut day = local(item.start()).0.max(first);
        while day <= last {
            let whole = day_range(day);
            if whole.start() >= item.end() {
                break;
            }
            if let Some(part) = TimeRange::new(item.start().max(whole.start()), item.end().min(whole.end())) {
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
    }
    days
}

/// Makes every rest day of `first..=last` ([`RestDays::applies()`] with `first` as today, ADR 0028) one part over the
/// whole day, in place of what `days` held for it; the other days stay. A `last` before `first` changes nothing.
pub fn close_rest_days(days: &mut BTreeMap<Date, Vec<DayBusy>>, rest: RestDays, first: Date, last: Date) {
    let mut date = first;
    while date <= last {
        if rest.applies(date, first) {
            days.insert(
                date,
                vec![DayBusy {
                    from: 0,
                    until: DAY_MINUTES,
                }],
            );
        }
        let Ok(next) = date.tomorrow() else {
            break;
        };
        date = next;
    }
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
