---
name: delegate
description: Run a round of work packages through implementer and reviewer subagents, or a small fix by the main session. Load before handing any implementation work to a subagent.
---

# Delegate a round

## Order
Per package:
1. Brief → `implementer` in a worktree (`isolation: "worktree"`).
2. `reviewer` → fixes by the same implementer (SendMessage), until "Merge: yes".
3. The window-test mutation run, if the brief asked for one.
4. Merge, then the real-app check if the package changes what the user sees (a web page: before the merge).

After the last package: a cross-package review, `full-build.sh`, a last real-app check, then remove the worktrees
(never before the gate is green).

- Mutation runs are bounded (implementer.md step 6). Leftovers for which the reviewer names no killing test go to
  `.claude/mutants/gaps.tsv` and the round report.
- One implementer at a time: worktrees share the target dir and the mutation-run folder. Parallel packages first need a
  worktree check script and an ADR on per-worktree `CARGO_TARGET_DIR`; neither exists yet.
- One mutation run at a time across the main session and every agent (`mutation-check.sh` refuses a second, exit 4).
- While an implementer builds, the main session runs its own `verify.sh`/`run-app.sh` with `BASH_ENV=
  CARGO_TARGET_DIR=$ROOT/target/sandbox-main` (`/etc/sandbox-persistent.sh` sets one target dir for every shell); else
  the other checkout swaps the test binary mid-run ("Permission denied", foreign results).
- While a package runs, leave the docs its brief names alone (an ADR amendment waits for the merge): edits on both
  sides stop the merge at its autosquash. A requirement change waits for the next review message.
- Role files created or changed in this session may not be listed as agent types yet: until they are, use the `claude`
  agent type with "read and follow `.claude/agents/<role>.md`" and the role's model.

## Real-app check
`run-app.sh --seed <scenario>` plants data, `app-drive.sh` clicks, types and takes screenshots; look at them in both
themes, also at 800 × 500. Take a new screenshot before clicking by coordinates once the layout may have moved. Try
what tests cannot do:
- a press and move within one frame (`app-drive.sh press`), a held key (`app-drive.sh hold`);
- Tab through every field, and Enter right after a change (does the focus still sit where it was?);
- two records with long texts one after the other; a window made larger while scrolled to its end;
- for anything that writes, a failing save (a second connection holding `BEGIN IMMEDIATE` on a copy of the data folder).

A web page: serve it and look at headless Chromium screenshots (`chromium --headless --screenshot`), narrow and wide, in
each language (`--lang`/`LANGUAGE`) and with the longest user text it can show (a 40-character studio name).

## Small fix by the main session
One file, a few lines: fix it yourself, test red first, commit, run `mutation-check.sh --base <commit before the fix>`
(no edit or commit in that checkout until `--wait` has returned), then a `reviewer` on `git diff <commit before>..HEAD`.

## Model choice: split first, escalate second
Sonnet by default. Opus for an implementer only for: schema-migration or storage internals; concurrency; the core
rule of a new ADR that others build on; a new custom widget whose drag or press timing its tests pin down; a package
that failed review twice on Sonnet. Views, pages, sheets and look go to Sonnet first: Opus passed its first review there
no more often at about five times the cost (ADR 0001); what fails them is caught by the brief's focus, id and held-key
cases (`.claude/rules/ui.md`), not by the model. Put the reason in the description: `[opus: concurrency] P2 sync engine`.

## The brief
The implementer knows nothing else. `new-brief.sh <package> --display N --scratch <dir>` writes the skeleton (base,
display, scratch folder, one heading per item below) and prints the prompt header (role file, base check, red-log rule):
paste that header, never type a hash. One scratch folder per round; it holds seven briefs, one per display 93-99, then
take a second one. Write the text with the Write tool, not a heredoc: the loop hook refuses a command whose text
has "while" or "until" and "sleep".

1. Goal and acceptance criteria as observable behaviour.
2. Files and types to touch; anything else needs a stop-and-report. Every claim about what existing code does (a call
   order, what a setter does with an unknown id, which keys a page has) is read in that code first, not assumed.
