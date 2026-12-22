# Data storage

Where the studio's data lives and how the app opens it. Decision and reasons: ADR 0003.

## Behaviour
- On start the app creates its data folder if needed and opens (or creates) `oh3-studio-manager.sqlite3` in it.
  - macOS: `~/Library/Application Support/de.oh3-studios.manager/`
  - Linux: `$XDG_DATA_HOME/oh3-studio-manager/` (default `~/.local/share/oh3-studio-manager/`)
  - `OH3_DATA_DIR` replaces the folder (development; `./local-dev.sh` uses `tmp/dev-data`).
- The same folder holds `settings.ron`, the language and theme choices and the window geometry
  ([configuration](configuration.md)).
- It holds `website/`, where the website thread writes the studios' public calendars (`studio-<uuid>.html` and
  `.json`; [website calendar](website-calendar.md)).
- It also holds `backup-staging/`, where a backup is first written with `VACUUM INTO` and checked before it is copied
  into the backup folder, and where a file picked for a restore is checked and staged. It is empty after every backup
  and every restore, whatever the outcome, except after a removal that failed (logged) or a crash, which may leave a
  staging file.
  When the file's schema is older than the app's (version 1 to below the known one), a `pre-update` backup is written
  into the backup folder (or the next one that works) before anything is written to the file; if none works, nothing is
  migrated and the start fails with the reason (the window says that no backup could be written before updating the
  data and that the data was not changed, with the technical text below). A new file and a current one get no backup.
  The database is opened in the eframe creator, after the backup settings are read, because the backup folder is one of
  them: the picked folder first, then `backups/` in the data folder. Decision: ADR 0024; behaviour: [backup](backup.md).
- The schema is migrated to the version the app knows (currently 4: the baseline of 2026-12-18, ADR 0019, migration 2
  of 2026-12-19, `planning.break_minutes`, the first after release 1.0, migration 3 of 2026-12-19,
  `entry_types.staffing` in place of `needs_person`, ADR 0023, and migration 4 of 2026-12-22, `planning.rest_days`, ADR
  0028). Development files of the pre-1.0 history (test data only) are of no use any more: one at the old versions 1 to
  3 fails the first migration it gets (2 and 4 find no `planning` table, 3 no `entry_types`), stays as it is, and the
  app does not start; one at the old version 4 opens as current, and its first read of the entry types fails; one at
  versions 5 to 7 is refused as too new. Delete any of them.
- Diagram of all tables, columns, rules and references, generated from a new database by a test:
  [database schema diagram](../diagrams/database-schema.mmd) (Mermaid); table rules and indexes:
  [database schema](../diagrams/database-schema.md).
