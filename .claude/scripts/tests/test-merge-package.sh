#!/usr/bin/env bash
# test-merge-package.sh — tests merge-package.sh in fixture repos with a real `git worktree`, a fake cargo
# (`check` passes, or fails on the commit whose subject is in $FAKE/check-fails-on), a fake shellcheck, and a
# fixture verify.sh / tests/run.sh that print canned digests (forms copied from real verify logs).
# shellcheck disable=SC2016,SC2119,SC2317  # helpers are called indirectly
set -u
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

FAKE="$WORK/fake"
export FAKE
fake_bin cargo <<'F'
#!/usr/bin/env bash
subject="$(git log -1 --format=%s 2>/dev/null)"
echo "$* @$subject" >>"$FAKE/cargo.log"
if [ "$1" = metadata ]; then
  # canned `cargo metadata --no-deps`: one package whose targets are every .rs file of the checkout's crates
  # (a real one lists each target's src_path the same way: absolute, also for a relative or slash-ended manifest path)
  manifest=""
  while [ $# -gt 0 ]; do [ "$1" = --manifest-path ] && manifest="$2"; shift; done
  dir="$(cd "$(dirname "$manifest")" 2>/dev/null && pwd)" || { echo "error: manifest path \`$manifest\` does not exist" >&2; exit 101; }
  if [ -f "$FAKE/metadata-fails" ]; then echo 'error: failed to parse manifest' >&2; exit 101; fi
  if [ -f "$FAKE/metadata-empty" ]; then echo '{"packages":[{"targets":[]}]}'; exit 0; fi
  # cargo succeeds and still warns on stderr (e.g. a member's [profile.release]): stdout stays pure JSON
  if [ -f "$FAKE/metadata-warns" ]; then echo 'warning: profiles for the non root package will be ignored' >&2; fi
  # plus the path in $FAKE/outside when it exists: a target outside the checkout, which must never be touched
  # ($FAKE/metadata-outside-only: that one alone)
  { [ -f "$FAKE/metadata-outside-only" ] || find "$dir/crates" -name '*.rs'; if [ -f "$FAKE/outside" ]; then cat "$FAKE/outside"; fi; } | jq -R -s '{packages: [{targets: (split("\n") | map(select(length > 0)) | map({src_path: .}))}]}'
  exit 0
fi
if [ "$1" = check ]; then
  # Stale mtime on every target source: only merge-package's own `touch` makes it newer again.
  find crates -name '*.rs' -print0 | while IFS= read -r -d '' f; do touch -d 2000-01-01 "$f"; done
  if [ -f "$FAKE/check-fails-on" ] && [ "$subject" = "$(cat "$FAKE/check-fails-on")" ]; then
    echo 'error[E0425]: cannot find value `nothing` in this scope'
    exit 101
  fi
fi
exit 0
F
fake_bin shellcheck <<'F'
#!/usr/bin/env bash
echo "$*" >>"$FAKE/shellcheck.log"
if [ -f "$FAKE/shellcheck.status" ]; then
  echo 'In foo.sh line 3: SC2086 (info): Double quote to prevent globbing and word splitting.'
  exit "$(cat "$FAKE/shellcheck.status")"
fi
exit 0
F

FAKE_VERIFY='#!/usr/bin/env bash
cd "$(dirname "$0")/../.." || exit 9
kind=changed
case " $* " in *" --ui "*) kind=ui ;; esac
echo "verify $PWD $*" >>"$FAKE/verify.log"
if [ -f "$FAKE/move-master" ]; then # master moves while the merge runs: the fast-forward fails
  git -C "$(cat "$FAKE/move-master")" commit -q --allow-empty -m "master moved"
fi
if [ "$kind" = changed ]; then
  find crates -name "*.rs" -print0 | while IFS= read -r -d "" f; do
    [ -n "$(find "$f" -newermt 2001-01-01 2>/dev/null)" ] && echo "touched $f" >>"$FAKE/touched.log"
  done
fi
cat "$FAKE/verify-$kind.out"
exit "$(cat "$FAKE/verify-$kind.status")"
'
FAKE_RUN='#!/usr/bin/env bash
echo "run.sh $PWD" >>"$FAKE/run.log"
cat "$FAKE/run.out"
exit "$(cat "$FAKE/run.status")"
'