3. Signatures and behaviour of new API, incl. which thread it runs on. External tools' behaviour as measured.
4. Tests per behaviour with their level; the function to extract from a widget; existing test files to extend (one
   near 500 lines: name the new file to split into); the input on which only each new guard decides; the
   failing-on-master test for a fix; hostile inputs.
   - A feature split into an app-side and a view package: the view's brief lists every path of the app side it must
     reach and asks for a test per path driven through the view.
   - A part added to a frame others fill too (a warning box, a banner, a row): the fullest state, with every part at
     once, after a failed save, at 800 × 500.
5. Test targets beyond `verify.sh --changed`; whether the package needs the window-test mutation run (wiring only
   window tests reach). A package that changes what the window shows where (a panel, a margin, a page's layout) runs
   `verify.sh --ui` too: the window tests read pixels at fixed places.
6. Docs to update (a package that replaces an API or command: grep `docs/` for its name and list every hit).
7. Docs to read (with sections), so it skips the index.
8. The interactions the plan decided (which thread does what, who starts and stops background work, which package
   owns which migration), repeated in every brief that provides or uses them.

Read the finished brief against the plan's Decisions: a brief that says something else wins unnoticed until the last
review.

## Review loop
- Before the review, run the worktree's copy, `<worktree>/.claude/scripts/check-red.sh <base> --red <red.txt>` (from the
  main checkout it sees no new tests and fails). Any last line but `check-red: OK …`, or a red log written by hand or
  summarised, sends the package back. `unmatched red:` lines are information. The red log of bash script tests is
  hand-written: check it with `comm` against the case names the tests print (`docs/testing.md`, "Red first").
- Give the reviewer the diff command, the brief and the report, not your conclusions.
- Before sending a finding back, check it: declared errors, every caller, the call order, and library defaults
  (measure them). A finding that describes no defect is dropped, not fixed.
- Blockers and Shoulds go back to the same implementer as `fixup!` commits, each fix with its test shown red first.
  Re-review only after a Blocker fix; for Shoulds read the fix diff yourself. Nits: fix in a line yourself or drop
  and list them.

## Merge
From the main checkout: `.claude/scripts/merge-package.sh <worktree> [--expect-tests N] [--no-ui]` (steps and refusals
in its header). `--expect-tests` is the test count of the implementer's `verify.sh --changed`, not the number of new
tests. Don't pass the brief's display: the merge uses the main session's. It ends `merge-package: OK <branch> <head>` or
`merge-package: FAILED (<step>)` with that step's output tail; read that, never the success lines alone. An unformatted
branch fails at verify: `cargo fmt` in the worktree, commit it as a `fixup!`, run it again.

A conflict stays manual; the script aborts the rebase, which leaves the branch on its old base:
1. In the worktree, squash on the old base: `GIT_SEQUENCE_EDITOR=: GIT_EDITOR=true git rebase -i --autosquash
   $(git merge-base master HEAD)`. If that conflicts too, abort, soft-reset to that merge-base (never to `master`: that
   would revert master's newer commits) and regroup into logical commits.
2. `git diff <old head> HEAD` must be empty.
3. `git rebase master`, resolve, and run `merge-package.sh` again. Never run script tests inside a `git rebase -x`.

## Housekeeping
- After each agent reports: `.claude/scripts/cleanup-agent.sh --worktree <path> --displays <the brief's display>`
  (`--dry-run` looks first). It stops the agent's leftover processes.
- After the gate is green: `cleanup-agent.sh --round-end` removes the merged, clean, unlocked worktrees, their branches
  and `target/sandbox-main`, and lists what it kept. Pass `--include-locked` only after every agent of the round has
  reported: a lock is the only sign that an agent may still be in a worktree.
- The round report: what was built, commits, Sonnet/Opus counts, Nits dropped, what was not verified, timings per
  package with their mutation minutes (the `minutes=` lines).