- Tables:
  - `studios` (`WITHOUT ROWID`): `id`, `name`, `position`, `color`.
    - `id`: the `StudioId`, a UUIDv7 the app makes when adding (ADR 0011), stored as a 16-byte BLOB (`CHECK
      (typeof(id) = 'blob' AND length(id) = 16)`; `hex(id)` shows it in the `sqlite3` CLI). A deleted studio's id is
      never handed out again. Studios on the same position (only by editing the file) are listed in id order.
    - `name`: trimmed, 1 to 100 characters (Unicode characters, not bytes), no control characters; several studios
      may share a name. `StudioName::parse` (oh3-core) turns every control character (tab, newline, NUL, …) into a
      space, then trims and counts, so a pasted "Studio⏎A" becomes "Studio A". A `CHECK` guards the file as well:
      `length(name) BETWEEN 1 AND 100` and no NUL (SQLite's `length()` stops counting at a NUL). Reading parses
      every stored name again: one with surrounding spaces is trimmed, an empty or too long one is an error.
    - `color`: the key of a `StudioColor` (`red`, `orange`, `yellow`, `green`, `teal`, `blue`, `purple`, `pink`),
      never RGB (ADR 0012). `NOT NULL DEFAULT 'blue'` with a `CHECK` on the eight keys. Reading maps the key back; an
      unknown one is `InvalidStudioColor`.
    - `position`: the user's order, 0-based and contiguous (0..n-1). A new studio comes last; deleting one moves
      the ones after it up; a reorder must list every studio exactly once, otherwise nothing changes. No UNIQUE
      index on it, so a reorder can rewrite the positions one by one inside its transaction.
    - Deleting a studio deletes its entries first, in the same transaction; an unknown studio is
      `StudioNotFound` and nothing changes.
  - `entry_types` (`WITHOUT ROWID`): `id`, `name`, `position`, `pattern`, `staffing`.
    - `id`: the `EntryTypeId`, a UUIDv7 as a 16-byte BLOB like the studios' (same `CHECK`). The five seeds
      the migration inserts (Fotoshooting, Mietstudio, All-You-Can-Shoot, Blockiert, Event, positions 0 to 4, all
      plain) have the fixed ids of `oh3_core::SEED_ENTRY_TYPES` (ADR 0013), so every database has the same ids
      for them; a test compares the two.
    - `name`: trimmed, 1 to 50 characters, no control characters (`TypeName::parse`); a `CHECK` guards length and NUL
      like the studios'. Unique ignoring case (`TypeName::same_as`: "EVENT" is "Event", "ÄRGER" is "Ärger"), checked
      by the app inside the write transaction, not by SQL: adding or renaming to a taken name is
      `DuplicateTypeName` and nothing is written. Renaming a type to its own name in other case is allowed. Reading
      parses every stored name again; a broken one is `InvalidTypeName`.
    - `pattern`: the key of a `TypePattern` (`plain`, `stripes`, `reverse_stripes`, `dots`, `wide_stripes`), the
      pattern the type's entries are drawn with (ADR 0015). `NOT NULL DEFAULT 'plain'` with a `CHECK` on the five
      keys. Reading maps the key back; an unknown one is `InvalidTypePattern`.
    - `staffing`: the type's planning role (ADR 0023), the key of a `StaffingRole`: `binds` (its entries keep a team
      member busy, ADR 0018), `free` (they need somebody free while they run) or `marker` (they only block time).
      `TEXT NOT NULL DEFAULT 'free' CHECK (staffing IN ('binds', 'free', 'marker'))`; `'Binds'`, `''`, `'needs'`,
      `1` and NULL are refused. Of the seeds "Fotoshooting" binds and "Blockiert" marks, by their fixed ids; the others
      need somebody free. Adding and updating a type write it together with name and pattern (`TypeFields`). Reading
      maps the key back; an unknown one is `InvalidTypeStaffing`. Migration 3 added it in place of the flag
      `needs_person` (`ADD COLUMN`, then `DROP COLUMN`, no rebuild): every type that bound binds, "Blockiert" (also
      renamed) marks unless it bound, all others need somebody free; every row stays.
    - `position`: the user's order, as for studios (new last, delete moves up, reorder lists every type once or
      fails with `TypeReorderMismatch`).
    - Deleting a type sets `type_id` of its entries to NULL first, in the same transaction; the entries stay. An
      unknown type is `EntryTypeNotFound` and nothing changes.
  - `planning`: the studio's planning settings that every machine must agree on, in exactly one row
    (ADR 0018).
    - `id`: `INTEGER PRIMARY KEY CHECK (id = 1)`, so a second row is refused. The migration inserts the row.
    - `people_working`: how many people work, `INTEGER NOT NULL DEFAULT 1` with `CHECK (typeof(people_working) =
      'integer' AND people_working BETWEEN 1 AND 9)`; 1 in a new database. As for `bookings.people`, a digit text such
      as `'3'` is stored as the number; 0, 10, `2.5`, `'drei'` and NULL are refused.
    - `break_minutes` (migration 2, ADR 0018 amendment "configurable break"): the break after an entry, `INTEGER NOT
      NULL DEFAULT 30` with `CHECK (typeof(break_minutes) = 'integer' AND break_minutes BETWEEN 5 AND 60 AND
      break_minutes % 5 = 0)`; 30 in a new database, and the existing row of a version-1 file gets 30 on update
      (`ALTER TABLE … ADD COLUMN` takes the DEFAULT). A digit text such as `'45'` is stored as the number; 0, 4, 7, 61,
      `2.5`, `'dreißig'` and NULL are refused.
    - `rest_days` (migration 4, ADR 0028): the weekdays the studio is closed on, the bits of a `RestDays` (1 is Monday,
      2 Tuesday, … 64 Sunday), `INTEGER NOT NULL DEFAULT 0` with `CHECK (typeof(rest_days) = 'integer' AND rest_days
      BETWEEN 0 AND 127)`; 0, no rest day, in a new database and in the existing row of an older file on update. A digit
      text such as `'127'` is stored as the number; 128, -1, `2.5`, `'x'` and NULL are refused.
    - `planning()` reads the three columns at once as a `Planning` (`PeopleWorking`, `BreakLength` and `RestDays`);
      without the row (a file changed by hand) it is `PlanningMissing`; a stored number outside 1 to 9 is
      `InvalidPeopleWorking`, a stored break outside 5 to 60 in steps of 5 `InvalidBreakLength` and stored rest days
      outside 0 to 127 `InvalidRestDays` (these three only by editing the file with the CHECKs off).
      `set_people_working()` and `set_break_length()` update their column of the row. `set_rest_day(day, rest)` sets or
      clears one weekday's bit in a single `UPDATE`, without reading the set first, so the other weekdays stay as the
      file holds them, whoever set them. Without the row each of them is `PlanningMissing` and nothing is written.
  - `customers` (`WITHOUT ROWID`):
    - `id`: the `CustomerId`, a UUIDv7 as a 16-byte BLOB (same `CHECK`).
    - `name`: required, the rule and the `CHECK` of the studios' names. `email` (up to 200 characters), `phone` (40),
      `notes` (2000, several lines): `TEXT NOT NULL DEFAULT ''`, checked by `CustomerDetails::parse` (oh3-core), not by
      SQL. Reading parses a row again; a broken one is `InvalidCustomer`.
    - `archived_at`: NULL, or the UTC Unix second it was archived (`CHECK (archived_at IS NULL OR typeof(archived_at) =
      'integer')`). Rows are never deleted. `customers()` returns
      archived ones too, flagged.
    - An e-mail address belongs to one active customer, ignoring case; the app checks it in the write transaction
      (`DuplicateCustomerEmail`). Changing an unknown or archived customer is `CustomerNotFound`.
    - `archive_customer` fails with `CustomerHasUpcoming` while the customer has bookings from today on that are neither
      cancelled nor archived, or entries of their own that end after today began (`customer_upcoming` counts both).
  - `bookings` (`WITHOUT ROWID`; ADR 0014, payment flag and status `editing`: ADR 0016):
    - `id`: the `BookingId` (same `CHECK`). `customer_id`: `NOT NULL REFERENCES customers (id)`.
    - `day`: the Berlin date as text, `2026-03-30`, with `CHECK (date(day) IS day)` (what it accepts: ADR 0014).
    - `status`: `requested`, `confirmed`, `editing`, `done` or `cancelled` (`CHECK`). Payment is no status but the
      flag below.
    - `paid`: `INTEGER NOT NULL DEFAULT 0 CHECK (paid IN (0, 1))`, whether the booking is paid, whatever
      its status. Adding and updating write it; the rule for deleted customers does not look at it, so the payment of an
      upcoming booking of a deleted customer can still be changed.
    - `people`: NULL (unknown) or an integer from 1 to 999 (`CHECK`). The column's INTEGER affinity turns a digit text
      such as `'3'` into the number 3 before the CHECK runs, so it is stored as an integer; `'drei'`, `2.5`, 0 and 1000
      are refused.
    - `title` (up to 100), `note` (2000): as the texts of an entry.
    - `archived_at`: as for customers. An archived booking and its entries are no longer read.
    - `bookings()` returns those not archived, cancelled ones included, by day, then id, each with its entries by
      start, then id. It takes two queries in one read transaction, however many bookings there are. A broken row is
      `InvalidBooking`.
    - Adding needs a customer who is not archived; an update may keep the archived one the booking has, otherwise
      `CustomerNotFound`. An update that changes the day moves the booking's entries with it, or fails with
      `EntryCannotMove` and changes nothing (ADR 0014). An update that makes it an upcoming booking of an archived customer,
      which it was not before, is `UpcomingForDeletedCustomer` ("today" is a parameter). An unknown or archived booking is
      `BookingNotFound`.
    - Indexes: `bookings_by_customer (customer_id)`, `bookings_by_day (day)`.
  - `calendar_entries` (`WITHOUT ROWID`):
    - `id`: the `EntryId`, a UUIDv7 as a 16-byte BLOB (same `CHECK`).
    - `studio_id`: `NOT NULL REFERENCES studios (id)`. `type_id`: `REFERENCES entry_types (id)`, NULL for an entry
      without type. Adding or updating an entry whose studio or type is not stored is `StudioNotFound` /
      `EntryTypeNotFound` (checked by a SELECT in the write transaction; the foreign key would not say which).
    - `customer_id REFERENCES customers (id)`, `booking_id REFERENCES bookings (id)`: the entry's link (`EntryLink`). At
      most one is set (`CHECK`); both NULL: an entry without customer. Adding, updating and `link_entry` check the link
      (ADR 0014): `BookingNotFound`, `EntryNotOnBookingDay`, `CustomerNotFound`, and `UpcomingForDeletedCustomer` where an
      archived customer would get an upcoming entry that was not one of theirs before ("today" is a parameter).
    - `starts_at`, `ends_at`: the half-open range [start, end) as UTC Unix seconds (ADR 0013), `INTEGER NOT NULL`
      with `CHECK (typeof(…) = 'integer')`, `ends_at > starts_at` and `ends_at - starts_at <= 90000`. Whole seconds:
      a fraction of a second is truncated. A text that is no number is refused. The length limit is 25 hours
      because an entry lies within one Berlin day (ADR 0013), and the fall-back day is the longest; the read below
      relies on it.
    - `title`, `note` (several lines): `TEXT NOT NULL DEFAULT ''`. Their rules live in `EntryDetails::parse`
      (oh3-core), not in SQL.
    - Indexes: `entries_by_start (starts_at)` for the calendar's read, `entries_by_studio (studio_id, starts_at)`,
      `entries_by_type (type_id)`, `entries_by_customer (customer_id)` and `entries_by_booking (booking_id)` for the
      counts, the deletes and the lists of one customer or booking.
    - Reading (`entries_in(range)`) returns every entry with `starts_at < range end AND ends_at > range start`,
      so entries that only touch the range are left out, ordered by start, then id; entries of cancelled and archived
      bookings are left out as well. Since no entry lasts longer than 25 hours, it also asks
      `starts_at > range start - 90000` (`MAX_ENTRY_SECONDS`), so it searches `entries_by_start` between two bounds
      instead of reading the whole history before the range (a test checks the query plan). Each row is checked again
      like a new entry: the seconds must be in jiff's range, the end after the start, the details valid
      (`EntryDetails::parse`), not both a customer and a booking; otherwise the read fails with
      `InvalidEntry { id, reason }` naming the entry.
    - An entry of an archived booking cannot be changed: `update_entry` and `link_entry` are `EntryNotFound` and write
      nothing. `delete_entry` still deletes it.
    - `entries_of_booking(id)` returns a booking's entries whatever its status, none for an archived one. The counts and
      the deletes take every row, those of cancelled and archived bookings included.
    - `entries_of_customer(id)` returns the customer's standalone entries (`customer_id = id`) and those of their
      bookings that are neither archived nor cancelled (`booking_id IN (SELECT id FROM bookings WHERE customer_id = id AND
      archived_at IS NULL AND status <> 'cancelled')`) by start then id, also for an archived customer; it searches
      `entries_by_customer` and, for the bookings, `bookings_by_customer` and `entries_by_booking` (SQLite's multi-index
      OR), and sorts the rows found (a test pins the query plan).
  - No reference has an `ON DELETE` (or `ON UPDATE`) action, on purpose. Migrations run inside one transaction with
    `foreign_keys` ON, and dropping a table deletes its rows first: a `CASCADE` would delete every entry, a `SET NULL`
    untype them, as soon as a migration after 1.0 rebuilds `studios`, `entry_types`, `customers` or `bookings` (e.g. to
    add a colour, ADR 0012, or a status). The deletes above do the work in the app instead. Such a rebuild follows the
    rule in the `MIGRATIONS` doc comment: `PRAGMA defer_foreign_keys = ON` first; copy the rows to a plain copy table;
    drop the table; create it again under its own name with the new definition; insert the rows back; create the
    table's indexes again (the drop takes them with it); drop the copy. Never rename a new table onto the referenced
    name: with SQLite 3.55.0 that fails at the commit even with the pragma. A rebuild that loses a referenced row
    fails at the commit as well, and the whole migration run rolls back. Tests:
    `crates/oh3-storage/src/entries/rebuild_tests.rs`.
