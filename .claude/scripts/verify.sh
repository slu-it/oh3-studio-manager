#!/usr/bin/env bash
# verify.sh — format, lint and test a subset of the workspace; prints a short digest instead of the full log.
#
# Usage:
#   verify.sh                         all packages, headless tests
#   verify.sh oh3-storage [oh3-core]  these packages' tests
#   verify.sh --changed               packages changed against master plus every package depending on them
#   verify.sh -E 'test(/locale/)'     a cargo-nextest filter expression (combinable with packages)
#   verify.sh --ui [--display N]      only the window tests (#[ignore]d, crates/*/tests/window_*.rs) on Xvfb :N
#                                     (default :90; agents use the display number from their brief)
#   verify.sh --no-fmt ...            check formatting instead of applying it
#   verify.sh --no-lint ...           skip clippy: for the red step, where stubs trip dead-code lints. Never for a
#                                     final or reported verify.
#
# Steps: docs index check → cargo fmt (applies) → cargo clippy --all-targets -D warnings (whole workspace) →
# cargo nextest run → cargo doc (RUSTDOCFLAGS="-D warnings", --no-deps --locked) for the selected packages; the doc
# step runs only with packages (<crate>… or --changed), clippy, no --ui and no -E; prints "doc: OK".
# The full log goes to $TARGET_DIR/agent-logs/verify-<time>.log; its path is printed.
#
# Last line: "verify: OK", "verify: FAILED (<step>)" (step: docs index, cargo fmt, formatting, clippy, tests,
# compile = nextest exited non-zero without a test failure and the log holds a compile error, doc) or
# "verify: INCOMPLETE (<reason>)".
# Exit codes: 0 OK, 1 FAILED, 2 INCOMPLETE (tool missing, nothing selected, run cut short), 3 usage error.

set -u
# shellcheck source=lib/common.sh
source "$(dirname "$0")/lib/common.sh"
cd "$ROOT" || exit 3

packages=()
filter=""
changed=0
ui=0
display="$DISPLAY_VERIFY"
fmt_mode=apply
lint=1
while [ $# -gt 0 ]; do
  case "$1" in
    --changed) changed=1 ;;
    --ui) ui=1 ;;
    --display) shift; display="${1:-}" ;;
    --no-fmt) fmt_mode=check ;;
    --no-lint) lint=0 ;;
    -E) shift; filter="${1:-}" ;;
    -h|--help) sed -n '2,/^$/p' "$0"; exit 0 ;;
    -*) echo "verify: unknown option $1"; exit 3 ;;
    *) packages+=("$1") ;;
  esac
  shift
done

log="$LOG_DIR/verify-$(date +%Y%m%d-%H%M%S).log"
: > "$log"
echo "log=$log"

incomplete() { echo "verify: INCOMPLETE ($1)"; exit 2; }
failed() { echo "verify: FAILED ($1)"; exit 1; }

cargo nextest --version >/dev/null 2>&1 || incomplete "cargo-nextest missing: run .claude/scripts/setup-tools.sh"

if [ "$changed" -eq 1 ]; then
  mapfile -t base < <(changed_packages)
  if [ "${#base[@]}" -eq 0 ] && [ "${#packages[@]}" -eq 0 ]; then
    echo "verify: no package changed against master"
    incomplete "nothing selected"
  fi
  mapfile -t packages < <(with_dependents "${base[@]}" "${packages[@]}")
fi
[ "${#packages[@]}" -gt 0 ] && echo "packages: ${packages[*]}"

# 0. Docs index (cheap; catches docs edited without their index row)
if ! "$ROOT/.claude/scripts/check-docs-index.sh" >>"$log" 2>&1; then
  grep -E '^  - ' "$log" | head -10
  failed "docs index"
fi

# 1. Format
if [ "$fmt_mode" = apply ]; then
  cargo fmt --all >>"$log" 2>&1 || failed "cargo fmt"
else
  if ! cargo fmt --all -- --check >>"$log" 2>&1; then
    grep -E '^Diff in' "$log" | head -20
    failed "formatting"
  fi
fi

