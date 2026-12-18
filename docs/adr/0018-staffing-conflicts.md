# 0018. Staffing conflicts: entries that keep a team member busy, people working, one sweep

- **Status:** Accepted
- **Date:** 2026-12-18

## Context

Some entries need a member of the studio's team for their whole time (a shooting), others do not (a rented studio).
After such an entry the person needs a break before the next one. The studio wants to see where the entries ask for
more people than are working: two shootings at the same time with one person, or one starting right after another
with no break between. The studios share one team, so an entry in one studio and one in another compete for the same
people. Nothing is measured here; the rule is decided.

The rule runs on the UI thread (cached) for every entry the calendar and the entry sheet look at, so it must not
compare every entry with every other one.

## Decision

**Which entries.** An entry type has a flag `needs_person` (`EntryType`): an entry of a flagged type keeps one person
busy from its start until 15 minutes (`BREAK`) after its end, busy = `[start, end + BREAK)`, running = `[start, end)`.
Entries without a type, or with a type id not in the types list, are never flagged (`busy_entries`). The rule ignores
the studio: all studios count together, one team.

**People working.** One number N from 1 to 9 (`PeopleWorking`), default 1. It is stored in the database in a
single-row table (`planning`, migration 7), not in `settings.ron`, so every machine of the studio agrees. Migration 7
flags the seed "Fotoshooting" by its fixed id (`SEED_ENTRY_TYPES`); the other types start unflagged.

**Where a conflict is.** Wherever more than N flagged entries are busy at the same instant. This is exact: the fewest
people a set of intervals needs is the most of them busy at once. The time line splits into **conflict segments**,
maximal spans where the busy count is above N and the kind does not change:
- **Overlap:** more than N entries run.
- **Back-to-back:** more than N are busy, but no more than N run (someone is still in a break).

**What an entry is marked with** (`conflicts`, per entry E; `EntryConflicts`):
- **Overlaps:** the spans, clipped to E's running time, sorted and apart, where E runs inside an Overlap segment; the
  partners are the other entries running at some instant of those spans.
- **Ends too close** (lower edge): E's break `[end, end + BREAK)` meets a Back-to-back segment. Partners: the other
  entries busy (running or in their break) at some instant where the break and such a segment meet.
- **Starts too close** (upper edge): E's start lies inside a Back-to-back segment (`t1 <= start < t2`). Partners: the
  other entries busy at E's start.
- An entry that only runs through a Back-to-back segment, with its start and its break outside it, is not marked.
- Partners are sorted by start, then id, each once, never E itself.

Examples (the tests' table): with N = 1, A 10:00–12:00 and B 12:00–13:00 (any studios) mark A's end and B's start;
the same with B from 12:14; B from 12:15 marks nothing. With N = 1, A 10–12 and B 11–13 both overlap 11–12, and A's
break 12:00–12:15 meets a Back-to-back segment (A's break and B running: two busy, one running), so A also ends too
close (partner B); B's break meets nothing. With N = 2, A 10–12, C 11–13 and B 12:05–14 make a Back-to-back segment
12:05–12:15: A ends too close, B starts too close, C is not marked.

**The entry sheet.** `draft_conflicts(draft, busy, people)` puts the draft in place of the stored entry with its id
(or adds it, for a new entry's id) and returns the draft's marks: an edited entry never conflicts with its stored self.

**How.** One sweep over the starts, ends and break ends sorted by time finds the segments; a second sweep answers, per
mark, which entries are busy (or running) at the start of its span from the set it keeps, plus those that start within
the span from the entries sorted by start. O(n log n) plus the partners found; never pairwise. The rule is pure: it
reads no clock and knows no "today"; hiding past days and the range to watch are the app's.

**Warn only.** Conflicts are marks, never errors: nothing in the app refuses or blocks a save because of them.

Alternatives:
- Counting back-to-back pairs (an entry starting within 15 minutes of another's end): wrong for mixed cases. A pair
  does not tell how many people it needs once a third entry overlaps or runs through the changeover; the busy count
  decides every case with one rule.
- A team per studio: the studio has one team that works in every studio.
- A number of people per weekday: kept as an idea, not needed for the first version.
- People working in `settings.ron`: each machine would warn differently.

## Consequences

- The calendar (marks on entries), the entry sheet and the configuration (flag per type, the number) build on
  `oh3_core::staffing`; storage adds migration 7 with the `planning` table and the flag column.
- Back-to-back conflicts depend on a fixed 15-minute break; a different break would need a setting and a change here.
- Warn-only means a wrong number of people working only changes the marks, never the data.
