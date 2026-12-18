//! Staffing conflicts: where more entries keep a team member busy than people are working (ADR 0018).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use jiff::{SignedDuration, Timestamp};

use crate::{BookingId, CalendarEntry, EntryId, EntryLink, EntryType, EntryTypeId, TimeRange};

/// How long an entry keeps its team member busy after it ends: the break before the next one.
pub const BREAK: SignedDuration = SignedDuration::from_mins(15);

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

/// An entry that keeps a team member busy (its type needs a person): its id, its running time and its booking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Busy {
    pub id: EntryId,
    pub time: TimeRange,
    /// The booking the entry belongs to; `None` for a standalone entry. Entries of one booking that follow each other
    /// need no break between them (ADR 0018, same booking).
    pub booking: Option<BookingId>,
}

/// The entries among `entries` whose type in `types` needs a person, in their order. An entry without a type, or with
/// a type not in `types`, needs none.
pub fn busy_entries(entries: &[CalendarEntry], types: &[EntryType]) -> Vec<Busy> {
    let flagged: HashSet<EntryTypeId> = types
        .iter()
        .filter(|kind| kind.needs_person)
        .map(|kind| kind.id)
        .collect();
    entries
        .iter()
        .filter(|entry| entry.kind.is_some_and(|kind| flagged.contains(&kind)))
        .map(|entry| Busy {
            id: entry.id,
            time: entry.time,
            booking: match entry.link {
                EntryLink::Booking(booking) => Some(booking),
                EntryLink::Standalone(_) => None,
            },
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

/// The staffing conflicts of every entry in `busy` with `people` working. All studios count together: one team.
///
/// An entry keeps a person busy from its start until [`BREAK`] after its end. An overlap is where more entries run
/// than people work; each entry is marked with the part of it that runs there. A back-to-back conflict is a start that
/// cuts other entries' breaks while more entries are busy (running or in their break) than people work: those in their
/// break end too close, those starting start too close. A sweep over the starts, ends and break ends: O(n log n) plus
/// the partners found.
pub fn conflicts(busy: &[Busy], people: PeopleWorking) -> Conflicts {
    let people = usize::from(people.get());
    let cuts = cuts(busy);
    let changes = changes(busy, &cuts);
    let mut found: Vec<Found> = vec![Found::default(); busy.len()];
    overlaps(busy, &changes, people, &mut found);
    back_to_back(&changes, &continuations(busy, &cuts), people, &mut found);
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
pub fn draft_conflicts(draft: Busy, busy: &[Busy], people: PeopleWorking) -> EntryConflicts {
    let mut with_draft: Vec<Busy> = busy.iter().filter(|entry| entry.id != draft.id).copied().collect();
    with_draft.push(draft);
    conflicts(&with_draft, people)
        .by_entry
        .remove(&draft.id)
        .unwrap_or_default()
}

/// When `entry` stops keeping its person busy: [`BREAK`] after its end (the last instant if that is past jiff's range).
fn free_at(entry: &Busy) -> Timestamp {
    entry.time.end().checked_add(BREAK).unwrap_or(Timestamp::MAX)
}

/// Where each entry's break is cut short, by index: at the earliest start of another entry of its booking in its break
/// (`end <= start < end + BREAK`), else `None`. The person goes straight on to that entry: the same customer needs no
/// break in between (ADR 0018, same booking). Standalone entries are never cut. Per booking by sorted starts.
fn cuts(busy: &[Busy]) -> Vec<Option<Timestamp>> {
    let mut starts: HashMap<BookingId, Vec<Timestamp>> = HashMap::new();
    for entry in busy {
        if let Some(booking) = entry.booking {
            starts.entry(booking).or_default().push(entry.time.start());
        }
    }
    for booking in starts.values_mut() {
        booking.sort_unstable();
    }
    busy.iter()
        .map(|entry| {
            let starts = starts.get(&entry.booking?)?;
            let next = starts.get(starts.partition_point(|&start| start < entry.time.end()))?;
            (*next < free_at(entry)).then_some(*next)
        })
        .collect()
}

/// Which entries, by index, continue their booking where its person goes straight on: at the entry's start the booking
/// has as many breaks cut (`cuts`, by index) as entries starting, or more. Such a start keeps the person who was there
/// busy and needs no other: it cuts nobody else's break. Where more of a booking's entries start than breaks it cuts,
/// which of them takes the person on is not known, and all of them count as starts.
fn continuations(busy: &[Busy], cuts: &[Option<Timestamp>]) -> Vec<bool> {
    // Per booking and instant: the breaks cut there and the entries starting there.
    let mut at: HashMap<(BookingId, Timestamp), (usize, usize)> = HashMap::new();
    for (entry, cut) in busy.iter().zip(cuts) {
        if let Some(booking) = entry.booking {
            at.entry((booking, entry.time.start())).or_default().1 += 1;
            if let Some(cut) = *cut {
                at.entry((booking, cut)).or_default().0 += 1;
            }
        }
    }
    busy.iter()
        .map(|entry| {
            entry.booking.is_some_and(|booking| {
                at.get(&(booking, entry.time.start()))
                    .is_some_and(|&(cut, starting)| cut >= starting)
            })
        })
        .collect()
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
/// An entry is free at its cut (`cuts`, by index) where it has one, else [`BREAK`] after its end.
fn changes(busy: &[Busy], cuts: &[Option<Timestamp>]) -> Vec<(Timestamp, Change, usize)> {
    let mut changes: Vec<(Timestamp, Change, usize)> = busy
        .iter()
        .enumerate()
        .flat_map(|(index, entry)| {
            [
                (entry.time.start(), Change::Start, index),
                (entry.time.end(), Change::End, index),
                (cuts[index].unwrap_or_else(|| free_at(entry)), Change::Free, index),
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
/// starting start too close to those in their break. A start that continues its booking (`continues`, by index) keeps
/// the person who was there: it counts as running but cuts no break and is not marked.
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
