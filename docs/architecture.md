# Architecture

## Crates

| Crate | Kind | Responsibility | May depend on |
|---|---|---|---|
| `oh3-core` | lib | Toolkit-free model and logic: commands in, state out (studios, entry types, entries, customers, bookings, what is upcoming for a customer, the unpaid and editing lists, staffing conflicts, people working and the planning role of entry types (ADR 0018, 0023), rest days (ADR 0028), the public availability rule and the entries of its `.ics` files (ADR 0026), text search and sort keys, calendar time and view, language, settings choices, navigation). No egui, no SQLite; no file, network or database I/O; only the ids' `new()` (`StudioId`, `EntryId`, `EntryTypeId`, `CustomerId`, `BookingId`) read the clock and OS randomness (ADR 0011); "now" and "today" are parameters (ADR 0013). | – |
| `oh3-storage` | lib | Data directory resolution, SQLite connection, schema migrations, the tables (studios, entry types, entries, customers, bookings, planning). Example `seed`: plants scenarios for real-app checks through the public API (`run-app.sh --seed`, docs/testing.md). | `oh3-core` (model types: used since the studios table) |
| `oh3-website` | lib | The public availability calendars (ADR 0026): per studio and combined (`studios.*`) the JSON of the studios' items per day with their names and colours, the HTML page (the template with the calendar's three scripts (labels, layout, calendar) and CSS inlined, sources in `assets/`) and the iCalendar files `.ics` to subscribe to (`ics.rs`, one event per entry, with its type), each with the rest days (ADR 0028), and writing them into a folder (only changed files, by temp file and rename; stale files removed); `is_generated` tells the names it writes, for the upload. No thread, no clock, no network; the thread that calls it lives in `oh3-ui`. The page's pure functions are tested with node (`js-tests/`, run by one Rust test). | `oh3-core` |
| `oh3-upload` | lib | The website upload by SFTP (ADR 0027): the target, the password (masked), the host key and its check, the errors, the synchronous `Remote` trait a transport implements, the plan of what goes up and what is removed, the mirror run over any `Remote` (`run`), the connection test's write check (`test_folder`), and the SFTP transport over russh (`upload`, `test_connection`; each call runs its own current-thread tokio runtime and blocks), and the password store (`secret::SecretStore`: keychain, or the `0600` fallback file; every call may block). No thread of its own, no clock (the deadline and `now` are parameters), no UI; the website thread that calls it lives in `oh3-ui`. Feature `test-support`: the in-memory `fake::FakeRemote` for the thread's tests above. | `oh3-website` (`is_generated`) |
| `oh3-ui` | lib | The UI kit the views share (ADR 0022): style and theme, studio and staffing colours, entry type patterns, booking status and text, contact lines, names, the settings (eframe storage), the storage worker and its channels (`store`), the backup thread `oh3-backup` with its timer and the restore (`backup`, ADR 0024), the website thread `oh3-website` that times, makes and writes the public calendars (`website`, ADR 0026) and uploads them with retries, stops and the exit's budget (ADR 0027), the upload settings (`settings::UploadSettings`), `Directory` (customers and bookings by id), date and time formatting (`format`), customer rows, the widgets. Feature `test-support`: the test hooks and `test_support` (fixtures, painted-shape queries, interactions) for the crates above. | `oh3-core`, `oh3-storage`, `oh3-website`, `oh3-upload` |
| `oh3-calendar` | lib | The calendar (ADR 0022): toolbar, day, week and month views, entry blocks, dragging and resizing, the filter, staffing marks, the grey and label of rest days (ADR 0028); reports what the user asked for (`CalendarAction`). Feature `test-support`: the test hooks of `State` and `test_support` (`Fixture`, entries, drag and touch helpers) for the whole-app tests of `oh3-app`. | `oh3-core`, `oh3-ui` |
| `oh3-sheets` | lib | The sheets (ADR 0022): the modals that add or edit a studio, an entry type, an entry, a booking or a customer, and the confirmation of a delete; `Dialogs` (which are open, the saves they wait for) and `Known` (what the app last confirmed). Feature `test-support`: the test hooks of `Dialogs` (`open_waiting_customer`, `customer_sheet_failure`) for the whole-app tests of `oh3-app`. | `oh3-core`, `oh3-storage`, `oh3-ui`, `oh3-calendar` |
| `oh3-app` | bin `oh3-studio-manager` | egui views (thin adapters): app, pages, sidebar, to-do panel; wiring of core, storage and the kit, startup; the locale file's completeness test. | `oh3-core`, `oh3-storage`, `oh3-ui`, `oh3-calendar`, `oh3-sheets`, `oh3-website` (the folder name, `file_stem` and `COMBINED_STEM` for the Website tab's file names; `Written` in tests), `oh3-upload` (the password, its store and where it is, the upload error in the status) |

