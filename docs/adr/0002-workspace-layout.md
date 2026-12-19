# 0002. Cargo workspace layout, toolchain pin and sandbox target dir

- **Status:** Accepted, amended by [0022](0022-crate-split.md): the app is split into `oh3-ui` → `oh3-calendar` → `oh3-sheets` → `oh3-app`
- **Date:** 2026-12-12

## Context

The model/view split is the foundation for testing without a display, so it should exist from day one. Builds run
both in the Linux agent sandbox and natively on the user's Mac, on the same mounted working tree. The sandbox
overlay has 20 GB (19 GB free at the start); the host disk has far more.

## Decision

- One Cargo workspace (`resolver = "3"`, edition 2024) with crates under `crates/`: `oh3-core` (toolkit-free model),
  `oh3-storage` (data dir, SQLite), `oh3-ui` (the UI kit), `oh3-calendar`, `oh3-sheets` and `oh3-app` (binary
  `oh3-studio-manager`, egui). Direction and reasons per dependency in `docs/architecture.md`. More crates are added
  per capability as features arrive. (Amended by ADR 0022: the UI kit, the calendar and the sheets moved out of
  `oh3-app` into `oh3-ui`, `oh3-calendar` and `oh3-sheets`.)
- Versions only in `[workspace.dependencies]`; lints in `[workspace.lints]` (clippy pedantic as warnings,
  `unwrap_used`/`expect_used` warned, `unsafe_code` forbidden); CI and scripts deny warnings.
- `rust-toolchain.toml` pins the toolchain (1.100.1) so the sandbox, the Mac and CI compile with the same compiler.
  Bumping it is a deliberate commit.
- Tests run with cargo-nextest (`.config/nextest.toml`: profiles `default`, `ci` with JUnit, `ui`, `ui-ci`).
- Inside the sandbox `CARGO_TARGET_DIR=<repo>/target/sandbox` (in `/etc/sandbox-persistent.sh` and set by
  `.claude/scripts/lib/common.sh`), so Linux builds never clobber the Mac's `target/debug` and the build cache lives
  on the host disk.
- Dev profile with `debug = "line-tables-only"` and no debuginfo for dependencies, to keep builds and mutation runs
  small.

## Consequences

Worktrees of parallel agents will each need a target dir; that decision is due with the first parallel round.
The Mac's first build after a toolchain bump downloads the pinned toolchain through rustup.
