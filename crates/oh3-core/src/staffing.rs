//! Staffing conflicts: where more entries keep a team member busy than people are working (ADR 0018).

use std::collections::{BTreeMap, BTreeSet, HashSet};

use jiff::{SignedDuration, Timestamp};

use crate::{CalendarEntry, EntryId, EntryType, EntryTypeId, TimeRange};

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

/// An entry that keeps a team member busy (its type needs a person): its id and its running time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Busy {
    pub id: EntryId,
    pub time: TimeRange,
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
/// once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EntryConflicts {
    /// The times, within the entry's own, where more entries run than people work; sorted and apart.
    pub overlaps: Vec<TimeRange>,
    /// The other entries running at some time in [`EntryConflicts::overlaps`].
    pub overlap_partners: Vec<EntryId>,
    /// The entry ends too close to others: in its break more entries keep someone busy than people work, though no
    /// more run. The others busy then; empty if it does not.
    pub ends_too_close: Vec<EntryId>,
    /// The entry starts too close to others: at its start more entries keep someone busy than people work, though no
    /// more run. The others busy then; empty if it does not.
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
/// An entry keeps a person busy from its start until [`BREAK`] after its end. Wherever more entries are busy than
/// people work, there is a conflict: an overlap where more also run, otherwise a back-to-back one. An entry is marked
/// where it runs in an overlap, where its break meets a back-to-back conflict (ends too close), and where it starts in
/// one (starts too close). A sweep over the starts and ends: O(n log n) plus the partners found.
pub fn conflicts(busy: &[Busy], people: PeopleWorking) -> Conflicts {
    let changes = changes(busy);
    let segments = segments(&changes, usize::from(people.get()));
    let mut found: Vec<Found> = vec![Found::default(); busy.len()];
    let mut queries = Vec::new();
    for (owner, entry) in busy.iter().enumerate() {
        let (start, end, free) = (entry.time.start(), entry.time.end(), free_at(entry));
        for (from, until) in meeting(&segments.overlap, start, end) {
            found[owner].overlaps.extend(TimeRange::new(from, until));
            queries.push(Query {
                owner,
                mark: Mark::Overlap,
                from,
                until,
            });
        }
        for (from, until) in meeting(&segments.back_to_back, end, free) {
            queries.push(Query {
                owner,
                mark: Mark::EndsTooClose,
                from,
                until,
            });
        }
        if contains(&segments.back_to_back, start) {
            queries.push(Query {
                owner,
                mark: Mark::StartsTooClose,
                from: start,
                until: start,
            });
        }
    }
    answer(busy, &changes, &mut queries, &mut found);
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

/// What happens to an entry at an instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    /// It starts running and keeps its person busy.
    Start,
    /// It stops running; its break begins.
    End,
    /// Its break ends; its person is free.
    Free,
}

/// Every entry's start, end and free instants with the entry's index, by instant.
fn changes(busy: &[Busy]) -> Vec<(Timestamp, Change, usize)> {
    let mut changes: Vec<(Timestamp, Change, usize)> = busy
        .iter()
        .enumerate()
        .flat_map(|(index, entry)| {
            [
                (entry.time.start(), Change::Start, index),
                (entry.time.end(), Change::End, index),
                (free_at(entry), Change::Free, index),
            ]
        })
        .collect();
    changes.sort_unstable_by_key(|&(at, _, _)| at);
    changes
}

/// The conflict segments, each list sorted and apart: `[from, until)` spans of one kind.
#[derive(Debug, Default)]
struct Segments {
    /// More entries run than people work.
    overlap: Vec<(Timestamp, Timestamp)>,
    /// More entries keep someone busy than people work, but no more run.
    back_to_back: Vec<(Timestamp, Timestamp)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Overlap,
    BackToBack,
}

