# 0022. Crate split of the app: oh3-ui → oh3-calendar → oh3-sheets → oh3-app

- **Status:** Accepted
- **Date:** 2026-12-19

## Context

`oh3-app` was one binary crate with 17.5k production and 45.7k test lines (about 1750 tests). Every edit and every
mutant rebuilt and retested all of it: `verify.sh --changed` after a one-line edit in a widget, the calendar or a
dialog took about 21 s each (build 5.4 s, tests 15 s, all 3278 oh3-app tests), and a mutant caught only by a late
oh3-app test cost about 15 s. `mutation-check.sh` already runs pass 1 on the mutated crate only and pass 2 on its
dependents; that pays off only once the app is several crates.

An explorer map (2026-12-19) found that production code already fits a layering: the only upward edges went through
two misplaced modules, `app/directory.rs` (`Directory`) and `calendar/format.rs`. The knots were in test code: hooks
under `#[cfg(test)]` used across layers (`Store::fake`, `Directory::of`, `StatusSet::of`, `MemoryStorage`, …) and a
`test_support.rs` that served both the widgets' tests and the whole-app tests.

A spike (2026-12-19, rust-i18n 4.2.4, egui 0.38, resolver 3) measured:
- `t!` expands to `crate::_rust_i18n_t!`, so a wrapper macro in a lower crate cannot serve the crates above: every
  crate that uses `t!` needs its own `i18n!` at its root. Each costs about 44 KB of binary and 0.1 s of build.
- rust-i18n's build script watches only its own crate directory. A crate whose `i18n!` reads a folder outside it was
  "Fresh" after an edit of the locale file, unless its own `build.rs` prints `cargo:rerun-if-changed` for that folder.
- `set_locale` is process-global, so one rust-i18n version serves the whole graph.
- A cargo feature enabled only in `[dev-dependencies]` is absent from `cargo build --release -p oh3-app` and from
  `cargo tree -p oh3-app -e features,normal` (plain `-e features` lists the dev edges too). It is present in unit
  tests, in the binary built for the window tests (`CARGO_BIN_EXE_…`; harmless there) and in any build with
  `--all-targets`.

## Decision

- **Four crates**, one-way: `oh3-ui` → `oh3-calendar` → `oh3-sheets` → `oh3-app`, each depending only on the ones
  left of it (plus `oh3-core`, `oh3-storage`).
  - `oh3-ui` (lib): style, theme, studio and staffing colours, entry type patterns, booking status and text, contact
    lines, names, settings, the storage worker (`store`), `directory::Directory`, date and time formatting
    (`format`), customer rows, the widgets, and the kit half of the test helpers (`oh3_ui::test_support`).
  - `oh3-calendar` (lib): the calendar: toolbar, day, week and month views, blocks, dragging, filter, staffing marks,
    and its own sizes (`style.rs`: the constants only the calendar uses; one the app or another crate also uses, such
    as `DAY_EDGE`, `CALENDAR_DOT` or `SIDEBAR_WIDTH`, stays in `oh3_ui::style`).
  - `oh3-sheets` (lib): the sheets (the former `dialogs` module of `oh3-app`): `Dialogs`, the state of which modals are
    open and which saves they wait for, `Known`, what the app last confirmed, and the studio, entry type, entry, booking
    and customer sheets with the delete confirmation. They use the kit and `oh3_calendar::{block, staffed_of}`.
  - `oh3-app` (bin `oh3-studio-manager`): app, pages, sidebar, unpaid panel, startup, the app icon, and every test
    that starts the whole app. The package and binary names stay, so CI, packaging and the window tests are unchanged.
  - The split went one crate per package: oh3-ui, then oh3-calendar, then oh3-sheets.
