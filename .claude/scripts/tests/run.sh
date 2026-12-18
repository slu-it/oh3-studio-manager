#!/usr/bin/env bash
# run.sh — runs every test-*.sh of the workflow script tests.
#
# Usage:
#   run.sh [<dir>]    run <dir>/test-*.sh (default: the directory of this script); prints each file's lines
#
# A test file that exits non-zero or prints a "FAIL " line counts as failed.
# Last line: "script-tests: OK" or "script-tests: FAILED (<file names>)" ("no test files" when <dir> has none).
# Exit codes: 0 OK, 1 a file failed.

set -u
dir="${1:-$(cd "$(dirname "$0")" && pwd)}"
failed=()
for t in "$dir"/test-*.sh; do
  [ -e "$t" ] || continue
  name="$(basename "$t")"
  echo "=== $name"
  out="$(bash "$t" 2>&1)"
  status=$?
  printf '%s\n' "$out"
  if [ "$status" -ne 0 ] || printf '%s\n' "$out" | grep -q '^FAIL '; then failed+=("$name"); fi
done
ran="$(find "$dir" -maxdepth 1 -name 'test-*.sh' | wc -l)"
if [ "$ran" -eq 0 ]; then echo "script-tests: FAILED (no test files)"; exit 1; fi
if [ "${#failed[@]}" -eq 0 ]; then echo "script-tests: OK"; exit 0; fi
echo "script-tests: FAILED (${failed[*]})"
exit 1