Direction: `oh3-app` → `oh3-sheets` → `oh3-calendar` → `oh3-ui` → (`oh3-upload` → `oh3-website` → `oh3-core`,
`oh3-storage`) (ADR 0022, 0026, 0027).
Model and storage crates never depend on a UI crate or on egui; a UI crate never depends on one above it, also not in
its tests. When storage needs model types, `oh3-storage` may depend on `oh3-core`, never the reverse. Unrelated feature
crates do not depend on each other; the app crate wires them. A piece two crates need goes into a small shared crate.

Public surface: `pub` only for what another crate uses, with every module on its path `pub mod`; everything else
`pub(crate)` or private; no re-export shims that keep an old path alive (a crate may offer its API at its root through
`pub use`). Test hooks are `pub` only under `cfg(any(test, feature = "test-support"))`, and a crate above turns
`test-support` on only in its `[dev-dependencies]` (ADR 0022).

Strings: one `locales/app.toml` at the workspace root; every crate that uses `t!` has `i18n!` at its root and a
`build.rs` that watches `../../locales` (ADR 0005, ADR 0022).

Node (not a crate dependency) runs the page's JavaScript tests: `crates/oh3-website/tests/js.rs` starts `node --test` over `js-tests/*.test.mjs`; node must be on the machine and on CI (ADR 0026).

## Dependencies

Every external dependency has a row here (versions live in the workspace `Cargo.toml`).