CASE=0
# new_case: a fresh fixture repo ($repo, on master) with a worktree $wt on branch pkg holding two commits
# ("First change", "Second change"); fake state in $FAKE.
new_case() {
  CASE=$((CASE + 1))
  rm -rf "$WORK/target" "$FAKE"
  mkdir -p "$FAKE"
  repo="$(make_fixture_repo)"
  mkdir -p "$repo/crates/oh3-app/src" "$repo/crates/oh3-core/src"
  echo 'fn main() {}' >"$repo/crates/oh3-app/src/main.rs"
  echo 'pub fn lib() {}' >"$repo/crates/oh3-core/src/lib.rs"
  mkdir -p "$repo/crates/oh3-core/tests" "$repo/crates/oh3-app/examples/demo"
  echo '// test' >"$repo/crates/oh3-core/tests/t.rs"
  echo 'fn main() {}' >"$repo/crates/oh3-app/examples/demo/main.rs"
  mkdir -p "$repo/crates/oh3-app/src/bin"
  echo 'fn main() {}' >"$repo/crates/oh3-app/src/bin/tool.rs"
  # a target at a non-standard path with a space (a custom `path =`): only cargo metadata names it, and as one path
  mkdir -p "$repo/crates/oh3-core/odd dir"
  echo '// test' >"$repo/crates/oh3-core/odd dir/entry.rs"
  printf '%s' "$FAKE_VERIFY" >"$repo/.claude/scripts/verify.sh"
  printf '%s' "$FAKE_RUN" >"$repo/.claude/scripts/tests/run.sh"
  printf 'one\ntwo\nthree\n' >"$repo/f.txt"
  git -C "$repo" add -A
  git -C "$repo" commit -q -m "fixture fakes"
  wt="$WORK/wt-$CASE"
  git -C "$repo" worktree add -q -b pkg "$wt" master
  wt="$(cd "$wt" && pwd -P)"
  # outside the worktree, in a sibling whose name starts with the worktree's: a prefix match without the slash takes it
  outside="${wt}x/crates/x.rs"
  mkdir -p "$(dirname "$outside")"
  echo '// outside the worktree' >"$outside"
  touch -d 2000-01-01 "$outside"
  echo "$outside" >"$FAKE/outside"
  repo="$(cd "$repo" && pwd -P)"
  commit_wt crates/oh3-core/src/a.rs 'fn a() {}' "First change"
  commit_wt crates/oh3-core/src/b.rs 'fn b() {}' "Second change"
  printf '%s\n' 'log=/x' 'packages: oh3-core' 'Summary [   0.020s] 12 tests run: 12 passed, 0 skipped' 'doc: OK' 'verify: OK' >"$FAKE/verify-changed.out"
  echo 0 >"$FAKE/verify-changed.status"
  printf '%s\n' 'log=/x' 'Summary [   2.000s] 3 tests run: 3 passed, 0 skipped' 'verify: OK' >"$FAKE/verify-ui.out"
  echo 0 >"$FAKE/verify-ui.status"
  printf '%s\n' '=== test-a.sh' 'PASS a' 'script-tests: OK' >"$FAKE/run.out"
  echo 0 >"$FAKE/run.status"
}
# commit_wt <path> <content> <subject> [<mode>]: a commit on the worktree's branch.
commit_wt() {
  mkdir -p "$(dirname "$wt/$1")"
  printf '%s\n' "$2" >"$wt/$1"
  chmod "${4:-644}" "$wt/$1"
  git -C "$wt" add -A
  git -C "$wt" commit -q -m "$3"
}
mp() { bash "$repo/.claude/scripts/merge-package.sh" "$@"; }
# Without a worktree argument the script's cwd must not be a repository that matters: a broken guard would act on it.
mp_nowhere() { (cd "$WORK" && bash "$repo/.claude/scripts/merge-package.sh" "$@"); }
head_of() { git -C "$1" rev-parse "$2"; }
expect_same() { # <case> <got> <wanted>
  if [ "$2" = "$3" ]; then pass "$1"; else fail "$1" "got '$2', wanted '$3'"; fi
}
expect_log_has() { # <case> <file> <fixed string>
  if grep -qF -- "$3" "$2" 2>/dev/null; then pass "$1"; else fail "$1" "$2 lacks '$3' ($(tr '\n' ';' <"$2" 2>/dev/null))"; fi
}
expect_no_file() { # <case> <file>
  if [ -e "$2" ]; then fail "$1" "$2 exists"; else pass "$1"; fi
}
run_log() { sed -n 's/^log=//p' "$WORK/out"; } # the log file the last run printed
no_step_file() { # <case>: no <log>.step file is left behind
  if compgen -G "$WORK/target/agent-logs/*.step" >/dev/null; then fail "$1" "left $(ls "$WORK"/target/agent-logs/*.step)"; else pass "$1"; fi
}
no_rebase() { # <case> <worktree>: no rebase in progress, branch checked out, tree clean
  local gd
  gd="$(git -C "$2" rev-parse --git-dir)"
  if [ -e "$gd/rebase-merge" ] || [ -e "$gd/rebase-apply" ]; then fail "$1" "a rebase is still in progress"; return; fi
  expect_same "$1" "$(git -C "$2" rev-parse --abbrev-ref HEAD):$(git -C "$2" status --short)" "pkg:"
}

