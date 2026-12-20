//! Staffing conflicts: where more entries keep a team member busy than people are working (ADR 0018).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap};

use jiff::{SignedDuration, Timestamp};

use crate::{BookingId, CalendarEntry, EntryId, EntryType, EntryTypeId, StaffingRole, TimeRange};

mod no_one_free;
mod planning;

pub use planning::{BreakLength, PeopleWorking, Planning};

/// An entry the staffing rule looks at: its id, its running time and its booking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Busy {
    pub id: EntryId,
    pub time: TimeRange,
    /// The booking the entry belongs to; `None` for a standalone entry. Entries of one booking that follow each other
    /// need no break between them (ADR 0018, same booking).
    pub booking: Option<BookingId>,
}

/// The entries the staffing rule looks at (ADR 0023), each in the order of the entries it was taken from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Staffed {
    /// The entries that keep a team member busy: those of a type that binds ([`StaffingRole::Binds`]).
    pub bound: Vec<Busy>,
    /// The entries that need somebody free while they run: every entry but the bound ones and those of a type that
    /// only marks time ([`StaffingRole::Marker`]). An entry without a type, or with a type not in the list, is watched.
    pub watched: Vec<Busy>,
}

/// The entries among `entries` that bind a person or are watched, by the planning role of their type in `types`: an
/// entry of a type that binds is bound, one of a type that marks is left out, every other one is watched (also one
/// without a type or with a type not in `types`).
pub fn staffed_entries(entries: &[CalendarEntry], types: &[EntryType]) -> Staffed {
    let roles: HashMap<EntryTypeId, StaffingRole> = types.iter().map(|kind| (kind.id, kind.staffing)).collect();
    let mut staffed = Staffed::default();
    for entry in entries {
        let busy = Busy {
            id: entry.id,
            time: entry.time,
            booking: entry.link.booking(),
        };
        match entry.kind.and_then(|kind| roles.get(&kind)) {
            Some(StaffingRole::Binds) => staffed.bound.push(busy),
            Some(StaffingRole::Marker) => {}
            Some(StaffingRole::NeedsFree) | None => staffed.watched.push(busy),
        }
    }
    staffed
}

/// How the entry sheet's draft counts for the staffing rule: as a bound entry or as a watched one ([`Staffed`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Counted {
    /// The draft's type binds: it joins [`Staffed::bound`], keeps a team member busy and is never warned that nobody
    /// is free.
    Bound,
    /// The draft's type needs somebody free (or it has none): it joins [`Staffed::watched`] and may be warned that
    /// nobody is free.
    Watched,
}

/// The staffing conflicts of every entry that has one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Conflicts {
    by_entry: BTreeMap<EntryId, EntryConflicts>,
}

impl Conflicts {
    /// The conflicts of entry `id`, if it has any.
    pub fn of(&self, id: EntryId) -> Option<&EntryConflicts> {
        self.by_entry.get(&id)
    }

    /// Whether no entry has a conflict.
    pub fn is_empty(&self) -> bool {
        self.by_entry.is_empty()
    }
}

/// The staffing conflicts of one entry. The partners are the other entries, earliest start first (then by id), each
/// once. No entry is a partner in two of the three groups: an overlap partner runs while the entry does, one in
/// `starts_too_close` ended before it starts and one in `ends_too_close` starts after it ends (the entry sheet and the
/// hover text rely on it).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EntryConflicts {
    /// The times, within the entry's own, where more entries run than people work; sorted and apart.
    pub overlaps: Vec<TimeRange>,
    /// The other entries running at some time in [`EntryConflicts::overlaps`].
    pub overlap_partners: Vec<EntryId>,
    /// The entry ends too close to others: entries start in its break while more entries keep someone busy than people
    /// work. Those entries; empty if none does.
    pub ends_too_close: Vec<EntryId>,
    /// The entry starts too close to others: it starts in their break while more entries keep someone busy than people
    /// work. Those in their break then; empty if it does not.
    pub starts_too_close: Vec<EntryId>,
    /// The times, within a watched entry's own, where every person working is bound by others and none of them is with
    /// this entry's booking (ADR 0023); sorted and apart. A bound entry never has them.
    pub no_one_free: Vec<TimeRange>,
    /// The bound entries keeping someone busy at some time in [`EntryConflicts::no_one_free`].
    pub no_one_free_partners: Vec<EntryId>,
}

impl EntryConflicts {
    /// Whether the entry has no conflict at all.
    pub fn is_empty(&self) -> bool {
        self.overlaps.is_empty()
            && self.overlap_partners.is_empty()
            && self.ends_too_close.is_empty()
            && self.starts_too_close.is_empty()
            && self.no_one_free.is_empty()
            && self.no_one_free_partners.is_empty()
    }
}

