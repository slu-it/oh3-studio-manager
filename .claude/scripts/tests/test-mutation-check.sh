#!/usr/bin/env bash
# test-mutation-check.sh — tests mutation-check.sh's pre-check, two passes, digest and --rerun in a fixture repo with a
# fake cargo.
#
# The fake cargo answers `metadata` (two packages, oh3-app depends on oh3-core), `mutants --version`,
# `nextest --version`, `nextest run …` (pre-check: output from $FAKE/nextest.out, status from $FAKE/nextest.status;
# a run without --no-run moves the fake clock by $FAKE/nextest.seconds) and `mutants …`: call N records its arguments
# ($FAKE/callN/args), the files that were in <--output>/mutants.out when it started ($FAKE/callN/in/) and the run's
# phase, then writes $FAKE/mN.{caught,missed,unviable,timeout} into <--output>/mutants.out as cargo-mutants does (an
# existing mutants.out moves to mutants.out.old; with --iterate previously_caught.txt = the earlier caught lists) and
# exits with $FAKE/mN.status. A fake `date` makes `date +%s` the fake clock, a fake `pgrep` shows only the cargo-mutants
# stand-ins listed in $FAKE/cargo-mutants.pids, never a real run. Line forms are cargo-mutants' own.
# shellcheck disable=SC2016,SC2119,SC2317  # helpers are called indirectly
set -u
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