# --- refusals (exit 3)
new_case
expect_exit "usage: no worktree argument exits 3" 3 mp_nowhere
expect_out_has "usage: no worktree argument prints the usage" "usage: merge-package.sh <worktree>"
expect_exit "usage: unknown option exits 3" 3 mp "$wt" --bogus
new_case
echo scratch >"$wt/untracked.txt"
expect_exit "refuses a worktree with an untracked file: exit 3" 3 mp "$wt"
expect_out_has "refuses a worktree with an untracked file: says why" "not clean"
expect_no_file "refuses a worktree with an untracked file: nothing ran" "$FAKE/cargo.log"
new_case
echo '// edit' >>"$wt/crates/oh3-core/src/a.rs"
expect_exit "refuses a worktree with a modified file: exit 3" 3 mp "$wt"
new_case
expect_exit "refuses a directory that does not exist: exit 3" 3 mp "$WORK/nothing-here"
expect_out_has "refuses a directory that does not exist: says why" "no such directory"
new_case
git -C "$wt" checkout -q --detach
expect_exit "refuses a detached worktree: exit 3" 3 mp "$wt"
expect_out_has "refuses a detached worktree: says why" "detached HEAD"
new_case
expect_exit "help: exit 0" 0 mp_nowhere --help
expect_out "help: prints the usage line" "#   merge-package.sh <worktree> [--expect-tests N] [--no-ui] [--display N]"
expect_out_lacks "help: stops at the header" "set -u"
new_case
mkdir "$WORK/plain"
expect_exit "refuses a directory that is no worktree: exit 3" 3 mp "$WORK/plain"
expect_out_has "refuses a directory that is no worktree: says why" "not a worktree of this repository"
new_case
expect_exit "refuses the main checkout itself: exit 3" 3 mp "$repo"
new_case
other="$(make_fixture_repo)"
git -C "$other" worktree add -q -b foreign "$WORK/foreign-wt" master
expect_exit "refuses another repository's worktree: exit 3" 3 mp "$WORK/foreign-wt"
new_case
git -C "$repo" checkout -q -b side
expect_exit "refuses a main checkout not on master: exit 3" 3 mp "$wt"
expect_out_has "refuses a main checkout not on master: says why" "not on master"
new_case
echo '// edit' >>"$repo/f.txt"
expect_exit "refuses a main checkout with a modified tracked file: exit 3" 3 mp "$wt"
expect_out_has "refuses a main checkout with a modified tracked file: says why" "modified tracked files"
new_case
lockdir="$repo/.git/merge-package.lock"
mkdir "$lockdir"
echo $$ >"$lockdir/pid"
expect_exit "refuses while another merge holds the lock: exit 4" 4 mp "$wt"
expect_out_has "refuses while another merge holds the lock: names the holder" "(pid $$)"
expect_out_lacks "refuses while another merge holds the lock: a running holder is not called stale" "not running"
expect_same "refuses while another merge holds the lock: lock stays" "$(cat "$lockdir/pid")" "$$"
expect_no_file "refuses while another merge holds the lock: nothing ran" "$FAKE/cargo.log"
expect_exit "the lock is shared across target dirs: exit 4" 4 env CARGO_TARGET_DIR="$WORK/another-target" bash "$repo/.claude/scripts/merge-package.sh" "$wt"
new_case
lockdir="$repo/.git/merge-package.lock"
dead="$(bash -c 'echo $$')"
mkdir "$lockdir"
echo "$dead" >"$lockdir/pid"
expect_exit "a lock whose holder is gone: exit 4" 4 mp "$wt"
expect_out_has "a lock whose holder is gone: says how to clear it" "(holder $dead not running; remove $lockdir)"
expect_no_file "a lock whose holder is gone: nothing ran" "$FAKE/cargo.log"

