#!/usr/bin/env bash
# mutation-check.sh — runs cargo-mutants on the changed lines and lists every mutant no test killed.
#
# Usage:
#   mutation-check.sh [--base <commit>] [--all] [-p <package>] [-f <file>]... [-j N]   run in the foreground
#   mutation-check.sh ... --detach    start in the background; prints "run=<dir>" and returns at once
#   mutation-check.sh --wait [<dir>]  waits up to 100 s (inside the Bash tool's 2-minute default) for the latest
#                                     (or given) run; exit 5 if it still runs — then call --wait again. Never write
#                                     your own wait loop.
#
# --base: diff base (default: merge-base of master and HEAD); uncommitted changes to tracked files count too.
#   On master itself that default is HEAD: pass --base <commit before the change>, or the run is INCOMPLETE.
# --all: every mutant of the selected packages (gap backfill), not only the diff.
# -f <file>: only mutants in this file, path from the repo root (repeatable; combines with the diff). A FAILED run
#   prints the -f list of the files with survivors. When to run what: implementer.md step 6.
# --ui [--display N]: also run the #[ignore]d window tests, on Xvfb :N (default 90). For startup wiring (main.rs,
#   App::ui, data-dir resolution) that only a window test reaches; once per package, after review (step 6).
# Accepted survivors live in .claude/mutants/accepted.tsv: "<file>\t<mutation text>\t<reason>" — the mutation text is
# the part of cargo-mutants' line after "file:line:col: ", so line shifts don't break entries. The reason names the
# input that cannot tell the mutant apart. Known gaps live in .claude/mutants/gaps.tsv, same format, the reason naming
# why no test reaches the mutant (the reviewer agreed). Both still run, are reported separately and do not fail a run.
#
# Builds run in copies under $TARGET_DIR/mutants-tmp (host disk), with CARGO_TARGET_DIR unset so parallel jobs do
# not share a target dir. Without --ui, window tests (#[ignore]) are not run. On aarch64 Linux with ld.lld installed
# (setup-tools.sh), only these builds link with lld instead of GNU ld: about 40% less wall time (measured 2026-12-13,
# 17 mutants: 89 s → 53 s). x86_64 Linux links with rust-lld by default already; normal builds, macOS and CI keep
# their linker. A CARGO_ENCODED_RUSTFLAGS in the environment would win over the flag, so the script then skips it.
# The digest's linker= line says which linker the run used.
#
# Measured 2026-12-12 (12 cores, -j 4, --ui): 28 mutants across all three crates in about 2 minutes, most of it
# building eframe in the copies. Measured 2026-12-13 (-j 3, GNU ld): 7-10 s per mutant building and linking, 1-2.5 s
# testing; the 317 mutants of `--all -p oh3-app --ui` took about 17 minutes. With lld the build median fell from
# 10.1 s to 4.4 s. The digest's minutes= line is the run's wall time.
#
# Last line: "mutation-check: OK (<n> caught, ...)" or "mutation-check: FAILED (<n> survivors)" or "... INCOMPLETE".
# One run at a time, across the main session and every agent: a run refuses to start (exit 4) while a cargo-mutants
# process is alive, or a cargo, rustc, linker or test process still works in the mutant copies (a hard-killed run
# can leave those behind). Two runs at once (6 build jobs on the virtiofs target dir) hung ld.lld in D state and
# wedged the sandbox until a restart (2026-12-13, 23:52 + 23:56). There is no lock file to clear; a run killed before
# it finished never writes its exit file, so --wait on it reports "still running": start a new run instead.
#
# Exit codes: 0 no survivors outside accepted.tsv/gaps.tsv, 1 survivors, 2 incomplete (baseline failed, tool missing),
#             3 usage error, 4 another run is active, 5 still running (--wait).

set -u
# shellcheck source=lib/common.sh
source "$(dirname "$0")/lib/common.sh"
cd "$ROOT" || exit 3

ACCEPTED="$ROOT/.claude/mutants/accepted.tsv"
GAPS="$ROOT/.claude/mutants/gaps.tsv"
RUNS="$LOG_DIR/mutants"
mkdir -p "$RUNS"

base=""
all=0
detach=0
wait_run=""
waiting=0
jobs=3
ui=0
display="$DISPLAY_VERIFY"
packages=()
files=()
while [ $# -gt 0 ]; do
  case "$1" in
    --base) shift; base="${1:-}" ;;
    --all) all=1 ;;
    -p) shift; packages+=("${1:-}") ;;
    -f) shift; files+=("${1:-}") ;;
    -j) shift; jobs="${1:-3}" ;;
    --ui) ui=1 ;;
    --display) shift; display="${1:-}" ;;
    --detach) detach=1 ;;
    --wait) waiting=1; if [ -n "${2:-}" ] && [ "${2#-}" = "$2" ]; then shift; wait_run="$1"; fi ;;
    -h|--help) sed -n '2,/^$/p' "$0"; exit 0 ;;
    *) echo "mutation-check: unknown argument $1"; exit 3 ;;
  esac
  shift
