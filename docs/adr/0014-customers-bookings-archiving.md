# 0014. Customers and bookings: the entry's link, the booking's day, archiving instead of deleting

- **Status:** Accepted
- Amended 2026-12-18 by [0019](0019-schema-baseline-and-diagram.md): migration 4 is folded into one baseline
  migration; the schema version restarted at 1.
- **Date:** 2026-12-16

## Context

Until schema 3 a calendar entry carried its customer as free text (name, phone, e-mail) and a number of people. The
studio wants customers as records of their own, and bookings that group several entries of one customer on one day.
Past work must keep the name of the customer it was for, also after the customer is deleted in the app.

Words: a **calendar entry** (`CalendarEntry`, German "Kalendereintrag") is a time in a studio; a **booking** (`Booking`,
"Buchung") is the new record with 0..n entries. German says "Eintrag" where the calendar itself is on screen (its
toolbar, block names, month cells) or a sentence names the calendar, and "Kalendereintrag" everywhere else; the booking
page's buttons beside its entry chips use the short form ("Neuer Eintrag", "Eintrag zuordnen"): the page shows the
booking's day in the calendar below them, and the long form did not fit in one row at 1200 × 800. English
follows: "entry" where German says "Eintrag", "calendar entry" where it says "Kalendereintrag". The fallback name of an
entry without a title (`calendar.entry`) is always the short "Eintrag" / "Entry", wherever it appears, the entry sheet's
overlap and staffing lines included. The German word was "Termin" before. An entry type is an "Eintragsart". Documents
up to ADR 0013 say "booking" for what is now an entry.

Measured with SQLite 3.55.0 (the bundled one), a table with `day TEXT NOT NULL CHECK (date(day) IS day)`:
- All 3,652,425 days from 0000-01-01 to 9999-12-31 are accepted; all 67,575 combinations of year, month and a day from
  28 to 31 that do not exist are refused (`2026-02-30`).
- Refused as well: `2026-2-3`, the empty text, a time suffix, surrounding spaces, `today`, `20260330`, `30.03.2026`, a
  trailing NUL, numbers and blobs. `now` fails with an error of its own (non-deterministic use in a CHECK).
- `-0001-01-01` is accepted. jiff writes a negative year with six digits (`-000001-01-01`), which is refused, so a day
  before year 0 cannot be stored.

## Decision

**The link of an entry** is an enum, `EntryLink { Standalone(Option<CustomerId>), Booking(BookingId) }`: an entry stands
alone, with or without a customer of its own, or belongs to exactly one booking, whose customer it is for. The table has
two nullable columns, `customer_id` and `booking_id`, and `CHECK (customer_id IS NULL OR booking_id IS NULL)`, so the
file cannot hold both either. Storage checks a link inside its write transaction:
- the booking exists and is not archived (`BookingNotFound`), and the entry starts on the booking's day in Berlin
  (`EntryNotOnBookingDay`);
- the customer exists and is not archived (`CustomerNotFound`). An archived customer is allowed only where the entry is
  for that customer already, itself or through the booking it is taken out of.

**A deleted customer gets nothing upcoming again.** What blocks a deletion must not come back after it: a customer's
entry from Monday, dragged to Friday after they were deleted on Wednesday, or their cancelled booking confirmed again. A write is
refused (`UpcomingForDeletedCustomer`) if afterwards the booking or entry is for a deleted customer and counts as
upcoming, and did not count so before for the same customer. So the past of a deleted customer stays editable, and what was
upcoming for them already (written by a second app instance, say) can still be changed.
- What counts as upcoming is the definition that blocks the deletion: a booking from today on that is not cancelled, an
  entry on its own that ends after today began. An entry of a booking counts as its booking does; so an upcoming booking of
  a deleted customer takes no further entries, while linking one to a cancelled or a past booking stays possible.
- The rule is one function in `oh3-core` (`refused_for_deleted`, with `booking_upcoming_for` and `entry_upcoming_for`).
  Storage checks it inside the write transaction when it changes a booking and when it adds, changes or links an entry;
  "today" (Berlin) is a parameter, as for archiving. A new booking needs no check of its own: it cannot be for a deleted
  customer at all. The sheets and a drag in the calendar ask the same function first, so they refuse what storage
  would, with one exception: a customer deleted while the sheet of a new booking on a past day is open shows as a failed save.