FAKE="$WORK/fake"
export FAKE
repo=""
export repo
export OH3_MUTANTS_TMP="$WORK/copies"
export OH3_MAX_MUTATION_RUNS=99
export OH3_WAIT_ROUNDS=1 OH3_WAIT_STEP=0.1
fake_bin date <<'F'
#!/usr/bin/env bash
if [ "${1:-}" = "+%s" ]; then cat "$FAKE/clock"; exit 0; fi
exec /usr/bin/date "$@"
F
# The production script counts live runs by `pgrep -x cargo-mutants`, which also finds a real run of the machine (a
# spiker, another agent): only the pids in $FAKE/cargo-mutants.pids (stand-ins the case starts) are visible here.
# Any other pgrep call is refused: the script makes no other.
fake_bin pgrep <<'F'
#!/usr/bin/env bash
if [ "$*" != "-x cargo-mutants" ]; then echo "fake pgrep: unexpected arguments: $*" >&2; exit 2; fi
[ -s "$FAKE/cargo-mutants.pids" ] || exit 1
cat "$FAKE/cargo-mutants.pids"
F
fake_bin cargo <<'F'
#!/usr/bin/env bash
sub="$1"
latest="$CARGO_TARGET_DIR/agent-logs/mutants/latest"
case "$sub" in
  metadata) cat "$FAKE/metadata.json"; exit 0 ;;
  nextest)
    [ "${2:-}" = "--version" ] && { echo "cargo-nextest 0.9.100"; exit 0; }
    echo "$* DISPLAY=${DISPLAY:-} phase=$(cat "$latest/phase" 2>/dev/null)" >>"$FAKE/nextest.calls"
    case " $* " in
      *" --no-run "*) [ -f "$FAKE/build.out" ] && cat "$FAKE/build.out"
        [ -f "$FAKE/build.status" ] && exit "$(cat "$FAKE/build.status")"; exit 0 ;;
    esac
    if [ -f "$FAKE/hold" ]; then
      touch "$FAKE/waiting"
      timeout 30 bash -c 'until [ -f "$1" ]; do sleep 0.1; done' _ "$FAKE/release"
    fi
    echo $(( $(cat "$FAKE/clock") + $(cat "$FAKE/nextest.seconds") )) >"$FAKE/clock"
    cat "$FAKE/nextest.out"
    exit "$(cat "$FAKE/nextest.status")" ;;
  mutants)
    [ "${2:-}" = "--version" ] && { echo "cargo-mutants 27.1.0"; exit 0; }
    n=$(( $(find "$FAKE" -maxdepth 1 -name 'call*' | wc -l) + 1 ))
    d="$FAKE/call$n"; mkdir -p "$d/in"
    echo "$*" >"$d/args"
    out=""; prev=""
    for a in "$@"; do [ "$prev" = --output ] && out="$a"; prev="$a"; done
    if [ -d "$out/mutants.out" ]; then
      cp "$out/mutants.out"/* "$d/in/" 2>/dev/null
      rm -rf "$out/mutants.out.old"; mv "$out/mutants.out" "$out/mutants.out.old"
    fi
    run="$out"; [ "$(basename "$out")" = pass2 ] && run="$(dirname "$out")"
    cat "$run/phase" >"$d/phase" 2>/dev/null
    # m<n>.nomutants: what cargo-mutants printed when it found nothing to mutate; it writes no mutants.out then
    # (measured on the real tool: the log is just " INFO No mutants to filter", exit 0)
    [ -f "$FAKE/m$n.nomutants" ] && { cat "$FAKE/m$n.nomutants"; exit "$(cat "$FAKE/m$n.status" 2>/dev/null || echo 0)"; }
    mkdir -p "$out/mutants.out"
    for k in caught missed unviable timeout; do
      : >"$out/mutants.out/$k.txt"
      [ -f "$FAKE/m$n.$k" ] && cat "$FAKE/m$n.$k" >>"$out/mutants.out/$k.txt"
    done
    case " $* " in *" --iterate "*) cat "$d/in/caught.txt" "$d/in/previously_caught.txt" 2>/dev/null \
      | sort -u >"$out/mutants.out/previously_caught.txt" ;; esac
    [ -f "$FAKE/m$n.edit" ] && echo edited >>"$repo/$(cat "$FAKE/m$n.edit")"
    [ -f "$FAKE/m$n.create" ] && echo new >"$repo/$(cat "$FAKE/m$n.create")"
    [ -f "$FAKE/m$n.log" ] && cat "$FAKE/m$n.log"
    [ -f "$FAKE/m$n.status" ] && exit "$(cat "$FAKE/m$n.status")"
    exit 0 ;;
esac
exit 0
F

PASS_LOG='        Starting 2 tests across 1 binary
     Summary [   0.020s] 2 tests run: 2 passed, 0 skipped'
FAIL_LOG='        FAIL [   0.053s] (1/2) oh3-core booking::tests::overlaps
     Summary [   0.100s] 2 tests run: 1 passed, 1 failed, 0 skipped'
CORE=crates/oh3-core/src/a.rs
APP=crates/oh3-app/src/b.rs
# Mutant lines as cargo-mutants writes them (path:line:col: text).
core_x="$CORE:5:9: replace f -> bool with true"
core_y="$CORE:6:9: replace g -> bool with false"
core_z="$CORE:7:9: replace h -> u8 with 0"
app_x="$APP:5:9: replace w -> bool with true"
caught_a="$CORE:1:9: replace a -> bool with true"
caught_b="$CORE:2:9: replace b -> bool with true"
unviable_u="$CORE:3:9: replace c -> Foo with Default::default()"

# new_case: a fresh fixture repo ($repo) with two crates (one uncommitted change each) and fake state: a pre-check that
# passes in 10 fake seconds, every cargo-mutants call catching nothing and exiting 0.
new_case() {
  rm -rf "$FAKE" "$OH3_MUTANTS_TMP" "$CARGO_TARGET_DIR/agent-logs/mutants"
  mkdir -p "$FAKE"
  echo 1000000 >"$FAKE/clock"
  echo 10 >"$FAKE/nextest.seconds"
  echo 0 >"$FAKE/nextest.status"
  echo "$PASS_LOG" >"$FAKE/nextest.out"
  repo="$(make_fixture_repo)"
  printf '#!/usr/bin/env bash\nexit 0\n' >"$repo/.claude/scripts/setup-display.sh"
  mkdir -p "$repo/crates/oh3-core/src" "$repo/crates/oh3-app/src" "$repo/.claude/mutants"
  printf 'fn f() {}\n' >"$repo/$CORE"
  printf 'fn w() {}\n' >"$repo/$APP"
  cat >"$FAKE/metadata.json" <<J
{"packages":[
 {"name":"oh3-core","manifest_path":"$repo/crates/oh3-core/Cargo.toml","dependencies":[]},
 {"name":"oh3-app","manifest_path":"$repo/crates/oh3-app/Cargo.toml","dependencies":[{"name":"oh3-core","path":"$repo/crates/oh3-core"}]}
]}
J
  git -C "$repo" add -A
  git -C "$repo" commit -q -m crates
  printf 'fn g() {}\n' >>"$repo/$CORE"
  printf 'fn x() {}\n' >>"$repo/$APP"
}
mc() { (cd "$repo" && bash .claude/scripts/mutation-check.sh --base HEAD -j 1 "$@"); }
canned() { # <call number> <kind> <lines…>: the fake's output for that cargo-mutants call
  local n="$1" k="$2"
  shift 2
  printf '%s\n' "$@" >"$FAKE/m$n.$k"
}
run_of_out() { sed -n 's/^run=//p' "$WORK/out" | head -1; }
ncalls() { find "$FAKE" -maxdepth 1 -name 'call*' | wc -l; }
expect_ncalls() { # <case> <count>
  local n
  n="$(ncalls)"
  if [ "$n" -eq "$2" ]; then pass "$1"; else fail "$1" "cargo mutants ran $n times, wanted $2"; fi
}
call_has() { # <case> <call number> <fixed string in that call's arguments>
  if grep -qF -- "$3" "$FAKE/call$2/args" 2>/dev/null; then pass "$1"; else fail "$1" "call $2 lacks '$3' ($(cat "$FAKE/call$2/args" 2>/dev/null))"; fi
}
call_lacks() { # <case> <call number> <fixed string>
  if grep -qF -- "$3" "$FAKE/call$2/args" 2>/dev/null; then fail "$1" "call $2 has '$3' ($(cat "$FAKE/call$2/args"))"; else pass "$1"; fi
}
in_has() { # <case> <call number> <file> <fixed line that file had when the call started>
  if grep -qxF -- "$4" "$FAKE/call$2/in/$3" 2>/dev/null; then pass "$1"; else fail "$1" "call $2 started without '$4' in $3 ($(head -c 200 "$FAKE/call$2/in/$3" 2>/dev/null))"; fi
}
in_lacks() { # <case> <call number> <file> <fixed line>
  if grep -qxF -- "$4" "$FAKE/call$2/in/$3" 2>/dev/null; then fail "$1" "call $2 started with '$4' in $3"; else pass "$1"; fi
}
nextest_has() { # <case> <fixed string in the nextest calls>
  if grep -qF -- "$2" "$FAKE/nextest.calls" 2>/dev/null; then pass "$1"; else fail "$1" "no nextest call with '$2' ($(cat "$FAKE/nextest.calls" 2>/dev/null))"; fi
}

# --- pre-check
new_case
echo 100 >"$FAKE/nextest.status"
echo "$FAIL_LOG" >"$FAKE/nextest.out"
expect_exit "precheck fails: exit 2" 2 mc
expect_last "precheck fails: last line" "mutation-check: INCOMPLETE (the unmutated tree fails its tests)"
expect_out_has "precheck fails: names the failing test" "FAIL [   0.053s] (1/2) oh3-core booking::tests::overlaps"
expect_ncalls "precheck fails: no mutant is built" 0
mc --wait "$(run_of_out)" >"$WORK/out" 2>&1
expect_out_has "precheck fails: the digest has a minutes line" "minutes="
expect_out_has "precheck fails: the digest has a linker line" "linker="

new_case
echo 101 >"$FAKE/build.status"
echo 'error[E0599]: no method named `frobnicate` found' >"$FAKE/build.out"
expect_exit "precheck build fails: exit 2" 2 mc
expect_last "precheck build fails: last line" "mutation-check: INCOMPLETE (the unmutated tree does not build)"
expect_out_has "precheck build fails: shows the error" 'error[E0599]: no method named `frobnicate`'
expect_ncalls "precheck build fails: no mutant is built" 0

new_case
expect_exit "precheck ok: exit 0" 0 mc
nextest_has "precheck builds the workspace first" "nextest run --workspace --no-run"
nextest_has "precheck runs every test, none stopping the others" \
  "nextest run --workspace --no-fail-fast --status-level fail --final-status-level fail"
expect_out_has "precheck 10 s: timeout is the 60 s floor" "precheck=10s timeout=60s"
call_has "precheck ok: baseline skipped" 1 "--baseline skip"
call_has "precheck 10 s: mutant timeout 60" 1 "--timeout 60 "
call_lacks "no minimum test timeout" 1 "--minimum-test-timeout"

new_case
echo 30 >"$FAKE/nextest.seconds"
expect_exit "precheck 30 s: exit 0" 0 mc
expect_out_has "precheck 30 s: timeout is three times it" "precheck=30s timeout=90s"
call_has "precheck 30 s: mutant timeout 90" 1 "--timeout 90 "

new_case
echo 100 >"$FAKE/nextest.status"
printf '%s\nthread main panicked: harness blew up\n' "$PASS_LOG" >"$FAKE/nextest.out"
expect_exit "precheck non-zero without a FAIL line: exit 2" 2 mc
expect_out_has "precheck non-zero without a FAIL line: shows the end of the log" "harness blew up"
expect_last "precheck non-zero without a FAIL line: last line" "mutation-check: INCOMPLETE (the unmutated tree fails its tests)"

# --- pass 1
new_case
expect_exit "pass 1: exit 0" 0 mc
call_has "pass 1: tested by its own crate's tests" 1 "--test-workspace=false"
call_has "pass 1: nextest" 1 "--test-tool nextest"
run="$(run_of_out)"
call_has "pass 1: output is the run folder" 1 "--output $run "
expect_out_has "one pass: digest says so" "passes=1"

# --- pass 2
new_case
canned 1 caught "$caught_a" "$caught_b"
canned 1 missed "$core_x" "$core_y" "$app_x"
canned 1 unviable "$unviable_u"
echo 2 >"$FAKE/m1.status"
canned 2 caught "$core_x"
canned 2 missed "$core_y" "$app_x"
echo 2 >"$FAKE/m2.status"
expect_exit "pass 2: survivors exit 1" 1 mc
expect_ncalls "pass 2: runs after a miss in oh3-core" 2
call_has "pass 2: every test of the workspace" 2 "--test-workspace=true"
call_has "pass 2: only what is left" 2 "--iterate"
call_has "pass 2: baseline skipped" 2 "--baseline skip"
call_has "pass 2: same timeout" 2 "--timeout 60 "
run="$(run_of_out)"
call_has "pass 2: own output folder" 2 "--output $run/pass2 "
call_lacks "pass 1: not iterating" 1 "--iterate"
in_has "pass 2 starts with pass 1's caught" 2 caught.txt "$caught_a"
in_has "pass 2 starts with pass 1's caught, all of them" 2 caught.txt "$caught_b"
in_has "pass 2 starts with pass 1's unviable" 2 unviable.txt "$unviable_u"
in_lacks "pass 2 does not start with pass 1's missed as caught" 2 caught.txt "$core_x"
expect_out_has "two passes: digest says so" "passes=2"
expect_out_has "merged digest: caught of both passes, missed of pass 2, unviable of pass 1" \
  "caught=3 missed=2 timeout=0 unviable=1 accepted=0 gaps=0"
expect_out_has "merged digest: lists pass 2's survivor" "$core_y"
expect_out_has "merged digest: lists pass 2's survivor in oh3-app" "$app_x"
expect_out_lacks "merged digest: pass 1's miss that pass 2 caught is no survivor" "$core_x"
expect_out_lacks "merged digest: pass 1's caught are no survivors" "$caught_a"

new_case
canned 1 timeout "$core_z"
echo 3 >"$FAKE/m1.status"
canned 2 caught "$core_z"
expect_exit "pass 2: a timeout in oh3-core, caught by pass 2, exits 0" 0 mc
expect_ncalls "pass 2: runs after a timeout in oh3-core" 2

new_case
canned 1 missed "$core_x"
echo 2 >"$FAKE/m1.status"
echo 100 >"$FAKE/m2.status"
expect_exit "pass 2 broken: exit 2" 2 mc
expect_last "pass 2 broken: last line" "mutation-check: INCOMPLETE (cargo-mutants exited 100)"

new_case
canned 1 missed "$app_x"
echo 2 >"$FAKE/m1.status"
expect_exit "pass 2 skipped: a miss only in oh3-app exits 1" 1 mc
expect_ncalls "pass 2 skipped: a miss only in oh3-app" 1
expect_out_has "pass 2 skipped: its digest says one pass" "passes=1"
expect_out_has "pass 2 skipped: the miss is a survivor" "$app_x"

new_case
canned 1 caught "$caught_a"
expect_exit "pass 2 skipped: nothing missed exits 0" 0 mc
expect_ncalls "pass 2 skipped: nothing missed" 1

new_case
canned 1 missed "$core_x"
echo 1 >"$FAKE/m1.status"
expect_exit "pass 1 broken: exit 2" 2 mc
expect_ncalls "pass 1 broken: no pass 2" 1
expect_last "pass 1 broken: last line" "mutation-check: INCOMPLETE (cargo-mutants exited 1)"

# --- accepted and known gaps apply to the merged lists
new_case
canned 1 missed "$core_x" "$core_y" "$core_z"
echo 2 >"$FAKE/m1.status"
canned 2 caught "$core_x"
canned 2 missed "$core_y" "$core_z"
echo 2 >"$FAKE/m2.status"
printf '%s\t%s\t%s\n' "$CORE" "replace g -> bool with false" "g is never false here" >"$repo/.claude/mutants/accepted.tsv"
printf '%s\t%s\t%s\n' "$CORE" "replace h -> u8 with 0" "no test reaches h" >"$repo/.claude/mutants/gaps.tsv"
expect_exit "accepted and gaps: nothing else survives" 0 mc
expect_out_has "accepted and gaps: counted on pass 2's list" "caught=1 missed=2 timeout=0 unviable=0 accepted=1 gaps=1"
expect_out_has "accepted and gaps: the gap is listed" "--- known gaps (gaps.tsv) ---"
expect_last "accepted and gaps: OK line" "mutation-check: OK (1 caught, 0 unviable, 1 accepted, 1 known gaps)"

new_case
canned 1 missed "$core_x" "$core_y"
echo 2 >"$FAKE/m1.status"
canned 2 caught "$core_x"
canned 2 missed "$core_y"
echo 2 >"$FAKE/m2.status"
printf '%s\t%s\t%s\n' "$CORE" "replace f -> bool with true" "old entry" >"$repo/.claude/mutants/accepted.tsv"
expect_exit "stale entry: the other survivor still fails" 1 mc
expect_out_has "stale entry: an entry pass 2 caught is reported" "--- caught now, so remove their accepted.tsv/gaps.tsv entries ---"
expect_out_has "stale entry: names the mutant" "$core_x"

# --- the window tests
new_case
expect_exit "ui: exit 0" 0 mc --ui --display 94
nextest_has "ui: the pre-check also runs the ignored window tests" "--run-ignored all"
nextest_has "ui: the pre-check runs on the run's display" "DISPLAY=:94"
call_has "ui: pass 1 runs the window tests" 1 "--cargo-test-arg=--run-ignored=all"

new_case
canned 1 missed "$core_x"
echo 2 >"$FAKE/m1.status"
mc --ui --display 94 >"$WORK/out" 2>&1
call_has "ui: pass 2 runs the window tests" 2 "--cargo-test-arg=--run-ignored=all"

new_case
expect_exit "no ui: exit 0" 0 mc
if grep -qF -- "--run-ignored" "$FAKE/nextest.calls" "$FAKE"/call*/args; then fail "no ui: no window tests anywhere" "a call has --run-ignored"; else pass "no ui: no window tests anywhere"; fi

