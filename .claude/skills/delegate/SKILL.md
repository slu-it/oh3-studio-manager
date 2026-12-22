---
name: delegate
description: Run a round of work packages through implementer and reviewer subagents, or a small fix by the main session. Load before handing any implementation work to a subagent.
---

# Delegate a round

## Order per package
brief → `implementer` in a worktree (`isolation: "worktree"`) → `reviewer` → fixes by the same implementer
(SendMessage) → after "Merge: yes", the window-test mutation run if the brief asked for one → merge. Mutation runs
are bounded (implementer.md step 6): one over the diff, then reruns with `--rerun <the failed run's dir>`.
Leftovers for which the reviewer names no killing test go to `.claude/mutants/gaps.tsv` and the round report.
After each merged package that changes what the user sees: a real-app check (`run-app.sh --seed <scenario>` plants
data, `app-drive.sh` clicks, types and takes screenshots in both themes, looked at), also at 800 × 500 and with
what tests cannot do: a press and move within one frame (`app-drive.sh press`), a held key (`app-drive.sh hold`), Tab
through every field, Enter right after a change (does the focus still
sit where it was?), two records with long texts one after the other, a window made larger while scrolled to its end, and a
failing save for anything that writes
(a second connection holding `BEGIN IMMEDIATE` on a copy of the data folder). A package that makes a web page: the
main session serves it and looks at headless Chromium screenshots (`chromium --headless --screenshot`, narrow and wide,
`--lang`/`LANGUAGE` for each language, and with the longest user text it can show, e.g. a 40-character studio name)
before the merge; node tests do not see CSS. After the last package: a cross-package review, `full-build.sh`, a last real-app check, then
remove the worktrees (never before the gate is green).

One implementer at a time: worktrees still share the target dir and the mutation-run folder. One mutation run at a time
across the main session and every agent (`mutation-check.sh` refuses a second, exit 4): the main session's own run waits
until the implementer's has finished, and vice versa. Parallel packages need `worktree-check.sh` and an ADR on
per-worktree `CARGO_TARGET_DIR` first (`merge-package.sh` exists and takes a lock, so two merges never run at once).

Role files created or changed in this session may not be listed as agent types yet: until they are, use the
`claude` agent type with "read and follow `.claude/agents/<role>.md`" and the role's model.

## Small fix by the main session
One file, a few lines: fix it yourself, test red first, commit, run
`mutation-check.sh --base <commit before the fix>`, then a `reviewer` on `git diff <commit before>..HEAD`. Commit before
starting the run and neither edit nor commit in that checkout until `--wait` has returned: any change ends the run
INCOMPLETE (the tree changed during the run).

## Model choice: split first, escalate second
Sonnet by default. Opus for an implementer only for: schema-migration or storage internals; concurrency; the core
rule of a new ADR that others build on; a new custom widget whose drag or press timing its tests pin down; a package
that failed review twice on Sonnet. Views, pages, sheets and look go to Sonnet first: on UI packages Opus passed its
first review no more often than Sonnet at about five times the cost (retrospective 2026-12-19); what fails them is
caught by the brief's focus, id and held-key cases (`.claude/rules/ui.md`), not by the model. Put the reason in the
description: `[opus: concurrency] P2 sync engine`.

## The brief (the implementer knows nothing else)
Read the finished brief against the plan's Decisions: a brief that says something else wins unnoticed until the last review.
1. Goal and acceptance criteria as observable behaviour.
2. Files and types to touch; anything else needs a stop-and-report. Every claim about what existing code does (a call
   order, what a setter does with an unknown id, which keys a page has) is read in that code first, not assumed.