- A refusal that reaches the error banner names the customer in the user's language instead of the technical text with its id
  (`Failure::deleted_customer`), because an ordinary action leads there.

**The booking's day** is a civil date in Berlin, stored as ISO text (`2026-03-30`) with the CHECK above. It is no
instant: ADR 0013 stores instants as UTC seconds, but a day has no time and means the same date under every zone rule.
The text sorts by date and compares with "today" as it is. Giving a booking another day moves all its entries there at
the same wall-clock times, in the same transaction (`moved_to_day`). If one entry cannot move, nothing is written
(`EntryCannotMove`): the clock skips one of its times on the new day, or its end would not be after its start there.
The latter happens to an entry that runs from the first pass of the repeated hour into the second, e.g. 02:45 to
02:15. An edit that keeps the day moves nothing: in the hour that happens twice, moving an entry onto its own day
would put it an hour earlier.

**Archiving instead of deleting.** Customers and bookings have `archived_at` (UTC seconds, NULL while active); no method
deletes their rows.
- An archived customer is still read, flagged, because past bookings and entries show the name. It cannot be edited or
  picked anew. Archiving is refused while the customer has a booking from today on that is neither cancelled nor
  archived, or an entry of their own that ends after today began (`CustomerHasUpcoming`).
- An archived booking is no longer read. Whether an entry is archived is not stored on the entry: it follows from its
  booking, so the two cannot disagree. The calendar's read leaves out the entries of archived bookings, and those of
  cancelled ones, which return when the status changes back.
- An entry of an archived booking cannot be changed: `update_entry` and `link_entry` answer `EntryNotFound`, as for an
  entry that is not stored, so it cannot come back alone or in another booking.
- Deleting a single entry stays a real delete, as does deleting a studio with its entries, those of archived and
  cancelled bookings included; `delete_entry` takes an entry of an archived booking too.
- Amendment 2026-12-17: the customer's page lists the entries of their bookings too (those neither cancelled nor
  archived), next to their standalone ones; `entries_of_customer` reads both.

**The status** is stored by key (`requested`, `confirmed`, `paid`, `done`, `cancelled`) with a CHECK, as the studio
colours are (ADR 0012). Any status can follow any other.
- Amendment 2026-12-17: `paid` is a flag and `editing` a status since migration 6, ADR 0016.

**One e-mail address, one active customer.** Compared ignoring case by the app (`email_owner`) inside the write
transaction, as the names of entry types are, not by a UNIQUE index: SQLite's `NOCASE` folds ASCII only, an empty
address may repeat, and an archived customer's address is free again.

**Migration 4** creates `entry_types`, `customers`, `bookings` and `calendar_entries`, and drops `booking_types` and the
old `bookings`. Existing entries keep studio, type, time, title and note and stand alone without a customer. Their
customer texts and the number of people are dropped: there was only test data, and the user decided so.

Alternatives:
- Two optional fields on the entry instead of an enum: every reader would have to decide what both or neither mean.
- The day as the UTC second of its midnight: moves with the zone rules and has to be turned back into a date to compare.
- An `archived_at` on entries too: a second copy of the booking's state, to be kept in step by every write.
- Deleting for good, with the name copied into past entries: the customer's history would be lost.

## Consequences

- Past work keeps its customer. The app has no way to show or restore archived records, and no way to erase a customer's
  personal data for good: `docs/ideas/customer-erasure.md`.
- A new status needs a rebuild of `bookings`, a referenced table: the rule in the `MIGRATIONS` doc comment. `bookings`
  has two indexes, which the drop takes with it, so the rebuild creates the table's indexes again
  (`crates/oh3-storage/src/entries/rebuild_tests.rs`, case `bookings`).
- Every query for entries must decide whether hidden ones count. The calendar's read leaves them out; counts and deletes
  take every row, because the foreign keys do.
- Checking an e-mail reads all customers on each save. That is fine for one studio's list.