# --- the runner's phases
new_case
canned 1 missed "$core_x"
echo 2 >"$FAKE/m1.status"
mc >"$WORK/out" 2>&1
nextest_has "phase: the pre-check is the precheck phase" "phase=precheck"
if [ "$(cat "$FAKE/call1/phase")" = "pass 1" ]; then pass "phase: pass 1"; else fail "phase: pass 1" "phase was '$(cat "$FAKE/call1/phase")'"; fi
if [ "$(cat "$FAKE/call2/phase")" = "pass 2" ]; then pass "phase: pass 2"; else fail "phase: pass 2" "phase was '$(cat "$FAKE/call2/phase")'"; fi

# --- the rerun command of a failed run
new_case
canned 1 missed "$app_x"
echo 2 >"$FAKE/m1.status"
mc >"$WORK/out" 2>&1
run="$(run_of_out)"
base_hash="$(git -C "$repo" rev-parse HEAD)"
expect_out "failed digest: the complete rerun command" \
  "rerun: .claude/scripts/mutation-check.sh --base $base_hash -j 1 --rerun $run"
expect_out_lacks "failed digest: no file list any more" "rerun only these files"

new_case
canned 1 missed "$app_x"
echo 2 >"$FAKE/m1.status"
mc --ui --display 94 -f "$APP" >"$WORK/out" 2>&1
run="$(run_of_out)"
base_hash="$(git -C "$repo" rev-parse HEAD)"
expect_out "failed digest: the rerun command keeps ui, display and files" \
  "rerun: .claude/scripts/mutation-check.sh --base $base_hash -f $APP -j 1 --ui --display 94 --rerun $run"

