#!/usr/bin/env bash
# test-prove-red.sh — tests prove-red.sh in a fixture repo whose verify.sh and `cargo nextest list` are fakes.
#
# The fake verify.sh copies $FAKE/canned.log to $FAKE/verify.log, prints `log=<that>`, runs $FAKE/hook (if any),
# prints $FAKE/digest and exits with $FAKE/status. Canned logs have the forms real nextest logs have
# (agent-logs/verify-*.log). The fake cargo prints $FAKE/list.out for `nextest list`.
# shellcheck disable=SC2016,SC2119,SC2317  # backticks in canned logs; the hook runs from a file
set -u
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

FAKE="$WORK/fake"
export FAKE
fake_bin cargo <<'F'
#!/usr/bin/env bash
echo "$*" >>"$FAKE/cargo.args"
if [ "$1 $2" = "nextest list" ] && [ -f "$FAKE/list.out" ]; then cat "$FAKE/list.out"; exit 0; fi
exit 1
F

LIB="crates/oh3-core/src/language.rs"
RED_LOG='        Starting 2 tests across 1 binary
        FAIL [   0.004s] (1/2) oh3-core language::tests::parses::case_1_bcp47
        FAIL [   0.004s] (2/2) oh3-core language::tests::parses::case_2
────────────
     Summary [   0.006s] 2 tests run: 0 passed, 2 failed, 0 skipped
        FAIL [   0.004s] (1/2) oh3-core language::tests::parses::case_1_bcp47
  stdout ───

    running 1 test
    test language::tests::parses::case_1_bcp47 ... FAILED

    failures:

    failures:
        language::tests::parses::case_1_bcp47

    test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 3277 filtered out; finished in 0.00s

  stderr ───

    thread '"'"'language::tests::parses::case_1_bcp47'"'"' (984626) panicked at crates/oh3-core/src/language.rs:50:9:
    assertion `left == right` failed
      left: En
     right: De
    note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

        FAIL [   0.004s] (2/2) oh3-core language::tests::parses::case_2
  stdout ───

    running 1 test
    test language::tests::parses::case_2 ... FAILED

    failures:

    failures:
        language::tests::parses::case_2

    test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 3277 filtered out; finished in 0.00s

  stderr ───

    thread '"'"'language::tests::parses::case_2'"'"' (984626) panicked at crates/oh3-core/src/language.rs:50:9:
    the language must be German
    note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
'

# new_case <digest line> <status> <canned log>: a fresh fixture repo ($repo) with an uncommitted production file.
new_case() {
  rm -rf "$FAKE" "$WORK/red.txt"
  mkdir -p "$FAKE"
  repo="$(make_fixture_repo)"
  mkdir -p "$repo/crates/oh3-core/src" "$repo/crates/oh3-core/tests"
  printf 'fn one() {}\nfn two() {}\nfn three() {}\n' >"$repo/$LIB"
  printf 'fn t() {}\n' >"$repo/crates/oh3-core/tests/it.rs"
  printf 'fn t() {}\n' >"$repo/crates/oh3-core/src/foo_tests.rs"
  cat >"$repo/.claude/scripts/verify.sh" <<'V'
#!/usr/bin/env bash
echo "$*" >>"$FAKE/verify.args"
cp "$FAKE/canned.log" "$FAKE/verify.log"
echo "log=$FAKE/verify.log"
[ -f "$FAKE/hook" ] && bash "$FAKE/hook"
cat "$FAKE/digest"
exit "$(cat "$FAKE/status")"
V
  chmod +x "$repo/.claude/scripts/verify.sh"
  echo "$1" >"$FAKE/digest"
  echo "$2" >"$FAKE/status"
  printf '%s\n' "$3" >"$FAKE/canned.log"
}
prove() { bash "$repo/.claude/scripts/prove-red.sh" "$@"; }
sha() { sha256sum "$1" | cut -d' ' -f1; }
red_lines() { cat "$WORK/red.txt" 2>/dev/null; }
expect_red_file() { # <case> <expected whole content, \n separated>
  if [ "$(red_lines)" = "$2" ]; then pass "$1"; else fail "$1" "red file is '$(red_lines | tr '\n' '|')', wanted '$(printf '%s' "$2" | tr '\n' '|')'"; fi
}
TAB=$'\t'

