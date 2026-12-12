# 0006. UI testing: egui_kittest headless, one window smoke test on Xvfb

- **Status:** Accepted
- **Date:** 2026-12-12

## Context

UI tests that need a display are slow and fragile, and the sandbox has no screen. egui_kittest drives egui through
its AccessKit tree without rendering (no `wgpu`/`snapshot` features), so most UI tests run as plain unit tests.

## Decision

- View tests use `egui_kittest::Harness::new_ui_state` on the view's `show(ui)` method and query by label. They run
  with all other tests in `verify.sh`.
- Window tests live in `crates/oh3-app/tests/window_*.rs`, are Linux-only and `#[ignore]`d, and run through
  `verify.sh --ui` (nextest profile `ui`, one at a time) on an Xvfb display from `setup-display.sh`. The first one
  starts the real binary with a throwaway home, waits for its window via `xdotool` with a 30 s deadline, and checks
  the database file was created. It failed (red) when the Wayland workaround was removed.
- The real-app check uses `run-app.sh` (throwaway home, screenshots with ImageMagick `import`).
- Pixel snapshots (kittest `snapshot` + `wgpu`) are not used yet; add them by ADR when the look of a custom widget
  needs pinning.
- Display numbers: 90 `verify.sh --ui`, 91 `run-app.sh`, 92 `full-build.sh`, 93–99 handed to agents in briefs.

## Consequences

CI runs the window test under `xvfb-run` on Linux only; on macOS only headless tests run.