# --- --rerun
new_case
canned 1 caught "$caught_a" "$caught_b"
canned 1 missed "$core_x" "$core_y"
canned 1 unviable "$unviable_u"
echo 2 >"$FAKE/m1.status"
canned 2 caught "$core_x"
canned 2 missed "$core_y"
echo 2 >"$FAKE/m2.status"
mc >"$WORK/out" 2>&1
run1="$(run_of_out)"
printf '%s\t%s\t%s\n' "$CORE" "replace a -> bool with true" "old entry" >"$repo/.claude/mutants/accepted.tsv"
canned 3 missed "$core_y"
echo 2 >"$FAKE/m3.status"
canned 4 missed "$core_y"
echo 2 >"$FAKE/m4.status"
expect_exit "rerun: the survivor of the first run still fails" 1 mc --rerun "$run1"
run2="$(run_of_out)"
call_has "rerun: pass 1 iterates" 3 "--iterate"
call_has "rerun: pass 1 is still pass 1" 3 "--test-workspace=false"
in_has "rerun: pass 1 starts with the caught of pass 1 of the run before" 3 caught.txt "$caught_a"
in_has "rerun: pass 1 starts with the caught of pass 2 of the run before" 3 caught.txt "$core_x"
in_has "rerun: pass 1 starts with the unviable of the run before" 3 unviable.txt "$unviable_u"
in_lacks "rerun: pass 1 does not start with a survivor as caught" 3 caught.txt "$core_y"
in_has "rerun: pass 2 starts with the earlier caught list" 4 previously_caught.txt "$core_x"
in_has "rerun: pass 2 starts with the unviable of the run before" 4 unviable.txt "$unviable_u"
expect_out_has "rerun: the digest counts this run's catches and the unviable of the runs before" \
  "caught=0 missed=1 timeout=0 unviable=1 accepted=0 gaps=0"