# --- before-code, two rstest cases red
new_case "verify: FAILED (tests)" 1 "$RED_LOG"
expect_exit "before-code: two failing cases exit 0" 0 prove --red "$WORK/red.txt" oh3-core -E 'test(/parses/)'
expect_out "before-code: digest names case 1" "red: language::tests::parses::case_1_bcp47"
expect_out "before-code: digest names case 2" "red: language::tests::parses::case_2"
expect_last "before-code: last line" "prove-red: OK (2 red)"
expect_red_file "before-code: lines appended, form is name TAB before-code TAB first message line TAB binary id" \
  "language::tests::parses::case_1_bcp47${TAB}before-code${TAB}assertion \`left == right\` failed${TAB}oh3-core
language::tests::parses::case_2${TAB}before-code${TAB}the language must be German${TAB}oh3-core"
if grep -qxF -- "--no-lint oh3-core -E test(/parses/)" "$FAKE/verify.args"; then pass "before-code: verify called with --no-lint, crate and filter"; else fail "before-code: verify called with --no-lint, crate and filter" "$(cat "$FAKE/verify.args")"; fi
printf 'old line\n' >"$WORK/red.txt"
prove --red "$WORK/red.txt" oh3-core -E 'x' >/dev/null 2>&1
if [ "$(head -n 1 "$WORK/red.txt")" = "old line" ] && [ "$(wc -l <"$WORK/red.txt")" -eq 3 ]; then pass "before-code: appends, never overwrites"; else fail "before-code: appends, never overwrites" "$(red_lines)"; fi

# --- the binary id (from the FAIL line) is the 4th field: a binary target and an integration test binary
new_case "verify: FAILED (tests)" 1 '        FAIL [   0.004s] (1/2) oh3-app::bin/oh3-studio-manager studio_colors::tests::name::case_4_teal_dark
        FAIL [   0.010s] (2/2) oh3-app::window_smoke opens
     Summary [   0.020s] 2 tests run: 0 passed, 2 failed, 0 skipped
        FAIL [   0.004s] (1/2) oh3-app::bin/oh3-studio-manager studio_colors::tests::name::case_4_teal_dark
  stderr ───

    thread '"'"'studio_colors::tests::name::case_4_teal_dark'"'"' (7) panicked at crates/oh3-app/src/studio_colors.rs:9:5:
    assertion failed: dark

        FAIL [   0.010s] (2/2) oh3-app::window_smoke opens
  stderr ───

    thread '"'"'opens'"'"' (8) panicked at crates/oh3-app/tests/window_smoke.rs:5:5:
    assertion failed: open
'
expect_exit "binary id: red exits 0" 0 prove --red "$WORK/red.txt" oh3-app -E 'x'
expect_red_file "binary id: the 4th field names the binary of each test" \
  "studio_colors::tests::name::case_4_teal_dark${TAB}before-code${TAB}assertion failed: dark${TAB}oh3-app::bin/oh3-studio-manager
opens${TAB}before-code${TAB}assertion failed: open${TAB}oh3-app::window_smoke"

# --- stayed green
new_case "verify: FAILED (tests)" 1 "$(printf '%s\n' "$RED_LOG" | sed 's/2 tests run: 0 passed, 2 failed/3 tests run: 1 passed, 2 failed/')"
printf 'oh3-core language::tests::parses::case_1_bcp47\noh3-core language::tests::parses::case_2\noh3-core language::tests::sane\n' >"$FAKE/list.out"
expect_exit "stayed green: exit 1" 1 prove --red "$WORK/red.txt" oh3-core -E 'test(/language/)'
expect_out "stayed green: names the passing test" "not red: language::tests::sane (stayed green)"
expect_out "stayed green: failing ones still shown red" "red: language::tests::parses::case_2"
expect_last "stayed green: last line" "prove-red: FAILED (1 not red)"
if [ "$(red_lines | wc -l)" -eq 2 ] && ! red_lines | grep -q sane; then pass "stayed green: failing ones are logged, the green one is not"; else fail "stayed green: failing ones are logged, the green one is not" "$(red_lines)"; fi