# --- git errors fail closed
new_case
git -C "$repo" config core.bare true
expect_exit "refuses when git cannot tell: core.bare=true: exit 3" 3 mp "$wt"
expect_no_file "refuses when git cannot tell: core.bare=true, nothing ran" "$FAKE/cargo.log"
new_case
printf 'garbage' >"$repo/.git/worktrees/$(basename "$wt")/index"
expect_exit "refuses a worktree whose git status fails: exit 3" 3 mp "$wt"
new_case
printf 'garbage' >"$repo/.git/index"
expect_exit "refuses a main checkout whose git status fails: exit 3" 3 mp "$wt"
expect_no_file "refuses a main checkout whose git status fails: nothing ran" "$FAKE/cargo.log"

# --- option values and the caller's git environment
new_case
expect_exit "option: --expect-tests without a value exits 3" 3 mp "$wt" --expect-tests
expect_exit "option: --expect-tests taking the next option exits 3" 3 mp "$wt" --expect-tests --no-ui
expect_exit "option: --expect-tests with a non-number exits 3" 3 mp "$wt" --expect-tests many
expect_exit "option: --display without a value exits 3" 3 mp "$wt" --display
expect_exit "option: --display with an empty value exits 3" 3 mp "$wt" --display ""
expect_exit "option: --display with a non-number exits 3" 3 mp "$wt" --display 9x
expect_no_file "option: refused values start nothing" "$FAKE/cargo.log"
for var in GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_COMMON_DIR; do
  new_case
  expect_exit "environment: $var of the caller is ignored: exit 0" 0 env "$var=$WORK/nowhere" bash "$repo/.claude/scripts/merge-package.sh" "$wt" --no-ui
done

# --- autosquash
new_case
commit_wt f.txt $'ONE\ntwo\nthree' "Edit f first"
commit_wt f.txt $'ONE-other\ntwo\nthree' "Edit f again"
git -C "$wt" commit -q --allow-empty -m "unrelated"
printf 'TWO\n' >"$wt/f.txt"
git -C "$wt" add -A
git -C "$wt" commit -q -m "fixup! Edit f first"
before="$(head_of "$wt" HEAD)"
expect_exit "autosquash conflict: exit 1" 1 mp "$wt"
expect_last "autosquash conflict: last line" "merge-package: FAILED (autosquash)"
expect_out "autosquash conflict: tells how to regroup" "rebase onto master stopped (conflict): see the delegate skill, Merge (squash on the old base, then rebase onto master by hand), then run merge-package.sh again"
expect_same "autosquash conflict: branch unchanged" "$(head_of "$wt" HEAD)" "$before"
no_rebase "autosquash conflict: rebase aborted, branch checked out" "$wt"
expect_no_file "autosquash conflict: lock released" "$repo/.git/merge-package.lock"
expect_no_file "autosquash conflict: nothing after it ran" "$FAKE/verify.log"
expect_log_has "autosquash conflict: the log keeps the step's output" "$(run_log)" "=== autosquash"
expect_log_has "autosquash conflict: the log keeps the conflict" "$(run_log)" "CONFLICT"
no_step_file "autosquash conflict: no .step file is left"

