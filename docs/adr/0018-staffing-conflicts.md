# 0018. Staffing conflicts: entries that keep a team member busy, people working, one sweep

- **Status:** Accepted
- **Date:** 2026-12-18

## Context

Some entries need a member of the studio's team for their whole time (a shooting), others do not (a rented studio).
After such an entry the person needs a break before the next one. The studio wants to see where the entries ask for
more people than are working: two shootings at the same time with one person, or one starting right after another
with no break between. The studios share one team, so an entry in one studio and one in another compete for the same
people. Nothing is measured here; the rule is decided.

The rule runs on the UI thread for every entry the calendar and the entry sheet look at, so it must not compare every
entry with every other one. The calendar caches its result between frames; the entry sheet computes its draft's conflicts
afresh each frame from the app's entries (the calendar's watched range and the sheet's day, up to six weeks in the
month view): one sweep, which stays cheap at these sizes.

## Decision

**Which entries.** An entry type has a flag `needs_person` (`EntryType`): an entry of a flagged type keeps one person
busy from its start until 15 minutes (`BREAK`) after its end, busy = `[start, end + BREAK)`, running = `[start, end)`.
Entries without a type, or with a type id not in the types list, are never flagged (`busy_entries`). The rule ignores
the studio: all studios count together, one team.

**People working.** One number N from 1 to 9 (`PeopleWorking`), default 1. It is stored in the database in a
single-row table (`planning`, migration 7), not in `settings.ron`, so every machine of the studio agrees. Migration 7
flags the seed "Fotoshooting" by its fixed id (`SEED_ENTRY_TYPES`); the other types start unflagged.

**Where a conflict is.** Wherever more than N flagged entries are busy at the same instant. This is exact: the fewest
people a set of intervals needs is the most of them busy at once. Two kinds, each marked on the entries it concerns
(`conflicts`, `EntryConflicts`):
- **Overlap:** the spans where more than N entries run. Each entry gets the parts of its running time inside them
  (sorted and apart), with the other entries running at some instant of those parts as partners.
- **Back-to-back:** a start that cuts somebody's break while more than N are busy. At each instant `s` where entries
  start, `breaks(s)` are the entries in their break (`end <= s < end + BREAK`) and `busy(s)` are those running at `s`
  (the ones starting at `s` too) plus `breaks(s)`. If `busy(s)` is above N and `breaks(s)` is not empty, every entry in
  `breaks(s)` **ends too close** (lower edge), with the entries starting at `s` as partners, and every entry starting
  at `s` **starts too close** (upper edge), with `breaks(s)` as partners. Running counts too: a start that also makes
  an overlap still cuts the break before it.
- Partners add up over all instants and are sorted by start, then id, each once, never the entry itself. An entry
  that only runs through, or whose break no start cuts, gets no back-to-back mark; two entries ending together with
  nothing after them get none.

Why at the starts: the busy count only rises at a start, so every excess begins at one, and the entries whose break it
cuts are the ones that had no break. Looking at the whole time where the count is above N instead marks entries whose
breaks merely end together, and misses a break cut by a start that also makes an overlap.

Examples (the tests' table): with N = 1, A 10:00–12:00 and B 12:00–13:00 (any studios) mark A's end and B's start;
the same with B from 12:14; B from 12:15 marks nothing. With N = 1, A 10–12 and B 11–13 overlap 11–12 and get nothing
else: no start lies in A's break. With N = 1, A 10–12 and B and C both 12–13: A ends too close (partners B, C), B and C
start too close (partner A) and overlap 12–13. With N = 2, A 10–12, X 9–14 and B 12:05–13: A ends too close, B starts
too close, X is not marked.

**The entry sheet.** `draft_conflicts(draft, busy, people)` puts the draft in place of the stored entry with its id
(or adds it, for a new entry's id) and returns the draft's marks: an edited entry never conflicts with its stored self.

**How.** The starts, ends and break ends sorted by time (at one instant: starts, then ends, then break ends). One sweep
counts the running entries and finds the overlap spans; a second answers, per overlap part, which entries run at its
start from the set it keeps, plus those that start within it from the entries sorted by start. A third keeps the set
of entries in their break and marks back-to-back at the instants with a start. O(n log n) plus the partners found;
never pairwise. The rule is pure: it reads no clock and knows no "today"; hiding past days and the range to watch are
the app's.

**Warn only.** Conflicts are marks, never errors: nothing in the app refuses or blocks a save because of them.

Alternatives:
- Counting back-to-back pairs (an entry starting within 15 minutes of another's end): wrong for mixed cases. A pair
  does not tell how many people it needs once a third entry overlaps or runs through the changeover; the busy count
  decides every case with one rule.
- Conflict segments (spans where the busy count is above N, back-to-back where no more than N run) with marks for
  breaks and starts inside them: noisy, because breaks that end together mark each other with nothing after them, and
  blind to a break cut by a start that also makes an overlap (A 10–12 with B and C 12–13 and N = 1 gave A no mark).
- A team per studio: the studio has one team that works in every studio.
- A number of people per weekday: kept as an idea, not needed for the first version ([staffing extras](../ideas/staffing-extras.md)).
- People working in `settings.ron`: each machine would warn differently.

## Consequences

- The calendar (marks on entries), the entry sheet and the configuration (flag per type, the number) build on
  `oh3_core::staffing`; storage adds migration 7 with the `planning` table and the flag column.
- Back-to-back conflicts depend on a fixed 15-minute break; a different break would need a setting and a change here.
- Warn-only means a wrong number of people working only changes the marks, never the data.