new_case "verify: INCOMPLETE (clippy skipped; tests passed)" 2 '        Starting 1 test across 1 binary
     Summary [   0.020s] 1 test run: 1 passed, 0 skipped'
printf 'oh3-core language::tests::sane\n' >"$FAKE/list.out"
expect_exit "all green: exit 1" 1 prove --red "$WORK/red.txt" oh3-core -E 'test(/sane/)'
expect_out "all green: names the test" "not red: language::tests::sane (stayed green)"
expect_last "all green: last line" "prove-red: FAILED (1 not red)"
expect_red_file "all green: nothing logged" ""

# --- compile error, todo, nothing matched
new_case "verify: FAILED (compile)" 1 'error[E0599]: no method named `x` found'
expect_exit "compile error: exit 1" 1 prove --red "$WORK/red.txt" oh3-core -E 'x'
expect_out_has "compile error: reason printed" "a compile error is not red"
expect_last "compile error: last line" "prove-red: FAILED (compile error)"

TODO_LOG='        FAIL [   0.004s] (1/2) oh3-core booking::tests::a
        FAIL [   0.004s] (2/2) oh3-core booking::tests::b
     Summary [   0.006s] 2 tests run: 0 passed, 2 failed, 0 skipped
        FAIL [   0.004s] (1/2) oh3-core booking::tests::a
  stderr ───

    thread '"'"'booking::tests::a'"'"' (1) panicked at crates/oh3-core/src/booking.rs:5:9:
    not yet implemented

        FAIL [   0.004s] (2/2) oh3-core booking::tests::b
  stderr ───

    thread '"'"'booking::tests::b'"'"' (2) panicked at crates/oh3-core/src/booking.rs:9:9:
    not implemented: later
'
new_case "verify: FAILED (tests)" 1 "$TODO_LOG"
expect_exit "todo panic: exit 1" 1 prove --red "$WORK/red.txt" oh3-core -E 'x'
expect_out "todo panic: todo!() is not red" "not red: booking::tests::a (todo!() is not red)"
expect_out "todo panic: unimplemented!() is not red" "not red: booking::tests::b (todo!() is not red)"
expect_last "todo panic: last line" "prove-red: FAILED (2 not red)"
expect_red_file "todo panic: nothing logged" ""

new_case "verify: INCOMPLETE (no tests matched)" 2 'error: no tests to run'
expect_exit "no test matched: exit 1" 1 prove --red "$WORK/red.txt" oh3-core -E 'test(/nothing/)'
expect_out_has "no test matched: reason printed" "the filter matched no test"
expect_last "no test matched: last line" "prove-red: FAILED (no test matched)"

new_case "verify: INCOMPLETE (nextest exited 101 without a test failure)" 2 'error: trouble'
expect_exit "other verify end: exit 1" 1 prove --red "$WORK/red.txt" oh3-core -E 'x'
expect_last "other verify end: last line names it" "prove-red: FAILED (verify ended: verify: INCOMPLETE (nextest exited 101 without a test failure))"

# --- usage
new_case "verify: FAILED (tests)" 1 "$RED_LOG"
expect_exit "usage: no --red exits 3" 3 prove oh3-core -E 'x'
expect_exit "usage: no -E exits 3" 3 prove --red "$WORK/red.txt" oh3-core
expect_exit "usage: --display without --ui exits 3" 3 prove --red "$WORK/red.txt" oh3-app --display 95 -E 'x'
expect_out "usage: --display without --ui says so" "prove-red: --display needs --ui"