# --- every commit compiles
new_case
echo "First change" >"$FAKE/check-fails-on"
before="$(head_of "$wt" HEAD)"
expect_exit "non-compiling commit: exit 1" 1 mp "$wt"
expect_last "non-compiling commit: last line" "merge-package: FAILED (compile)"
expect_out_has "non-compiling commit: names the commit" "First change"
expect_out_lacks "non-compiling commit: not the branch tip" "Second change"
expect_out_has "non-compiling commit: shows the compiler output" "error[E0425]"
expect_same "non-compiling commit: branch unchanged" "$(head_of "$wt" HEAD)" "$before"
no_rebase "non-compiling commit: rebase aborted, branch checked out" "$wt"
expect_no_file "non-compiling commit: verify did not run" "$FAKE/verify.log"
expect_log_has "non-compiling commit: the log keeps the step's output" "$(run_log)" "=== compile"
expect_log_has "non-compiling commit: the log keeps the compiler output" "$(run_log)" "error[E0425]"
no_step_file "non-compiling commit: no .step file is left"

new_case
expect_exit "every commit is checked: success exit 0" 0 mp "$wt"
expect_log_has "every commit is checked: first commit" "$FAKE/cargo.log" "check -q --all-targets @First change"
expect_log_has "every commit is checked: second commit" "$FAKE/cargo.log" "check -q --all-targets @Second change"
expect_log_has "the bin crate's main.rs is touched before the worktree's verify" "$FAKE/touched.log" "touched crates/oh3-app/src/main.rs"
expect_log_has "the lib crate's lib.rs is touched before the worktree's verify" "$FAKE/touched.log" "touched crates/oh3-core/src/lib.rs"
expect_log_has "an integration test file is touched before the worktree's verify" "$FAKE/touched.log" "touched crates/oh3-core/tests/t.rs"
expect_log_has "an example's main.rs is touched before the worktree's verify" "$FAKE/touched.log" "touched crates/oh3-app/examples/demo/main.rs"
expect_log_has "a src/bin target is touched before the worktree's verify" "$FAKE/touched.log" "touched crates/oh3-app/src/bin/tool.rs"
expect_log_has "a target at a non-standard path with a space is touched before the worktree's verify" "$FAKE/touched.log" "touched crates/oh3-core/odd dir/entry.rs"
if [ -z "$(find "$outside" -newermt 2001-01-01)" ]; then pass "a target outside the worktree keeps its mtime"; else fail "a target outside the worktree keeps its mtime" "touched"; fi

# cargo metadata succeeds with a warning on stderr: the warning is no part of the JSON, the targets are touched
new_case
touch "$FAKE/metadata-warns"
expect_exit "cargo metadata with a warning: exit 0" 0 mp "$wt"
expect_log_has "cargo metadata with a warning: the targets are touched" "$FAKE/touched.log" "touched crates/oh3-core/src/lib.rs"

# cargo metadata fails: no verify without the touch
new_case
touch "$FAKE/metadata-fails"
expect_exit "failing cargo metadata: exit 1" 1 mp "$wt"
expect_out "failing cargo metadata: names the step" "merge-package: FAILED (touch)"
expect_out_has "failing cargo metadata: cargo's own error is shown" "error: failed to parse manifest"
expect_no_file "failing cargo metadata: verify did not run" "$FAKE/verify.log"

# cargo metadata lists no target: no verify without the touch
new_case
touch "$FAKE/metadata-empty"
expect_exit "cargo metadata without targets: exit 1" 1 mp "$wt"
expect_out "cargo metadata without targets: names the step" "merge-package: FAILED (touch)"
expect_no_file "cargo metadata without targets: verify did not run" "$FAKE/verify.log"

# cargo metadata lists targets, but none under the worktree: no verify without the touch
new_case
touch "$FAKE/metadata-outside-only"
expect_exit "no target under the worktree: exit 1" 1 mp "$wt"
expect_out "no target under the worktree: names the step" "merge-package: FAILED (touch)"
expect_no_file "no target under the worktree: verify did not run" "$FAKE/verify.log"

# --- verify checks the formatting of the branch (--no-fmt) instead of applying it
new_case
mp "$wt" --no-ui >"$WORK/out" 2>&1
expect_log_has "verify is called with --changed --no-fmt" "$FAKE/verify.log" "verify $wt --changed --no-fmt"

