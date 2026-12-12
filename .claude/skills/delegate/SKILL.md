---
name: delegate
description: Run a round of work packages through implementer and reviewer subagents. Load before handing any implementation work to a subagent.
---

# Delegate a round

## Order per package
brief → `implementer` in a worktree (`isolation: "worktree"`) → `reviewer` → fixes by the same implementer
(SendMessage) → final mutation run → merge. After each merged package that changes what the user sees: a real-app
check (`run-app.sh`, screenshots in both themes, looked at). After the last package: a cross-package review,
`full-build.sh`, a last real-app check, then remove the worktrees (never before the gate is green).

## Model choice: split first, escalate second
Sonnet by default. Opus for an implementer only for: the foundation package others build on (cross-crate API, the
core of a new ADR); concurrency, process or file-watcher internals; a new view or custom widget whose layout, focus
or event timing its tests pin down; a design gap a better brief cannot close; a package that failed review twice
on Sonnet (once for UI work). Put the reason in the description: `[opus: concurrency] P2 sync engine`.

## The brief (the implementer knows nothing else)
1. Goal and acceptance criteria as observable behaviour.
2. Files and types to touch; anything else needs a stop-and-report.
3. Signatures and behaviour of new API, incl. which thread it runs on. External tools' behaviour as measured.
4. Tests per behaviour with their level; the function to extract from a widget; existing test files to extend; the
   input on which only each new guard decides; the failing-on-master test for a fix; hostile inputs.
5. Test targets beyond `verify.sh --changed`.
6. Docs to update, 7. docs to read (with sections), so it skips the index.
8. Base commit: paste the output of `git rev-parse master`, never type a hash. Its display number (93–99) and its
   scratch folder (`/tmp/claude-…/scratchpad/<package>`), both named explicitly.
9. The interactions the plan decided (coordinate spaces, whose events are the user's, key/focus ownership,
   lifecycle), repeated in every brief that provides or uses the hook.

## Review loop
- Give the reviewer the diff command, the brief and the report, not your conclusions.
- Blockers and Shoulds go back to the same implementer, each fix with its test shown red first. Re-review only after
  a Blocker fix; for Shoulds read the fix diff yourself. Nits: fix in a line yourself or drop and list them.
- A requirement change while a package runs waits for the next review message.

## Merge
Rebase the package branch onto master, compile every commit (`git rebase -x 'cargo check --all-targets'`), run
`verify.sh --changed`, fast-forward master. Never two merges at once. (Add `merge-package.sh` and
`worktree-check.sh` with the first round of parallel packages.)

## Parallel packages (at most three)
Disjoint files except their own index/architecture rows; one owner per shared declaration, others use the frozen
name; freeze shared constructor signatures; named anchors in shared registries; split a file near the size limit
before the wave. Decide the worktrees' `CARGO_TARGET_DIR` first (ADR due).

## Housekeeping
When an agent reports: list its leftover processes (`ps -eo pid,etime,comm | grep -E 'cargo|rustc|oh3'`) and stop
them. In the round report: Sonnet/Opus counts, Nits dropped, what was not verified, timings per package.