expect_out "rerun: the earlier catches are counted apart" "carried=3"
expect_out_lacks "rerun: an entry for an earlier catch is no stale hint" "caught now"
expect_out "rerun: the rerun hint names this run" \
  "rerun: .claude/scripts/mutation-check.sh --base $(git -C "$repo" rev-parse HEAD) -j 1 --rerun $run2"
canned 5 missed "$core_y"
echo 2 >"$FAKE/m5.status"
mc --rerun "$run2" >"$WORK/out" 2>&1
in_has "rerun of a rerun: still starts with the unviable of the first run" 5 unviable.txt "$unviable_u"
in_has "rerun of a rerun: starts with every caught" 5 caught.txt "$caught_b"

new_case
expect_exit "rerun: a folder without results is a usage error" 3 mc --rerun "$WORK/nowhere"
expect_out_has "rerun: says what is missing" "--rerun needs a finished run's folder"

new_case
mc >"$WORK/out" 2>&1
if grep -qF -- "--iterate" "$FAKE/call1/args"; then fail "no rerun: pass 1 runs everything" "has --iterate"; else pass "no rerun: pass 1 runs everything"; fi

# --- --wait
new_case
mkdir -p "$WORK/w1"
echo "pass 1" >"$WORK/w1/phase"
echo "3/12 mutants tested" >"$WORK/w1/log"
expect_exit "wait: a running run exits 5" 5 mc --wait "$WORK/w1"
expect_out "wait: names pass 1" "phase: pass 1"
expect_out_has "wait: pass 1's progress" "3/12 mutants tested"
expect_last "wait: still running" "mutation-check: still running (call --wait again)"

