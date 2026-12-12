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
crates changed against `master` and their dependents.

## Choosing the test level

Logic lives in `oh3-core` or in plain functions/structs, tested as unit tests. A view gets a kittest test per
view→logic connection that fails when that call is removed. Window tests only for what needs a real window
(startup wiring, the event loop, the real renderer).

## Window tests and the real app

- `verify.sh --ui` starts Xvfb display :90 (`setup-display.sh`, which installs Xvfb, openbox, xdotool, ImageMagick,
  Mesa) and runs `crates/*/tests/window_*.rs` one at a time.
- The sandbox sets `WAYLAND_DISPLAY` without a compositor: anything starting the app must unset it (the scripts and
  the window test do).
- Global state such as the i18n locale is safe to set in a test only because nextest runs each test in its own
  process. Use `verify.sh`, not `cargo test`.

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
