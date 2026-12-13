# 0003. Storage: one SQLite file in the OS data directory, own migration runner

- **Status:** Accepted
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
  (SQLite ignores it there), and `foreign_keys` is ON while migrations run. So a table-rebuild migration must never
  `DROP` a table that other tables reference with `ON DELETE CASCADE`: the drop deletes every row first and silently
  deletes the child rows with them. Such a migration needs its own design (and an ADR amendment). Our own ~20-line
  runner instead of `rusqlite_migration`, to stay free of its rusqlite version lock-step.
- Opening reads `user_version` before writing anything. A file that is no database, or whose version is above the
  known one, is refused before anything is written to it (`StorageError::Open` / `SchemaTooNew`). Closing the connection may
  fold a `-wal` file a newer version left behind into the main file; the contents stay the same.
- Connection settings: 5 s busy timeout (set before the first read; rusqlite's default is the same, measured, so
  no test can tell the two apart),
  WAL journal, `foreign_keys = ON`.
- The app opens the database on the main thread before the event loop starts; on failure the window shows the
  error instead of crashing. After opening, the `Database` moves to the storage worker thread, the only place that
  uses it (ADR 0008).

## Consequences

Migration 1 creates the `studios` table (studio management), migration 2 adds its `color` column (ADR 0012); its methods
live in `oh3-storage/src/studios.rs` as an `impl Database` block, one module per table. Writes that touch several rows
(delete with renumbering, reorder) run in an `IMMEDIATE` transaction. `oh3-storage` now depends on `oh3-core` for the
model types it stores and returns (`Studio`, `StudioColor`, `StudioId`, `StudioName`), and re-checks a stored name with
`StudioName::parse` when reading (an invalid one is `StorageError::InvalidStudioName`, an unknown colour key
`InvalidStudioColor`, never a panic). Backups, export and a second instance writing the same file are open topics (ideas
when they come up). The macOS location is verified only by the user (human-todo).

Studio ids are UUIDv7s the app makes, stored as 16-byte BLOBs, so a deleted studio's id is never handed out again
and held ids (navigation, open sheet or dialog, future bookings) can never point at another studio: ADR 0011.
The append-only rule applies from the first release on; migration 1 was amended before it (nothing had shipped).
