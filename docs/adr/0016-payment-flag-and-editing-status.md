# 0016. Payment as a flag, the status "Editing"

- **Status:** Accepted
- Amended 2026-12-18 by [0019](0019-schema-baseline-and-diagram.md): migration 6 is folded into one baseline
  migration; the schema version restarted at 1.
- **Date:** 2026-12-17

## Context

Since ADR 0014 a booking has one of five statuses: Requested, Confirmed, Paid, Done, Cancelled. Payment is no stage of
the work, though: a customer may pay before the shoot (a voucher, a deposit) or after it, and a booking that is paid can
still be anything from confirmed to done. With Paid as a status, the status says either how far the work is or whether
the money came, never both.

The studio's own shoots usually need edited photos afterwards. Between the shoot and handing the photos over, the
booking is neither confirmed (the shoot is over) nor done (the photos are not out yet), and the studio wants a list of
exactly these bookings: its to-do list for editing.

A status is stored by key with a CHECK (ADR 0012, ADR 0014). SQLite cannot alter a CHECK, so another set of keys needs a
rebuild of `bookings`, which calendar entries reference: the rebuild rule in the `MIGRATIONS` doc comment.

## Decision

**Statuses**, in this order: Requested (`requested`), Confirmed (`confirmed`), Editing (`editing`,
"Nachbearbeitung"/"Editing", icon: magic wand), Done (`done`), Cancelled (`cancelled`). The key `paid` is gone and must
not be used again for a status. Editing takes up its studios' time and counts as upcoming like every status but
Cancelled. Any status can still follow any other; a new booking is Confirmed.

**Paid is a flag**: `paid: bool` on `Booking`, `NewBooking` and `BookingDraft`, false for a new booking. Every status may
be paid, Cancelled too (a payment to give back). The rule that a deleted customer gets nothing upcoming (ADR 0014) looks
at customer, status and day only, so the payment of an upcoming booking of a deleted customer can still be changed.

**Migration 6** rebuilds `bookings` by the rebuild rule: `PRAGMA defer_foreign_keys = ON`, a plain copy, drop, the
table again under its own name with the columns of migration 4 plus `paid INTEGER NOT NULL DEFAULT 0 CHECK (paid IN (0,
1))` and the CHECK `status IN ('requested','confirmed','editing','done','cancelled')`, the rows back, both indexes again,
drop the copy. A booking with the status `paid` becomes `confirmed` with `paid = 1`; every other keeps its status with
`paid = 0`; archived rows too. The schema version rises to 6, so an older app refuses the file (ADR 0003).

**The UI** (as built; details in `features/bookings.md`):
- the bookings table gets a column "Bezahlt"/"Paid";
- the Bookings page gets a payment filter: "Alle Zahlungen"/"Any payment", "Bezahlt"/"Paid", "Offen"/"Unpaid"; its
  accessible name is "Zahlung: …"/"Payment: …";
- the booking sheet and the booking's page get a checkbox for paid; on the booking's page it is saved at once, like the
  status, and stands beside the status, or under it on a page narrower than 823 pt, so the title keeps its room
  (ADR 0009);
- the calendar shows the status only, not the payment;
- the to-do list for editing is reached by the existing filters: the period Vergangen/Past or Alle/All and only
  Nachbearbeitung ticked.

Alternatives:
- Migrating `paid` to `done` with the flag set: would claim work finished that may still be open, such as photos not yet
  edited.
- Keeping Paid as a status and adding Editing: a paid booking would hide the stage its work is in, and an editing one
  whether it is paid.
- A period "Offen" or a sidebar entry of its own for the to-do list: kept as an idea; the filters reach the same
  list with two clicks.

## Consequences

- The status says how far the work is, the flag whether the money came; both can be filtered on their own.
- A file of schema 5 is migrated once; a paid booking shows as confirmed and paid afterwards, which the studio may have to
  correct by hand where the work was further along.
- The status set of all three crates changed together: the keys (`oh3-core`), the CHECK (migration 6), the icons, names
  and the `StatusSet` bits (`booking_status.rs`) and the strings (`locales/app.toml`).
- A future status needs a rebuild of `bookings` again (`entries/rebuild_tests.rs`, case `bookings`, which now keeps
  `paid` as well).