# --- --break
mk_break_hook() { # a hook that copies the broken file to $FAKE/seen
  printf 'cp "%s" "%s/seen"\n' "$repo/$LIB" "$FAKE" >"$FAKE/hook"
}
new_case "verify: FAILED (tests)" 1 "$RED_LOG"
mk_break_hook
before="$(sha "$repo/$LIB")"
expect_exit "break: red exits 0" 0 prove --red "$WORK/red.txt" oh3-core -E 'test(/parses/)' --break "$LIB:2"
expect_last "break: last line" "prove-red: OK (2 red)"
if [ "$(printf '%s' "$(cat "$FAKE/seen")")" = "$(printf 'fn one() {}\n\nfn three() {}')" ]; then pass "break: the line is emptied while verify runs, later lines keep their numbers"; else fail "break: the line is emptied while verify runs, later lines keep their numbers" "$(cat "$FAKE/seen")"; fi
if [ "$(sha "$repo/$LIB")" = "$before" ]; then pass "break: file restored byte for byte"; else fail "break: file restored byte for byte" "sha differs"; fi
expect_red_file "break: lines say broken <path>:<line>" \
  "language::tests::parses::case_1_bcp47${TAB}broken $LIB:2${TAB}assertion \`left == right\` failed${TAB}oh3-core
language::tests::parses::case_2${TAB}broken $LIB:2${TAB}the language must be German${TAB}oh3-core"

new_case "verify: FAILED (tests)" 1 "$RED_LOG"
mk_break_hook
expect_exit "break --with: red exits 0" 0 prove --red "$WORK/red.txt" oh3-core -E 'x' --break "$LIB:2" --with 'fn two() { 1; }'
if [ "$(sed -n 2p "$FAKE/seen")" = "fn two() { 1; }" ]; then pass "break --with: the line is replaced by the text"; else fail "break --with: the line is replaced by the text" "$(cat "$FAKE/seen")"; fi
if [ "$(cat "$repo/$LIB")" = "$(printf 'fn one() {}\nfn two() {}\nfn three() {}')" ]; then pass "break --with: file restored"; else fail "break --with: file restored" "$(cat "$repo/$LIB")"; fi

new_case "verify: FAILED (compile)" 1 'error[E0599]: x'
expect_exit "break compile error: exit 1" 1 prove --red "$WORK/red.txt" oh3-core -E 'x' --break "$LIB:2"
expect_out_has "break compile error: asks for --with" "the break does not compile: give --with '<line text>'"
if [ "$(cat "$repo/$LIB")" = "$(printf 'fn one() {}\nfn two() {}\nfn three() {}')" ]; then pass "break compile error: file restored"; else fail "break compile error: file restored" "$(cat "$repo/$LIB")"; fi

new_case "verify: FAILED (tests)" 1 "$RED_LOG"
before="$(sha "$repo/$LIB")"
expect_exit "break past the end: exit 3" 3 prove --red "$WORK/red.txt" oh3-core -E 'x' --break "$LIB:4"
expect_out_has "break past the end: says why" "line 4 is past the end of $LIB (3 lines)"
if [ ! -f "$FAKE/verify.args" ] && [ "$(sha "$repo/$LIB")" = "$before" ]; then pass "break past the end: verify not run, file untouched"; else fail "break past the end: verify not run, file untouched" "verify ran or file changed"; fi

expect_exit "break on tests/ file: exit 3" 3 prove --red "$WORK/red.txt" oh3-core -E 'x' --break crates/oh3-core/tests/it.rs:1
expect_out_has "break on tests/ file: says why" "breaking a test file proves nothing"
expect_exit "break on *_tests.rs file: exit 3" 3 prove --red "$WORK/red.txt" oh3-core -E 'x' --break crates/oh3-core/src/foo_tests.rs:1
expect_exit "break on a missing file: exit 3" 3 prove --red "$WORK/red.txt" oh3-core -E 'x' --break crates/oh3-core/src/none.rs:1