# --- verify --changed
new_case
printf '%s\n' 'Summary [   0.100s] 2 tests run: 1 passed, 1 failed, 0 skipped' 'verify: FAILED (tests)' >"$FAKE/verify-changed.out"
echo 1 >"$FAKE/verify-changed.status"
before="$(head_of "$repo" master)"
expect_exit "verify failure: exit 1" 1 mp "$wt"
expect_last "verify failure: last line" "merge-package: FAILED (verify)"
expect_out_has "verify failure: shows the verify tail" "verify: FAILED (tests)"
expect_out_lacks "verify failure: no formatting hint for a test failure" "the branch is not formatted"
expect_same "verify failure: master untouched" "$(head_of "$repo" master)" "$before"
if grep -q -- '--ui' "$FAKE/verify.log"; then fail "verify failure: ui did not run" "$(cat "$FAKE/verify.log")"; else pass "verify failure: ui did not run"; fi

new_case
printf '%s\n' 'Diff in /x/src/a.rs:1:' 'verify: FAILED (formatting)' >"$FAKE/verify-changed.out"
echo 1 >"$FAKE/verify-changed.status"
expect_exit "verify formatting failure: exit 1" 1 mp "$wt"
expect_out "verify formatting failure: says how to fix it" "the branch is not formatted: run cargo fmt in the worktree, commit it as a fixup!, run merge-package.sh again"
expect_last "verify formatting failure: last line" "merge-package: FAILED (verify)"

new_case
printf '%s\n' 'verify: no package changed against master' 'verify: INCOMPLETE (nothing selected)' >"$FAKE/verify-changed.out"
echo 2 >"$FAKE/verify-changed.status"
expect_exit "verify nothing selected: counts as skipped, exit 0" 0 mp "$wt"
expect_out "verify nothing selected: reported as skipped" "verify: skipped (nothing selected)"
expect_same "verify nothing selected: master fast-forwarded" "$(head_of "$repo" master)" "$(head_of "$wt" HEAD)"

new_case
printf '%s\n' 'verify: INCOMPLETE (clippy skipped; tests passed)' >"$FAKE/verify-changed.out"
echo 2 >"$FAKE/verify-changed.status"
expect_exit "verify incomplete for another reason: exit 1" 1 mp "$wt"
expect_last "verify incomplete for another reason: last line" "merge-package: FAILED (verify)"

new_case
expect_exit "verify OK: success" 0 mp "$wt"
expect_out "verify OK: prints the test count" "tests: 12"
expect_log_has "verify OK: ran the worktree's own copy" "$FAKE/verify.log" "verify $wt --changed"
expect_out "verify OK: prints the window test count" "ui: OK (display :90, 3 tests)"
runlog="$(sed -n 's/^log=//p' "$WORK/out")"
expect_log_has "verify OK: the log keeps the verify output" "$runlog" "12 tests run: 12 passed"
expect_log_has "verify OK: the log keeps the window tests' output" "$runlog" "3 tests run: 3 passed"

new_case
expect_exit "test count as expected: exit 0" 0 mp "$wt" --expect-tests 12
new_case
before="$(head_of "$repo" master)"
expect_exit "test count differs: exit 1" 1 mp "$wt" --expect-tests 13
expect_last "test count differs: last line" "merge-package: FAILED (test count 12, expected 13)"
expect_same "test count differs: master untouched" "$(head_of "$repo" master)" "$before"
new_case
printf '%s\n' 'verify: no package changed against master' 'verify: INCOMPLETE (nothing selected)' >"$FAKE/verify-changed.out"
echo 2 >"$FAKE/verify-changed.status"
expect_exit "test count expected but verify skipped: exit 1" 1 mp "$wt" --expect-tests 5
expect_last "test count expected but verify skipped: last line" "merge-package: FAILED (test count none, expected 5)"

# --- script tests, shellcheck, modes: only when .claude/scripts changed
new_case
expect_exit "crates-only branch: exit 0" 0 mp "$wt"
expect_no_file "crates-only branch: script tests did not run" "$FAKE/run.log"
expect_no_file "crates-only branch: shellcheck did not run" "$FAKE/shellcheck.log"

