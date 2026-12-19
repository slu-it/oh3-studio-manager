# Architecture

## Crates

| Crate | Kind | Responsibility | May depend on |
|---|---|---|---|
| `oh3-core` | lib | Toolkit-free model and logic: commands in, state out (studios, entry types, entries, customers, bookings, what is upcoming for a customer, the unpaid list, staffing conflicts and people working (ADR 0018), text search and sort keys, calendar time and view, language, settings choices, navigation). No egui, no SQLite; no file, network or database I/O; only the ids' `new()` (`StudioId`, `EntryId`, `EntryTypeId`, `CustomerId`, `BookingId`) read the clock and OS randomness (ADR 0011); "now" and "today" are parameters (ADR 0013). | – |
| `oh3-storage` | lib | Data directory resolution, SQLite connection, schema migrations, the tables (studios, entry types, entries, customers, bookings, planning). Example `seed`: plants scenarios for real-app checks through the public API (`run-app.sh --seed`, docs/testing.md). | `oh3-core` (model types: used since the studios table) |
| `oh3-app` | bin `oh3-studio-manager` | egui views (thin adapters), i18n strings, wiring of core and storage, startup. | `oh3-core`, `oh3-storage` |

Direction: `oh3-app` → (`oh3-core`, `oh3-storage`). Library crates never depend on `oh3-app` or on a GUI crate.
When storage needs model types, `oh3-storage` may depend on `oh3-core`, never the reverse. Unrelated feature crates
do not depend on each other; the app crate wires them. A piece two crates need goes into a small shared crate.

Public surface: `pub` only for what another crate uses; everything else `pub(crate)` or private.

## Dependencies

Every external dependency has a row here (versions live in the workspace `Cargo.toml`).

| Dependency | Used by | Why |
|---|---|---|
| `rstest` | all (dev) | Parameterized tests instead of copied tests. |
| `rusqlite` (bundled, uuid) | `oh3-storage`, `oh3-app` (dev) | SQLite access; bundled SQLite gives every platform the same version (ADR 0003). The `uuid` feature stores a `Uuid` as a 16-byte BLOB (ADR 0011). In app tests: a second connection that breaks the file in ways the app never would. |
| `jiff` (std, tzdb-bundle-always; no default features) | `oh3-core`, `oh3-storage`, `oh3-app` | Dates and instants for the calendar; Europe/Berlin from the tzdb compiled into the binary, so every OS uses the same rules and never reads its own zoneinfo (ADR 0013). `oh3-core` exposes `jiff::Timestamp` and `jiff::civil::Date` in its API and keeps the zone (`berlin()`) to itself; the app names them in the calendar and reads the clock (`Timestamp::now`) in one place, `OH3App::clock`. |
| `uuid` (v7) | `oh3-core`, `oh3-app` (dev) | Entity ids: `StudioId` wraps a UUIDv7 the app makes (ADR 0011). In app tests: fixed ids from small numbers. |
| `dirs` | `oh3-storage` | The OS per-user data directory (`~/Library/Application Support`, `$XDG_DATA_HOME`). |
| `thiserror` | `oh3-storage` | Typed errors in library crates. |
| `tempfile` | `oh3-storage`, `oh3-app` (dev) | Temp dirs in tests; never the user's real data dir. |
| `eframe`, `egui` | `oh3-app` | GUI toolkit and native window/renderer (wgpu) (ADR 0004). eframe's `persistence` feature (brings `serde`, `ron`) stores the settings and the window geometry (ADR 0010). |
| `egui-phosphor` (Regular) | `oh3-app` | Icon font (Phosphor) installed at startup: icon-only buttons with an SF-Symbols-like look (ADR 0009). |
| `rust-i18n` | `oh3-app` | German/English strings from `locales/app.toml` via `t!` (ADR 0005). |
| `sys-locale` | `oh3-app` | The OS language at startup (ADR 0005). |
| `tracing`, `tracing-subscriber` | `oh3-app` | Logging to stderr, filtered by `RUST_LOG`. |
| `egui_kittest` | `oh3-app` (dev) | Headless view tests through the AccessKit tree (ADR 0006). |
| `x11rb` | `oh3-app` (dev) | Window tests close the real window with `WM_DELETE_WINDOW` and read its own pixels via Composite (in the lock file through winit). |
| `toml` | `oh3-app` (dev) | Parses the locale file in the completeness test. |
