# 0018. Staffing conflicts: entries that keep a team member busy, people working, one sweep

- **Status:** Accepted; amended 2026-12-18 (same booking), 2026-12-19 (configurable break)
- Amended 2026-12-18 by [0019](0019-schema-baseline-and-diagram.md): migration 7 is folded into one baseline
  migration; the schema version restarted at 1.
- Amended 2026-12-19 by [0023](0023-planning-role-and-nobody-free.md): the flag `needs_person` became the planning
  role `StaffingRole` (Binds is the flag; migration 3), `busy_entries` became `staffed_entries`, and entries that need
  somebody free are warned where everybody working is bound.
- Since 2026-12-22 `Planning` also carries the rest days ([0028](0028-rest-days.md)), which the staffing rule does not
  read; the amendment "configurable break" below describes the two values it does.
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
(Since the amendment "configurable break" the break is a setting, `BreakLength`, default 30 minutes; `BREAK` below
stands for it. The examples keep their 15 minutes.)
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

## Amendment: same booking (2026-12-18)

Two shootings of one booking right after each other, in different studios, need no break between them: it is the same
customer, so the person goes straight on (Stefan, testing the feature).

- **Which entries chain.** Only entries linked to the same booking (`EntryLink::Booking`, `Busy::booking`). Entries of
  different bookings never chain, even of the same customer; nor does a booking's entry with a standalone one, nor two
  standalone ones, whatever their customer.
- **One continuous shooting.** When an entry F of E's booking starts in E's break (`E.end <= F.start < E.end + BREAK`)
  and takes it, E's break ends at F's start `s`: E keeps its person busy over `[E.start, s)`, the gap `[E.end, s)` too
  (the person stays with the customer), and at `s` the person moves on to F. So E and F never mark each other. The
  break after the last entry of the chain is the full break.
- **One start takes one break.** Only one person can go on to F, so each start of a booking takes at most one of that
  booking's breaks it lies in and no other start took. Of several it takes the one that **ended last**: the person who
  just finished goes straight on, the others rest their full break. On a tie, the one that started first, then the lower
  id. A booking's starts take breaks in time order, then by id. A break no start takes stays full.
  Example, N = 2: E1 10–12 (X, studio A) and E2 10–12 (X, studio B), then F 12–13 (X) and H 12:05–13 (Y). F takes E1's
  break (the tie goes to the lower id); E2's runs until 12:15, so at 12:05 E2's break, F and H need three people: E2
  ends too close to H, H starts too close after E2. With E1 ending 11:58 instead, F (from 12:05) takes E2's break, the
  one that ended last, and H from 12:07 starts too close after E1, whose break runs until 12:13.
- **A start that takes a break cuts no other.** At `s` the start of F keeps the person who was at E; it needs nobody
  else. So F counts as running, but at `s` it neither starts too close nor makes another entry's break end too close. A
  start that takes no break (none is open, or another start of the booking took the last one) is an ordinary start.
- **Overlap within a booking is still a conflict.** Two entries of one booking running at the same time (`F.start <
  E.end`) are no continuation: they overlap as before, and E keeps its full break.
- Everything else stays: cancelled bookings never count, the today cut, the people working, the marks, the sheet box.

Examples (N = 1; X, Y, Z bookings; the tests' table in `staffing/tests/same_booking.rs`):
- A 10–12 (X, studio A), B 12–13 (X, studio B): no marks.
- A 10–12 (X), B 12–13 (X), G 12:05–13 (Z): B and G overlap 12:05–13; A has no mark (its break ended at 12:00), G no
  upper mark (no break runs at 12:05).
- A 10–12 (X), B 12:10–13 (X), G 12:05–12:30 (Z): at 12:05 A is still in its break (until 12:10), so A ends too close
  to G and G starts too close after A; G and B overlap 12:10–12:30.
- With N = 2, A 10–12 (X) → B 12–13 (X) and C 10–12 (Y) → D 12–13 (Z): C ends too close to D, D starts too close after
  C; A and B have no marks.

**How.** Before the sweeps, the hand-overs (`hand_overs`): per booking, its entries by end and its starts in time order;
walking the starts, the entries that ended by then go into a heap of open breaks keyed by end (latest first, then the
earlier start, then the lower id). A start takes the top break unless that one is over, in which case all open ones are
(a later end means a later break end), and the heap is emptied. The taken entry's free instant is the start that took
it, so the event order at one instant (starts, ends, frees) makes it not count at `s`; the back-to-back sweep leaves
the starts that took a break out of its marks. O(n log n) plus the partners found.

## Amendment: configurable break (2026-12-19)

The fixed 15 minutes become a setting the studio chooses (Stefan, after release 1.0), with 30 minutes by default.

- **The length.** `BreakLength`: 5 to 60 minutes in steps of 5 (`MIN`, `MAX`, `STEP`, `shorter`, `longer`), default 30
  (Stefan's choice).
- **Stored with the people working.** In the `planning` row, column `break_minutes` (migration 2, the first after
  release 1.0, ADR 0019): an `ALTER TABLE … ADD COLUMN` with `DEFAULT 30` and a CHECK (integer, 5 to 60, a multiple of
  5), so the live database's row gets 30 on update and keeps its people working and every other row. Like the number
  of people, it lives in the database so that every machine of the studio agrees. A stored value outside the rule (a
  file changed by hand) is `StorageError::InvalidBreakLength`.
- **One value for the rule.** `Planning` carries the number of people working and the break. `Database::planning()`
  reads both columns at once, the worker sends them as `StoreEvent::Planning`, the app keeps `Option<Planning>`, and
  `conflicts` and `draft_conflicts` take it: the break replaces `BREAK` everywhere it was used (an entry's free instant
  `end + break`, the hand-over window `end <= start < end + break`). `StoreCommand::SetBreakLength` stores a new length
  and sends the planning again. The calendar's kept result is keyed by the whole `Planning`, so a changed break works
  the marks out again.
- **The watch widens by the maximum.** The calendar's range and the entry sheet's day are watched 60 minutes
  (`BreakLength::MAX`) further on each side, whatever the setting: a change of the break then needs no new watch. The
  extra entries are the few within an hour of the shown days (not measured).
- **Setting it.** A stepper on the Configuration page's Planning tab (5-minute steps, 5 to 60) sends `SetBreakLength`;
  the calendar's hover lines and the entry sheet's line say the set minutes.

Alternatives:
- The break in `settings.ron`: each machine would warn differently, as for the people working.
- A watch that follows the setting: a change of the break would need a new watch, and until its answer the entries a
  longer break newly reaches would be missing.

## Consequences

- The calendar (marks on entries), the entry sheet and the configuration (flag per type, the number) build on
  `oh3_core::staffing`; storage adds migration 7 with the `planning` table and the flag column.
- Back-to-back conflicts depended on a fixed 15-minute break; the amendment "configurable break" made it a setting,
  stepped on the Planning tab in 5-minute steps from 5 to 60; the hover and sheet texts say the set minutes.
- Warn-only means a wrong number of people working only changes the marks, never the data.