new_case
commit_wt .claude/scripts/foo.sh $'#!/usr/bin/env bash\nexit 0' "Add foo" 755
expect_exit "scripts branch: exit 0" 0 mp "$wt"
expect_log_has "scripts branch: run.sh of the worktree ran" "$FAKE/run.log" "run.sh $wt"
expect_log_has "scripts branch: the log keeps the script tests' output" "$(sed -n 's/^log=//p' "$WORK/out")" "PASS a"
expect_log_has "scripts branch: shellcheck with source path" "$FAKE/shellcheck.log" "-x -P SCRIPTDIR"
expect_log_has "scripts branch: shellcheck covers the new script" "$FAKE/shellcheck.log" "foo.sh"
expect_log_has "scripts branch: shellcheck covers tests/*.sh" "$FAKE/shellcheck.log" "tests/run.sh"
expect_log_has "scripts branch: shellcheck covers lib/*.sh" "$FAKE/shellcheck.log" "lib/common.sh"

new_case
commit_wt .claude/scripts/foo.sh $'#!/usr/bin/env bash\nexit 0' "Add foo" 755
printf '%s\n' '=== test-a.sh' 'FAIL a: broken' 'script-tests: FAILED (test-a.sh)' >"$FAKE/run.out"
echo 1 >"$FAKE/run.status"
before="$(head_of "$repo" master)"
expect_exit "script tests fail: exit 1" 1 mp "$wt"
expect_last "script tests fail: last line" "merge-package: FAILED (script tests)"
expect_out_has "script tests fail: shows their tail" "FAIL a: broken"
expect_same "script tests fail: master untouched" "$(head_of "$repo" master)" "$before"

new_case
commit_wt .claude/scripts/foo.sh $'#!/usr/bin/env bash\nexit 0' "Add foo" 755
printf '%s\n' '=== test-a.sh' 'PASS a' >"$FAKE/run.out"
expect_exit "script tests without the OK line: exit 1" 1 mp "$wt"
expect_last "script tests without the OK line: last line" "merge-package: FAILED (script tests)"

new_case
commit_wt .claude/scripts/foo.sh $'#!/usr/bin/env bash\nexit 0' "Add foo" 755
echo 1 >"$FAKE/shellcheck.status"
expect_exit "shellcheck finds something: exit 1" 1 mp "$wt"
expect_last "shellcheck finds something: last line" "merge-package: FAILED (shellcheck)"
expect_out_has "shellcheck finds something: shows it" "SC2086"
expect_log_has "shellcheck finds something: the log keeps the step's output" "$(run_log)" "=== shellcheck"
expect_log_has "shellcheck finds something: the log keeps the findings" "$(run_log)" "SC2086"
no_step_file "shellcheck finds something: no .step file is left"

new_case
commit_wt .claude/scripts/foo.sh $'#!/usr/bin/env bash\nexit 0' "Add foo" 644
expect_exit "script without the executable bit: exit 1" 1 mp "$wt"
expect_last "script without the executable bit: last line" "merge-package: FAILED (script modes)"
expect_out_has "script without the executable bit: names it" ".claude/scripts/foo.sh"
expect_log_has "script without the executable bit: the log keeps the step" "$(run_log)" "=== script modes"
expect_log_has "script without the executable bit: the log keeps the bad file" "$(run_log)" ".claude/scripts/foo.sh"

new_case
commit_wt .claude/scripts/tests/test-x.sh $'#!/usr/bin/env bash\nexit 0' "Add a test" 644
expect_exit "a test file without the executable bit: exit 1" 1 mp "$wt"
expect_last "a test file without the executable bit: last line" "merge-package: FAILED (script modes)"
expect_out_has "a test file without the executable bit: names it" ".claude/scripts/tests/test-x.sh"
expect_out_has "a test file without the executable bit: gives the remedy" "git add --chmod=+x"

new_case
commit_wt .claude/scripts/tests/run.sh "${FAKE_RUN%$'\n'}" "Rewrite run.sh" 644
expect_exit "tests/run.sh without the executable bit: exit 1" 1 mp "$wt"
expect_last "tests/run.sh without the executable bit: last line" "merge-package: FAILED (script modes)"
expect_out_has "tests/run.sh without the executable bit: names it" ".claude/scripts/tests/run.sh"

