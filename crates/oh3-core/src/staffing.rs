//! Staffing conflicts: where more entries keep a team member busy than people are working (ADR 0018).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet};

use jiff::{SignedDuration, Timestamp};

use crate::{BookingId, CalendarEntry, EntryId, EntryType, EntryTypeId, StaffingRole, TimeRange};

/// The number of people working, 1 to 9.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PeopleWorking(u8);

impl PeopleWorking {
    /// One person, the fewest.
    pub const MIN: PeopleWorking = PeopleWorking(1);
    /// Nine people, the most.
    pub const MAX: PeopleWorking = PeopleWorking(9);

    /// `n` people, if `n` is 1 to 9.
    pub fn new(n: u8) -> Option<PeopleWorking> {
        (PeopleWorking::MIN.0..=PeopleWorking::MAX.0)
            .contains(&n)
            .then_some(PeopleWorking(n))
    }

    /// The number of people.
    pub fn get(self) -> u8 {
        self.0
    }

    /// One person fewer, unless this is [`PeopleWorking::MIN`].
    pub fn fewer(self) -> Option<PeopleWorking> {
        PeopleWorking::new(self.0.checked_sub(1)?)
    }

    /// One person more, unless this is [`PeopleWorking::MAX`].
    pub fn more(self) -> Option<PeopleWorking> {
        PeopleWorking::new(self.0.checked_add(1)?)
    }
}

/// One person.
impl Default for PeopleWorking {
    fn default() -> PeopleWorking {
        PeopleWorking::MIN
    }
}

/// How long an entry keeps its team member busy after it ends: the break before the next one, 5 to 60 minutes in steps
/// of 5 (ADR 0018, configurable break). Shorter where an entry of the same booking starts in it and takes that person on
/// (ADR 0018, same booking). The studio sets it; it is stored with the people working.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BreakLength(u8);

impl BreakLength {
    /// Five minutes, the shortest.
    pub const MIN: BreakLength = BreakLength(5);
    /// An hour, the longest.
    pub const MAX: BreakLength = BreakLength(60);
    /// The step between two lengths, in minutes.
    pub const STEP: u8 = 5;

    /// A break of `minutes`, if that is 5 to 60 and a multiple of 5.
    pub fn new(minutes: u8) -> Option<BreakLength> {
        ((BreakLength::MIN.0..=BreakLength::MAX.0).contains(&minutes) && minutes.is_multiple_of(BreakLength::STEP))
            .then_some(BreakLength(minutes))
    }

    /// The length in minutes.
    pub fn minutes(self) -> u8 {
        self.0
    }

    /// Five minutes shorter, unless this is [`BreakLength::MIN`].
    pub fn shorter(self) -> Option<BreakLength> {
        BreakLength::new(self.0.checked_sub(BreakLength::STEP)?)
    }

    /// Five minutes longer, unless this is [`BreakLength::MAX`].
    pub fn longer(self) -> Option<BreakLength> {
        BreakLength::new(self.0.checked_add(BreakLength::STEP)?)
    }

    /// The length as a duration.
    pub fn duration(self) -> SignedDuration {
        SignedDuration::from_mins(i64::from(self.0))
    }
}

/// Half an hour.
impl Default for BreakLength {
    fn default() -> BreakLength {
        BreakLength(30)
    }
}

/// The studio's planning settings the staffing rule reads, stored in the database so that every machine agrees: the
/// number of people working and the break after each entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Planning {
    pub people: PeopleWorking,
    pub break_length: BreakLength,
}

/// An entry that keeps a team member busy (its type needs a person): its id, its running time and its booking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Busy {
    pub id: EntryId,
    pub time: TimeRange,
    /// The booking the entry belongs to; `None` for a standalone entry. Entries of one booking that follow each other
    /// need no break between them (ADR 0018, same booking).
    pub booking: Option<BookingId>,
}

/// The entries among `entries` whose type in `types` binds a person ([`StaffingRole::Binds`]), in their order. An entry without a type, or with
/// a type not in `types`, needs none.
pub fn busy_entries(entries: &[CalendarEntry], types: &[EntryType]) -> Vec<Busy> {
    let flagged: HashSet<EntryTypeId> = types
        .iter()
        .filter(|kind| kind.staffing == StaffingRole::Binds)
        .map(|kind| kind.id)
        .collect();
    entries
        .iter()
        .filter(|entry| entry.kind.is_some_and(|kind| flagged.contains(&kind)))
        .map(|entry| Busy {
            id: entry.id,
            time: entry.time,
            booking: entry.link.booking(),
        })
        .collect()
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
}

impl EntryConflicts {
    /// Whether the entry has no conflict at all.
    pub fn is_empty(&self) -> bool {
        self.overlaps.is_empty()
            && self.overlap_partners.is_empty()
            && self.ends_too_close.is_empty()
            && self.starts_too_close.is_empty()
    }
}

