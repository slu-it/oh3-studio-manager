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
- Schema migrations are an append-only list of SQL batches in `oh3-storage/src/migrations.rs`; `PRAGMA
  user_version` counts the applied ones. Each migration and its version bump run in one transaction. Our own ~20-line
  runner instead of `rusqlite_migration`, to stay free of its rusqlite version lock-step.
- Opening reads `user_version` before writing anything. A file that is no database, or whose version is above the
  known one, is refused and left byte-for-byte untouched (`StorageError::Open` / `SchemaTooNew`).
- Connection settings: WAL journal, `foreign_keys = ON`, 5 s busy timeout.
- The app opens the database on the main thread before the event loop starts; on failure the window shows the
  error instead of crashing.

## Consequences

The first feature with tables adds migration 1 and starts using `Database`'s connection. Backups, export and a
second instance writing the same file are open topics (ideas when they come up). The macOS location is verified only
by the user (human-todo).
