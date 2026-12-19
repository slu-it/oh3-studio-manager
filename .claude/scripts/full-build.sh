#!/usr/bin/env bash
# full-build.sh — the final gate of a round. Main session only, after the last review. Read its output in full.
#
# Usage: full-build.sh [--no-ui]
#
# Steps: refuse if another cargo process runs (a shared target dir makes files vanish under running tests) →
# verify.sh --no-fmt (fmt check, clippy, all headless tests) → verify.sh --ui on display :92 (window tests) →
# cargo doc with warnings denied → release features check (no test-support in oh3-app's normal feature graph, ADR
# 0022) → docs index check → packaging/test-packaging.sh → script tests
# (.claude/scripts/tests/run.sh) → shellcheck of .claude/scripts (with tests/ and lib/), packaging and root scripts
# (if installed).
#
# Last line: "full-build: OK" or "full-build: FAILED (<steps>)".
# Exit codes: 0 OK, 1 a step failed, 2 refused (another cargo process runs) or incomplete.

set -u
# shellcheck source=lib/common.sh
source "$(dirname "$0")/lib/common.sh"
cd "$ROOT" || exit 2

# By process name, never by command line (a command-line grep can match the caller's own shell).
running="$(ps -eo pid,comm | awk '$2 ~ /^(cargo|cargo-nextest|cargo-mutants|rustc|clippy-driver)$/' || true)"
if [ -n "$running" ]; then
  echo "full-build: refused, cargo is running:"
  echo "$running"
  exit 2
fi

failed_steps=()
incomplete=0
step() {
  local name="$1"; shift
  echo "=== $name"
  "$@"
  local s=$?
  if [ "$s" -eq 2 ]; then incomplete=1; failed_steps+=("$name (incomplete)");
  elif [ "$s" -ne 0 ]; then failed_steps+=("$name"); fi
}

step "verify (fmt check, clippy, tests)" "$ROOT/.claude/scripts/verify.sh" --no-fmt
if [ "${1:-}" != "--no-ui" ]; then
  step "window tests" "$ROOT/.claude/scripts/verify.sh" --ui --display "$DISPLAY_FULL_BUILD"
fi
# shellcheck disable=SC2317  # functions below are called through step()
doc() {
  if RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked >"$LOG_DIR/full-build-doc.log" 2>&1; then
    echo "doc: OK"
  else
    grep -E -A5 '^(error|warning)' "$LOG_DIR/full-build-doc.log" | head -30
    return 1
  fi
}
step "cargo doc" doc
step "release features" check_release_features
step "docs index" "$ROOT/.claude/scripts/check-docs-index.sh"
step "packaging tests" bash "$ROOT/packaging/test-packaging.sh"
step "script tests" bash "$ROOT/.claude/scripts/tests/run.sh"
if command -v shellcheck >/dev/null 2>&1; then
  # shellcheck disable=SC2317
  shell() {
    local files=("$ROOT"/.claude/scripts/*.sh "$ROOT"/.claude/scripts/tests/*.sh "$ROOT"/.claude/scripts/lib/*.sh)
    [ -d "$ROOT/packaging" ] && files+=("$ROOT"/packaging/*.sh)
    files+=("$ROOT"/*.sh)
    shellcheck -x -P SCRIPTDIR "${files[@]}" && echo "shellcheck: OK"
  }
  step "shellcheck" shell
else
  echo "=== shellcheck: not installed (sudo apt-get install -y shellcheck), skipped"
fi

if [ "${#failed_steps[@]}" -eq 0 ]; then echo "full-build: OK"; exit 0; fi
echo "full-build: FAILED (${failed_steps[*]})"
[ "$incomplete" -eq 1 ] && exit 2
exit 1
