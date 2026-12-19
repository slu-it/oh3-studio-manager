#!/usr/bin/env bash
# test-modes.sh — the scripts roles call by path are executable in git's index (mode 100755), not only on disk.
set -u
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

repo="$(cd "$SCRIPTS_SRC/../.." && pwd)"
while read -r mode _ _ path; do
  if [ "$mode" = 100755 ]; then pass "mode: $path is executable in the index"; else fail "mode: $path is executable in the index" "index mode $mode"; fi
done < <(git -C "$repo" ls-files -s -- '.claude/scripts/*.sh' '.claude/scripts/tests/run.sh' '.claude/scripts/tests/test-*.sh' | grep -vE '^[0-9]+ [0-9a-f]+ [0-9]\s+\.claude/scripts/(lib/|tests/lib\.sh$)')
finish
