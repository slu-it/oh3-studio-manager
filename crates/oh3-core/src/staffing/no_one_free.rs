//! Entries that need somebody free (ADR 0023): a watched entry is warned where every person working is bound by others.

use std::collections::HashMap;

use jiff::{SignedDuration, Timestamp};

use super::{Busy, Change, EntryConflicts, Query, answer, freed, meeting, spans};
use crate::{BookingId, EntryId, TimeRange};

/// The warnings of the `watched` entries that have one, with their ids: the parts of each where the `bound` entries keep
/// at least `people` busy, without those where a bound entry of its own booking does, and the bound entries busy then
/// (by start, then id, each once). `changes` are the bound entries' ([`super::changes()`]); `cuts` and `rest` say when
/// each of them frees its person ([`freed()`]). One sweep for the spans, one for the partners: O(n log n) plus the
/// partners found.
pub(super) fn warned(
    bound: &[Busy],
    cuts: &[Option<Timestamp>],
    rest: SignedDuration,
    changes: &[(Timestamp, Change, usize)],
    watched: &[Busy],
    people: usize,
) -> Vec<(EntryId, EntryConflicts)> {
    let all_bound = spans(changes, Change::Free, people);
    let with_customer = busy_by_booking(bound, cuts, rest);
    let mut parts: Vec<Vec<(Timestamp, Timestamp)>> = Vec::with_capacity(watched.len());
    let mut queries = Vec::new();
    for (owner, entry) in watched.iter().enumerate() {
        let own = entry
            .booking
            .and_then(|booking| with_customer.get(&booking))
            .map_or(&[][..], Vec::as_slice);
        let mut warned = Vec::new();
        for (from, until) in meeting(&all_bound, entry.time.start(), entry.time.end()) {
            for (from, until) in without(from, until, own) {
                warned.push((from, until));
                queries.push(Query { owner, from, until });
            }
        }
        parts.push(warned);
    }
    let found = answer(bound, changes, &mut queries, Change::Free);
    let mut partners: Vec<Vec<usize>> = vec![Vec::new(); watched.len()];
    for (query, found) in queries.iter().zip(found) {
        partners[query.owner].extend(found);
    }
    watched
        .iter()
        .zip(parts)
        .zip(partners)
        .filter(|((_, parts), _)| !parts.is_empty())
        .map(|((entry, parts), mut partners)| {
            partners.sort_unstable_by_key(|&index| (bound[index].time.start(), bound[index].id));
            partners.dedup();
            let marks = EntryConflicts {
                no_one_free: parts
                    .into_iter()
                    .filter_map(|(from, until)| TimeRange::new(from, until))
                    .collect(),
                no_one_free_partners: partners.into_iter().map(|index| bound[index].id).collect(),
                ..EntryConflicts::default()
            };
            (entry.id, marks)
        })
        .collect()
}

/// Per booking, where its bound entries keep someone busy (from their start until [`freed()`]): merged, sorted and
/// apart.
fn busy_by_booking(
    bound: &[Busy],
    cuts: &[Option<Timestamp>],
    rest: SignedDuration,
) -> HashMap<BookingId, Vec<(Timestamp, Timestamp)>> {
    let mut by_booking: HashMap<BookingId, Vec<(Timestamp, Timestamp)>> = HashMap::new();
    for (entry, &cut) in bound.iter().zip(cuts) {
        if let Some(booking) = entry.booking {
            by_booking
                .entry(booking)
                .or_default()
                .push((entry.time.start(), freed(entry, cut, rest)));
        }
    }
    for spans in by_booking.values_mut() {
        *spans = merged(std::mem::take(spans));
    }
    by_booking
}

/// `spans` sorted and merged where they overlap or touch.
pub(super) fn merged(mut spans: Vec<(Timestamp, Timestamp)>) -> Vec<(Timestamp, Timestamp)> {
    spans.sort_unstable();
    let mut merged: Vec<(Timestamp, Timestamp)> = Vec::with_capacity(spans.len());
    for (start, end) in spans {
        match merged.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    merged
}

/// The parts of `[from, until)` outside `holes` (sorted and apart), in order.
pub(super) fn without(
    from: Timestamp,
    until: Timestamp,
    holes: &[(Timestamp, Timestamp)],
) -> Vec<(Timestamp, Timestamp)> {
    let mut parts = Vec::new();
    let mut at = from;
    for (start, end) in meeting(holes, from, until) {
        if at < start {
            parts.push((at, start));
        }
        at = end;
    }
    if at < until {
        parts.push((at, until));
    }
    parts
}
