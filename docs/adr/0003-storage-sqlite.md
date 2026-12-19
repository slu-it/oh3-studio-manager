# 0003. Storage: one SQLite file in the OS data directory, own migration runner

- **Status:** Accepted; amended 2026-12-13 (bookings, migration 3: references without actions and the rebuild rule)
- Amended 2026-12-18 by [0019](0019-schema-baseline-and-diagram.md): migrations 1 to 7 became one baseline migration
  (schema version 1), append-only from release 1.0 on; a generated schema diagram.
- Since 2026-12-16 the code calls a booking of this ADR a calendar entry (`CalendarEntry`).
- Amended 2026-12-16 by [0014](0014-customers-bookings-archiving.md): migration 4 replaces `booking_types` and
  `bookings` with `entry_types` and `calendar_entries` and adds `customers` and a new `bookings`.
- Amended 2026-12-19 by [0024](0024-backups.md): backups (written with `VACUUM INTO`, a `pre-update` backup before
  every migration, restore in place) are decided there.
- **Date:** 2026-12-12

## Context

The studio's data lives on one Mac, used by the staff there. It must survive app updates, and an older app version
must never damage data written by a newer one. macOS apps keep such data in `~/Library/Application Support/<bundle
id>`. `rusqlite_migration` 2.9 (the usual migration crate) required rusqlite 0.43 while 0.44 was current
(measured with the crates.io index on 2026-12-12).

## Decision

- One SQLite file `oh3-studio-manager.sqlite3`, accessed with `rusqlite` (`bundled` SQLite, so every platform runs
  the same SQLite version).
- Location: `dirs::data_dir()` + app folder: `de.oh3-studios.manager` on macOS (the bundle id), `oh3-studio-manager`
  elsewhere (`$XDG_DATA_HOME`, usually `~/.local/share`). Not `directories::ProjectDirs`, which would name the Linux
  folder just `manager`. The folder name is pinned by a test, because changing it strands user data.
- `OH3_DATA_DIR` (non-empty) replaces the whole data folder, used as given (relative to the working directory if
  relative). For development (`local-dev.sh` points it
  at `tmp/dev-data`), so a dev run never migrates or damages the real data; users never set it.
- Schema migrations are an append-only list of SQL batches in `oh3-storage/src/migrations.rs`; `PRAGMA
  user_version` counts the applied ones. All pending migrations and the version bump run in one `IMMEDIATE`
  transaction that reads the version only after taking the write lock, so a failed run changes nothing and two
  instances starting together cannot apply a migration twice (tested with a busy handler as the signal).
  Consequence for authors: a migration runs inside that transaction, so it cannot switch `PRAGMA foreign_keys`
  (SQLite ignores it there), and `foreign_keys` is ON while migrations run; dropping a table deletes its rows first.
  So references between tables carry no `ON DELETE` or `ON UPDATE` action (a `CASCADE` would delete, a `SET NULL`
  untype every child row in such a drop), and a migration that rebuilds a referenced table follows the rebuild rule
  in the `MIGRATIONS` doc comment: `PRAGMA defer_foreign_keys = ON` first, copy the rows out to a plain copy table,
  drop the table, create it again under the same name, copy the rows back, create the table's indexes again (the drop
  takes them with it), drop the copy; never rename a new table
  onto the name (that fails at the commit, measured with SQLite 3.55.0). Details: `features/data-storage.md`; tests
  in `crates/oh3-storage/src/entries/rebuild_tests.rs`
  (`rebuilding_a_referenced_table_with_deferred_foreign_keys_keeps_the_entries`,
  `rebuilding_a_referenced_table_without_deferred_foreign_keys_fails_and_keeps_everything`,
  `a_deferred_rebuild_that_loses_a_referenced_row_fails_and_keeps_everything`,
  `renaming_a_new_table_onto_a_referenced_name_fails_even_with_deferred_foreign_keys`). Our own ~20-line runner
  instead of `rusqlite_migration`, to stay free of its rusqlite version lock-step.
- Opening reads `user_version` before writing anything. A file that is no database, or whose version is above the
  known one, is refused before anything is written to it (`StorageError::Open` / `SchemaTooNew`). Closing the connection may
  fold a `-wal` file a newer version left behind into the main file; the contents stay the same.
- Connection settings: 5 s busy timeout (set before the first read; rusqlite's default is the same, measured, so
  no test can tell the two apart),
  WAL journal, `foreign_keys = ON`.
- The app opens the database on the main thread in the eframe creator, before the first frame (the backup folder is a
  setting, so the creator reads the settings first; ADR 0024); on failure the window shows the
  error instead of crashing. After opening, the `Database` moves to the storage worker thread, the only place that
  uses it (ADR 0008).

## Consequences

Since ADR 0019 one baseline migration creates every table; before it, migration 1 created `studios`, and later ones
added the rest (ADR 0012 to 0018). The table methods
live in `oh3-storage/src/studios.rs` as an `impl Database` block, one module per table. Writes that touch several rows
(delete with renumbering, reorder) run in an `IMMEDIATE` transaction. `oh3-storage` now depends on `oh3-core` for the
model types it stores and returns (`Studio`, `StudioColor`, `StudioId`, `StudioName`), and re-checks a stored name with
`StudioName::parse` when reading (an invalid one is `StorageError::InvalidStudioName`, an unknown colour key
`InvalidStudioColor`, never a panic). Backups are decided in ADR 0024; export and a second instance writing the same file are
open topics (ideas when they come up). The macOS location is verified only by the user (human-todo).

Studio ids are UUIDv7s the app makes, stored as 16-byte BLOBs, so a deleted studio's id is never handed out again
and held ids (navigation, open sheet or dialog, bookings) can never point at another studio: ADR 0011.
The append-only rule applies from release 1.0 on; before it, the pre-1.0 migrations were folded into one baseline
(ADR 0019).
