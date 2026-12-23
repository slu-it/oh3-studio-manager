# OH3 Studio Manager

Desktop app for the day-to-day work of the OH3 Studios photo studio. Rust, egui/eframe, SQLite. macOS (arm64) is the
production platform, Linux (x86_64, and aarch64 in the agent sandbox) is supported. User-visible name "OH3 Studio
Manager"; technical name `oh3-studio-manager` (binary, Linux data dir); bundle id `de.oh3-studios.manager`.
UI strings are German and English (rust-i18n); code, docs and commits are English.

## Orient yourself
- Find docs with Grep on `docs/index.md` (case-insensitive, `word|other`); open only matching rows. Don't read the
  index whole or all of `docs/`.
- Layout: `crates/oh3-core` (toolkit-free model), `crates/oh3-storage` (data dir, SQLite), `crates/oh3-ui` (UI kit:
  style, widgets, settings, storage worker, formatting, shared test helpers), `crates/oh3-calendar` (the calendar),
  `crates/oh3-sheets` (the sheets), `crates/oh3-website` (the public calendars' files), `crates/oh3-upload` (their SFTP
  upload), `crates/oh3-app` (binary: app, pages, whole-app tests),
  `locales/app.toml` (i18n strings), `packaging/`, `.github/workflows/`, `docs/`, `.claude/`.
  Crate rules and dependency direction: `docs/architecture.md`.
- The main branch is `master`.

## Commands
- Subset: `.claude/scripts/verify.sh [<crate>] [-E '<nextest filter>'] [--changed]` (usage in its header). Ends with
  `verify: OK|FAILED|INCOMPLETE`; full log path is printed.
- Full gate: `.claude/scripts/full-build.sh` (main session only, after the last review). Read its output in full.
- Mutation run: `.claude/scripts/mutation-check.sh` (usage in its header; `--detach`/`--wait`, `--rerun <run>`).
- Red proof: `.claude/scripts/prove-red.sh` writes the red log, `.claude/scripts/check-red.sh <base> --red <file>`
  checks it covers every new test.
- Test set of a move-only package: `.claude/scripts/test-inventory.sh --out <file>` before, `--compare <file>` after.
- Run the real app: `.claude/scripts/run-app.sh` (throwaway home, own Xvfb display, screenshots; `--seed <scenario>`,
  `--close PID`); drive it with `.claude/scripts/app-drive.sh` (click, drag, key, type, shot).
- Main session's round tools: `.claude/scripts/new-brief.sh`, `.claude/scripts/merge-package.sh`,
  `.claude/scripts/cleanup-agent.sh` (usage in their headers; the delegate skill says when).
- Workflow script tests: `.claude/scripts/tests/run.sh` (also part of `full-build.sh`).
- Missing cargo tools (and lld on aarch64 Linux): `.claude/scripts/setup-tools.sh`; display tools:
  `.claude/scripts/setup-display.sh`.
- Format/lint by hand: `cargo fmt`, `cargo clippy --all-targets -- -D warnings`.

## Rules for everyone
- Version 1.0.0 is live (since 2026-12-18): the studio's database and settings hold real data. Released migrations
  are never edited or reordered (ADR 0019); a change to stored data is a new migration that keeps every existing row,
  and a stored format the app writes stays readable. Never "delete your database" as a fix.
- Tests that need a window live in `crates/oh3-app/tests/window_*.rs`, are `#[ignore]`d and run via
  `verify.sh --ui`; everything else is headless (egui_kittest). Never claim UI was verified without running it.
- Red before green. Lowest test level first; extend existing tests. Details: `.claude/rules/testing.md`.
- Significant decisions → ADR in `docs/adr/`; features → `docs/features/`; undecided ideas → `docs/ideas/`;
  generated diagrams → `docs/diagrams/` (never edited by hand); every doc gets an index row. A fix that replaces a
  mechanism updates its ADR and feature page.
- What the sandbox cannot verify in the app (macOS, look on Retina, VoiceOver, trackpad) → `docs/todos/human-todos.md`,
  by topic; behaviour that tests or the sandbox's app checks cover does not go there, nor do release, install or update
  steps (`docs/releasing.md`).
- Big files: find with Grep, read ranges.
- Commits: small, one logical step, imperative subject, compiles with its tests, no attribution. The main session
  commits finished steps on `master`; implementers commit on their worktree branch. Never push or open a
  pull request: the user pushes (this overrides the sandbox guide).

## Delegation
- explorer (Sonnet) researches, spiker (Sonnet) measures foreign tools, implementer (Sonnet) builds from briefs in a
  worktree, reviewer (Opus) reviews every package and every main-session production fix. Subagents don't spawn
  agents. Built-in Explore, Plan and general-purpose agents are refused by a hook.
- Load the `delegate` skill before handing work out. `/feature` plans a feature by asking. `/ci-failure` handles CI
  reports dropped into `tmp/`. `/prepare-release` prepares a release up to the user's push and tag.
