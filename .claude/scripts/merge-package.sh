#!/usr/bin/env bash
# merge-package.sh — merges an implementer's worktree branch into master the way the delegate skill describes.
#
# Usage (main session, from the main checkout):
#   merge-package.sh <worktree> [--expect-tests N] [--no-ui] [--display N]
#
# Refuses (exit 3) when <worktree> is not a linked worktree of this repository, when its `git status --short` is not
# empty, or when the main checkout is not on master or has modified tracked files (untracked files are fine), or
# when git itself fails on any of those checks (bare config, broken index). A missing or non-numeric value of
# --expect-tests/--display is exit 3 too. Takes the lock <git common dir>/merge-package.lock (a directory holding
# the holder's pid; removed on exit); a held lock exits 4 and names the holder's pid, and says when that process is
# gone and the directory can be removed. --display is the display of the window tests (default 90: the main session
# runs merges).
# Steps, each stopping at the first failure with its output tail and "merge-package: FAILED (<step>)" (exit 1):
#   1. autosquash   in the worktree: GIT_SEQUENCE_EDITOR=: GIT_EDITOR=true git rebase -i --autosquash master (a
#                   conflict aborts the rebase and prints the hint: squash on the old base, then rebase onto master by
#                   hand, then run again; delegate skill "Merge")
#   2. compile      git rebase -x 'cargo check -q --all-targets' master: every commit compiles (a failure aborts the
#                   rebase and names the commit)
#   3.              touch the source file of every cargo target in the worktree (src_path of each target in cargo
#                   metadata --no-deps: lib, bins, tests, examples, custom paths; shared target dir: else a stale
#                   binary or test binary runs; files outside the worktree are left alone); a failing cargo
#                   metadata, or one that lists no target, is "FAILED (touch)"
#   4. verify       the worktree's own verify.sh --changed --no-fmt (formatting is checked, not applied: an
#                   unformatted branch fails here with a hint to run cargo fmt and commit a fixup!, and the worktree
#                   stays clean) ends "verify: OK"; "INCOMPLETE (nothing selected)" counts as skipped. Prints
#                   "tests: <n>" from the Summary line; --expect-tests N with another count fails as
#                   "test count <got|none>, expected <N>"
#   5. script tests only when the branch changes something under .claude/scripts/: the worktree's tests/run.sh ends
#                   "script-tests: OK" (run after the rebases, never inside one); shellcheck -x -P SCRIPTDIR over
#                   *.sh, tests/*.sh and lib/*.sh is clean ("shellcheck"); every top-level *.sh, tests/run.sh and
#                   tests/test-*.sh is 100755 in the worktree's index ("script modes")
#   6. ui           unless --no-ui: the worktree's verify.sh --ui --display N (default 90) ends "verify: OK";
#                   prints "ui: OK (display :N, <n> tests)"
#   7. merge        in the main checkout: git merge --ff-only <branch>
# Last line: "merge-package: OK <branch> <short head>" or "merge-package: FAILED (<step>)".
# The log named on the first line ("log=…") keeps every step's output under "=== <step>", on success and on failure:
# autosquash, compile, touch, verify, script tests, shellcheck, script modes (the bad files, or a line saying they
# are fine), ui and merge.
# Exit codes: 0 OK, 1 FAILED, 3 usage error or refused, 4 another merge holds the lock.

set -u
# shellcheck source=lib/common.sh
source "$(dirname "$0")/lib/common.sh"

number() { # <option> <value>: a missing or non-numeric value is a usage error
  case "$2" in ''|*[!0-9]*) echo "merge-package: refused: $1 needs a number, got '$2'"; exit 3 ;; esac
}
wt=""
expect=""
ui=1
display="$DISPLAY_VERIFY"
while [ $# -gt 0 ]; do
  case "$1" in
    --expect-tests) shift; expect="${1:-}"; number "--expect-tests" "$expect" ;;
    --no-ui) ui=0 ;;
    --display) shift; display="${1:-}"; number "--display" "$display" ;;
    -h|--help) sed -n '2,/^$/p' "$0"; exit 0 ;;
    -*) echo "merge-package: unknown option $1"; exit 3 ;;
    *) wt="$1" ;;
  esac
  shift
done
if [ -z "$wt" ]; then echo "merge-package: usage: merge-package.sh <worktree> [--expect-tests N] [--no-ui] [--display N]"; exit 3; fi

refuse() { echo "merge-package: refused: $1"; exit 3; }

# --- refusals
wt="$(cd "$wt" 2>/dev/null && pwd -P)" || refuse "no such directory"
main="$(cd "$ROOT" && pwd -P)"
linked_worktree() { # <canonical path>: is it a linked (not the main) worktree of this repository?
  local p
  [ "$1" = "$main" ] && return 1
  while IFS= read -r p; do
    [ "$(cd "$p" 2>/dev/null && pwd -P)" = "$1" ] && return 0
  done < <(git -C "$ROOT" worktree list --porcelain | sed -n 's/^worktree //p')
  return 1
}
linked_worktree "$wt" || refuse "$wt is not a worktree of this repository"
# Every git call that guards something is checked for its exit status: a failing git (a bare config, a broken index)
# prints nothing, which must not read as "clean".
branch="$(git -C "$wt" rev-parse --abbrev-ref HEAD 2>/dev/null)"
[ "$branch" = HEAD ] && refuse "the worktree has a detached HEAD"
wt_status="$(git -C "$wt" status --short)" || refuse "git status failed in the worktree"
[ -z "$wt_status" ] || refuse "the worktree is not clean (git status --short)"
main_branch="$(git -C "$ROOT" rev-parse --abbrev-ref HEAD 2>/dev/null)"
[ "$main_branch" = master ] || refuse "the main checkout is not on master"
main_status="$(git -C "$ROOT" status --short --untracked-files=no)" || refuse "git status failed in the main checkout"
[ -z "$main_status" ] || refuse "the main checkout has modified tracked files"

