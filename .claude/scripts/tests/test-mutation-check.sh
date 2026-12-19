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
# exits with $FAKE/mN.status. A fake `date` makes `date +%s` the fake clock. Line forms are cargo-mutants' own.
# shellcheck disable=SC2016,SC2119,SC2317  # helpers are called indirectly
set -u
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

FAKE="$WORK/fake"
export FAKE
export OH3_MUTANTS_TMP="$WORK/copies"
export OH3_MAX_MUTATION_RUNS=99
export OH3_WAIT_ROUNDS=1 OH3_WAIT_STEP=0.1
fake_bin date <<'F'
#!/usr/bin/env bash
if [ "${1:-}" = "+%s" ]; then cat "$FAKE/clock"; exit 0; fi
exec /usr/bin/date "$@"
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
    mkdir -p "$out/mutants.out"
    for k in caught missed unviable timeout; do
      : >"$out/mutants.out/$k.txt"
      [ -f "$FAKE/m$n.$k" ] && cat "$FAKE/m$n.$k" >>"$out/mutants.out/$k.txt"
    done
    case " $* " in *" --iterate "*) cat "$d/in/caught.txt" "$d/in/previously_caught.txt" 2>/dev/null \
      | sort -u >"$out/mutants.out/previously_caught.txt" ;; esac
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

new_case
printf 'ERROR cargo test failed in an unmutated tree, so no mutants were tested\n' >"$FAKE/m1.log"
echo 4 >"$FAKE/m1.status"
expect_exit "tree changed during the run: exit 2" 2 mc
expect_last "tree changed during the run: last line" "mutation-check: INCOMPLETE (the unmutated tree fails its tests)"

finish
