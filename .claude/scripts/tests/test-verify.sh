#!/usr/bin/env bash
# test-verify.sh — tests verify.sh's digest and its doc step in a fixture repo with a fake cargo.
#
# The fake cargo (dispatching on its first argument) prints canned output from $FAKE/<sub>.out, exits with
# $FAKE/<sub>.status (default 0) and records every call to $FAKE/args.log. Canned lines have the forms real
# nextest/rustc/rustdoc logs have (taken from agent-logs/verify-*.log).
# shellcheck disable=SC2016,SC2119,SC2317  # backticks in canned logs; helpers are called indirectly
set -u
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

FAKE="$WORK/fake"
export FAKE
fake_bin cargo <<'F'
#!/usr/bin/env bash
sub="$1"
echo "$* RUSTDOCFLAGS=${RUSTDOCFLAGS:-}" >>"$FAKE/args.log"
case "$sub" in
  metadata) cat "$FAKE/metadata.json"; exit 0 ;;
  nextest) [ "${2:-}" = "--version" ] && { echo "cargo-nextest 0.9.100"; exit 0; } ;;
esac
[ -f "$FAKE/$sub.out" ] && cat "$FAKE/$sub.out"
[ -f "$FAKE/$sub.status" ] && exit "$(cat "$FAKE/$sub.status")"
exit 0
F

PASS_LOG='        Starting 2 tests across 1 binary
     Summary [   0.020s] 2 tests run: 2 passed, 0 skipped'

# new_case <nextest status> <nextest output>: a fresh fixture repo ($repo) and fake state.
new_case() {
  rm -rf "$FAKE"
  mkdir -p "$FAKE"
  repo="$(make_fixture_repo)"
  printf '#!/usr/bin/env bash\nexit 0\n' >"$repo/.claude/scripts/setup-display.sh"
  cat >"$FAKE/metadata.json" <<J
{"packages":[
 {"name":"oh3-core","manifest_path":"$repo/crates/oh3-core/Cargo.toml","dependencies":[]},
 {"name":"oh3-app","manifest_path":"$repo/crates/oh3-app/Cargo.toml","dependencies":[{"name":"oh3-core","path":"$repo/crates/oh3-core"},{"name":"serde","path":null}]}
]}
J
  echo "$2" >"$FAKE/nextest.out"
  echo "$1" >"$FAKE/nextest.status"
}
verify() { bash "$repo/.claude/scripts/verify.sh" "$@"; }
doc_calls() { grep -c '^doc ' "$FAKE/args.log" 2>/dev/null; }
expect_doc_calls() { # <case> <count>
  local n
  n="$(doc_calls)"
  if [ "${n:-0}" -eq "$2" ]; then pass "$1"; else fail "$1" "cargo doc ran ${n:-0} times, wanted $2"; fi
}
expect_doc_call() { # <case> <fixed string of one recorded doc call>
  if grep '^doc ' "$FAKE/args.log" | grep -qF -- "$2"; then pass "$1"; else fail "$1" "no doc call '$2' in: $(grep '^doc' "$FAKE/args.log" | tr '\n' ';')"; fi
}

# --- compile errors
COMPILE_LOG='error[E0599]: no method named `frobnicate` found for struct `Booking` in the current scope
  --> crates/oh3-core/src/booking.rs:42:9
   |
42 |     b.frobnicate();
   |       ^^^^^^^^^^ method not found in `Booking`

error: could not compile `oh3-core` (lib test) due to 1 previous error'
new_case 101 "$COMPILE_LOG"
expect_exit "compile error: exit 1" 1 verify --no-lint oh3-core
expect_last "compile error: last line" "verify: FAILED (compile)"
expect_out "compile error: heading" "--- compile errors (first 40 lines) ---"
expect_out_has "compile error: shows the error block" 'error[E0599]: no method named `frobnicate`'

SYNTAX_LOG='error: expected `;`, found `}`
 --> crates/oh3-core/src/booking.rs:42:20
  |
42 |     let x = 1
  |                ^ help: add `;` here

error: could not compile `oh3-core` (lib test) due to 1 previous error'
new_case 101 "$SYNTAX_LOG"
expect_exit "compile error without a code: exit 1" 1 verify --no-lint oh3-core
expect_last "compile error without a code: last line" "verify: FAILED (compile)"
expect_out_has "compile error without a code: shows the block" 'error: expected `;`, found `}`'

new_case 101 'error[E0432]: unresolved import `crate::nothing`
 --> crates/oh3-core/src/booking.rs:1:5'
expect_exit "compile error without could-not-compile line: exit 1" 1 verify --no-lint oh3-core
expect_last "compile error without could-not-compile line: last line" "verify: FAILED (compile)"

FAIL_LOG='        FAIL [   0.053s] (1/2) oh3-core booking::tests::overlaps
     Summary [   0.100s] 2 tests run: 1 passed, 1 failed, 0 skipped
thread '"'"'booking::tests::overlaps'"'"' panicked at crates/oh3-core/src/booking.rs:10:5:
assertion failed: false
error[E0599]: printed by the test itself
error: could not compile `x` (printed by the test itself)'
new_case 100 "$FAIL_LOG"
expect_exit "test failure: exit 1" 1 verify --no-lint oh3-core
expect_last "test failure: still FAILED (tests)" "verify: FAILED (tests)"
expect_out_lacks "test failure: no compile heading" "compile errors"

