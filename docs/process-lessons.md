# Process lessons

The incidents behind agent-workflow rules. Kept for humans; agents read the rules, not this page.
Add a row whenever a rule, hook or script is added because something went wrong.

| Date | What happened | Rule / script that fixes it |
|---|---|---|
| 2026-12-12 | Inherited from the previous project (polling loops, vacuous tests, unindexed docs, expensive built-in agents); see ADR 0001. | Loop and agent-type hooks, mutation runs, docs index check. |
| 2026-12-12 | A worktree agent started from a stale dangling commit (likely the HEAD recorded at session start), not current `master`. | implementer.md: check the base, reset an empty branch onto it. |
| 2026-12-12 | Agent role files created mid-session were not available as agent types right away (they appeared later in the session). | Use `claude` + "follow .claude/agents/<role>.md" until they are listed. |
| 2026-12-12 | Mutants in `oh3-storage` survived because cargo-mutants tested only the mutated crate; the window test in `oh3-app` never ran. | `mutation-check.sh` passes `--test-workspace=true`. |
| 2026-12-12 | The release tag check passed on a wrong tag: a caller workflow has no `pipefail` without `defaults.run.shell: bash`, so `check \| tee` took tee's exit code. Found by the Opus review. | `shell: bash` default in every workflow; guard in the publish step. |
| 2026-12-12 | `xdotool search --pid P --name T` ORs conditions by default; the window test matched any window with the title. | `--all` and an anchored title in the window test and `run-app.sh`. |
| 2026-12-12 | Mutation runs skipped `#[ignore]`d window tests, so startup wiring looked untested. | `mutation-check.sh --ui` runs them on Xvfb. |
| 2026-12-12 | A review "Should" (busy timeout set too late) described no defect: rusqlite already defaults to 5 s. The test written for it could not fail and slept. | Measure a library's default before fixing a finding about it; delete tests that cannot fail. |
| 2026-12-13 | An edited `locales/app.toml` did not rebuild the app: rust-i18n's build script watches its own crate only. Found while measuring `local-dev.sh --watch`. | `crates/oh3-app/build.rs` (`rerun-if-changed=locales`), ADR 0005. |
