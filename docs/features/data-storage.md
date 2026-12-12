# Data storage

Where the studio's data lives and how the app opens it. Decision and reasons: ADR 0003.

## Behaviour
- On start the app creates its data folder if needed and opens (or creates) `oh3-studio-manager.sqlite3` in it.
  - macOS: `~/Library/Application Support/de.oh3-studios.manager/`
  - Linux: `$XDG_DATA_HOME/oh3-studio-manager/` (default `~/.local/share/oh3-studio-manager/`)
  - `OH3_DATA_DIR` replaces the folder (development; `./local-dev.sh` uses `tmp/dev-data`).
- The schema is migrated to the version the app knows. There are no tables yet.
- The app refuses, and does not modify, a file that is no SQLite database or that a newer app version wrote. The
  window then shows a translated error with the path and the reason.

## Code
`crates/oh3-storage`: `default_data_dir()`, `Database::open_in()`, `StorageError`; migrations in `migrations.rs`.