/// The staffing conflicts of every entry in `staffed` with the people working and the break of `planning`. All studios
/// count together: one team.
///
/// The bound entries mark each other as follows.
/// An entry keeps a person busy from its start until the break after its end. An entry of a booking that starts in the
/// break of another entry of the same booking takes that person on: the break ends at its start, the two never mark each
/// other, and its start cuts no other break. Each start takes at most one break, the one that ended last. An overlap is
/// where more entries run than people work; each entry is marked with the part of it that runs there. A back-to-back
/// conflict is a start that cuts other entries' breaks while more entries are busy (running or in their break) than
/// people work: those in their break end too close, those starting start too close. A sweep over the starts, ends and
/// break ends: O(n log n) plus the partners found.
///
/// A watched entry is warned that nobody is free where the bound entries keep at least as many people busy (running or
/// in their break) as work, except where a bound entry of its own booking does: that person is with its customer
/// (ADR 0023). The watched entries never mark the bound ones.
pub fn conflicts(staffed: &Staffed, planning: Planning) -> Conflicts {
    let busy = &staffed.bound;
    let people = usize::from(planning.people.get());
    let rest = planning.break_length.duration();
    let hand_overs = hand_overs(busy, rest);
    let changes = changes(busy, &hand_overs.cuts, rest);
    let mut found: Vec<Found> = vec![Found::default(); busy.len()];
    overlaps(busy, &changes, people, &mut found);
    back_to_back(&changes, &hand_overs.continues, people, &mut found);
    let mut by_entry: BTreeMap<EntryId, EntryConflicts> = busy
        .iter()
        .zip(found)
        .map(|(entry, found)| (entry.id, found.into_conflicts(entry.id, busy)))
        .filter(|(_, marks)| !marks.is_empty())
        .collect();
    by_entry.extend(no_one_free::warned(
        busy,
        &hand_overs.cuts,
        rest,
        &changes,
        &staffed.watched,
        people,
    ));
    Conflicts { by_entry }
}

/// The conflicts of `draft` when it stands in for the entry with its id in either list of `staffed` (if there is one) and
/// joins the list `counted` names: the entry sheet passes the edited entry's id, or a new one for a new entry. The edited
/// entry never conflicts with its stored self.
pub fn draft_conflicts(draft: Busy, counted: Counted, staffed: &Staffed, planning: Planning) -> EntryConflicts {
    let others = |list: &[Busy]| -> Vec<Busy> { list.iter().filter(|entry| entry.id != draft.id).copied().collect() };
    let mut with_draft = Staffed {
        bound: others(&staffed.bound),
        watched: others(&staffed.watched),
    };
    match counted {
        Counted::Bound => with_draft.bound.push(draft),
        Counted::Watched => with_draft.watched.push(draft),
    }
    conflicts(&with_draft, planning)
        .by_entry
        .remove(&draft.id)
        .unwrap_or_default()
}

/// When `entry` stops keeping its person busy after a full break of `rest`: that long after its end (the last instant if
/// that is past jiff's range). A break an entry of the same booking takes ends sooner, at that entry's start
/// ([`hand_overs()`]).
fn free_at(entry: &Busy, rest: SignedDuration) -> Timestamp {
    entry.time.end().checked_add(rest).unwrap_or(Timestamp::MAX)
}

/// When `entry` stops keeping its person busy: at `cut`, the start that took its break ([`hand_overs()`]), else after a
/// full break of `rest`.
pub(crate) fn freed(entry: &Busy, cut: Option<Timestamp>, rest: SignedDuration) -> Timestamp {
    cut.unwrap_or_else(|| free_at(entry, rest))
}

/// The hand-overs within bookings (ADR 0018, same booking), by index into `busy`: where an entry's break ends early because
/// an entry of its booking starts in it and takes its person on, and which entries' starts take a break so.
#[derive(Debug)]
pub(crate) struct HandOvers {
    /// Where the entry's break ends: at the start of the entry that took it; `None` for a full break.
    pub(crate) cuts: Vec<Option<Timestamp>>,
    /// Whether the entry's start took a break: the person who was there goes straight on, nobody else is needed.
    pub(crate) continues: Vec<bool>,
}