/// The staffing conflicts of every entry in `busy` with the people working and the break of `planning`. All studios
/// count together: one team.
///
/// An entry keeps a person busy from its start until the break after its end. An entry of a booking that starts in the
/// break of another entry of the same booking takes that person on: the break ends at its start, the two never mark each
/// other, and its start cuts no other break. Each start takes at most one break, the one that ended last. An overlap is
/// where more entries run than people work; each entry is marked with the part of it that runs there. A back-to-back
/// conflict is a start that cuts other entries' breaks while more entries are busy (running or in their break) than
/// people work: those in their break end too close, those starting start too close. A sweep over the starts, ends and
/// break ends: O(n log n) plus the partners found.
pub fn conflicts(busy: &[Busy], planning: Planning) -> Conflicts {
    let people = usize::from(planning.people.get());
    let rest = planning.break_length.duration();
    let hand_overs = hand_overs(busy, rest);
    let changes = changes(busy, &hand_overs.cuts, rest);
    let mut found: Vec<Found> = vec![Found::default(); busy.len()];
    overlaps(busy, &changes, people, &mut found);
    back_to_back(&changes, &hand_overs.continues, people, &mut found);
    let by_entry = busy
        .iter()
        .zip(found)
        .map(|(entry, found)| (entry.id, found.into_conflicts(entry.id, busy)))
        .filter(|(_, marks)| !marks.is_empty())
        .collect();
    Conflicts { by_entry }
}

/// The conflicts of `draft` when it stands in for the entry with its id among `busy` (if there is one): the entry sheet
/// passes the edited entry's id, or a new one for a new entry. The edited entry never conflicts with its stored self.
pub fn draft_conflicts(draft: Busy, busy: &[Busy], planning: Planning) -> EntryConflicts {
    let mut with_draft: Vec<Busy> = busy.iter().filter(|entry| entry.id != draft.id).copied().collect();
    with_draft.push(draft);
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

/// The hand-overs within bookings (ADR 0018, same booking), by index into `busy`: where an entry's break ends early because
/// an entry of its booking starts in it and takes its person on, and which entries' starts take a break so.
#[derive(Debug)]
struct HandOvers {
    /// Where the entry's break ends: at the start of the entry that took it; `None` for a full break.
    cuts: Vec<Option<Timestamp>>,
    /// Whether the entry's start took a break: the person who was there goes straight on, nobody else is needed.
    continues: Vec<bool>,
}

/// Matches each start of a booking's entries to at most one break (of `rest`) of the same booking that it lies in
/// (`end <= start < end + rest`) and no other start took: only one person can go on to an entry. Of several such breaks it takes the one
/// that ended last (the person who just finished goes straight on, the others rest), on a tie the one that started
/// first, then the lower id. Starts are taken in time order, then by id. Breaks no start takes stay full; standalone
/// entries never hand over. Per booking, a heap of the open breaks by end: O(n log n).
fn hand_overs(busy: &[Busy], rest: SignedDuration) -> HandOvers {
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
enum Change {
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
                (cuts[index].unwrap_or_else(|| free_at(entry, rest)), Change::Free, index),
            ]
        })
        .collect();
    changes.sort_unstable_by_key(|&(at, change, _)| (at, change));
    changes
}

/// Marks every entry with the parts of it that run where more than `people` entries run, and finds their partners.
fn overlaps(busy: &[Busy], changes: &[(Timestamp, Change, usize)], people: usize, found: &mut [Found]) {
    let spans = overlap_spans(changes, people);
    let mut queries = Vec::new();
    for (owner, entry) in busy.iter().enumerate() {
        for (from, until) in meeting(&spans, entry.time.start(), entry.time.end()) {
            found[owner].overlaps.extend(TimeRange::new(from, until));
            queries.push(Query { owner, from, until });
        }
    }
    answer(busy, changes, &mut queries, found);
}

/// The maximal spans `[from, until)` where more than `people` entries run, sorted and apart.
fn overlap_spans(changes: &[(Timestamp, Change, usize)], people: usize) -> Vec<(Timestamp, Timestamp)> {
    let mut spans = Vec::new();
    let mut running = 0_usize;
    let mut since = None;
    for group in changes.chunk_by(|a, b| a.0 == b.0) {
        let at = group[0].0;
        for &(_, change, _) in group {
            match change {
                Change::Start => running += 1,
                Change::End => running -= 1,
                Change::Free => {}
            }
        }
        match (since, running > people) {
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

/// The partners of entry `owner` in one of its overlap spans: the entries running at some instant of `[from, until)`.
#[derive(Debug)]
struct Query {
    owner: usize,
    from: Timestamp,
    until: Timestamp,
}

/// Finds the partners of every query in one sweep: those running at `from`, from the set kept while passing the
/// changes, and those starting after `from` and before `until`, from the entries by start.
fn answer(busy: &[Busy], changes: &[(Timestamp, Change, usize)], queries: &mut [Query], found: &mut [Found]) {
    queries.sort_unstable_by_key(|query| query.from);
    let mut by_start: Vec<usize> = (0..busy.len()).collect();
    by_start.sort_unstable_by_key(|&index| busy[index].time.start());
    let mut running = BTreeSet::new();
    let mut changes = changes.iter().peekable();
    for query in queries.iter() {
        while let Some(&(_, change, index)) = changes.next_if(|&&(at, _, _)| at <= query.from) {
            match change {
                Change::Start => {
                    running.insert(index);
                }
                Change::End => {
                    running.remove(&index);
                }
                Change::Free => {}
            }
        }
        let after = by_start.partition_point(|&index| busy[index].time.start() <= query.from);
        let starting = by_start[after..]
            .iter()
            .take_while(|&&index| busy[index].time.start() < query.until);
        found[query.owner]
            .overlap_partners
            .extend(running.iter().chain(starting).copied());
    }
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
        }
    }
}

#[cfg(test)]
mod tests;