mkdir -p "$WORK/w2"
echo "pass 2" >"$WORK/w2/phase"
echo "12/12 mutants tested" >"$WORK/w2/log"
echo "1/2 mutants tested" >"$WORK/w2/log2"
mc --wait "$WORK/w2" >"$WORK/out" 2>&1
expect_out "wait: names pass 2" "phase: pass 2"
expect_out_has "wait: pass 2's progress, not pass 1's" "1/2 mutants tested"
expect_out_lacks "wait: no stale pass 1 progress in pass 2" "12/12"

mkdir -p "$WORK/w3"
echo "precheck" >"$WORK/w3/phase"
mc --wait "$WORK/w3" >"$WORK/out" 2>&1
expect_out "wait: names the pre-check" "phase: precheck"

# --- one run at a time
new_case
runs="$CARGO_TARGET_DIR/agent-logs/mutants"
mkdir -p "$runs/20000101-000000"
(exec -a mutation-check.sh sleep 60) &
sleeper=$!
on_exit "kill $sleeper 2>/dev/null"
sleep 60 &
bystander=$!
on_exit "kill $bystander 2>/dev/null"
echo "$sleeper" >"$runs/20000101-000000/runner.pid"
echo precheck >"$runs/20000101-000000/phase"
export OH3_MAX_MUTATION_RUNS=1
expect_exit "one run at a time: a run in its pre-check counts" 4 mc
expect_out_has "one run at a time: names it" "20000101-000000"
expect_ncalls "one run at a time: nothing started" 0
export OH3_MAX_MUTATION_RUNS=99
mkdir -p "$OH3_MUTANTS_TMP/20000101-000000"
touch -d '10 minutes ago' "$OH3_MUTANTS_TMP/20000101-000000"
expect_exit "live run: the next run goes ahead when more are allowed" 0 mc
if [ -d "$OH3_MUTANTS_TMP/20000101-000000" ]; then pass "live run: its copies are not cleaned up as stray"; else fail "live run: its copies are not cleaned up as stray" "folder removed"; fi
echo "$bystander" >"$runs/20000101-000000/runner.pid"
export OH3_MAX_MUTATION_RUNS=1
expect_exit "one run at a time: a live process that is no runner does not count" 0 mc
export OH3_MAX_MUTATION_RUNS=99
echo 2999999 >"$runs/20000101-000000/runner.pid"
export OH3_MAX_MUTATION_RUNS=1
expect_exit "one run at a time: a dead run's pid does not count" 0 mc
export OH3_MAX_MUTATION_RUNS=99
# a cargo-mutants process (a stand-in with the --output argument of a real run) counts, whoever started it
# Its output goes nowhere and its sleep child is killed with it: a child holding our stdout would keep run.sh waiting.
(exec -a cargo-mutants bash -c 'sleep 60; :' _ --output /elsewhere/20000101-111111) </dev/null >/dev/null 2>&1 &
foreign=$!
on_exit "pkill -P $foreign 2>/dev/null; kill $foreign 2>/dev/null"
timeout 10 bash -c 'until tr "\0" "\n" <"/proc/$1/cmdline" | grep -qx -- --output; do sleep 0.05; done' _ "$foreign"
echo "$foreign" >"$FAKE/cargo-mutants.pids"
echo 2999999 >"$runs/20000101-000000/runner.pid"
export OH3_MAX_MUTATION_RUNS=1
expect_exit "one run at a time: a cargo-mutants process counts" 4 mc
expect_out_has "one run at a time: names the process's run" "20000101-111111"
: >"$FAKE/cargo-mutants.pids"
export OH3_MAX_MUTATION_RUNS=99
echo 0 >"$runs/20000101-000000/exit"
echo "$sleeper" >"$runs/20000101-000000/runner.pid"
export OH3_MAX_MUTATION_RUNS=1
expect_exit "one run at a time: a finished run does not count" 0 mc
export OH3_MAX_MUTATION_RUNS=99