/// Matches each start of a booking's entries to at most one break (of `rest`) of the same booking that it lies in
/// (`end <= start < end + rest`) and no other start took: only one person can go on to an entry. Of several such breaks it takes the one
/// that ended last (the person who just finished goes straight on, the others rest), on a tie the one that started
/// first, then the lower id. Starts are taken in time order, then by id. Breaks no start takes stay full; standalone
/// entries never hand over. Per booking, a heap of the open breaks by end: O(n log n).
pub(crate) fn hand_overs(busy: &[Busy], rest: SignedDuration) -> HandOvers {
    let mut by_booking: HashMap<BookingId, Vec<usize>> = HashMap::new();
    for (index, entry) in busy.iter().enumerate() {
        if let Some(booking) = entry.booking {
            by_booking.entry(booking).or_default().push(index);
        }
    }
    let mut hand_overs = HandOvers {
        cuts: vec![None; busy.len()],
        continues: vec![false; busy.len()],
    };
    for entries in by_booking.values() {
        let mut by_end = entries.clone();
        by_end.sort_unstable_by_key(|&index| busy[index].time.end());
        let mut by_start = entries.clone();
        by_start.sort_unstable_by_key(|&index| (busy[index].time.start(), busy[index].id));
        let mut ended = by_end.into_iter().peekable();
        let mut open = BinaryHeap::new();
        for index in by_start {
            let start = busy[index].time.start();
            while let Some(done) = ended.next_if(|&done| busy[done].time.end() <= start) {
                let entry = &busy[done];
                open.push((entry.time.end(), Reverse(entry.time.start()), Reverse(entry.id), done));
            }
            let Some(&(.., last)) = open.peek() else {
                continue;
            };
            // The break that ended last ends last: once it is over, so is every other open one.
            if free_at(&busy[last], rest) <= start {
                open.clear();
                continue;
            }
            open.pop();
            hand_overs.cuts[last] = Some(start);
            hand_overs.continues[index] = true;
        }
    }
    hand_overs
}

/// What happens to an entry at an instant, in the order the sweeps take them at the same instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Change {
    /// It starts running and keeps its person busy.
    Start,
    /// It stops running; its break begins.
    End,
    /// Its break ends; its person is free. After [`Change::End`]: past jiff's range both are the last instant.
    Free,
}

/// Every entry's start, end and free instants with the entry's index, by instant, then starts before ends before frees.
/// An entry is free where its break was taken (`cuts`, by index, from [`hand_overs()`]), else `rest` after its end.
fn changes(busy: &[Busy], cuts: &[Option<Timestamp>], rest: SignedDuration) -> Vec<(Timestamp, Change, usize)> {
    let mut changes: Vec<(Timestamp, Change, usize)> = busy
        .iter()
        .enumerate()
        .flat_map(|(index, entry)| {
            [
                (entry.time.start(), Change::Start, index),
                (entry.time.end(), Change::End, index),
                (freed(entry, cuts[index], rest), Change::Free, index),
            ]
        })
        .collect();
    changes.sort_unstable_by_key(|&(at, change, _)| (at, change));
    changes
}

/// Marks every entry with the parts of it that run where more than `people` entries run, and finds their partners.
fn overlaps(busy: &[Busy], changes: &[(Timestamp, Change, usize)], people: usize, found: &mut [Found]) {
    let spans = spans(changes, Change::End, people + 1);
    let mut queries = Vec::new();
    for (owner, entry) in busy.iter().enumerate() {
        for (from, until) in meeting(&spans, entry.time.start(), entry.time.end()) {
            found[owner].overlaps.extend(TimeRange::new(from, until));
            queries.push(Query { owner, from, until });
        }
    }
    let partners = answer(busy, changes, &mut queries, Change::End);
    for (query, partners) in queries.iter().zip(partners) {
        found[query.owner].overlap_partners.extend(partners);
    }
}

/// The maximal spans `[from, until)` where at least `count` entries are counted, sorted and apart: an entry counts from
/// its start until its change `leaves` ([`Change::End`]: while it runs, [`Change::Free`]: while it keeps its person
/// busy).
pub(crate) fn spans(
    changes: &[(Timestamp, Change, usize)],
    leaves: Change,
    count: usize,
) -> Vec<(Timestamp, Timestamp)> {
    let mut spans = Vec::new();
    let mut counted = 0_usize;
    let mut since = None;
    for group in changes.chunk_by(|a, b| a.0 == b.0) {
        let at = group[0].0;
        for &(_, change, _) in group {
            if change == Change::Start {
                counted += 1;
            } else if change == leaves {
                counted -= 1;
            }
        }
        match (since, counted >= count) {
            (None, true) => since = Some(at),
            (Some(from), false) => {
                spans.push((from, at));
                since = None;
            }
            _ => {}
        }
    }
    spans
}

