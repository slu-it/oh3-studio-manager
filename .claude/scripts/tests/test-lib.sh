#!/usr/bin/env bash
# test-lib.sh — tests lib.sh's own helpers: git isolation, on_exit, expect_exit's stdin.
# shellcheck disable=SC2119  # make_fixture_repo takes an optional dir
set -u
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

# Git identity and config come from the lib, never from the host.
expect_exit "git: config isolated" 0 test "${GIT_CONFIG_GLOBAL:-unset}" = /dev/null -a "${GIT_CONFIG_NOSYSTEM:-unset}" = 1
repo="$(make_fixture_repo)"
expect_exit "git: commits without a host identity" 0 env HOME="$WORK/no-home" git -C "$repo" commit --allow-empty -qm again
expect_exit "git: identity variables are set" 0 test -n "${GIT_AUTHOR_NAME:-}" -a -n "${GIT_AUTHOR_EMAIL:-}" -a -n "${GIT_COMMITTER_NAME:-}" -a -n "${GIT_COMMITTER_EMAIL:-}"

# on_exit hooks run next to the lib's own clean-up, in a test file that has its own idea of cleaning up.
cat >"$WORK/hooks.sh" <<T
source "$SCRIPTS_SRC/tests/lib.sh"
on_exit 'echo first >>"$WORK/hooks.log"'
on_exit 'echo second >>"$WORK/hooks.log"'
echo "\$WORK" >"$WORK/hooks.work"
T
expect_exit "on_exit: the test file exits 0" 0 bash "$WORK/hooks.sh"
if [ "$(tr '\n' ' ' <"$WORK/hooks.log" 2>/dev/null)" = "first second " ]; then pass "on_exit: hooks ran in order"; else fail "on_exit: hooks ran in order" "log: $(cat "$WORK/hooks.log" 2>&1)"; fi
if [ -d "$(cat "$WORK/hooks.work")" ]; then fail "on_exit: the lib still removes its temp dir" "still there"; else pass "on_exit: the lib still removes its temp dir"; fi

# A script under test never reads the caller's stdin.
printf 'leak\n' | expect_exit "expect_exit: stdin is /dev/null" 0 cat
expect_out_lacks "expect_exit: the command saw no input" "leak"

# Git location variables of the caller (a rebase -x exec sets GIT_DIR) never reach the fixtures.
scratch="$WORK/scratch-repo"
git init -q -b master "$scratch"
git -C "$scratch" commit -q --allow-empty -m scratch
scratch_head="$(git -C "$scratch" rev-parse HEAD)"
cat >"$WORK/leak.sh" <<T
source "$SCRIPTS_SRC/tests/lib.sh"
r="\$(make_fixture_repo | tail -n 1)"
git -C "\$r" commit --allow-empty -qm in-fixture
[ "\$(git -C "\$r" log --format=%s -1)" = in-fixture ] && [ "\$(git -C "\$r" rev-parse --show-toplevel)" = "\$(cd "\$r" && pwd -P)" ] && echo ok >"$WORK/leak.ok"
T
env GIT_DIR="$scratch/.git" GIT_WORK_TREE="$scratch" bash "$WORK/leak.sh" >/dev/null 2>&1 </dev/null
if [ "$(git -C "$scratch" rev-parse HEAD)" = "$scratch_head" ]; then pass "git: the caller's repository keeps its HEAD"; else fail "git: the caller's repository keeps its HEAD" "HEAD moved"; fi
if [ -f "$WORK/leak.ok" ]; then pass "git: the fixture has the commit"; else fail "git: the fixture has the commit" "not found"; fi

finish