# interrupted run: the fake verify sends TERM to prove-red.sh (its parent) and goes on
new_case "verify: FAILED (tests)" 1 "$RED_LOG"
# the hook is run by bash from the fake verify: $PPID there is the fake verify; take prove-red's pid from its parent
printf 'kill -TERM "$(ps -o ppid= -p $PPID | tr -d " ")"\nsleep 1\n' >"$FAKE/hook"
before="$(sha "$repo/$LIB")"
prove --red "$WORK/red.txt" oh3-core -E 'x' --break "$LIB:2" >"$WORK/out" 2>&1 </dev/null
code=$?
if [ "$code" -eq 143 ]; then pass "break interrupted by TERM: exit 143"; else fail "break interrupted by TERM: exit 143" "$code"; fi
if [ "$(sha "$repo/$LIB")" = "$before" ]; then pass "break interrupted by TERM: file restored byte for byte"; else fail "break interrupted by TERM: file restored byte for byte" "$(cat "$repo/$LIB")"; fi

# restore failure: the fake verify replaces the file by a different one at the same moment the trap would restore
new_case "verify: FAILED (tests)" 1 "$RED_LOG"
mk_break_hook
printf 'chmod 444 "%s"\n' "$repo/$LIB" >>"$FAKE/hook"
# a read-only file cannot be restored by cat >: prove-red must say so (running as root ignores modes: skip then)
if [ "$(id -u)" -ne 0 ]; then
  expect_exit "break restore failure: exit 2" 2 prove --red "$WORK/red.txt" oh3-core -E 'x' --break "$LIB:2"
  expect_out_has "break restore failure: names file and copy" "restore failed: $LIB"
  chmod 644 "$repo/$LIB"
fi

# --- hangs and crashes are not red (verify.sh counts TIMEOUT/SIGSEGV/SIGABRT as test failures)
KILL_LOG='        Starting 4 tests across 1 binary
        TIMEOUT [  30.002s] (1/4) oh3-core booking::tests::hangs
        SIGSEGV [   0.050s] (2/4) oh3-core booking::tests::crashes
        SIGABRT [   0.050s] (3/4) oh3-core booking::tests::aborts
        FAIL [   0.004s] (4/4) oh3-core booking::tests::asserts
────────────
     Summary [  30.100s] 4 tests run: 0 passed, 4 failed, 0 skipped
        FAIL [   0.004s] (4/4) oh3-core booking::tests::asserts
  stderr ───

    thread '"'"'booking::tests::asserts'"'"' (2) panicked at crates/oh3-core/src/booking.rs:9:9:
    assertion failed: false
'
new_case "verify: FAILED (tests)" 1 "$KILL_LOG"
expect_exit "hang or crash: exit 1" 1 prove --red "$WORK/red.txt" oh3-core -E 'x'
expect_out "hang: a timeout is not red" "not red: booking::tests::hangs (timeout)"
expect_out "crash: a SIGSEGV is not red" "not red: booking::tests::crashes (sigsegv)"
expect_out "abort: a SIGABRT is not red" "not red: booking::tests::aborts (sigabrt)"
expect_out "hang or crash: the asserting test is still red" "red: booking::tests::asserts"
expect_last "hang or crash: last line" "prove-red: FAILED (3 not red)"
if [ "$(red_lines | wc -l)" -eq 1 ] && red_lines | grep -q '^booking::tests::asserts'; then pass "hang or crash: only the asserting test is logged"; else fail "hang or crash: only the asserting test is logged" "$(red_lines)"; fi

new_case "verify: FAILED (tests)" 1 '        TIMEOUT [  30.002s] (1/1) oh3-core booking::tests::hangs
        TIMEOUT [  30.002s] (1/1) oh3-core booking::tests::hangs
     Summary [  30.100s] 1 test run: 0 passed, 1 failed, 0 skipped'
