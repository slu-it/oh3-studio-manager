# shellcheck shell=bash
# lib.sh — helpers for the workflow script tests (tests/test-*.sh); sourced, not run on its own.
#
# Provides: make_fixture_repo, fake_bin, expect_exit, expect_out, expect_out_has, pass, fail, finish.
# Sets WORK (one temp dir for everything, removed on exit), FAKE_BIN (first on PATH), SCRIPTS_SRC (the real
# .claude/scripts tree) and exports CARGO_TARGET_DIR=$WORK/target so no script writes into the real target dir.

SCRIPTS_SRC="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WORK="$(mktemp -d)"
FAKE_BIN="$WORK/bin"
mkdir -p "$FAKE_BIN"
export CARGO_TARGET_DIR="$WORK/target"
export PATH="$FAKE_BIN:$PATH"
trap 'rm -rf "$WORK"' EXIT
fails=0

pass() { echo "PASS $1"; }
fail() { echo "FAIL $1: $2"; fails=$((fails + 1)); }

# expect_exit <case> <expected code> <command...>: the command's stdout+stderr go to $WORK/out.
expect_exit() {
  local name="$1" want="$2" got
  shift 2
  "$@" >"$WORK/out" 2>&1
  got=$?
  if [ "$got" -eq "$want" ]; then pass "$name"; else fail "$name" "exit $got, wanted $want ($(head -c 200 "$WORK/out"))"; fi
}

expect_out() { # <case> <fixed string that must be a whole line of $WORK/out>
  if grep -qxF -- "$2" "$WORK/out"; then pass "$1"; else fail "$1" "output lacks line '$2' ($(head -c 200 "$WORK/out"))"; fi
}

expect_out_has() { # <case> <substring that must be in $WORK/out>
  if grep -qF -- "$2" "$WORK/out"; then pass "$1"; else fail "$1" "output lacks '$2' ($(head -c 200 "$WORK/out"))"; fi
}

expect_out_lacks() { # <case> <substring that must not be in $WORK/out>
  if grep -qF -- "$2" "$WORK/out"; then fail "$1" "output has '$2' ($(head -c 200 "$WORK/out"))"; else pass "$1"; fi
}

# finish: prints the summary; exits 1 if any case failed.
finish() {
  if [ "$fails" -eq 0 ]; then echo "cases: OK"; exit 0; fi
  echo "cases: $fails failed"
  exit 1
}

# fake_bin <name> <<'EOF' … EOF: writes an executable (script body from stdin) into the temp bin dir.
fake_bin() {
  cat >"$FAKE_BIN/$1"
  chmod +x "$FAKE_BIN/$1"
}

# make_fixture_repo [<dir>]: a git repository with one commit on master holding a copy of .claude/scripts and a
# minimal docs/index.md. Prints its path.
make_fixture_repo() {
  local dir="${1:-$(mktemp -d "$WORK/repo.XXXXXX")}"
  mkdir -p "$dir/.claude" "$dir/docs"
  cp -R "$SCRIPTS_SRC" "$dir/.claude/scripts"
  cat >"$dir/docs/index.md" <<'MD'
# Index

| Doc | Summary | Keywords | Related |
|---|---|---|---|
MD
  git -C "$dir" init -q -b master
  git -C "$dir" add -A
  git -C "$dir" -c user.name=t -c user.email=t@example.org commit -q -m fixture
  echo "$dir"
}