# One lock for the repository, not per target dir.
lock="$(git -C "$ROOT" rev-parse --path-format=absolute --git-common-dir)/merge-package.lock"
if ! mkdir "$lock" 2>/dev/null; then
  holder="$(cat "$lock/pid" 2>/dev/null || echo unknown)"
  msg="merge-package: another merge holds the lock $lock (pid $holder)"
  if [ "$holder" != unknown ] && ! kill -0 "$holder" 2>/dev/null; then msg="$msg (holder $holder not running; remove $lock)"; fi
  echo "$msg"
  exit 4
fi
echo $$ >"$lock/pid"
trap 'rm -rf "$lock"' EXIT

log="$LOG_DIR/merge-package-$(date +%Y%m%d-%H%M%S).log"
: >"$log"
echo "log=$log"

# keep <step>: append the step's output to the run's log, so a run that went well can be checked afterwards.
keep() { { echo "=== $1"; cat "$out"; } >>"$log" 2>/dev/null; }
hint=""
failed() { # <step> [<output file>]
  if [ -n "${2:-}" ]; then tail -n 30 "$2"; fi
  if [ -n "$hint" ]; then echo "$hint"; fi
  rm -f "$log.step"
  echo "merge-package: FAILED ($1)"
  exit 1
}

# --- 1. autosquash
out="$log.step"
if ! (cd "$wt" && GIT_SEQUENCE_EDITOR=: GIT_EDITOR=true git rebase -i --autosquash master) >"$out" 2>&1; then
  (cd "$wt" && git rebase --abort) >>"$out" 2>&1
  keep autosquash
  echo "rebase onto master stopped (conflict): see the delegate skill, Merge (squash on the old base, then rebase onto master by hand), then run merge-package.sh again"
  failed autosquash "$out"
fi
keep autosquash
echo "autosquash: OK"

# --- 2. every commit compiles
if ! (cd "$wt" && git rebase -x 'cargo check -q --all-targets' master) >"$out" 2>&1; then
  bad="$(cd "$wt" && git log -1 --format='%h %s')"
  (cd "$wt" && git rebase --abort) >>"$out" 2>&1
  keep compile
  echo "did not compile: $bad"
  failed compile "$out"
fi
keep compile
echo "compile: OK (every commit)"

# --- 3. a stale binary (or a lib's test binary) otherwise runs
if ! touch_targets "$wt" >"$out" 2>&1; then keep touch; failed touch "$out"; fi
keep touch

# --- 4. verify --changed
"$wt/.claude/scripts/verify.sh" --changed --no-fmt >"$out" 2>&1
keep verify
last="$(tail -n 1 "$out")"
count=""
case "$last" in
  "verify: OK") ;;
  "verify: INCOMPLETE (nothing selected)") echo "verify: skipped (nothing selected)" ;;
  "verify: FAILED (formatting)")
    hint="the branch is not formatted: run cargo fmt in the worktree, commit it as a fixup!, run merge-package.sh again"
    failed verify "$out" ;;
  *) failed verify "$out" ;;
esac
count="$(sed -nE 's/^ *Summary \[[^]]*\] ([0-9]+) tests? run.*/\1/p' "$out" | tail -n 1)"
if [ -n "$count" ]; then echo "tests: $count"; fi
if [ -n "$expect" ] && [ "${count:-none}" != "$expect" ]; then
  failed "test count ${count:-none}, expected $expect"
fi

# --- 5. workflow scripts
if [ -n "$(git -C "$wt" diff --name-only master HEAD -- .claude/scripts/)" ]; then
  (cd "$wt" && bash .claude/scripts/tests/run.sh) >"$out" 2>&1
  keep "script tests"
  [ "$(tail -n 1 "$out")" = "script-tests: OK" ] || failed "script tests" "$out"
  echo "script-tests: OK"
  (cd "$wt/.claude/scripts" && shellcheck -x -P SCRIPTDIR ./*.sh tests/*.sh lib/*.sh) >"$out" 2>&1
  sc_status=$?
  keep shellcheck
  [ "$sc_status" -eq 0 ] || failed shellcheck "$out"
  echo "shellcheck: OK"
  bad="$(git -C "$wt" ls-files -s -- ':(glob).claude/scripts/*.sh' ':(glob).claude/scripts/tests/run.sh' ':(glob).claude/scripts/tests/test-*.sh' | grep -v '^100755 ' | cut -f2)"
  if [ -n "$bad" ]; then
    { echo "not 100755 in the index (git add --chmod=+x):"; echo "$bad"; } >"$out"
    keep "script modes"
    cat "$out"
    failed "script modes"
  fi
  echo "script modes: OK" >"$out"
  keep "script modes"
  cat "$out"
fi

# --- 6. window tests
if [ "$ui" -eq 1 ]; then
  "$wt/.claude/scripts/verify.sh" --ui --display "$display" >"$out" 2>&1
  keep ui
  [ "$(tail -n 1 "$out")" = "verify: OK" ] || failed ui "$out"
  uicount="$(sed -nE 's/^ *Summary \[[^]]*\] ([0-9]+) tests? run.*/\1/p' "$out" | tail -n 1)"
  echo "ui: OK (display :$display, ${uicount:-no} tests)"
fi

# --- 7. merge
git -C "$ROOT" merge --ff-only "$branch" >"$out" 2>&1
merge_status=$?
keep merge
[ "$merge_status" -eq 0 ] || failed merge "$out"
rm -f "$out"
echo "merge-package: OK $branch $(git -C "$ROOT" rev-parse --short HEAD)"