expect_exit "only a timeout, retried: exit 1" 1 prove --red "$WORK/red.txt" oh3-core -E 'x'
expect_last "only a timeout, retried: counted once" "prove-red: FAILED (1 not red)"

new_case "verify: FAILED (tests)" 1 '     Summary [   0.100s] 1 test run: 0 passed, 1 failed, 0 skipped'
expect_exit "failed run without any failure line: exit 1" 1 prove --red "$WORK/red.txt" oh3-core -E 'x'
expect_last "failed run without any failure line: no test red" "prove-red: FAILED (no test red)"

# --- window tests: --ui --display N go to verify, the list is the window one
new_case "verify: FAILED (tests)" 1 "$RED_LOG"
printf 'oh3-app::window_smoke window::opens\n' >"$FAKE/list.out"
expect_exit "ui: exit 1 (the listed window test stayed green)" 1 prove --red "$WORK/red.txt" oh3-app --ui --display 95 -E 'test(/opens/)'
if grep -qxF -- "--no-lint --ui --display 95 oh3-app -E test(/opens/)" "$FAKE/verify.args"; then pass "ui: verify gets --ui --display 95"; else fail "ui: verify gets --ui --display 95" "$(cat "$FAKE/verify.args")"; fi
if grep -q -- '--profile ui --run-ignored only' "$FAKE/cargo.args"; then pass "ui: the list is of the ignored window tests"; else fail "ui: the list is of the ignored window tests" "$(cat "$FAKE/cargo.args")"; fi
expect_out "ui: the listed window test is named" "not red: window::opens (stayed green)"

# --- --break inside an inline test module is refused
new_case "verify: FAILED (tests)" 1 "$RED_LOG"
printf 'fn prod() {}\n#[cfg(test)]\nmod tests {\n    fn t() {}\n}\n' >"$repo/crates/oh3-core/src/inline.rs"
INL=crates/oh3-core/src/inline.rs
expect_exit "break in an inline test module: exit 3" 3 prove --red "$WORK/red.txt" oh3-core -E 'x' --break "$INL:4"
expect_out_has "break in an inline test module: says why" "line 4 is inside the inline test module of $INL (from line 2)"
expect_exit "break on the #[cfg(test)] line: exit 3" 3 prove --red "$WORK/red.txt" oh3-core -E 'x' --break "$INL:2"
expect_exit "break before the inline test module: allowed" 0 prove --red "$WORK/red.txt" oh3-core -E 'x' --break "$INL:1"

# only the inline `#[cfg(test)] mod <x> {` block is refused, not production code below other #[cfg(test)] items
HLP=crates/oh3-core/src/helpers.rs
cat >"$repo/$HLP" <<'RS'
#[cfg(test)]
fn helper() {}