- **Visibility.** An item another crate uses is `pub`, and so is every module on its path (`pub mod` in `lib.rs`);
  everything else stays `pub(crate)` or private, fields too unless a caller or a test of another crate needs them.
  No re-export shims that keep an old path alive: the crates above name the item's real path
  (`oh3_ui::widgets::table::Table`). A crate may offer its API at its root through `pub use` (`oh3_core`,
  `oh3_storage`, `oh3_calendar::State`). The workspace lints `unreachable_pub` and `missing_debug_implementations`
  stay on without allows. A production doc comment links only to public items (`cargo doc` with `-D warnings` fails on
  a private link); a private one is named in plain code.
- **The `test-support` feature.** Each lower crate has `[features] test-support = […]`. Under
  `#[cfg(any(test, feature = "test-support"))]` it makes the test hooks `pub` and builds its `test_support` module;
  the optional dependencies only those need are switched on by it (`oh3-ui`: `dep:egui_kittest`, `dep:uuid`). A
  crate above enables it only in its `[dev-dependencies]`, next to the plain entry in `[dependencies]`:

  ```toml
  [dependencies]
  oh3-ui.workspace = true

  [dev-dependencies]
  oh3-ui = { workspace = true, features = ["test-support"] }
  ```

  A crate whose own `test-support` code uses a lower crate's hooks chains the feature, so that
  `cargo check -p <crate> --features test-support` builds on its own, and still enables the lower crate's feature in
  its `[dev-dependencies]` for its own tests (here `oh3-calendar` on `oh3-ui`):

  ```toml
  [features]
  test-support = ["oh3-ui/test-support", "dep:egui_kittest", "dep:uuid"]

  [dependencies]
  oh3-ui.workspace = true
  egui_kittest = { workspace = true, optional = true }

  [dev-dependencies]
  oh3-ui = { workspace = true, features = ["test-support"] }
  egui_kittest.workspace = true
  ```

  A crate whose hooks use only its own code, such as `oh3-sheets`, has `test-support = []` and chains nothing.

  Releases are never built with `--all-targets`, which would turn it on. Check:
  `cargo tree -p oh3-app -e features,normal | grep test-support` finds nothing. `full-build.sh` runs it as the step
  "release features".
  - clippy counts only `#[cfg(test)]` as test code (`clippy.toml` allows `unwrap`/`expect` there), not
    `cfg(any(test, …))`. cargo-mutants does not skip `cfg(any(test, …))` either, so a new hook needs an entry in
    `.cargo/mutants.toml` (`exclude_re`, or `exclude_globs` for a `test_support.rs`). So a `test_support` module starts
    with
    `#![allow(clippy::unwrap_used, clippy::expect_used, clippy::missing_panics_doc)]` and its reason, and a hook that
    unwraps (`FakeWorker::emit`) carries the same allow on the item.
  - A helper that needs the app (`OH3App`) stays in `oh3-app`'s own `test_support`; it imports the kit's helpers from
    `oh3_ui::test_support`.
- **Where a test lives.** A test that starts the whole app (`OH3App`) lives in `oh3-app`, even when it is about the
  calendar (`crates/oh3-app/src/calendar_tests/`); a test of the calendar alone, on its `Fixture`, lives in
  `oh3-calendar`. A file that mixes both is split test by test and the halves keep their names. The helpers both halves
  use (`Fixture`, entries, `point`, `y_of`, `range`, `update_of`, …) are in `oh3_calendar::test_support`; a trait the
  app implements for itself (`HasCalendar for OH3App`) is implemented in `oh3-app`. A test hook is a getter under
  `cfg(any(test, feature = "test-support"))`; a field's visibility cannot depend on a feature, so a test of another
  crate reads a private field through an accessor the production code has anyway (`State::date`).
- **i18n.** One locale file for all crates, `locales/app.toml` at the workspace root (ADR 0005). Every crate that uses
  `t!` has, at its crate root, `rust_i18n::i18n!("../../locales", fallback = "de");` and a `build.rs` with
  `println!("cargo:rerun-if-changed=../../locales");`. The test
  `locale_rebuild_tests::every_crate_with_i18n_at_its_root_has_a_build_rs_watching_the_locales` (oh3-app) fails for a
  crate with `i18n!` in its `lib.rs`/`main.rs` and no such line. The completeness test of the locale file stays once,
  in oh3-app.
