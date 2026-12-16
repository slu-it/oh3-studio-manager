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
| 2026-12-13 | Sonnet implementers wrote most tests after the code in three UI packages, although the brief said red first; reviews had to check each test for vacuity. | implementer.md: red lines go to `red.txt` before the code; delegate skill checks it before review. |
| 2026-12-13 | Fixups that appended to test files could not be autosquashed; the package was regrouped by hand. | implementer.md: fixups checked on a throwaway branch; delegate skill: regroup on conflict. |
| 2026-12-13 | The settings load in the eframe creator closure was untested and invisible to cargo-mutants (closures are not mutated); found by the cross-package review. | testing.md: closure wiring needs a window test. |
| 2026-12-13 | A pixel window test read the screen; parallel mutation jobs on the same display covered the window, so timeouts counted as kills. | testing.md: Composite capture (`WindowCapture`). |
| 2026-12-13 | A window test ran a stale binary: worktrees share the target dir and a scratch checkout had built last. | Delegate skill brief item 8: `touch` the sources before verify. |
| 2026-12-13 | Mutation runs took about 3 h 25 min of the 7 h 05 min studios round: after each survivor fix the whole diff ran again, often with window tests (P4 seven `--ui` runs, P7 four runs of all 317 `oh3-app` mutants, about 92 min). A previous project (Thoreau) lost the same share the same way. | `mutation-check.sh -f` and its rerun list, `minutes=` line, `gaps.tsv`; implementer.md step 6: bounded runs, reruns name their files, window tests once after review; reviewer checks list entries first; delegate skill: `Xvfb` in the leftover check; mutant builds link with lld on aarch64 Linux (build median 10.1 → 4.4 s per mutant there). |
| 2026-12-13 | Studio colours round: reviews found docs still naming the replaced `Rename` (studios.md, ADR 0008) and older human-todo items the new swatches made wrong; two test files crossed 500 lines because the briefs allowed no new file, costing a review round each. | Delegate skill brief items 4 and 6: name the split file, grep docs for a replaced API; feature skill: update older human-todos. |
| 2026-12-16 | Calendar round: mutation runs hung four times (ld.lld in D state on virtiofs), once with a single run; three sandbox restarts. | `mutation-check.sh` builds its copies in `/var/tmp/oh3-mutants` on the sandbox disk, one run at a time; no hang since. |
| 2026-12-16 | A worktree's verify reported the main checkout's tests (461 instead of 606): shared target dir, stale binary. | Delegate skill, Merge: touch, the worktree's own `verify.sh`, compare the test count. |
| 2026-12-16 | Fixups gave the same final tree but did not compile at the commit they were squashed into. | implementer.md step 5: `-x 'cargo check -q --all-targets'` in the throwaway rebase. |
| 2026-12-16 | With all tests green, the real app showed that a flick moved the wrong booking, Tab focused hidden fields and a low window's hour labels overlapped. | Delegate skill: real-app check with one-frame drags, Tab, 800 × 500 and a failing save; testing.md: assertions reject the broken state. |
| 2026-12-16 | The booking sheet closed before its save was confirmed, so a failed save lost the typed text; the cross-package review took it for the accepted pattern. The user decided otherwise. | ADR 0008 amendment; `docs/ideas/sheet-waits-for-save.md` for the other sheets. |
