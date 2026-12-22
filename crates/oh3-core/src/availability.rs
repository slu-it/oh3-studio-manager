//! The public availability calendars (ADR 0026) from the stored entries: the page's rule (anonymised busy items per
//! studio) and the entries the iCalendar files show (each with its type's name).

use std::collections::HashMap;
use std::hash::BuildHasher;

use jiff::civil::Date;
use jiff::{SignedDuration, Span, Timestamp};

use crate::staffing::{Change, freed, hand_overs, spans};
use crate::{
    BookingId, BookingStatus, BreakLength, Busy, CalendarEntry, EntryType, EntryTypeId, Planning, StaffingRole,
    StudioId, TimeRange, TypeName, day_range,
};

mod days;

pub use days::{DayBusy, close_rest_days, item_days};

/// The days the public calendars show, from `today` through the same date 12 months later (jiff's date arithmetic:
/// 2028-02-29 gives 2029-02-28). `(first, last)`, both inclusive.
pub fn public_days(today: Date) -> (Date, Date) {
    (today, today.saturating_add(Span::new().years(1)))
}

/// The range the rule needs entries for: Berlin midnight of `first` to the midnight after `last` (a `last` before
/// `first` counts as `first`), widened by [`BreakLength::MAX`] on each side. The store reads every entry overlapping it.
// Its one `expect` cannot fail: see there.
#[allow(clippy::missing_panics_doc)]
pub fn availability_read_range(first: Date, last: Date) -> TimeRange {
    let widest = BreakLength::MAX.duration();
    let start = day_range(first).start();
    let end = day_range(last.max(first)).end();
    // `start` is not after `end` (the same or a later day's midnight); each moves an hour outwards, saturating at the
    // ends of jiff's range: they cannot meet there, since one of them is then an hour inside the other end.
    #[allow(clippy::expect_used)]
    TimeRange::new(
        start.checked_sub(widest).unwrap_or(Timestamp::MIN),
        end.checked_add(widest).unwrap_or(Timestamp::MAX),
    )
    .expect("the widened range of whole days is not empty")
}

/// Items per studio (ADR 0026, amendment "entries, lanes and colours"), in the order of `studios`, each sorted by start,
/// then end, not merged, cut to Berlin midnight of `first` .. the midnight after `last` (an item empty after the cut is
/// dropped).
///
/// Each entry of a studio is one item of it: a bound entry (a type that binds, [`StaffingRole::Binds`]) over the span
/// it keeps its person busy, from a break before it (none on a start that took a break) until the person is free (ADR
/// 0018, with the hand-overs of a booking); any other entry over its own time. Each span where such person spans, all
/// studios together, number at least the people working ("nobody free") is one item in every studio. `statuses`: the
/// status of each booking the entries link to; entries of a requested or cancelled booking are left out of everything,
/// and an entry linked to a booking missing from it counts as if the booking were confirmed (blocks rather than shows a
/// slot free; a caller that reads no entries of archived bookings never passes one). Entries of a studio not in
/// `studios` still count for the person rule but get no row. Sorting and one sweep: O(n log n) plus the studios' rows.
pub fn availability<S: BuildHasher>(
    entries: &[CalendarEntry],
    statuses: &HashMap<BookingId, BookingStatus, S>,
    types: &[EntryType],
    studios: &[StudioId],
    planning: Planning,
    first: Date,
    last: Date,
) -> Vec<(StudioId, Vec<TimeRange>)> {
    let rest = planning.break_length.duration();
    let roles: HashMap<EntryTypeId, StaffingRole> = types.iter().map(|kind| (kind.id, kind.staffing)).collect();
    let mut items: HashMap<StudioId, Vec<(Timestamp, Timestamp)>> = HashMap::new();
    let mut bound: Vec<Busy> = Vec::new();
    let mut bound_studios: Vec<StudioId> = Vec::new();
    for entry in entries.iter().filter(|entry| counts(entry, statuses)) {
        if entry.kind.and_then(|kind| roles.get(&kind)) == Some(&StaffingRole::Binds) {
            bound.push(Busy {
                id: entry.id,
                time: entry.time,
                booking: entry.link.booking(),
            });
            bound_studios.push(entry.studio);
        } else {
            items
                .entry(entry.studio)
                .or_default()
                .push((entry.time.start(), entry.time.end()));
        }
    }
    let persons = person_spans(&bound, rest);
    for (&studio, &span) in bound_studios.iter().zip(&persons) {
        items.entry(studio).or_default().push(span);
    }
    let nobody_free = nobody_free(&persons, usize::from(planning.people.get()));
    let range = (day_range(first).start(), day_range(last).end());
    studios
        .iter()
        .map(|studio| {
            let mut own = items.get(studio).cloned().unwrap_or_default();
            own.extend_from_slice(&nobody_free);
            (*studio, cut(&own, range))
        })
        .collect()
}