- **New crate's `Cargo.toml`:** `[package]` with every field `.workspace = true` (like `crates/oh3-ui/Cargo.toml`),
  `[features] test-support`, `[dependencies]` with `.workspace = true`, `[dev-dependencies]` (`egui_kittest`,
  `rstest`, …, and the lower crates with `test-support`), `[lints] workspace = true`. Its row goes into
  `docs/architecture.md` and its path into the workspace's `[workspace.dependencies]`.
- **Proof of a move.** A package that only moves code gets no mutation run. Instead
  `test-inventory.sh --compare <before>` shows the same multiset of test leaves (names and rstest cases) and the same
  count before and after, next to `verify.sh` for the whole workspace and `verify.sh --ui`. Moves use `git mv`, so
  blame follows.

## Consequences

- An edit in a calendar, sheet or page file no longer rebuilds or retests the kit; a mutant in the kit runs the kit's
  tests first. Measured after the round with the spike's commands (same edits, same 15 mutants, `-j 1`):
  - `verify.sh --changed` after a one-line edit: in `oh3-sheets` 15.5 s instead of about 21 s (1733 tests run), in
    `oh3-calendar` 19 s (2524 tests), in `oh3-ui` unchanged at 21-22.5 s: the kit's dependents are every UI crate,
    so its 3279 tests all run.
  - Per mutant (pass 1, mutants 2-5 of each file): the build fell from 2.9-3.3 s to 1.0-1.2 s in all three crates;
    the tests fell from 7.8 s to 0.7 s for a widget (two mutants only a late oh3-app test caught are now caught by
    oh3-ui's own tests in 0.9 s), from 1.5 to 1.2 s for the calendar and from 1.6 to 0.9 s for the sheets. The
    outcomes were the same (14 caught, 1 unviable).
- The kit's public surface is wide (about 120 paths used by the crates above, plus the test hooks), because the
  crates above use the widgets' fields directly.
- `Directory`'s setters (`set_customers`, `set_bookings`, `set_booking`, `set_status`, `set_paid`) and the
  `replace_*` hooks are `pub` now, so the compiler no longer ensures that only `app/store_events` and
  `app/booking_changes` write the directory. Kept for the move; narrowing it is a follow-up.
- Some constants of `oh3_ui::style` serve one higher crate only. They live in that crate's own `style.rs`:
  oh3-calendar's (with `selection_fill` and `off_hours_fill`) and oh3-app's (`UNPAID_*`, `CARD_PADDING`,
  `SUB_ROW_HEIGHT`, `CONTENT_MARGIN`, `MIN_DAY_VIEW`). `SIDEBAR_WIDTH` stays in `oh3_ui::style`: the calendar's tests
  use it too. The widgets with one user crate stay in `oh3-ui` all the same: the widget kit stays together.
- `oh3-ui`'s hooks under `test-support`: `Store::fake`, `FakeWorker`, `Directory::{of, of_customers,
  replace_customers, replace_bookings}`, `StatusSet::of`, `RowCache::computed` (customers page tests), and
  `MemoryStorage`, moved from `settings::tests` into `oh3_ui::test_support`.
- `oh3-calendar`'s hooks under `test-support`: `State::{mode, span, weeks, offset, hour_height}`, and `test_support`
  (`Fixture`, entries, painted-shape queries, `point`/`dragging`/`button` drag helpers).
- `oh3-sheets`'s hooks under `test-support`: `Dialogs::{open_waiting_customer, customer_sheet_failure}`. Its tests
  start no `OH3App`: they use their own `Dialogs` fixture (`tests.rs`), so its test helpers stay crate-internal. The
  feature is `test-support = []`: the hooks use only the crate's own code. `oh3-app`'s tests reach the `Dialogs`
  through `OH3App::dialogs_mut()`.
- A test of a lower crate never uses a higher one; a test that needs the whole app lives in `oh3-app`.