# 2. Lint (also compiles everything, tests included)
if [ "$lint" -eq 0 ]; then
  echo "clippy: SKIPPED (--no-lint)"
elif ! cargo clippy --workspace --all-targets -- -D warnings >>"$log" 2>&1; then
  echo "--- clippy / compile errors (first 40 lines) ---"
  grep -E -A6 '^(error|warning)(\[[A-Z0-9]+\])?: ' "$log" | grep -vE '^warning: .* generated [0-9]+ warning' | head -40
  failed "clippy"
fi

# 3. Tests
args=(nextest run --no-fail-fast --status-level fail --final-status-level fail --failure-output final)
if [ "${#packages[@]}" -gt 0 ]; then
  for p in "${packages[@]}"; do args+=(-p "$p"); done
else
  args+=(--workspace)
fi
window_filter='kind(test) and binary(/^window_/)'
if [ "$ui" -eq 0 ] && [ -n "$filter" ]; then args+=(-E "$filter"); fi
if [ "$ui" -eq 1 ]; then
  "$ROOT/.claude/scripts/setup-display.sh" "$display" >>"$log" 2>&1 \
    || incomplete "display :$display not available (see log)"
  export DISPLAY=":$display"
  # One expression: nextest ORs several -E options, which would let the filter pick non-window ignored tests.
  if [ -n "$filter" ]; then window_filter="($filter) and $window_filter"; fi
  args+=(--profile ui --run-ignored only -E "$window_filter")
fi

cargo "${args[@]}" >>"$log" 2>&1
status=$?

summary="$(grep -E '^ *Summary \[' "$log" | tail -1)"
if [ -n "$summary" ]; then echo "$summary" | sed -E 's/^ +//'; fi

if [ "$status" -ne 0 ]; then
  if grep -qE '^ *(FAIL|SIGSEGV|SIGABRT|TIMEOUT) ' "$log"; then
    echo "--- failures ---"
    grep -E '^ *(FAIL|SIGSEGV|SIGABRT|TIMEOUT) \[' "$log" | sed -E 's/^ +//' | sort -u | head -20
    echo "--- messages (first 40 lines) ---"
    grep -E -A4 "panicked at|^error:" "$log" | grep -vE '^note: run with' | head -40
    failed "tests"
  fi
  if grep -qE '^error\[E[0-9]+\]|could not compile' "$log"; then
    echo "--- compile errors (first 40 lines) ---"
    grep -E -A6 '^(error|warning)(\[[A-Z0-9]+\])?: ' "$log" | grep -vE '^warning: .* generated [0-9]+ warning' | head -40
    failed "compile"
  fi
  if grep -qE 'no tests to run' "$log"; then incomplete "no tests matched"; fi
  echo "--- tail of log ---"
  tail -15 "$log"
  incomplete "nextest exited $status without a test failure"
fi
if grep -qE 'Starting 0 tests' "$log"; then incomplete "0 tests ran"; fi

# 4. Docs of the selected packages (rustdoc warnings denied, as in full-build.sh); not for a filtered, window or
# whole-workspace run (full-build.sh has its own doc step)
if [ "${#packages[@]}" -gt 0 ] && [ "$lint" -eq 1 ] && [ "$ui" -eq 0 ] && [ -z "$filter" ]; then
  doc_log="$log.doc"
  doc_args=(doc --no-deps --locked)
  for p in "${packages[@]}"; do doc_args+=(-p "$p"); done
  RUSTDOCFLAGS="-D warnings" cargo "${doc_args[@]}" >"$doc_log" 2>&1
  doc_status=$?
  cat "$doc_log" >>"$log"
  if [ "$doc_status" -ne 0 ]; then
    echo "--- cargo doc (first 30 lines) ---"
    grep -E -A5 '^(error|warning)' "$doc_log" | head -30
    rm -f "$doc_log"
    failed "doc"
  fi
  rm -f "$doc_log"
  echo "doc: OK"
fi
if [ "$lint" -eq 0 ]; then echo "verify: INCOMPLETE (clippy skipped; tests passed)"; exit 2; fi
echo "verify: OK"
