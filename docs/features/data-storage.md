# Data storage

Where the studio's data lives and how the app opens it. Decision and reasons: ADR 0003.

## Behaviour
- On start the app creates its data folder if needed and opens (or creates) `oh3-studio-manager.sqlite3` in it.
  - macOS: `~/Library/Application Support/de.oh3-studios.manager/`
  - Linux: `$XDG_DATA_HOME/oh3-studio-manager/` (default `~/.local/share/oh3-studio-manager/`)
  - `OH3_DATA_DIR` replaces the folder (development; `./local-dev.sh` uses `tmp/dev-data`).
- The same folder holds `settings.ron`, the language and theme choices and the window geometry
  ([configuration](configuration.md)).
- The schema is migrated to the version the app knows (currently 3).
  A data file made before ADR 0011 (schema 1 with integer ids, local dev runs only) is not migrated: the studio list
  fails to load and Add fails. Delete it.
- Tables:
  - `studios` (migration 1, `WITHOUT ROWID`): `id`, `name`, `position`; `color` since migration 2.
    - `id`: the `StudioId`, a UUIDv7 the app makes when adding (ADR 0011), stored as a 16-byte BLOB (`CHECK
      (typeof(id) = 'blob' AND length(id) = 16)`; `hex(id)` shows it in the `sqlite3` CLI). A deleted studio's id is
      never handed out again. Studios on the same position (only by editing the file) are listed in id order.
    - `name`: trimmed, 1 to 100 characters (Unicode characters, not bytes), no control characters; several studios
      may share a name. `StudioName::parse` (oh3-core) turns every control character (tab, newline, NUL, …) into a
      space, then trims and counts, so a pasted "Studio⏎A" becomes "Studio A". A `CHECK` guards the file as well:
      `length(name) BETWEEN 1 AND 100` and no NUL (SQLite's `length()` stops counting at a NUL). Reading parses
      every stored name again: one with surrounding spaces is trimmed, an empty or too long one is an error.
    - `color` (migration 2): the key of a `StudioColor` (`red`, `orange`, `yellow`, `green`, `teal`, `blue`, `purple`,
      `pink`), never RGB (ADR 0012). `NOT NULL DEFAULT 'blue'` with a `CHECK` on the eight keys; studios that existed
      before the migration are blue. Reading maps the key back; an unknown one is `InvalidStudioColor`.
    - `position`: the user's order, 0-based and contiguous (0..n-1). A new studio comes last; deleting one moves
      the ones after it up; a reorder must list every studio exactly once, otherwise nothing changes. No UNIQUE
      index on it, so a reorder can rewrite the positions one by one inside its transaction.
    - Deleting a studio deletes its entries first, in the same transaction; an unknown studio is
      `StudioNotFound` and nothing changes.
  - The tables of the entry types and of the calendar entries keep their first names, `booking_types` and `bookings`,
    with their index names: the code says entry; a later migration may rename them.
  - `booking_types` (migration 3, `WITHOUT ROWID`): `id`, `name`, `striped`, `position`.
    - `id`: the `EntryTypeId`, a UUIDv7 as a 16-byte BLOB like the studios' (same `CHECK`). The five seeds the
      migration inserts (Fotoshooting, Mietstudio, All-You-Can-Shoot, Blockiert, Event, positions 0 to 4, none
      striped) have the fixed ids of `oh3_core::SEED_ENTRY_TYPES` (ADR 0013), so every database has the same ids
      for them; a test compares the two.
    - `name`: trimmed, 1 to 50 characters, no control characters (`TypeName::parse`); a `CHECK` guards length and NUL
      like the studios'. Unique ignoring case (`TypeName::same_as`: "EVENT" is "Event", "ÄRGER" is "Ärger"), checked
      by the app inside the write transaction, not by SQL: adding or renaming to a taken name is
      `DuplicateTypeName` and nothing is written. Renaming a type to its own name in other case is allowed. Reading
      parses every stored name again; a broken one is `InvalidTypeName`.
    - `striped`: 0 or 1 (`CHECK`), whether the type's entries are drawn striped; default 0.
    - `position`: the user's order, as for studios (new last, delete moves up, reorder lists every type once or
      fails with `TypeReorderMismatch`).
    - Deleting a type sets `type_id` of its entries to NULL first, in the same transaction; the entries stay. An
      unknown type is `EntryTypeNotFound` and nothing changes.
  - `bookings` (migration 3, `WITHOUT ROWID`):
    - `id`: the `EntryId`, a UUIDv7 as a 16-byte BLOB (same `CHECK`).
    - `studio_id`: `NOT NULL REFERENCES studios (id)`. `type_id`: `REFERENCES booking_types (id)`, NULL for an
      entry without type. Adding or updating an entry whose studio or type is not stored is `StudioNotFound` /
      `EntryTypeNotFound` (checked by a SELECT in the write transaction; the foreign key would not say which).
    - `starts_at`, `ends_at`: the half-open range [start, end) as UTC Unix seconds (ADR 0013), `INTEGER NOT NULL`
      with `CHECK (typeof(…) = 'integer')`, `ends_at > starts_at` and `ends_at - starts_at <= 90000`. Whole seconds:
      a fraction of a second is truncated. A text that is no number is refused. The length limit is 25 hours
      because an entry lies within one Berlin day (ADR 0013), and the fall-back day is the longest; the read below
      relies on it.
    - `title`, `note` (several lines), `customer_name`, `customer_phone`, `customer_email`: `TEXT NOT NULL DEFAULT
      ''`. Their rules live in `EntryDetails::parse` (oh3-core), not in SQL.
    - `people`: NULL (unknown) or an integer from 1 to 999 (`CHECK`). The column's INTEGER affinity turns a digit
      text such as `'3'` into the number 3 before the CHECK runs, so it is stored as an integer; `'drei'`, `2.5`, 0
      and 1000 are refused.
    - Indexes: `bookings_by_start (starts_at)` for the calendar's read, `bookings_by_studio (studio_id, starts_at)`
      and `bookings_by_type (type_id)` for the counts and the deletes.
    - Reading (`entries_in(range)`) returns every entry with `starts_at < range end AND ends_at > range start`,
      so entries that only touch the range are left out, ordered by start, then id. Since no entry lasts longer
      than 25 hours, it also asks `starts_at > range start - 90000` (`MAX_ENTRY_SECONDS`), so it searches
      `bookings_by_start` between two bounds instead of reading the whole history before the range (a test checks
      the query plan). Each row is checked again like a new entry: the seconds
      must be in jiff's range, the end after the start, the details valid (`EntryDetails::parse`); otherwise the
      read fails with `InvalidEntry { id, reason }` naming the entry.
  - No reference has an `ON DELETE` (or `ON UPDATE`) action, on purpose. Migrations run inside one transaction with
    `foreign_keys` ON, and dropping a table deletes its rows first: a `CASCADE` would delete every entry, a `SET
    NULL` untype them, as soon as a later migration rebuilds `studios` or `booking_types` (e.g. to add a colour,
    ADR 0012). The deletes above do the work in the app instead. Such a rebuild follows the rule in the
    `MIGRATIONS` doc comment: `PRAGMA defer_foreign_keys = ON` first; copy the rows to a plain copy table; drop the
    table; create it again under its own name with the new definition; insert the rows back; drop the copy. Never
    rename a new table onto the referenced name: with SQLite 3.55.0 that fails at the commit even with the pragma.
    A rebuild that loses a referenced row fails at the commit as well, and the whole migration run rolls back. Tests:
    `crates/oh3-storage/src/entries/rebuild_tests.rs`.
- The app refuses, and does not modify, a file that is no SQLite database or that a newer app version wrote. The
  window then shows a translated error with the path and the reason.

## Code
`crates/oh3-storage`: `default_data_dir()`, `Database::open_in()`, `StorageError`; migrations in `migrations.rs`;
studio methods (`studios`, `add_studio`, `update_studio` (name and colour together), `delete_studio` (with its
entries), `reorder_studios`) in `studios.rs`; entry type methods (`entry_types`, `add_entry_type`,
`update_entry_type`, `delete_entry_type`, `reorder_entry_types`) in `entry_types.rs`; entry methods
(`entries_in`, `add_entry`, `update_entry`, `delete_entry`, `entry_count_for_studio`,
`entry_count_for_type`) in `entries.rs`; the write transaction and the delete/reorder of ordered tables shared in
`database.rs`. All run on the storage worker thread (ADR 0008).
Model types and the name rules: `crates/oh3-core/src/studio.rs`, `crates/oh3-core/src/entry.rs`.
