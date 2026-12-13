# Data storage

Where the studio's data lives and how the app opens it. Decision and reasons: ADR 0003.

## Behaviour
- On start the app creates its data folder if needed and opens (or creates) `oh3-studio-manager.sqlite3` in it.
  - macOS: `~/Library/Application Support/de.oh3-studios.manager/`
  - Linux: `$XDG_DATA_HOME/oh3-studio-manager/` (default `~/.local/share/oh3-studio-manager/`)
  - `OH3_DATA_DIR` replaces the folder (development; `./local-dev.sh` uses `tmp/dev-data`).
- The same folder holds `settings.ron`, the language and theme choices and the window geometry
  ([configuration](configuration.md)).
- The schema is migrated to the version the app knows (currently 1).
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
- The app refuses, and does not modify, a file that is no SQLite database or that a newer app version wrote. The
  window then shows a translated error with the path and the reason.

## Code
`crates/oh3-storage`: `default_data_dir()`, `Database::open_in()`, `StorageError`; migrations in `migrations.rs`;
studio methods (`studios`, `add_studio`, `update_studio` (name and colour together), `delete_studio`,
`reorder_studios`) in `studios.rs`.
Model types and the name rule: `crates/oh3-core/src/studio.rs`.