- The app refuses, and does not modify, a file that is no SQLite database or that a newer app version wrote. The
  window then shows a translated error with the path and the reason.

## Code
`crates/oh3-app/src/startup.rs`: `open_database()` (data folder, backup settings and the Berlin time as parameters),
with the folders from `BackupSettings::pre_update_targets()` (`oh3-ui`, shared with the restore); the creator in
`main.rs` calls it.
`crates/oh3-storage`: `default_data_dir()`, `Database::open_in()`, `Database::open_in_with_backup()` (the pre-update
backup), `StorageError`; migrations in `migrations.rs`; backups in `backup/` (ADR 0024): names (`BackupName`,
`BackupKind`) in `name.rs`; `backups_in`, `prune`, `newest`, `remove_stale_temps` in `retention.rs`; `BackupSource`
(`open_in`, `data_version`, `write`), `BackupTarget`, `STAGING_DIR_NAME`, `BACKUP_DIR_NAME`, `default_backup_dir()` (the
one place the default
folder is built) in `write.rs`;
`stage_restore` and `swap_in` in `restore.rs`;
studio methods (`studios`, `add_studio`, `update_studio` (name and colour together), `delete_studio` (with its
entries), `reorder_studios`) in `studios.rs`; entry type methods (`entry_types`, `add_entry_type`,
`update_entry_type`, `delete_entry_type`, `reorder_entry_types`) in `entry_types.rs`; entry methods (`entries_in`,
`entries_of_booking`, `entries_of_customer`, `add_entry`, `update_entry`, `link_entry`, `delete_entry`, `entry_count_for_studio`,
`entry_count_for_type`) in `entries.rs`; customer methods (`customers`, `add_customer`, `update_customer`,
`customer_upcoming`, `archive_customer`) in `customers.rs`; booking methods (`bookings`, `add_booking`,
`update_booking`, `archive_booking`) in `bookings.rs`; `planning`, `set_people_working`,
`set_break_length` and `set_rest_day` in `planning.rs`; the write transaction and the delete/reorder of ordered tables
shared in `database.rs`. All run on the storage worker thread (`crates/oh3-ui/src/store/worker.rs`, ADR 0008); which
lists a command sends again is in `store/lists.rs`. Model types and their rules:
`crates/oh3-core/src/{studio,entry,customer,booking,staffing,rest_days}.rs`, shared text checks in `text.rs`.