new_case 101 "error: unexpected harness trouble"
expect_exit "other non-zero exit: exit 2" 2 verify --no-lint oh3-core
expect_last "other non-zero exit: still INCOMPLETE" "verify: INCOMPLETE (nextest exited 101 without a test failure)"

# --- doc step
new_case 0 "$PASS_LOG"
expect_exit "doc: package run exits 0" 0 verify oh3-core
expect_out "doc: success line" "doc: OK"
expect_last "doc: package run ends OK" "verify: OK"
expect_doc_calls "doc: runs once for one package" 1
expect_doc_call "doc: package, locked, no deps, warnings denied" "doc --no-deps --locked -p oh3-core RUSTDOCFLAGS=-D warnings"

new_case 0 "$PASS_LOG"
mkdir -p "$repo/crates/oh3-core/src"; echo x >"$repo/crates/oh3-core/src/new.rs"
expect_exit "doc: --changed exits 0" 0 verify --changed
expect_doc_call "doc: --changed documents the changed package" " -p oh3-core "
expect_doc_call "doc: --changed documents its dependents" " -p oh3-app "
expect_doc_calls "doc: --changed documents them in one call" 1

# --- --changed with --no-fmt (merge-package): formatting is checked, not applied
new_case 0 "$PASS_LOG"
mkdir -p "$repo/crates/oh3-core/src"; echo x >"$repo/crates/oh3-core/src/new.rs"
expect_exit "--changed --no-fmt: accepted, exit 0" 0 verify --changed --no-fmt
expect_out "--changed --no-fmt: selects the changed packages" "packages: oh3-app oh3-core"
if grep -qF 'fmt --all -- --check' "$FAKE/args.log"; then pass "--changed --no-fmt: checks the formatting"; else fail "--changed --no-fmt: checks the formatting" "calls: $(tr '\n' ';' <"$FAKE/args.log")"; fi
if grep -q '^fmt --all RUSTDOCFLAGS' "$FAKE/args.log"; then fail "--changed --no-fmt: does not apply the formatting" "cargo fmt --all ran"; else pass "--changed --no-fmt: does not apply the formatting"; fi

# --- --changed: a change only under .cargo/ (the mutants config) selects every package
new_case 0 "$PASS_LOG"
mkdir -p "$repo/.cargo"; echo x >"$repo/.cargo/mutants.toml"
expect_exit "--changed: a .cargo/ change exits 0" 0 verify --changed
expect_out "--changed: a .cargo/ change selects every package" "packages: oh3-app oh3-core"

# --- --changed: a change only under locales/ (the shared locale file) selects every package
new_case 0 "$PASS_LOG"
mkdir -p "$repo/locales"; echo x >"$repo/locales/app.toml"
expect_exit "--changed: a locales/ change exits 0" 0 verify --changed
expect_out "--changed: a locales/ change selects every package" "packages: oh3-app oh3-core"

new_case 0 "$PASS_LOG"
expect_exit "doc: skipped with --no-lint (tests pass, clippy skipped)" 2 verify --no-lint oh3-core
expect_doc_calls "doc: --no-lint does not run it" 0

new_case 0 "$PASS_LOG"
expect_exit "doc: -E run exits 0" 0 verify oh3-core -E 'test(/booking/)'
expect_doc_calls "doc: -E filter does not run it" 0

new_case 0 "$PASS_LOG"
expect_exit "doc: --ui run exits 0" 0 verify oh3-core --ui
expect_doc_calls "doc: --ui does not run it" 0

new_case 0 "$PASS_LOG"
expect_exit "doc: run without packages exits 0" 0 verify
expect_doc_calls "doc: whole workspace does not run it" 0
expect_last "doc: whole workspace ends OK" "verify: OK"

new_case 100 "$FAIL_LOG"
echo "warning: unresolved link" >"$FAKE/doc.out"
expect_exit "doc: not reached after a test failure" 1 verify oh3-core
expect_doc_calls "doc: failing tests skip it" 0

new_case 0 "$PASS_LOG"
expect_exit "help: exit 0" 0 verify --help
expect_out "help: prints the whole header" "# Exit codes: 0 OK, 1 FAILED, 2 INCOMPLETE (tool missing, nothing selected, run cut short), 3 usage error."
expect_out_lacks "help: stops at the header" "set -u"

new_case 0 "$PASS_LOG"
printf '%s\n' 'warning: unresolved link to `line`' ' --> crates/oh3-core/src/lib.rs:3:10' '  |' '3 | /// see [`line`]' '  |          ^^^^^^ no item named `line` in scope' 'error: could not document `oh3-core`' >"$FAKE/doc.out"
echo 1 >"$FAKE/doc.status"
expect_exit "doc failure: exit 1" 1 verify oh3-core
expect_last "doc failure: last line" "verify: FAILED (doc)"
expect_out "doc failure: heading" "--- cargo doc (first 30 lines) ---"
expect_out_has "doc failure: shows the warning" 'warning: unresolved link to `line`'
expect_out_lacks "doc failure: no doc: OK" "doc: OK"
if ls "$CARGO_TARGET_DIR"/agent-logs/*.doc >/dev/null 2>&1; then fail "doc failure: no leftover .doc file" "found $(ls "$CARGO_TARGET_DIR"/agent-logs/*.doc)"; else pass "doc failure: no leftover .doc file"; fi

finish