done

# Succeeds when the list file has an entry for this file and mutation text.
listed() {
  [ -f "$1" ] && awk -F'\t' -v f="$2" -v t="$3" '$1 == f && $2 == t {found=1} END {exit !found}' "$1"
}

# Prints the digest of a finished run directory and exits with the run's verdict.
summarize() {
  local run="$1" out="$1/mutants.out" status
  status="$(cat "$run/exit" 2>/dev/null || echo 2)"
  if [ ! -d "$out" ]; then
    tail -20 "$run/log"
    echo "mutation-check: INCOMPLETE (no results; log: $run/log)"
    exit 2
  fi
  local caught missed timeout unviable
  caught=$(grep -c . "$out/caught.txt" 2>/dev/null || true)
  timeout=$(grep -c . "$out/timeout.txt" 2>/dev/null || true)
  unviable=$(grep -c . "$out/unviable.txt" 2>/dev/null || true)
  missed=$(grep -c . "$out/missed.txt" 2>/dev/null || true)
  local survivors=() accepted_hits=() gap_hits=()
  while IFS= read -r line; do
    [ -n "$line" ] || continue
    local file text
    file="${line%%:*}"
    text="$(printf '%s' "$line" | sed -E 's/^[^:]+:[0-9]+:[0-9]+: //')"
    if listed "$ACCEPTED" "$file" "$text"; then
      accepted_hits+=("$line")
    elif listed "$GAPS" "$file" "$text"; then
      gap_hits+=("$line")
    else
      survivors+=("$line")
    fi
  done < <(cat "$out/missed.txt" "$out/timeout.txt" 2>/dev/null)
  echo "run=$run"
  echo "caught=${caught:-0} missed=${missed:-0} timeout=${timeout:-0} unviable=${unviable:-0}" \
    "accepted=${#accepted_hits[@]} gaps=${#gap_hits[@]}"
  [ -f "$run/seconds" ] && echo "minutes=$(( ($(cat "$run/seconds") + 30) / 60 ))"
  [ -f "$run/linker" ] && echo "linker=$(cat "$run/linker")"
  if grep -qE 'baseline.*fail|FAILED in an unmutated tree' "$run/log"; then
    grep -E -A5 'FAILED in an unmutated tree|baseline' "$run/log" | head -20
    echo "mutation-check: INCOMPLETE (the unmutated tree fails its tests)"
    exit 2
  fi
  if [ "$status" -ne 0 ] && [ "$status" -ne 2 ] && [ "$status" -ne 3 ]; then
    # cargo-mutants: 0 all caught, 2 missed mutants, 3 timeouts; anything else is a tool or build problem.
    tail -15 "$run/log"
    echo "mutation-check: INCOMPLETE (cargo-mutants exited $status)"
    exit 2
  fi
  if [ "${#gap_hits[@]}" -gt 0 ]; then
    echo "--- known gaps (gaps.tsv) ---"
    printf '%s\n' "${gap_hits[@]}"
  fi
  local stale=() line file text
  while IFS= read -r line; do
    [ -n "$line" ] || continue
    file="${line%%:*}"
    text="$(printf '%s' "$line" | sed -E 's/^[^:]+:[0-9]+:[0-9]+: //')"
    if listed "$ACCEPTED" "$file" "$text" || listed "$GAPS" "$file" "$text"; then stale+=("$line"); fi
  done < <(cat "$out/caught.txt" 2>/dev/null)
  if [ "${#stale[@]}" -gt 0 ]; then
    echo "--- caught now, so remove their accepted.tsv/gaps.tsv entries ---"
    printf '%s\n' "${stale[@]}"
  fi
  if [ "${#survivors[@]}" -gt 0 ]; then
    echo "--- survivors (kill with a sharper test, remove dead code, accept with a reason," \
      "or after review list as a known gap) ---"
    printf '%s\n' "${survivors[@]}"
    local rerun
    rerun="$(printf '%s\n' "${survivors[@]}" | cut -d: -f1 | sort -u | sed 's/^/-f /' | tr '\n' ' ')"
    echo "rerun only these files: $rerun"
    echo "mutation-check: FAILED (${#survivors[@]} survivors)"
    exit 1
  fi
  echo "mutation-check: OK (${caught:-0} caught, ${unviable:-0} unviable, ${#accepted_hits[@]} accepted," \
    "${#gap_hits[@]} known gaps)"
  exit 0
}

