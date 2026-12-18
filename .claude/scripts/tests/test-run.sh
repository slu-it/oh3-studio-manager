#!/usr/bin/env bash
# test-run.sh — tests run.sh's verdict with a passing and a failing test file in a temp tests dir.
set -u
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

dir="$WORK/tests-pass"
mkdir -p "$dir"
cat >"$dir/test-a.sh" <<'T'
echo "PASS a"
T
expect_exit "run.sh passes when every file passes" 0 bash "$SCRIPTS_SRC/tests/run.sh" "$dir"
expect_out "run.sh prints OK verdict" "script-tests: OK"
expect_out "run.sh prints the file's lines" "PASS a"

dir="$WORK/tests-fail"
mkdir -p "$dir"
cp "$WORK/tests-pass/test-a.sh" "$dir/"
cat >"$dir/test-b.sh" <<'T'
echo "FAIL b: broken"
T
cat >"$dir/test-c.sh" <<'T'
echo "PASS c"
exit 1
T
expect_exit "run.sh fails when a file prints FAIL or exits non-zero" 1 bash "$SCRIPTS_SRC/tests/run.sh" "$dir"
expect_out "run.sh names every failed file and only those" "script-tests: FAILED (test-b.sh test-c.sh)"

dir="$WORK/tests-none"
mkdir -p "$dir"
expect_exit "run.sh fails when the directory has no test files" 1 bash "$SCRIPTS_SRC/tests/run.sh" "$dir"
expect_out "run.sh names the missing test files" "script-tests: FAILED (no test files)"

finish