3. Signatures and behaviour of new API, incl. which thread it runs on. External tools' behaviour as measured.
4. Tests per behaviour with their level; the function to extract from a widget; existing test files to extend (one
   near 500 lines: name the new file to split into); the input on which only each new guard decides; the
   failing-on-master test for a fix; hostile inputs. A feature split into an app-side package and a view package: the
   view's brief lists every path of the app side it must reach and asks for a test per path driven through the view
   (the SFTP round's "a save loads the stored password" was tested on the app side only, and the view could not reach it).
5. Test targets beyond `verify.sh --changed`; whether the package needs the window-test mutation run (wiring only
   window tests reach). A package that changes what the window shows where (a panel, a margin, a page's layout) runs
   `verify.sh --ui` too: the window tests read pixels at fixed places.
   A package that adds a part to a frame others fill too (a warning box, a banner, a row) tests the fullest state: every
   part at once, after a failed save, at 800 × 500.
6. Docs to update (a package that replaces an API or command: grep `docs/` for its name and list every hit).
7. Docs to read (with sections), so it skips the index.
8. The agent's prompt names `prove-red.sh` (writes the red log, one line per new test and rstest case) and
   `check-red.sh <base> --red <file>` (its last line goes into the report); for Rust tests a hand-written or
   summarised red log is sent back before the review. A package with only bash script tests skips `check-red.sh`: its
   red log is hand-written, one line per new or changed case, `<test file>: <case name>\t<before-code|broken
   <path>:<line>>\t<failure>`, and the main session checks it with `comm` (Review loop).
9. `new-brief.sh <package> --display N --scratch <dir>` (one scratch folder per round; it holds seven briefs, one per
   display 93-99, then take a second folder) writes the brief's skeleton (base commit = `git rev-parse master`,
   display, scratch folder, one heading per item 1-10 above with the skill's wording shortened, items 8 and 9 saying
   that the prompt header and the lines above hold them, and an unnumbered "Report" heading last) and prints the
   agent's prompt header: role file, brief path, base with "only before your first commit: if `git log -1` is not
   <base>, `git reset --hard <base>`", scratch folder, display (ADR 0006; it refuses everything but 93-99 and a display
   another brief in `<dir>` uses) and the red-log rule. Paste that header, never type a hash. Write the brief's text with the Write tool, not a heredoc: the loop hook refuses a
   shell command whose text says "while". What stays by hand:
   worktrees share the target dir (`/etc/sandbox-persistent.sh` sets one `CARGO_TARGET_DIR` for every shell), so while
   an implementer builds, the main session runs its own `verify.sh`/`run-app.sh` with `BASH_ENV=
   CARGO_TARGET_DIR=$ROOT/target/sandbox-main`; else the other checkout swaps the test binary mid-run ("Permission
   denied", foreign results). `cleanup-agent.sh --round-end` removes that dir.
10. The interactions the plan decided (which thread does what, who starts and stops background work, which package
   owns which migration), repeated in every brief that provides or uses them.

## Review loop
- While a package runs, the main session leaves the docs the brief names for it alone (an ADR amendment waits for
  the merge): edits on both sides stop the merge at its autosquash.
- Give the reviewer the diff command, the brief and the report, not your conclusions. Run the worktree's copy,
  `<worktree>/.claude/scripts/check-red.sh <base> --red <red.txt>` (its first line, `checkout=<root>`, names what it
  checked; from the main checkout it sees no new tests and fails), before the review. It goes back before the review
  when the last line is anything other than `check-red: OK …`, not only on `missing:`. `unmatched red:` lines are
  information (a test renamed after its red proof or extended). `check-red.sh` applies to Rust tests: a package
  with only bash script tests keeps a hand-written red log (brief item 8 names its form), which the main session
  checks with `comm` against the case names its tests print; a package with Rust and bash tests keeps its bash lines
  in a separate red file, checked the same way, not in the one given to `check-red.sh`.
- The check is by name, done by the script, not by the report's word: every new `fn` under
  `#[test]`/`#[rstest]`/`#[tokio::test]` of the diff, and every rstest case, needs its line in the red log.
- Before sending a finding back, check it: declared errors, every caller, the call order, and library defaults
  (measure them). A finding that describes no defect is dropped, not fixed.
- Blockers and Shoulds go back to the same implementer as `fixup!` commits, each fix with its test shown red first.
  Re-review only after a Blocker fix; for Shoulds read the fix diff yourself. Nits: fix in a line yourself or drop
  and list them.
- A requirement change while a package runs waits for the next review message.

## Merge
From the main checkout: `.claude/scripts/merge-package.sh <worktree> [--expect-tests N] [--no-ui] [--display N]`
(`--expect-tests` = the test count of the implementer's `verify.sh --changed`, not the number of new tests; `--display` defaults to 90, the display the main session's window tests
use: the main session runs merges, so the brief's display is not passed). It refuses a dirty worktree, a main checkout
off master or with modified tracked files, a git that fails on those checks, and a second merge at the same time (one
lock in the git dir, exit 4; it says when the holder is gone and the folder can be removed). Then: autosquash onto
master, `cargo check` on every commit, touch of the source file of every cargo target (`src_path` in
`cargo metadata --no-deps`; a failing metadata stops the merge), the worktree's own
`verify.sh --changed --no-fmt` (formatting is checked, never applied: an unformatted branch fails there with a hint:
run `cargo fmt` in the worktree, commit it as a `fixup!`, run `merge-package.sh` again; test count compared), for a
branch touching `.claude/scripts/` the script tests, `shellcheck` and the index modes (the top-level scripts,
`tests/run.sh` and `tests/test-*.sh` must be 100755), the worktree's `verify.sh --ui` (unless `--no-ui`), then
`git merge --ff-only`. It ends `merge-package: OK <branch> <head>` or `merge-package: FAILED (<step>)` with the step's
output tail; read that, never the success lines alone. The log named on its first line keeps every step's output, on
success too.
Stays manual: if the rebase onto master stops (a conflict), the script aborts it, which leaves the
branch on its old base, and says so. In the worktree, first squash on the old base: `GIT_SEQUENCE_EDITOR=: GIT_EDITOR=true
git rebase -i --autosquash $(git merge-base master HEAD)`; if that conflicts too (a fixup against a later commit of
its own branch), abort, soft-reset to that merge-base (never to `master` itself: that would revert master's newer
commits) and regroup into logical commits. Either way `git diff <old head> HEAD` must stay empty. Then `git rebase
master`, resolve the conflicts with master's newer commits, and run `merge-package.sh` again. Never run script tests
inside a `git rebase -x`.

## Housekeeping
After each agent reports: `.claude/scripts/cleanup-agent.sh --worktree <path> --displays <the brief's display>` (add
`--dry-run` to look first; `<path>` is exactly one folder under `.claude/worktrees/`). It stops the agent's cargo,
rustc, linker, app, test-binary and Xvfb processes by cwd and display, never by command-line pattern, and refuses
displays 90-92. After the gate is green: `cleanup-agent.sh --round-end` (refuses while a build of this checkout runs)
removes the merged, clean, unlocked worktrees and their branches, lists unmerged, dirty and locked ones (`kept (locked:
<reason>)`), prunes, and deletes `target/sandbox-main`. A lock is the only sign that an agent may still be in a worktree
(it names the main claude process, which outlives the agent), so `--include-locked` (unlock, then remove) is passed only
after every agent of the round has reported. In the round report: Sonnet/Opus counts, Nits dropped, what was not
verified, timings per package with their mutation minutes (the `minutes=` lines).