# --- the tree must not change between the pre-check and the last pass
new_case
canned 1 missed "$core_x"
echo 2 >"$FAKE/m1.status"
echo "$CORE" >"$FAKE/m1.edit"
expect_exit "tree changed in pass 1: exit 2" 2 mc
expect_last "tree changed in pass 1: last line" "mutation-check: INCOMPLETE (the tree changed during the run)"
expect_out "tree changed in pass 1: names the phase" "tree changed during: pass 1"
mc --wait "$(run_of_out)" >"$WORK/out" 2>&1
expect_out_has "tree changed in pass 1: the digest has a minutes line" "minutes="
expect_out_has "tree changed in pass 1: the digest has a linker line" "linker="
expect_ncalls "tree changed in pass 1: pass 2 does not start" 1

new_case
canned 1 missed "$core_x"
echo 2 >"$FAKE/m1.status"
echo "$CORE" >"$FAKE/m2.edit"
expect_exit "tree changed in pass 2: exit 2" 2 mc
expect_last "tree changed in pass 2: last line" "mutation-check: INCOMPLETE (the tree changed during the run)"
expect_out "tree changed in pass 2: names the phase" "tree changed during: pass 2"

new_case
echo "$APP" >"$FAKE/m1.edit"
expect_exit "tree changed in the only pass: exit 2" 2 mc
expect_out "tree changed in the only pass: names pass 1" "tree changed during: pass 1"