fn prod_a() {}
#[cfg(test)]
mod x_tests;
fn prod_b() {}
#[cfg(test)]
#[allow(dead_code)]
mod tests {
    const S: &str = "}";
    const C: char = '}';
    const N: u8 = 1; // }
    fn t() {}
}
fn prod_c() {}
RS
expect_exit "break below a #[cfg(test)] helper fn: allowed" 0 prove --red "$WORK/red.txt" oh3-core -E 'x' --break "$HLP:4"
expect_exit "break below a #[cfg(test)] mod declaration: allowed" 0 prove --red "$WORK/red.txt" oh3-core -E 'x' --break "$HLP:7"
expect_exit "break in an inline test module with an attribute between: exit 3" 3 prove --red "$WORK/red.txt" oh3-core -E 'x' --break "$HLP:11"
expect_out_has "break in an inline test module with an attribute between: from its #[cfg(test)] line" "line 11 is inside the inline test module of $HLP (from line 8)"
expect_exit "break in an inline test module after a } in a string: exit 3" 3 prove --red "$WORK/red.txt" oh3-core -E 'x' --break "$HLP:12"
expect_exit "break in an inline test module after a } in a char: exit 3" 3 prove --red "$WORK/red.txt" oh3-core -E 'x' --break "$HLP:13"
expect_exit "break in an inline test module after a } in a comment: exit 3" 3 prove --red "$WORK/red.txt" oh3-core -E 'x' --break "$HLP:14"
expect_exit "break after the inline test module: allowed" 0 prove --red "$WORK/red.txt" oh3-core -E 'x' --break "$HLP:16"
printf '#[cfg(test)]\n#[allow(\n    dead_code\n)]\nmod tests {\n    fn t() {}\n}\n' >"$repo/crates/oh3-core/src/multi.rs"
expect_exit "break in an inline test module with a multi-line attribute between: exit 3" 3 prove --red "$WORK/red.txt" oh3-core -E 'x' --break crates/oh3-core/src/multi.rs:6
expect_out_has "break in an inline test module with a multi-line attribute between: from its #[cfg(test)] line" "(from line 1)"
printf 'fn prod() {}\n#[cfg(test)] mod tests {\n    fn t() {}\n}\n' >"$repo/crates/oh3-core/src/oneline.rs"
expect_exit "break in an inline test module declared on the #[cfg(test)] line: exit 3" 3 prove --red "$WORK/red.txt" oh3-core -E 'x' --break crates/oh3-core/src/oneline.rs:3
printf '#[cfg(test)]\nfn helper() {}\nmod inner {\n    fn prod() {}\n}\n' >"$repo/crates/oh3-core/src/inner.rs"
expect_exit "break in a production module below a #[cfg(test)] helper fn: allowed" 0 prove --red "$WORK/red.txt" oh3-core -E 'x' --break crates/oh3-core/src/inner.rs:4

# --- a break that does not parse: cargo fmt fails before the compiler
new_case "verify: FAILED (cargo fmt)" 1 'error: expected one of `!` or `::`, found `}`'
expect_exit "break that does not parse: exit 1" 1 prove --red "$WORK/red.txt" oh3-core -E 'x' --break "$LIB:2"
expect_out_has "break that does not parse: asks for --with" "the break does not compile: give --with '<line text>'"
expect_last "break that does not parse: last line" "prove-red: FAILED (compile error)"
if [ "$(cat "$repo/$LIB")" = "$(printf 'fn one() {}\nfn two() {}\nfn three() {}')" ]; then pass "break that does not parse: file restored"; else fail "break that does not parse: file restored" "$(cat "$repo/$LIB")"; fi
expect_exit "cargo fmt failure without a break: exit 1" 1 prove --red "$WORK/red.txt" oh3-core -E 'x'
expect_last "cargo fmt failure without a break: generic ending" "prove-red: FAILED (verify ended: verify: FAILED (cargo fmt))"

# --- last line without a newline, relative --red
new_case "verify: FAILED (tests)" 1 "$RED_LOG"
printf 'fn one() {}\nfn two() {}' >"$repo/$LIB"
before="$(sha "$repo/$LIB")"
expect_exit "break on a last line without newline: exit 0" 0 prove --red "$WORK/red.txt" oh3-core -E 'x' --break "$LIB:2"
if [ "$(sha "$repo/$LIB")" = "$before" ]; then pass "break on a last line without newline: file restored byte for byte"; else fail "break on a last line without newline: file restored byte for byte" "$(od -c "$repo/$LIB" | tail -3)"; fi

new_case "verify: FAILED (tests)" 1 "$RED_LOG"
rm -f "$WORK/rel.txt"
(cd "$WORK" && bash "$repo/.claude/scripts/prove-red.sh" --red rel.txt oh3-core -E 'x') >/dev/null 2>&1 </dev/null
if [ -s "$WORK/rel.txt" ]; then pass "a relative --red path is relative to the caller's directory"; else fail "a relative --red path is relative to the caller's directory" "no $WORK/rel.txt; repo has: $(ls "$repo/rel.txt" 2>&1)"; fi

new_case "verify: FAILED (tests)" 1 "$RED_LOG"
expect_exit "help: exit 0" 0 prove --help
finish
