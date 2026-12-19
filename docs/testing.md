# Testing

## Test kinds

| Kind | Where | Runs | Needs |
|---|---|---|---|
| Unit | `#[cfg(test)] mod tests` next to the code | `verify.sh` | nothing |
| Headless UI | `crates/oh3-app` unit tests with `egui_kittest` | `verify.sh` | nothing (AccessKit tree, no rendering) |
| Window | `crates/oh3-app/tests/window_*.rs`, `#[ignore]`d | `verify.sh --ui`, `full-build.sh` | Xvfb display (`setup-display.sh`) |

## Running a subset

`.claude/scripts/verify.sh` formats, runs clippy and runs the chosen tests with cargo-nextest, then prints a digest.
Arguments: a crate name (`oh3-storage`), a nextest filter expression (`-E 'test(/locale/)'`), or `--changed` for the
crates changed against `master` and their dependents. With crates selected (and no `-E`, `--ui` or `--no-lint`), it
finishes with `cargo doc` for them, rustdoc warnings denied (`doc: OK`, else `verify: FAILED (doc)`). A compile error
in a test ends `verify: FAILED (clippy)`, or `verify: FAILED (compile)` with `--no-lint`, where clippy does not
compile first.

## Workflow script tests

The scripts in `.claude/scripts` have bash tests in `.claude/scripts/tests/test-*.sh`; `tests/run.sh` runs them all
and ends `script-tests: OK` (`full-build.sh` runs it too). `tests/lib.sh` gives each test a fixture git repository
holding a copy of the scripts (`make_fixture_repo`), fake tools first on `PATH` (`fake_bin`, e.g. a `cargo` that
prints canned nextest lines and records its arguments), a temp `CARGO_TARGET_DIR`, and the `expect_*` helpers.
Red first as for Rust tests: the case fails on its assertion before the script change. Canned output uses lines
copied from real logs.

## Red first

A new test is shown red with `.claude/scripts/prove-red.sh --red <file> [<crate>…] -E '<filter>'`: it runs the
filter through `verify.sh --no-lint` and appends one line per test that fails on its assertion (compile errors,
`todo!()` panics, an empty filter and tests that stay green are not red), in the form
`<test path>\t<before-code | broken <path>:<line>>\t<panic message>\t<binary id>` (the binary id as nextest prints
it: `oh3-core`, `oh3-app::bin/oh3-studio-manager`, `oh3-app::window_smoke`). For a test written after its code,
`--break <path>:<line> [--with '<text>']` breaks the line it covers for the run and restores the file. The red log
is written only by this script; `.claude/scripts/check-red.sh <base> --red <file>` lists every new test (and rstest
case) of the diff without a line in it and ends `check-red: OK (…)` when none is missing. A line counts only for the
test of its full path (the module path from the file, `#[path]` and inline modules, then the function) and only with
the binary id of a binary that test runs in; a line without a binary id counts for nothing. An rstest needs one red
line per `#[case]` (its runs under `#[values]` count once per case); a case added to an old rstest needs the line of
its position (`case_<n>`); a `#[values]`-only rstest one line per function.
A test under `#[cfg(target_os = …)]` for another OS cannot run here: `check-red.sh` lists it as `not runnable here:`
for the report instead of asking for a line.

## Mutation runs

`mutation-check.sh` (header: usage and measurements) first runs every test of the workspace in the checkout, the pre-
check; a failing test ends the run before any mutant is built (cargo-mutants' own baseline runs only the mutated
package's tests and would call such a tree fully caught). Pass 1 tests each mutant with its own crate's tests; pass 2
reruns all of pass 1's survivors (oh3-app's too) with every test of the workspace as soon as one sits in
`oh3-core`/`oh3-storage`. After fixing survivors, `--rerun <the failed run's dir>` tests only what that run missed,
what moved and what is new.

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
- CI runners are slower and have fewer cores: no wall-clock limits in tests.
- Window tests are Linux-only (`#![cfg(target_os = "linux")]`): they need Xvfb and xdotool.

## Running the real app

See `.claude/scripts/run-app.sh` (header): throwaway `HOME`/XDG dirs, own Xvfb display, screenshots with
`import -window root`.