# --- the log of a run that went well holds every step's output
new_case
commit_wt .claude/scripts/foo.sh $'#!/usr/bin/env bash\nexit 0' "Add foo" 755
expect_exit "log of a good run: exit 0" 0 mp "$wt"
runlog="$(run_log)"
for step in autosquash compile verify "script tests" shellcheck "script modes" ui merge; do
  expect_log_has "log of a good run: has the step $step" "$runlog" "=== $step"
done
expect_log_has "log of a good run: compile output" "$runlog" "cargo check -q --all-targets"
expect_log_has "log of a good run: script modes line" "$runlog" "script modes: OK"
expect_log_has "log of a good run: merge output" "$runlog" "Fast-forward"
no_step_file "log of a good run: no .step file is left"

# --- ui
new_case
expect_exit "ui: default display, exit 0" 0 mp "$wt"
expect_log_has "ui: default display is 90" "$FAKE/verify.log" "verify $wt --ui --display 90"
new_case
expect_exit "ui: --display 96, exit 0" 0 mp "$wt" --display 96
expect_log_has "ui: --display is passed on" "$FAKE/verify.log" "verify $wt --ui --display 96"
new_case
expect_exit "--no-ui: exit 0" 0 mp "$wt" --no-ui
expect_out_lacks "--no-ui: no ui call" "ui:"
if grep -q -- '--ui' "$FAKE/verify.log"; then fail "--no-ui: verify was not called with --ui" "$(cat "$FAKE/verify.log")"; else pass "--no-ui: verify was not called with --ui"; fi
new_case
printf '%s\n' 'FAIL [ 0.5s] oh3-app::window_smoke x' 'verify: FAILED (tests)' >"$FAKE/verify-ui.out"
echo 1 >"$FAKE/verify-ui.status"
before="$(head_of "$repo" master)"
expect_exit "ui failure: exit 1" 1 mp "$wt"
expect_last "ui failure: last line" "merge-package: FAILED (ui)"
expect_same "ui failure: master untouched" "$(head_of "$repo" master)" "$before"
expect_log_has "ui failure: the log keeps the step's output" "$(run_log)" "window_smoke"

new_case
echo "$repo" >"$FAKE/move-master"
expect_exit "merge fails (master moved): exit 1" 1 mp "$wt" --no-ui
expect_last "merge fails (master moved): last line" "merge-package: FAILED (merge)"
expect_log_has "merge fails (master moved): the log keeps the step" "$(run_log)" "=== merge"
expect_log_has "merge fails (master moved): the log keeps git's message" "$(run_log)" "fast-forward"
no_step_file "merge fails (master moved): no .step file is left"

# --- success
new_case
echo scratch >"$repo/untracked.txt"
expect_exit "success: exit 0" 0 mp "$wt"
short="$(git -C "$repo" rev-parse --short HEAD)"
expect_last "success: last line" "merge-package: OK pkg $short"
expect_same "success: master fast-forwarded to the branch head" "$(head_of "$repo" master)" "$(head_of "$wt" HEAD)"
expect_same "success: both commits arrived" "$(git -C "$repo" log --format=%s -2 | tr '\n' ',')" "Second change,First change,"
expect_no_file "success: lock released" "$repo/.git/merge-package.lock"

new_case
commit_wt crates/oh3-core/src/b.rs 'fn b() { 2; }' "squash! Second change"
# no editor the user would have: any editor of the caller fails
expect_exit "squash: a squash! commit does not need an editor: exit 0" 0 env GIT_EDITOR=false EDITOR=false VISUAL=false bash "$repo/.claude/scripts/merge-package.sh" "$wt"
expect_same "squash: squashed into its commit before the merge" "$(git -C "$repo" log --format=%s master -3 | tr '\n' ',')" "Second change,First change,fixture fakes,"

new_case
commit_wt crates/oh3-core/src/a.rs 'fn a() { 1; }' "fixup! First change"
expect_exit "fixup: exit 0" 0 mp "$wt"
expect_same "fixup: squashed into its commit before the merge" "$(git -C "$repo" log --format=%s master -4 | tr '\n' ',')" "Second change,First change,fixture fakes,fixture,"

finish
