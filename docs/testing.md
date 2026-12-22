# Testing

## Test kinds

| Kind | Where | Runs | Needs |
|---|---|---|---|
| Unit | `#[cfg(test)] mod tests` next to the code | `verify.sh` | nothing |
| Headless UI | `crates/oh3-ui`, `crates/oh3-calendar`, `crates/oh3-sheets` and `crates/oh3-app` unit tests with `egui_kittest` (shared helpers: `oh3_ui::test_support`, `oh3_calendar::test_support`, and `oh3-app`'s `test_support` for the whole app) | `verify.sh` | nothing (AccessKit tree, no rendering) |
| JavaScript | `crates/oh3-website/js-tests/*.test.mjs` (the page's pure functions and its DOM part on a fake document, loading `assets/calendar.js` with `node:vm`) | `verify.sh`: one Rust test (`crates/oh3-website/tests/js.rs`) runs `node --test` with a deadline | node (24 in the sandbox; on the CI runners) |
| Window | `crates/oh3-app/tests/window_*.rs`, `#[ignore]`d | `verify.sh --ui`, `full-build.sh` | Xvfb display (`setup-display.sh`) |

## Running a subset

`.claude/scripts/verify.sh` formats, runs clippy and runs the chosen tests with cargo-nextest, then prints a digest.
Arguments: a crate name (`oh3-storage`), a nextest filter expression (`-E 'test(/locale/)'`), or `--changed` for the
crates changed against `master` and their dependents; a change to a root file (`Cargo.toml`, `Cargo.lock`,
`rust-toolchain.toml`, `clippy.toml`, `.config/`, `.cargo/`) or to `locales/` selects every package. With crates
selected (and no `-E`, `--ui` or `--no-lint`), it finishes with `cargo doc` for them, rustdoc warnings denied (`doc: OK`, else `verify: FAILED (doc)`). A compile error
in a test ends `verify: FAILED (clippy)`, or `verify: FAILED (compile)` with `--no-lint`, where clippy does not
compile first.

## Workflow script tests

The scripts in `.claude/scripts` have bash tests in `.claude/scripts/tests/test-*.sh`; `tests/run.sh` runs them all
and ends `script-tests: OK` (`full-build.sh` runs it too). `tests/lib.sh` gives each test a fixture git repository
holding a copy of the scripts (`make_fixture_repo`), fake tools first on `PATH` (`fake_bin`, e.g. a `cargo` that
prints canned nextest lines and records its arguments), a temp `CARGO_TARGET_DIR`, and the `expect_*` helpers.
Red first as for Rust tests: the case fails on its assertion before the script change. Canned output uses lines
copied from real logs.
`test-merge-package.sh` builds a fixture repository with a real `git worktree` and fakes for `cargo`, `shellcheck`
and the worktree's `verify.sh`/`tests/run.sh`; `test-cleanup-agent.sh` starts real stand-in processes (executables
named `cargo`, `Xvfb`, … that block on a fifo, on displays 193-195 so no real agent's display is touched) and stops
them in `on_exit`; `test-new-brief.sh` checks the written brief and the printed prompt header. A guard (a refusal, an
abort) is shown red by breaking the line that decides it, not only by a missing script. Never run script tests inside a
`git rebase -x`: git exports `GIT_DIR` there. Every script that runs git unsets the git location variables itself
(`lib/common.sh`, `check-docs-index.sh`); `test-git-env.sh` runs each with `GIT_DIR` pointing to another repository.
`test-modes.sh` checks that the scripts and the script tests are 100755 in the index. `merge-package.sh` keeps every
step's output in its log, checks the formatting of the branch (`verify.sh --changed --no-fmt`) and never applies it.

`test-inventory.sh` is for packages that only move code: `--out <file>` writes the sorted list of every test's leaf
name (binary id and module path dropped, `#[ignore]`d window tests included, `count=<n>` last), and `--compare <file>`
after the move ends `test-inventory: OK (<n> tests)` when the set is the same, else lists each `missing:`/`added:`
leaf, each duplicate leaf (`duplicate leaf: <name> ×<k>`) and a `duplicate leaves: <n>` line. A test that moved to
another module keeps its leaf, so a move-only package proves its test set unchanged. Blind spot: losing a test while
adding another with the same leaf as one that exists several times (two `works` in different modules) is no
difference; the reviewer of a move package checks the duplicate leaves by hand. Without `--from` the script first
touches the source file of every cargo target (`touch_targets` in `lib/common.sh`: the `src_path` of each target in
`cargo metadata --no-deps`; a failing metadata is exit 1), as `merge-package.sh` does before its verify: the target
dir is shared between worktrees.

## Red first

A new test is shown red with `.claude/scripts/prove-red.sh --red <file> [<crate>…] -E '<filter>'`: it runs the
filter through `verify.sh --no-lint` and appends one line per test that fails on its assertion (compile errors,
`todo!()` panics, an empty filter and tests that stay green are not red), in the form
`<test path>\t<before-code | broken <path>:<line>>\t<panic message>\t<binary id>` (the binary id as nextest prints
it: `oh3-core`, `oh3-ui`, `oh3-app::bin/oh3-studio-manager`, `oh3-app::window_smoke`). For a test written after its
code, `--break <path>:<line> [--with '<text>']` breaks the line it covers for the run and restores the file. For Rust
tests the red log is written only by this script (a package with only bash script tests keeps a hand-written red log,
which the main session checks with `comm` against the case names its tests print);
`.claude/scripts/check-red.sh <base> --red <file>` lists every new test (and rstest case) of the diff without a line
in it and ends `check-red: OK (…)` when none is missing. A line counts only for the test of its full path (the module
path from the file, `#[path]` and inline modules, then the function) and only with the binary id of a binary that
test runs in; a line without a binary id counts for nothing. An rstest needs one red line per `#[case]` (its runs
under `#[values]` count once per case); a case added to an old rstest needs the line of its position (`case_<n>`); a
`#[values]`-only rstest one line per function.
A test under `#[cfg(target_os = …)]` for another OS cannot run here: `check-red.sh` lists it as `not runnable here:`
for the report instead of asking for a line.
`check-red.sh` checks its own checkout and says so on its first line, `checkout=<root>`: run the copy in the worktree
that holds the tests. When the diff has no new tests, each red line's function (the last path segment, or the
function before `case_<n>` or a `#[values]` run) must be a `fn` in a changed `.rs` file of that checkout (committed,
uncommitted or untracked), as for a fix that extends an old test; a line whose function no changed file has fails
the check as a red log of another checkout. An old test strengthened only through a helper or a table in another
file fails it too (its own file is unchanged): touch the test, or tell the main session. A package with Rust and bash
tests and no new Rust test keeps its bash lines in a separate red file, not in the one given to `check-red.sh`; a
package with only bash tests skips `check-red.sh`. A red line matching no new test is listed as
`unmatched red: <test path>` for information (a test renamed after its red proof, or an old test extended).

## Mutation runs

`mutation-check.sh` (header: usage and measurements) first runs every test of the workspace in the checkout, the pre-
check; a failing test ends the run before any mutant is built (cargo-mutants' own baseline runs only the mutated
package's tests and would call such a tree fully caught). Pass 1 tests each mutant with its own crate's tests; pass 2
reruns all of pass 1's survivors (oh3-app's too) with every test of the workspace as soon as one sits in
a crate other crates depend on (every crate with dependents: oh3-core, oh3-storage, oh3-ui, oh3-calendar and
oh3-sheets). After fixing survivors, `--rerun <the failed run's dir>` tests only what that run missed, what moved and
what is new.

`.cargo/mutants.toml` keeps test helpers out of the mutants: cargo-mutants skips a plain `#[cfg(test)]` item but not
one under `#[cfg(any(test, feature = "test-support"))]` (ADR 0022), so the `test_support.rs` files are excluded by
`exclude_globs` and the hooks inside production files (`Store::fake`, `Directory::of`, `State::mode`, ...) by
`exclude_re`. A new hook gets its entry there; `cargo mutants --list | grep <name>` shows it is gone.

## Generated docs

`docs/diagrams/database-schema.md` and the diagram it links to, `docs/diagrams/database-schema.mmd`, are generated
from a fresh database (ADR 0019). The test `the_schema_diagram_in_docs_is_up_to_date` (oh3-storage) fails when either
is out of date. After a schema change, run
`OH3_UPDATE_DIAGRAMS=1 .claude/scripts/verify.sh oh3-storage -E 'test(schema_diagram)'` and commit both files with
the migration.

## Choosing the test level

Logic lives in `oh3-core` or in plain functions/structs, tested as unit tests. A view gets a kittest test per
view→logic connection that fails when that call is removed. Window tests only for what needs a real window
(startup wiring, the event loop, the real renderer).

## Window tests and the real app

- `verify.sh --ui` starts Xvfb display :90 (`setup-display.sh`, which installs Xvfb, openbox, xdotool, ImageMagick,
  Mesa) and runs `crates/*/tests/window_*.rs` one at a time.

## Fakes

Side effects (file dialogs, clipboard, processes, network, timers) go behind traits with a real and a fake
implementation. A fake behaves like the real thing on every case a test relies on; a `//` comment names how that was
checked against the real thing.

## Portability

Tests pass in the Linux aarch64 sandbox but run in CI on Linux x86_64 and macOS arm64. Known differences:
- macOS temp dirs are symlinks (`/var` → `/private/var`): canonicalize before comparing paths.
- macOS file systems are case-insensitive by default.
- macOS file systems (APFS, HFS+) refuse file names that are not UTF-8 (`EILSEQ`): a test that writes one is
  `#[cfg(all(unix, not(target_os = "macos")))]` and imports what only it uses inside its body (else macOS clippy
  fails on unused imports); building such a path without touching the disk works everywhere.
- A write to a TCP socket whose peer has closed draws a reset. On Linux the bytes that arrived before it can still be
  read; on macOS the reader got `Connection reset by peer` (seen in CI; that macOS drops the unread bytes is inferred,
  not measured). A client that promises a clean end waits for the peer's last message before it closes. A test server
  that may answer a client which has left reads ahead (`read_ahead` in `crates/oh3-upload/tests/common/mod.rs`).
- CI runners are slower and have fewer cores: no wall-clock limits in tests.
- Window tests are Linux-only (`#![cfg(target_os = "linux")]`): they need Xvfb and xdotool.

## Running the real app

See `.claude/scripts/run-app.sh` (header): throwaway `HOME`/XDG dirs, own Xvfb display, screenshots with
`import -window root`.

`run-app.sh --seed <scenario>` plants data before the app starts: it runs the example
`crates/oh3-storage/examples/seed/` (`main.rs` and a file per scenario), which uses only the public storage API and
values built through the core's checks. Every entry is placed relative to today's Berlin date, or `--today YYYY-MM-DD`
when run by hand, and a data folder that already has a studio is refused. The scenarios:

- `everyday`: 4 studios, 5 customers, 7 bookings (two studios in one, Anna, Jonas and Tobias with two each, two
  unpaid and past, one paid, one requested, two past ones in editing: one unpaid, so in both lists of the to-do panel,
  one paid) and entries on every day from 2 days before to 4 after today.
- `colours`: 8 studios, one per colour, with today one entry per entry type in each (every pattern on every colour).
- `staffing`: 2 people working; yesterday, today and tomorrow each have an overlap of three, a back-to-back start that
  cuts two breaks, an overlapping entry of a type needing somebody free (red side bars: nobody is free while the three
  run, ADR 0023) and a "Blockiert" entry (a marker type) in a busy time that stays unmarked.
- `long`: texts at the length limits (with wrapping words and one name without a space), 200 customers and 200 bookings
  over the 60 days before and after today, every fifth (paid or not) in editing, so both lists of the to-do panel
  scroll.

The seed is test tooling: cargo-mutants does not mutate example targets, so its tests (counts, conflicts, limits) pin its output instead.

`run-app.sh --close PID` closes the window like a window manager's close button (`WM_DELETE_WINDOW`, python3-xlib) and
waits up to 10 s, so eframe saves its settings; `--stop` kills. `app-drive.sh [--display N] <command> … [-- <command> …]`
drives the window: `click`, `dclick`, `drag` (a slow drag: press, then 8 moves, a pause of `APP_DRIVE_STEP_MS`
(default 50 ms) after the press and after each move, release), `press` (press and move in one call, no release) and
`release`, `key`, `hold <keysym> <ms>`, `type`, `shot <file>`, `wait <ms>`. Its tests and those of `run-app.sh` are
`.claude/scripts/tests/test-app-drive.sh` and `test-run-app.sh`.
