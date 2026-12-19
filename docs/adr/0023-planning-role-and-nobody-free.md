# 0023. A planning role per entry type, and the warning that nobody is free

- **Status:** Accepted
- **Date:** 2026-12-19

## Context

The staffing rule (ADR 0018) counts only the entries of types that keep a team member busy, such as a shooting. The
other entries were never looked at. But many of them need somebody too, not for the whole time: a rented studio needs
someone to open it, hand over the keys or answer a question. When every person working is busy with a shooting, nobody
is left for them. The studio wants a warning there (Stefan, 2026-12-19). Some entries need nobody at all: "Blockiert"
only blocks a studio's time and must never be warned or counted.

The rule runs on the UI thread like ADR 0018's: one sweep, no pairwise comparison. Nothing is measured here; the rule
is decided.

## Decision

**A planning role per entry type.** `oh3_core::StaffingRole` replaces the flag `needs_person` of `EntryType` and
`TypeFields`:
- `Binds` (key `binds`): an entry keeps one team member busy for its whole time and the break after it, exactly as the
  flag did (ADR 0018).
- `NeedsFree` (key `free`, the default): an entry needs somebody free while it runs.
- `Marker` (key `marker`): an entry only blocks time; it is never counted and never warned.

The keys are stored and never change for a released role (`StaffingRole::key`, `from_key`).

**Migration 3** (2026-12-19, the second after release 1.0, ADR 0019): `entry_types.staffing TEXT NOT NULL DEFAULT
'free' CHECK (staffing IN ('binds', 'free', 'marker'))` replaces `needs_person`. Every type that bound binds; the seed
"Blockiert" (its fixed id from `SEED_ENTRY_TYPES`, also when renamed) is a marker unless it bound; all other types
need somebody free. Every type keeps its id, name, pattern and position; every entry, booking and customer row stays as
it was. A new database ends with the five seeds as Binds, NeedsFree, NeedsFree, Marker, NeedsFree. `ADD COLUMN` and
`DROP COLUMN`, no table rebuild: SQLite changes the table in place. Measured once in a scratch test with SQLite 3.55.0
(the bundled one), foreign keys on, inside the migration transaction, on a version-2 file with a renamed "Blockiert", a
binding user type and entries of each type: the batch ran, every row kept its values, the entries kept their types and
`PRAGMA foreign_key_check` was empty. The dropped column's own CHECK goes with it; nothing else names it. A stored key
that is no role is `StorageError::InvalidTypeStaffing { id, key }`, like `InvalidTypePattern`.

**Which entries.** `staffed_entries(entries, types)` splits the entries into `Staffed { bound, watched }`: an entry of a
type that binds is **bound**; one of a type that marks is in neither list; **every other entry is watched**, also one
without a type or with a type not in the list (an unknown type is treated like the default).

**The rule.** A bound entry keeps its person busy from its start until it is free: the break after it, cut where an
entry of its booking takes the person on (ADR 0018, amendment "same booking"); the same span the existing sweep uses.
Where the bound entries busy at once number **at least** the people working, everybody is bound ("all bound"; the
overlap rule stays at more than the people working). A watched entry W is warned over W's time ∩ the all-bound spans,
**minus** the time where a bound entry of W's own booking keeps someone busy: that person is with W's customer.
`EntryConflicts` gains `no_one_free` (those parts, sorted and apart, within W's time) and `no_one_free_partners` (the
bound entries busy during them, by start, then id, each once). Bound entries never get `no_one_free`; watched entries
never mark bound ones and never mark each other; marker entries are in no list. One sweep for the all-bound spans, one
for the partners (the overlap rule's, with "busy" in place of "running"), the own booking's busy spans merged per
booking: O(n log n) plus the partners found.

Examples (one person, break 30): P bound 10:00–11:00, W 10:30–12:00 is warned 10:30–11:30 with partner P; the same W
of P's booking is not warned. Two people: W of booking b with P1 (b) and P2 (another) both 10:00–11:00 is not warned
(P1 is with b), with P1 and P2 of other bookings it is. A hand-over decides too: two people, break 30, P1 10:00–11:00
and P1' 11:10–12:00 of one booking: P1 is free at 11:10, so W 11:15–11:20 of another booking is not warned; with P1' of
another booking both are busy until 11:30 and W is warned 11:15–11:20. The tests' table is
`crates/oh3-core/src/staffing/tests/no_one_free.rs`.

**API.** `conflicts(&Staffed, Planning)`; `draft_conflicts(draft, Counted::{Bound, Watched}, &Staffed, Planning)`: the
draft stands in for the entry with its id in either list and joins the list `counted` names. `busy_entries` is gone.

**Warn only**, as in ADR 0018.

**What the app shows.** The look is decided with Stefan (2026-12-19): a watched entry's warning is drawn **like an
overlap**: red side bars over its `no_one_free` spans (cut to each part's day, the same text inset), a red month stripe
and ", Personalkonflikt" at the end of the name, on today and later. The hover text has a line per partner after the
overlaps and before the break lines, "Niemand frei: „Titel“ (Studio, 10:00–11:00)" (key `calendar.staffing_no_one_free`),
and the entry sheet's box lines "Niemand frei: 10:00–11:00 Hochzeit Müller, Studio B" (key `entry.staffing_no_one_free`).
The sheet's box shows for a draft of a type that binds (`Counted::Bound`) or that needs somebody free, has no type or
an unknown one (`Counted::Watched`), never for a Marker type. The calendar's `staffed_of` replaces `busy_of` and gives
both lists; the cache key is the whole `Staffed`. A drag runs the dragged entry at its target in the list that holds it.
The type sheet chooses the role with three radio buttons, one under the other ("Bindet eine Person aus dem Team",
"Braucht jemanden frei", "Nur Markierung", under the label "Personalplanung" with the (i)); a segmented control does
not fit the 480-pt sheet (decided with Stefan). The three rows make the sheet taller than the smallest window, so its
fields scroll under the title with Cancel and Save fixed. The types list's person icon and the screen reader's "bindet
eine Person" show for Binds; a Marker row gets a flag icon and ", nur Markierung".

Alternatives:
- Warn only entries that have no customer or booking linked: fragile, a rented studio is often linked to a customer
  and still needs someone to open it.
- Find "Blockiert" by its name: breaks when the studio renames it; the fixed seed id survives a rename.
- A flag per entry instead of per type: work on every entry, and forgotten on most; the type says what an entry needs.
- A second flag beside `needs_person`: two flags give four states for three meanings.

## Consequences

- `oh3-core` (role, rule), `oh3-storage` (migration 3, read and write by key), the type sheet and the types list
  change; the calendar and the entry sheet pass both lists and show the warning (package 2).
- An entry of a type the studio never thought about (every type but the binding ones and Blockiert) needs somebody
  free: the studio sees warnings on types that need nobody and should set them to Marker
  (with the radio buttons of the type sheet).
- The schema is at version 3; the diagram is regenerated (`docs/diagrams/database-schema.mmd`).