/// The maximal spans where more than `people` entries are busy and the kind of conflict stays the same.
fn segments(changes: &[(Timestamp, Change, usize)], people: usize) -> Segments {
    let mut segments = Segments::default();
    let (mut running, mut busy) = (0_usize, 0_usize);
    let mut open: Option<(Kind, Timestamp)> = None;
    for group in changes.chunk_by(|a, b| a.0 == b.0) {
        let at = group[0].0;
        for &(_, change, _) in group {
            match change {
                Change::Start => {
                    running += 1;
                    busy += 1;
                }
                Change::End => running -= 1,
                Change::Free => busy -= 1,
            }
        }
        let kind = if busy <= people {
            None
        } else if running > people {
            Some(Kind::Overlap)
        } else {
            Some(Kind::BackToBack)
        };
        if open.map(|(kind, _)| kind) != kind {
            if let Some((closed, since)) = open {
                match closed {
                    Kind::Overlap => segments.overlap.push((since, at)),
                    Kind::BackToBack => segments.back_to_back.push((since, at)),
                }
            }
            open = kind.map(|kind| (kind, at));
        }
    }
    segments
}

/// The parts of `segments` (sorted and apart) within `[from, until)`.
fn meeting(
    segments: &[(Timestamp, Timestamp)],
    from: Timestamp,
    until: Timestamp,
) -> impl Iterator<Item = (Timestamp, Timestamp)> {
    let first = segments.partition_point(|&(_, end)| end <= from);
    segments[first..]
        .iter()
        .take_while(move |&&(start, _)| start < until)
        .map(move |&(start, end)| (start.max(from), end.min(until)))
}

/// Whether one of `segments` (sorted and apart) contains `at`.
fn contains(segments: &[(Timestamp, Timestamp)], at: Timestamp) -> bool {
    let first = segments.partition_point(|&(_, end)| end <= at);
    segments.get(first).is_some_and(|&(start, _)| start <= at)
}

/// Which of an entry's marks a query looks for partners of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    Overlap,
    EndsTooClose,
    StartsTooClose,
}

/// The partners of entry `owner` for `mark`: the entries running (for an overlap) or busy (else) at some instant of
/// `[from, until)`, or at `from` when `until` is `from`.
#[derive(Debug)]
struct Query {
    owner: usize,
    mark: Mark,
    from: Timestamp,
    until: Timestamp,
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
    fn partners(&mut self, mark: Mark) -> &mut Vec<usize> {
        match mark {
            Mark::Overlap => &mut self.overlap_partners,
            Mark::EndsTooClose => &mut self.ends_too_close,
            Mark::StartsTooClose => &mut self.starts_too_close,
        }
    }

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

/// Finds the partners of every query in one sweep: those busy (or running) at `from`, from the set kept while passing
/// the changes, and those starting after `from` and before `until`, from the entries by start.
fn answer(busy: &[Busy], changes: &[(Timestamp, Change, usize)], queries: &mut [Query], found: &mut [Found]) {
    queries.sort_unstable_by_key(|query| query.from);
    let mut by_start: Vec<usize> = (0..busy.len()).collect();
    by_start.sort_unstable_by_key(|&index| busy[index].time.start());
    let (mut running, mut busy_now) = (BTreeSet::new(), BTreeSet::new());
    let mut next = 0;
    for query in queries.iter() {
        while let Some(&(at, change, index)) = changes.get(next)
            && at <= query.from
        {
            match change {
                Change::Start => {
                    running.insert(index);
                    busy_now.insert(index);
                }
                Change::End => {
                    running.remove(&index);
                }
                Change::Free => {
                    busy_now.remove(&index);
                }
            }
            next += 1;
        }
        let now = if query.mark == Mark::Overlap {
            &running
        } else {
            &busy_now
        };
        let after = by_start.partition_point(|&index| busy[index].time.start() <= query.from);
        let starting = by_start[after..]
            .iter()
            .take_while(|&&index| busy[index].time.start() < query.until);
        found[query.owner]
            .partners(query.mark)
            .extend(now.iter().chain(starting).copied());
    }
}

#[cfg(test)]
mod tests;
