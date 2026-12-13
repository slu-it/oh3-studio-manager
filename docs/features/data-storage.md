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
- Tables:
  - `studios` (migration 1): `id` (rowid, the `StudioId`), `name`, `position`.
    - `name`: trimmed, 1 to 100 characters (Unicode characters, not bytes), no control characters; several studios
      may share a name. `StudioName::parse` (oh3-core) turns every control character (tab, newline, NUL, …) into a
      space, then trims and counts, so a pasted "Studio⏎A" becomes "Studio A". A `CHECK` guards the file as well:
      `length(name) BETWEEN 1 AND 100` and no NUL (SQLite's `length()` stops counting at a NUL). Reading parses
      every stored name again: one with surrounding spaces is trimmed, an empty or too long one is an error.
    - `position`: the user's order, 0-based and contiguous (0..n-1). A new studio comes last; deleting one moves
      the ones after it up; a reorder must list every studio exactly once, otherwise nothing changes. No UNIQUE
      index on it, so a reorder can rewrite the positions one by one inside its transaction.
- The app refuses, and does not modify, a file that is no SQLite database or that a newer app version wrote. The
  window then shows a translated error with the path and the reason.

## Code
`crates/oh3-storage`: `default_data_dir()`, `Database::open_in()`, `StorageError`; migrations in `migrations.rs`;
studio methods (`studios`, `add_studio`, `rename_studio`, `delete_studio`, `reorder_studios`) in `studios.rs`.
Model types and the name rule: `crates/oh3-core/src/studio.rs`.