/// The parts of `spans` (sorted and apart) within `[from, until)`.
fn meeting(
    spans: &[(Timestamp, Timestamp)],
    from: Timestamp,
    until: Timestamp,
) -> impl Iterator<Item = (Timestamp, Timestamp)> {
    let first = spans.partition_point(|&(_, end)| end <= from);
    spans[first..]
        .iter()
        .take_while(move |&&(start, _)| start < until)
        .map(move |&(start, end)| (start.max(from), end.min(until)))
}

/// The partners of entry `owner` in one of its spans: the entries counted at some instant of `[from, until)`.
#[derive(Debug)]
struct Query {
    owner: usize,
    from: Timestamp,
    until: Timestamp,
}

/// Finds the partners of every query in one sweep: those counted at `from` (from their start until their change
/// `leaves`, as in [`spans()`]), from the set kept while passing the changes, and those starting after `from` and before
/// `until`, from the entries by start. Sorts `queries` by `from`; the partners are in that order, one list per query.
fn answer(
    busy: &[Busy],
    changes: &[(Timestamp, Change, usize)],
    queries: &mut [Query],
    leaves: Change,
) -> Vec<Vec<usize>> {
    queries.sort_unstable_by_key(|query| query.from);
    let mut by_start: Vec<usize> = (0..busy.len()).collect();
    by_start.sort_unstable_by_key(|&index| busy[index].time.start());
    let mut counted = BTreeSet::new();
    let mut changes = changes.iter().peekable();
    let mut partners = Vec::with_capacity(queries.len());
    for query in queries.iter() {
        while let Some(&(_, change, index)) = changes.next_if(|&&(at, _, _)| at <= query.from) {
            if change == Change::Start {
                counted.insert(index);
            } else if change == leaves {
                counted.remove(&index);
            }
        }
        let after = by_start.partition_point(|&index| busy[index].time.start() <= query.from);
        let starting = by_start[after..]
            .iter()
            .take_while(|&&index| busy[index].time.start() < query.until);
        partners.push(counted.iter().chain(starting).copied().collect());
    }
    partners
}

/// Marks the back-to-back conflicts: at each instant entries start, if more entries are busy (running, the starting
/// ones too, or in their break) than `people` work, those in their break end too close to those starting, and those
/// starting start too close to those in their break. A start that took a break of its booking (`continues`, by index,
/// from [`hand_overs()`]) keeps the person who was there: it counts as running but cuts no break and is not marked.
fn back_to_back(changes: &[(Timestamp, Change, usize)], continues: &[bool], people: usize, found: &mut [Found]) {
    let mut running = 0_usize;
    let mut breaks = BTreeSet::new();
    for group in changes.chunk_by(|a, b| a.0 == b.0) {
        for &(_, change, index) in group {
            match change {
                Change::Start => running += 1,
                Change::End => {
                    running -= 1;
                    breaks.insert(index);
                }
                Change::Free => {
                    breaks.remove(&index);
                }
            }
        }
        if running + breaks.len() <= people {
            continue;
        }
        let starting = group[..group.partition_point(|&(_, change, _)| change == Change::Start)]
            .iter()
            .map(|&(_, _, index)| index)
            .filter(|&index| !continues[index]);
        // Without a start there is nothing to mark; skipping those instants keeps the walk over the breaks within the
        // partners found.
        if starting.clone().next().is_some() {
            for &cut in &breaks {
                found[cut].ends_too_close.extend(starting.clone());
            }
            for index in starting {
                found[index].starts_too_close.extend(breaks.iter().copied());
            }
        }
    }
}

/// One entry's marks as they are found, partners as indices into `busy`, unsorted and maybe repeated.
#[derive(Debug, Clone, Default)]
struct Found {
    overlaps: Vec<TimeRange>,
    overlap_partners: Vec<usize>,
    ends_too_close: Vec<usize>,
    starts_too_close: Vec<usize>,
}

impl Found {
    /// The marks of the entry `own`: partners by start, then id, each once, never `own`.
    fn into_conflicts(self, own: EntryId, busy: &[Busy]) -> EntryConflicts {
        let sorted = |mut partners: Vec<usize>| {
            partners.sort_unstable_by_key(|&index| (busy[index].time.start(), busy[index].id));
            let mut ids: Vec<EntryId> = partners
                .into_iter()
                .map(|index| busy[index].id)
                .filter(|&id| id != own)
                .collect();
            ids.dedup();
            ids
        };
        EntryConflicts {
            overlaps: self.overlaps,
            overlap_partners: sorted(self.overlap_partners),
            ends_too_close: sorted(self.ends_too_close),
            starts_too_close: sorted(self.starts_too_close),
            ..EntryConflicts::default()
        }
    }
}

#[cfg(test)]
mod tests;