if [ "$waiting" -eq 1 ]; then
  [ -n "$wait_run" ] || wait_run="$(readlink "$RUNS/latest" 2>/dev/null || true)"
  [ -d "$wait_run" ] || { echo "mutation-check: no run to wait for"; exit 3; }
  for _ in $(seq 1 50); do
    [ -f "$wait_run/exit" ] && summarize "$wait_run"
    sleep 2
  done
  echo "run=$wait_run"
  grep -oE '[0-9]+/[0-9]+ mutants tested' "$wait_run/log" 2>/dev/null | tail -1
  echo "mutation-check: still running (call --wait again)"
  exit 5
fi

cargo mutants --version >/dev/null 2>&1 || { echo "mutation-check: INCOMPLETE (run setup-tools.sh)"; exit 2; }
cargo nextest --version >/dev/null 2>&1 || { echo "mutation-check: INCOMPLETE (run setup-tools.sh)"; exit 2; }

for f in "${files[@]}"; do
  case "$f" in /*|'') f="" ;; esac
  if [ -z "$f" ] || [ ! -f "$f" ]; then
    echo "mutation-check: every -f needs a file's path from the repo root"
    exit 3
  fi
done

# By process name, never by a pattern on the command line: that would also match shells and editors naming the tool.
active="$(pgrep -x cargo-mutants | head -1)"
[ -n "$active" ] || active="$(ps -eo pid=,comm=,args= | awk -v copies="$TARGET_DIR/mutants-tmp/" \
  '$2 ~ /^(cargo|rustc|ld|ld.lld|cc|cargo-nextest)$/ && index($0, copies) { print $1; exit }')"
if [ -n "$active" ]; then
  echo "mutation-check: another run is active (pid $active, latest run=$(readlink "$RUNS/latest"))."
  echo "mutation-check: one run at a time: let it finish (--wait <dir>), then start yours."
  exit 4
fi

run="$RUNS/$(date +%Y%m%d-%H%M%S)"
mkdir -p "$run" "$TARGET_DIR/mutants-tmp"
ln -sfn "$run" "$RUNS/latest"

# --test-workspace: a mutant in one crate is also tested by the crates depending on it.
# --minimum-test-timeout: longer than the window test's own 30 s deadline, so a missing window is a failure, not a
# timeout.
args=(mutants --test-tool nextest --test-workspace=true --minimum-test-timeout 60 --jobs "$jobs" --output "$run"
  --no-shuffle)
for f in "${files[@]}"; do args+=(--file "$f"); done
if [ "${#packages[@]}" -gt 0 ]; then
  for p in "${packages[@]}"; do args+=(--package "$p"); done
else
  args+=(--workspace)
fi
if [ "$all" -eq 0 ]; then
  if [ -z "$base" ]; then
    base="$(git merge-base master HEAD)"
    if [ "$base" = "$(git rev-parse HEAD)" ] && git diff --quiet HEAD -- '*.rs'; then
      echo "mutation-check: INCOMPLETE (on master with nothing uncommitted: pass --base <commit before the change>)"
      exit 2
    fi
  fi
  git diff "$base" -- '*.rs' > "$run/diff.patch"
  if [ ! -s "$run/diff.patch" ]; then
    echo "mutation-check: no Rust changes against $base"
    echo "mutation-check: OK (nothing to mutate)"
    exit 0
  fi
  args+=(--in-diff "$run/diff.patch")
  echo "base=$base"
fi

link_env=()
if [ "$(uname -s)-$(uname -m)" = "Linux-aarch64" ] && command -v ld.lld >/dev/null 2>&1 \
    && [ -z "${CARGO_ENCODED_RUSTFLAGS+set}" ]; then
  link_env=(RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-C link-arg=-fuse-ld=lld")
  echo lld > "$run/linker"
else
  echo default > "$run/linker"
fi
echo "linker=$(cat "$run/linker")"

ui_env=()
if [ "$ui" -eq 1 ]; then
  "$ROOT/.claude/scripts/setup-display.sh" "$display" >/dev/null || { echo "mutation-check: INCOMPLETE (display)"; exit 2; }
  args+=(--cargo-test-arg=--run-ignored=all)
  ui_env=(-u WAYLAND_DISPLAY DISPLAY=":$display" LIBGL_ALWAYS_SOFTWARE=1)
  echo "ui=:$display"
fi

runner() {
  local start status
  start=$(date +%s)
  env -u CARGO_TARGET_DIR "${ui_env[@]}" "${link_env[@]}" TMPDIR="$TARGET_DIR/mutants-tmp" \
    cargo "${args[@]}" >"$run/log" 2>&1
  status=$?
  echo $(( $(date +%s) - start )) > "$run/seconds"
  echo "$status" > "$run/exit.tmp" && mv "$run/exit.tmp" "$run/exit"
}

if [ "$detach" -eq 1 ]; then
  runner </dev/null >/dev/null 2>&1 &
  echo "run=$run"
  echo "mutation-check: started in the background; call --wait"
  exit 0
fi
runner
summarize "$run"
