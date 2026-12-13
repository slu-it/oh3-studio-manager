# Docs index

Grep this file for your task's words; open only matching docs. Row format:
`| [title](path) | summary (≤120 chars) | keywords (≤12, comma-separated) | related |`

## Guides

| Doc | Summary | Keywords | Related |
|---|---|---|---|
| [Architecture](architecture.md) | Crates, dependency direction, public surface, external dependencies with reasons | crates, workspace, dependencies, layering, pub | ADR 0002 |
| [Testing](testing.md) | Test kinds, running subsets, choosing the level, fakes, portability, running the real app | tests, nextest, kittest, xvfb, portability, fakes, ui tests | ADR 0006 |
| [Safety](safety.md) | Rules protecting the studio's data: files, DB, destructive actions, commands, network, secrets | data loss, database, schema, network, secrets, delete | ADR 0003 |
| [UI conventions](ui-conventions.md) | Strings and i18n keys, theme colours, long-running work, where state is stored | ui, egui, i18n, strings, theme, dark, threads | ADR 0005 |
| [Process lessons](process-lessons.md) | Incidents behind the agent-workflow rules, for humans | process, incidents, lessons, hooks, rules | ADR 0001 |
| [Releasing](releasing.md) | Master builds, making a tagged release, first start of the unsigned macOS build, data folders | release, tag, version, dmg, gatekeeper, unsigned, packaging, ci artifacts | ADR 0007 |

## ADRs

| Doc | Summary | Keywords | Related |
|---|---|---|---|
| [Template](adr/template.md) | Template for new ADRs | adr, template | |
| [0001 Agent workflow](adr/0001-agent-workflow.md) | Orchestrator plus Sonnet/Opus roles, docs index as memory, red before green, scripts over prose | agents, roles, review, workflow, mutation, docs | process-lessons |
| [0002 Workspace layout](adr/0002-workspace-layout.md) | Crate split core/storage/app, toolchain pin, nextest, sandbox CARGO_TARGET_DIR | workspace, crates, toolchain, nextest, target dir, lints | architecture |
| [0003 Storage](adr/0003-storage-sqlite.md) | SQLite file in OS data dir, bundle-id folder, own user_version migrations, refuse newer schema | sqlite, rusqlite, data dir, migrations, schema, user_version, bundle id, OH3_DATA_DIR, local-dev | data-storage |
| [0004 egui with wgpu](adr/0004-egui-wgpu.md) | egui/eframe 0.38, wgpu renderer; measured under Xvfb with lavapipe; WAYLAND_DISPLAY workaround | egui, eframe, wgpu, renderer, xvfb, wayland, lavapipe, theme | main-window |
| [0005 i18n](adr/0005-i18n-rust-i18n.md) | rust-i18n v2 TOML file with de+en per key, language from OS locale, completeness test | i18n, rust-i18n, german, english, locale, translation, strings, build.rs, rebuild | ui-conventions |
| [0006 Headless UI testing](adr/0006-headless-ui-testing.md) | egui_kittest for views, one Xvfb window smoke test, run-app.sh, display numbers | kittest, ui tests, xvfb, window test, screenshots, display numbers | testing |
| [0007 CI, packaging, release](adr/0007-ci-packaging-release.md) | Reusable build workflow, pinned actions, scripted .app/dmg/tar.gz, ad-hoc signing, tag release with version check | ci, github actions, release, packaging, dmg, codesign, semver, tag | releasing |
| [0008 Storage worker thread](adr/0008-storage-worker-thread.md) | One `oh3-storage` thread owns the Database; full studio list after each command, Failed then list, Drop joins | storage worker, thread, store, channel, mpsc, request_repaint, blocking, fake | ui-conventions |

## Features

| Doc | Summary | Keywords | Related |
|---|---|---|---|
| [Main window](features/main-window.md) | Window title/size, theme, language, empty content, startup database error display | window, theme, language, startup, error, title | ADR 0004, ADR 0005 |
| [Data storage](features/data-storage.md) | Where the database lives per OS, what happens on start, refusing foreign or newer files, the tables (studios) | database, sqlite, tables, studios, data folder, application support, startup, error, OH3_DATA_DIR, local-dev, dev data | ADR 0003 |

## Ideas

| Doc | Summary | Keywords | Related |
|---|---|---|---|

## Todos

| Doc | Summary | Keywords | Related |
|---|---|---|---|
| [Human todos](todos/human-todos.md) | Checks and decisions only the user can do: macOS, packaging, signing, look | macos, manual, checks, decide, release | |