/// An entry as the website's iCalendar files show it: its own time and its type's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudioEntry {
    pub time: TimeRange,
    pub kind: Option<TypeName>,
}

/// The entries of each studio for the website's iCalendar files (ADR 0026, amendment "entry types in the
/// subscriptions"), in the order of `studios`: every entry that counts (as for [`availability()`]) and overlaps Berlin
/// midnight of `first` .. the midnight after `last`, with its own time (not cut) and its type's name (none for a type
/// not in `types`). Not merged; sorted by start, then end, then entry id. Entries of a studio not in `studios` get no
/// row.
pub fn studio_entries<S: BuildHasher>(
    entries: &[CalendarEntry],
    statuses: &HashMap<BookingId, BookingStatus, S>,
    types: &[EntryType],
    studios: &[StudioId],
    first: Date,
    last: Date,
) -> Vec<(StudioId, Vec<StudioEntry>)> {
    let names: HashMap<EntryTypeId, &TypeName> = types.iter().map(|kind| (kind.id, &kind.name)).collect();
    let from = day_range(first).start();
    let until = day_range(last).end();
    let mut own: HashMap<StudioId, Vec<&CalendarEntry>> = HashMap::new();
    for entry in entries
        .iter()
        .filter(|entry| counts(entry, statuses))
        .filter(|entry| entry.time.end() > from)
        .filter(|entry| entry.time.start() < until)
    {
        own.entry(entry.studio).or_default().push(entry);
    }
    studios
        .iter()
        .map(|studio| {
            let mut entries = own.get(studio).cloned().unwrap_or_default();
            entries.sort_unstable_by_key(|entry| (entry.time.start(), entry.time.end(), entry.id));
            let shown = entries
                .into_iter()
                .map(|entry| StudioEntry {
                    time: entry.time,
                    kind: entry.kind.and_then(|kind| names.get(&kind).map(|&name| name.clone())),
                })
                .collect();
            (*studio, shown)
        })
        .collect()
}

/// Whether `entry` counts for the website: every entry but those of a requested or cancelled booking (by `statuses`; a
/// booking missing from it counts).
fn counts<S: BuildHasher>(entry: &CalendarEntry, statuses: &HashMap<BookingId, BookingStatus, S>) -> bool {
    let status = entry.link.booking().and_then(|booking| statuses.get(&booking));
    !matches!(status, Some(BookingStatus::Requested | BookingStatus::Cancelled))
}

/// The spans `[from, until)` the `bound` entries keep their persons busy, by index: from a break of `rest` before the
/// entry until the person is free ([`freed()`]). An entry whose start took a break of its booking ([`hand_overs()`])
/// continues that person and gets no break before it.
fn person_spans(bound: &[Busy], rest: SignedDuration) -> Vec<(Timestamp, Timestamp)> {
    let hand_overs = hand_overs(bound, rest);
    bound
        .iter()
        .zip(hand_overs.cuts.iter().zip(&hand_overs.continues))
        .map(|(entry, (&cut, &continues))| {
            let from = if continues {
                entry.time.start()
            } else {
                entry.time.start().checked_sub(rest).unwrap_or(Timestamp::MIN)
            };
            (from, freed(entry, cut, rest))
        })
        .collect()
}

/// The maximal spans where at least `people` of the `persons` spans meet, sorted and apart; spans that only touch do not
/// meet.
fn nobody_free(persons: &[(Timestamp, Timestamp)], people: usize) -> Vec<(Timestamp, Timestamp)> {
    let mut changes: Vec<(Timestamp, Change, usize)> = persons
        .iter()
        .enumerate()
        .flat_map(|(index, &(from, until))| [(from, Change::Start, index), (until, Change::Free, index)])
        .collect();
    changes.sort_unstable_by_key(|&(at, change, _)| (at, change));
    spans(&changes, Change::Free, people)
}

/// `items` cut to `range` (`[from, until)`), those empty after the cut dropped, sorted by start, then end.
fn cut(items: &[(Timestamp, Timestamp)], range: (Timestamp, Timestamp)) -> Vec<TimeRange> {
    let mut cut: Vec<TimeRange> = items
        .iter()
        .filter_map(|&(from, until)| TimeRange::new(from.max(range.0), until.min(range.1)))
        .collect();
    cut.sort_unstable_by_key(|item| (item.start(), item.end()));
    cut
}

#[cfg(test)]
mod tests;