new_case
echo crates/oh3-app/src/new.rs >"$FAKE/m1.create"
expect_exit "a new untracked file counts as a change" 2 mc
expect_last "a new untracked file: last line" "mutation-check: INCOMPLETE (the tree changed during the run)"

new_case
canned 1 missed "$core_x"
echo 2 >"$FAKE/m1.status"
mc >"$WORK/out" 2>&1
expect_out_lacks "an unchanged tree is not reported" "tree changed"

# --- a detached run is alive while its pre-check runs
new_case
touch "$FAKE/hold"
export OH3_MAX_MUTATION_RUNS=1
mc --detach >"$WORK/out" 2>&1
run="$(run_of_out)"
timeout 30 bash -c 'until [ -f "$1" ]; do sleep 0.1; done' _ "$FAKE/waiting"
expect_exit "detach: a second run is refused while the first tests" 4 mc
touch "$FAKE/release"
OH3_WAIT_ROUNDS=100 OH3_WAIT_STEP=0.2 mc --wait "$run" >"$WORK/out" 2>&1
expect_last "detach: the first run finishes" "mutation-check: OK (0 caught, 0 unviable, 0 accepted, 0 known gaps)"
export OH3_MAX_MUTATION_RUNS=99

# --- --rerun only from this checkout's runs
new_case
canned 1 missed "$app_x"
echo 2 >"$FAKE/m1.status"
mc >"$WORK/out" 2>&1
run="$(run_of_out)"
echo /somewhere/else >"$run/root"
expect_exit "rerun: a run of another checkout is refused" 3 mc --rerun "$run"
expect_out_has "rerun: names the reason" "another checkout"

# a diff with Rust changes in which cargo-mutants finds no mutant (examples, build scripts, comments only)
new_case
echo " INFO No mutants to filter" >"$FAKE/m1.nomutants"
expect_exit "no mutants found: exit 0" 0 mc
expect_last "no mutants found: nothing to mutate" "mutation-check: OK (nothing to mutate)"

new_case
echo "error: something else broke" >"$FAKE/m1.nomutants"
expect_exit "no results without the no-mutants message: exit 2" 2 mc
expect_out_has "no results without the no-mutants message: INCOMPLETE" "INCOMPLETE (no results"

new_case
echo " INFO No mutants to filter" >"$FAKE/m1.nomutants"
echo 1 >"$FAKE/m1.status"
expect_exit "no mutants text but cargo-mutants failed: exit 2" 2 mc
expect_out_has "no mutants text but cargo-mutants failed: INCOMPLETE" "INCOMPLETE (no results"

finish