| Dependency | Used by | Why |
|---|---|---|
| `rstest` | all (dev), `oh3-website` (dev) | Parameterized tests instead of copied tests. |
| `rusqlite` (bundled, uuid) | `oh3-storage`, `oh3-ui` (dev), `oh3-app` (dev) | SQLite access; bundled SQLite gives every platform the same version (ADR 0003). The `uuid` feature stores a `Uuid` as a 16-byte BLOB (ADR 0011). In `oh3-ui` and app tests: a second connection that breaks the file in ways the app never would. |
| `jiff` (std, tzdb-bundle-always; no default features) | `oh3-core`, `oh3-website`, `oh3-storage`, `oh3-ui`, `oh3-calendar`, `oh3-sheets`, `oh3-app` | Dates and instants for the calendar; Europe/Berlin from the tzdb compiled into the binary, so every OS uses the same rules and never reads its own zoneinfo (ADR 0013). `oh3-core` exposes `jiff::Timestamp` and `jiff::civil::Date` in its API, and the zone (`berlin()`) for the backup thread's clock; the app names them in the calendar and reads the clock (`Timestamp::now`) in one place, `OH3App::clock`. The backup thread and the website thread read their own clock (`oh3_ui::backup::berlin_now`, injected; ADR 0024, 0026), which `oh3-app` also uses for the pre-update backup. |
| `uuid` (v7) | `oh3-core`, `oh3-website` (the file names `studio-<uuid>`), `oh3-ui` and `oh3-calendar` (optional: `test-support`; dev), `oh3-sheets` (dev), `oh3-app` (dev) | Entity ids: `StudioId` wraps a UUIDv7 the app makes (ADR 0011). In tests and `oh3_ui::test_support`: fixed ids from small numbers. |
| `dirs` | `oh3-storage` | The OS per-user data directory (`~/Library/Application Support`, `$XDG_DATA_HOME`). |
| `thiserror` | `oh3-storage`, `oh3-website`, `oh3-upload` | Typed errors in library crates. |
| `tempfile` | `oh3-website` (dev), `oh3-upload` (dev), `oh3-storage`, `oh3-ui` (dev), `oh3-app` (dev) | Temp dirs in tests; never the user's real data dir. |
| `eframe`, `egui` | `oh3-ui`, `oh3-app`; `oh3-calendar` and `oh3-sheets` (`egui` only) | GUI toolkit and native window/renderer (wgpu) (ADR 0004). eframe's `persistence` feature (brings `serde`, `ron`; turned on by `oh3-app`) stores the settings and the window geometry (ADR 0010); `oh3-ui` needs only the `eframe::Storage` trait, which has no feature gate. |
| `egui-phosphor` (Regular) | `oh3-ui`, `oh3-calendar`, `oh3-sheets`, `oh3-app` | Icon font (Phosphor) installed at startup: icon-only buttons with an SF-Symbols-like look (ADR 0009). |
| `rfd` (0.18, `default-features = false`, `xdg-portal`) | `oh3-app` | The folder picker of the Backup tab and the file dialog of the restore, on a thread of its own (ADR 0024): `NSOpenPanel` on macOS, the XDG portal or `zenity` on Linux; with neither, `None`. |
| `rust-i18n` | `oh3-ui`, `oh3-calendar`, `oh3-sheets`, `oh3-app` | German/English strings from `locales/app.toml` via `t!` (ADR 0005); one `i18n!` per crate that uses `t!` (ADR 0022). |
| `sys-locale` | `oh3-app` | The OS language at startup (ADR 0005). |
| `tracing`, `tracing-subscriber` | `oh3-storage` and `oh3-ui` (`tracing`), `oh3-app` | Logging to stderr, filtered by `RUST_LOG`; the subscriber is set up in `oh3-app`. In `oh3-storage`: only a failed folder sync after a backup's or restore's rename (ADR 0024). |
| `egui_kittest` | `oh3-ui` and `oh3-calendar` (optional: `test-support`; dev), `oh3-sheets` (dev), `oh3-app` (dev) | Headless view tests through the AccessKit tree (ADR 0006); `oh3_ui::test_support` and `oh3_calendar::test_support` query harnesses with it. |
| `x11rb` | `oh3-app` (dev) | Window tests close the real window with `WM_DELETE_WINDOW` and read its own pixels via Composite (in the lock file through winit). |
| `toml` | `oh3-app` (dev) | Parses the locale file in the completeness test. |
| `russh` (0.66, `default-features = false`: `ring`, `key-rsa`, `key-ecdsa`, `kex-ecdh`, `cipher-aes-ctr`, `cipher-aes-gcm`) | `oh3-upload` | The SSH client of the website upload (ADR 0027), pure Rust with `ring` as its crypto backend: no `aws-lc-rs`, no C beyond `ring`'s own build. RSA and ECDSA host keys, since hosts with only those exist. Its `keys` module re-exports `ssh-key`, which parses the trusted host key and computes its fingerprint. Its advisories are checked at each dependency update. |
| `russh-sftp` (4, no default features) | `oh3-upload` | The SFTP client over a russh channel, with `posix-rename@openssh.com` (ADR 0027). In the tests: its server side, for the in-process test server. |
| `keyring-core` (1) | `oh3-upload` | The upload password's keychain interface and its mock store (ADR 0027): `keyring` 4 cannot be trimmed to the platform stores or mocked (the spike), `keyring-core` can. The default store is set once by `SecretStore::new`. |
| `apple-native-keyring-store` (1, feature `keychain`) | `oh3-upload` (macOS only) | The login Keychain store behind keyring-core: the production platform, where the password is kept as the item "de.oh3-studios.manager" (ADR 0027). |
| `zbus-secret-service-keyring-store` (1, feature `crypto-rust`) | `oh3-upload` (Unix but not macOS) | The Secret Service store (GNOME Keyring, KWallet) behind keyring-core, a pure-Rust D-Bus client: no libdbus (ADR 0027). Without a session bus or a Secret Service its `new` fails and the password goes to the fallback file. |
| `tokio` (`rt`, `net`, `time`; no default features) | `oh3-upload` | The runtime russh needs: a current-thread runtime per upload or connection test, dropped at its end; nothing async leaves the crate (ADR 0027). |
| `bytes` | `oh3-upload` (dev) | Decodes the `posix-rename@openssh.com` request in the in-process SFTP test server. |
