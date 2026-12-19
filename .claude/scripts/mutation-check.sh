#!/usr/bin/env bash
# mutation-check.sh — runs cargo-mutants on the changed lines and lists every mutant no test killed.
#
# Usage:
#   mutation-check.sh [--base <commit>] [--all] [-p <package>] [-f <file>]... [-j N]   run in the foreground
#   mutation-check.sh ... --rerun <run dir>   only what the earlier run left over (see --rerun below)
#   mutation-check.sh ... --detach    start in the background; prints "run=<dir>" and returns at once
#   mutation-check.sh --wait [<dir>]  waits up to 100 s (inside the Bash tool's 2-minute default) for the latest
#                                     (or given) run; exit 5 if it still runs — then call --wait again. Never write
#                                     your own wait loop.
#
# --base: diff base (default: merge-base of master and HEAD); uncommitted changes to tracked files count too.
#   On master itself that default is HEAD: pass --base <commit before the change>, or the run is INCOMPLETE.
# --all: every mutant of the selected packages (gap backfill), not only the diff.
# -f <file>: only mutants in this file, path from the repo root (repeatable; combines with the diff). When to run
#   what: implementer.md step 6.
# --rerun <run dir>: after a FAILED run and its fixes, test only what that run missed or timed out, what moved in the
#   diff and what is new. The new run's pass 1 starts from the earlier run's final lists (caught = both passes', plus
#   the ones its own earlier runs caught; unviable) and adds --iterate, which skips a mutant by its full name
#   (file:line:col: text); missed and timeout mutants are always retested. Usable with --base, -f, --ui. The FAILED
#   digest ends with the complete command: "rerun: mutation-check.sh --base <hash> [-f ..] [--ui] --rerun <this run>".
# --ui [--display N]: also run the #[ignore]d window tests, on Xvfb :N (default 90). For startup wiring (main.rs,
#   App::ui, data-dir resolution) that only a window test reaches; once per package, after review (step 6).
# Accepted survivors live in .claude/mutants/accepted.tsv: "<file>\t<mutation text>\t<reason>" — the mutation text is
# the part of cargo-mutants' line after "file:line:col: ", so line shifts don't break entries. The reason names the
# input that cannot tell the mutant apart. Known gaps live in .claude/mutants/gaps.tsv, same format, the reason naming
# why no test reaches the mutant (the reviewer agreed). Both still run, are reported separately and do not fail a run.
#
# A run has three phases (--wait prints "phase: precheck|pass 1|pass 2" and the progress line of the running pass):
# 1. precheck (replaces cargo-mutants' own baseline): `cargo nextest run --workspace --no-run`, then every test of the
#    workspace, in this checkout (with --ui: plus the window tests, --run-ignored all, on the run's display). A failing
#    test ends the run: the digest lists it and says "INCOMPLETE (the unmutated tree fails its tests)" (a build error:
#    "does not build"), exit 2, no mutant is built. cargo-mutants runs with --baseline skip --timeout T,
#    T = max(60, 3 x the pre-check's test seconds); the digest prints "precheck=<s>s timeout=<T>s". Why (spike with
#    cargo-mutants 27.1.0, 2026-12-19): the baseline runs only the mutated package's tests whatever --test-workspace
#    says, so a failing oh3-app test with a mutation in oh3-core passed it and made every mutant look caught; a failing
#    test in the mutated package stops the run with exit 4 ("cargo test failed in an unmutated tree"); --baseline
#    skip alone would make a broken tree look fully caught; without a baseline the timeout is --timeout or a fixed
#    300 s and --minimum-test-timeout is ignored. The pre-check certifies the checkout once and --baseline skip means
#    nothing re-checks it, so the script fingerprints the tree (HEAD, changes to tracked files, names and contents of
#    untracked files that are not ignored) before the pre-check and compares it before pass 2 and after the last pass;
#    a difference ends the run "INCOMPLETE (the tree changed during the run)" and names the phase. Do not edit the
#    checkout while a run is going. The --ui pre-check runs the window tests in parallel, like the passes (and unlike
#    verify.sh --ui's one-at-a-time profile): they read their pixels through Composite, and the pre-check should see
#    what the mutation tests see.
# cargo-mutants reads .cargo/mutants.toml (test helpers excluded, ADR 0022); never pass --exclude or --exclude-re here:
#    they would replace the config's lists.
# 2. pass 1: every mutant, --test-workspace=false: nextest runs only the mutated crate's tests and stops at the first
#    failing one (1.5-4 s; with --test-workspace=true oh3-app's roughly 2000 tests come first, so a mutant only an
#    oh3-core test catches waited about 12 s).
# 3. pass 2, only when pass 1 left a missed or timeout mutant in a crate other workspace crates depend on
#    (with_dependents in lib/common.sh: every crate with dependents gets a pass 2, today oh3-core, oh3-storage, oh3-ui,
#    oh3-calendar and oh3-sheets): --test-workspace=true --iterate over the same
#    diff, its output folder $run/pass2 prepared with pass 1's caught, previously_caught and unviable lists, so only
#    the uncaught mutants run again, now with every test.
# The digest merges the passes: caught = both, missed and timeout = pass 2's when it ran, else pass 1's, unviable =
# pass 1's; "passes=1|2" says which ran. caught= counts only what this run's passes caught (caught_now); carried=
# counts what earlier runs caught and a --rerun skipped. Accepted/gaps entries work on the merged missed lists, the
# stale-entry hint on caught_now. A --rerun refuses a run of another checkout (the runs folder is shared through
# CARGO_TARGET_DIR): exit 3. A run counts as running from its start (runner.pid), also in the pre-check, when no
# cargo-mutants process exists.
#
# Builds run in copies, one folder per run, with CARGO_TARGET_DIR unset so parallel jobs do not share a target dir,
# and without debug info (CARGO_PROFILE_DEV_DEBUG=0; the dev profile's line tables only, no test reads them). The copies live
# on the machine's own disk: /var/tmp/oh3-mutants/<run> when the repo is on another filesystem (the sandbox mounts it
# over virtiofs), else $TARGET_DIR/mutants-tmp/<run>; OH3_MUTANTS_TMP overrides. On the virtiofs mount, ld.lld hung
# in D state (__fuse_dax_fault) three times (2026-12-13/14) and wedged the sandbox until a restart. A run's copies
# are removed by cargo-mutants when it ends; a run killed before that leaves them, and the next run removes them.
# A copy measured 1.9 GB (2026-12-14, -j 3: 5.7 GB per run), so a run refuses to start (exit 4) without 2 GB per job
# free on that disk. The sandbox's own disk has 20 GB with about 9 GB free: room for one run, not two.
# Without --ui, window tests (#[ignore]) are not run. On aarch64 Linux with ld.lld installed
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
# Last line: "mutation-check: OK (<n> caught, ...)" or "OK (nothing to mutate)" (cargo-mutants found no mutant, e.g. Rust
# changes only in examples) or "mutation-check: FAILED (<n> survivors)" or "... INCOMPLETE".
# At most MAX_RUNS runs at a time, across the main session and every agent: a run refuses to start (exit 4) while
# that many cargo-mutants processes are alive, or while a cargo, rustc, linker or test process of a dead run still
# works in the copies (a hard-killed run can leave those behind). There is no lock file to clear; a run killed before
# it finished never writes its exit file, so --wait on it reports "still running": start a new run instead.
#
# Exit codes: 0 no survivors outside accepted.tsv/gaps.tsv, 1 survivors, 2 incomplete (pre-check failed, tool missing),
#             3 usage error, 4 too many runs active or too little room for the copies, 5 still running (--wait).

set -u
# shellcheck source=lib/common.sh
source "$(dirname "$0")/lib/common.sh"
cd "$ROOT" || exit 3

ACCEPTED="$ROOT/.claude/mutants/accepted.tsv"
GAPS="$ROOT/.claude/mutants/gaps.tsv"
RUNS="$LOG_DIR/mutants"
mkdir -p "$RUNS"
# Runs allowed at once; see the header.
MAX_RUNS="${OH3_MAX_MUTATION_RUNS:-1}"
# Free space a run needs per job for its copy (1.9 GB measured).
GB_PER_JOB=2

base=""
all=0
detach=0
wait_run=""
rerun=""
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
    --rerun) shift; rerun="${1:-}" ;;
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

# Writes <run>/final/{caught_now,caught,missed,timeout,unviable}.txt: the lists of both passes as one. caught_now = what
# this run's passes caught; caught = that plus what earlier runs caught (--iterate moved those to previously_caught.txt;
# the next --rerun starts from it); missed and timeout = pass 2's when it ran, else pass 1's; unviable = pass 1's plus
# the ones an earlier run found (prev-unviable.txt).
merge_lists() {
  local run="$1" o1="$1/mutants.out" o2="$1/pass2/mutants.out" fin="$1/final" src="$1/mutants.out"
  mkdir -p "$fin"
  [ -d "$o2" ] && src="$o2"
  cat "$o1/caught.txt" "$o2/caught.txt" 2>/dev/null | sort -u >"$fin/caught_now.txt"
  cat "$fin/caught_now.txt" "$o1/previously_caught.txt" "$o2/previously_caught.txt" 2>/dev/null \
    | sort -u >"$fin/caught.txt"
  cat "$src/missed.txt" >"$fin/missed.txt" 2>/dev/null
  cat "$src/timeout.txt" >"$fin/timeout.txt" 2>/dev/null
  cat "$o1/unviable.txt" "$run/prev-unviable.txt" 2>/dev/null | sort -u >"$fin/unviable.txt"
}

# Prints the digest of a finished run directory and exits with the run's verdict.
summarize() {
  local run="$1" out="$1/mutants.out" status
  status="$(cat "$run/exit" 2>/dev/null || echo 2)"
  if [ -f "$run/precheck.failed" ]; then
    echo "run=$run"
    [ -f "$run/seconds" ] && echo "minutes=$(( ($(cat "$run/seconds") + 30) / 60 ))"
    [ -f "$run/linker" ] && echo "linker=$(cat "$run/linker")"
    if [ "$(cat "$run/precheck.failed")" = build ]; then
      grep -E -A6 '^error' "$run/precheck-build.log" | head -40
      echo "mutation-check: INCOMPLETE (the unmutated tree does not build)"
      exit 2
    fi
    if grep -qE '^ *(FAIL|SIGSEGV|SIGABRT|TIMEOUT) \[' "$run/precheck.log"; then
      grep -E '^ *(FAIL|SIGSEGV|SIGABRT|TIMEOUT) \[' "$run/precheck.log" | sed -E 's/^ +//' | sort -u | head -20
    else
      tail -20 "$run/precheck.log"
    fi
    echo "mutation-check: INCOMPLETE (the unmutated tree fails its tests)"
    exit 2
  fi
  if [ -f "$run/tree.changed" ]; then
    echo "run=$run"
    [ -f "$run/seconds" ] && echo "minutes=$(( ($(cat "$run/seconds") + 30) / 60 ))"
    [ -f "$run/linker" ] && echo "linker=$(cat "$run/linker")"
    echo "tree changed during: $(cat "$run/tree.changed")"
    echo "mutation-check: INCOMPLETE (the tree changed during the run)"
    exit 2
  fi
  if [ ! -d "$out" ] && [ "$status" -eq 0 ] && grep -qF 'No mutants to filter' "$run/log" 2>/dev/null; then
    # cargo-mutants found nothing to mutate (Rust changes only in examples, say) and writes no results then.
    echo "run=$run"
    [ -f "$run/seconds" ] && echo "minutes=$(( ($(cat "$run/seconds") + 30) / 60 ))"
    echo "mutation-check: OK (nothing to mutate)"
    exit 0
  fi
  if [ ! -d "$out" ]; then
    tail -20 "$run/log"
    echo "mutation-check: INCOMPLETE (no results; log: $run/log)"
    exit 2
  fi
  local passes=1 fin="$run/final"
  [ -d "$run/pass2/mutants.out" ] && passes=2
  merge_lists "$run"
  out="$fin"
  local caught missed timeout unviable
  local carried
  caught=$(grep -c . "$out/caught_now.txt" 2>/dev/null || true)
  carried=$(( $(grep -c . "$out/caught.txt" 2>/dev/null || true) - ${caught:-0} ))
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
  echo "carried=$carried"
  echo "passes=$passes"
  [ -f "$run/seconds" ] && echo "minutes=$(( ($(cat "$run/seconds") + 30) / 60 ))"
  [ -f "$run/precheck" ] && cat "$run/precheck"
  [ -f "$run/linker" ] && echo "linker=$(cat "$run/linker")"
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
  done < <(cat "$out/caught_now.txt" 2>/dev/null)
  if [ "${#stale[@]}" -gt 0 ]; then
    echo "--- caught now, so remove their accepted.tsv/gaps.tsv entries ---"
    printf '%s\n' "${stale[@]}"
  fi
  if [ "${#survivors[@]}" -gt 0 ]; then
    echo "--- survivors (kill with a sharper test, remove dead code, accept with a reason," \
      "or after review list as a known gap) ---"
    printf '%s\n' "${survivors[@]}"
    echo "rerun: .claude/scripts/mutation-check.sh $(cat "$run/rerun-args" 2>/dev/null) --rerun $run"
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
  for _ in $(seq 1 "${OH3_WAIT_ROUNDS:-50}"); do
    [ -f "$wait_run/exit" ] && summarize "$wait_run"
    sleep "${OH3_WAIT_STEP:-2}"
  done
  echo "run=$wait_run"
  phase="$(cat "$wait_run/phase" 2>/dev/null)"
  [ -n "$phase" ] && echo "phase: $phase"
  progress_log="$wait_run/log"
  [ "$phase" = "pass 2" ] && progress_log="$wait_run/log2"
  grep -oE '[0-9]+/[0-9]+ mutants tested' "$progress_log" 2>/dev/null | tail -1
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

if [ -n "$rerun" ] && [ ! -d "$rerun/mutants.out" ]; then
  echo "mutation-check: --rerun needs a finished run's folder (the one a digest prints as run=...), got '$rerun'"
  exit 3
fi
if [ -n "$rerun" ] && [ -f "$rerun/root" ] && [ "$(cat "$rerun/root")" != "$ROOT" ]; then
  echo "mutation-check: --rerun '$rerun' belongs to another checkout ($(cat "$rerun/root")): its lists name other files"
  exit 3
fi

# Where the copies go: the machine's own disk, never the sandbox's virtiofs mount (see the header).
if [ -n "${OH3_MUTANTS_TMP:-}" ]; then
  copies_root="$OH3_MUTANTS_TMP"
elif [ "$(stat -f -c %T "$ROOT" 2>/dev/null)" != "$(stat -f -c %T /var/tmp 2>/dev/null)" ]; then
  copies_root=/var/tmp/oh3-mutants
else
  copies_root="$TARGET_DIR/mutants-tmp"
fi
mkdir -p "$copies_root"

# The live runs' folders, by the --output in cargo-mutants' arguments. Processes by name, never by a pattern on the
# whole command line: that would also match shells and editors naming the tool.
live_runs=()
for pid in $(pgrep -x cargo-mutants); do
  out="$(tr '\0' '\n' < "/proc/$pid/cmdline" 2>/dev/null | grep -A1 -x -- --output | tail -1)"
  [ -n "$out" ] && live_runs+=("$(basename "$out")")
done

# A run is also alive while its runner is: before and between cargo-mutants' passes no such process exists.
for pidfile in "$RUNS"/*/runner.pid; do
  [ -f "$pidfile" ] || continue
  rdir="$(dirname "$pidfile")"
  [ -f "$rdir/exit" ] && continue
  rpid="$(cat "$pidfile")"
  # The pid must still be a mutation-check: after a hard kill and a restart it may belong to any process.
  case "$(ps -p "$rpid" -o args= 2>/dev/null)" in *mutation-check.sh*) live_runs+=("$(basename "$rdir")") ;; esac
done

# Copies of runs that are no longer alive: left by a killed run. Its stray builds first, then its folder.
for dir in "$copies_root"/*/; do
  [ -d "$dir" ] || continue
  id="$(basename "$dir")"
  case " ${live_runs[*]} " in *" $id "*) continue ;; esac
  # A run that has made its folder but not yet started cargo-mutants is not left over: only folders idle 5 minutes.
  [ -n "$(find "$dir" -maxdepth 0 -mmin +5)" ] || continue
  stray="$(ps -eo pid=,comm=,args= | awk -v copies="$dir" \
    '$2 ~ /^(cargo|rustc|ld|ld.lld|cc|cargo-nextest)$/ && index($0, copies) { print $1; exit }')"
  if [ -n "$stray" ]; then
    echo "mutation-check: a killed run's build still works in $dir (pid $stray): wait for it to end, then start."
    exit 4
  fi
  rm -rf "$dir"
done

if [ "${#live_runs[@]}" -ge "$MAX_RUNS" ]; then
  echo "mutation-check: ${#live_runs[@]} run(s) active (${live_runs[*]}), at most $MAX_RUNS at a time:" \
    "let one finish (--wait <dir>), then start yours."
  exit 4
fi
free_gb=$(( $(df -Pk "$copies_root" | awk 'NR == 2 { print $4 }') / 1024 / 1024 ))
if [ "$free_gb" -lt $(( jobs * GB_PER_JOB + 1 )) ]; then
  echo "mutation-check: only ${free_gb} GB free in $copies_root; a run with -j $jobs needs" \
    "$(( jobs * GB_PER_JOB + 1 )) GB. Free some room or use fewer jobs."
  exit 4
fi

run="$RUNS/$(date +%Y%m%d-%H%M%S)"
copies="$copies_root/$(basename "$run")"
mkdir -p "$run"
ln -sfn "$run" "$RUNS/latest"

# Shared by the passes (see the header): tool, jobs, order. Each pass adds its own --output, --test-workspace and the
# --baseline skip --timeout the pre-check measured.
args=(--test-tool nextest --jobs "$jobs" --no-shuffle)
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

echo "$ROOT" >"$run/root"
# The command that repeats this run's selection, for the digest's rerun hint.
{
  if [ "$all" -eq 1 ]; then printf -- '--all'; else printf -- '--base %s' "$(git rev-parse --verify "$base^{commit}" 2>/dev/null || echo "$base")"; fi
  for p in "${packages[@]}"; do printf -- ' -p %s' "$p"; done
  for f in "${files[@]}"; do printf -- ' -f %s' "$f"; done
  [ "$jobs" -eq 3 ] || printf -- ' -j %s' "$jobs"
  if [ "$ui" -eq 1 ]; then
    printf -- ' --ui'
    [ "$display" = "$DISPLAY_VERIFY" ] || printf -- ' --display %s' "$display"
  fi
  echo
} >"$run/rerun-args"

# --rerun: pass 1 starts from the earlier run's final lists, so --iterate tests only what was missed or timed out, what
# moved and what is new (cargo-mutants skips by full name, line and column included).
iterate_first=()
if [ -n "$rerun" ]; then
  merge_lists "$rerun"
  mkdir -p "$run/mutants.out"
  cp "$rerun/final/caught.txt" "$run/mutants.out/caught.txt"
  cp "$rerun/final/unviable.txt" "$run/mutants.out/unviable.txt"
  cp "$rerun/final/unviable.txt" "$run/prev-unviable.txt"
  iterate_first=(--iterate)
  echo "rerun=$rerun"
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
echo "copies=$copies"

ui_env=()
if [ "$ui" -eq 1 ]; then
  "$ROOT/.claude/scripts/setup-display.sh" "$display" >/dev/null || { echo "mutation-check: INCOMPLETE (display)"; exit 2; }
  args+=(--cargo-test-arg=--run-ignored=all)
  ui_env=(-u WAYLAND_DISPLAY DISPLAY=":$display" LIBGL_ALWAYS_SOFTWARE=1)
  echo "ui=:$display"
fi

# A hash of the checkout's state: HEAD, every change to tracked files, the names and contents of untracked files that
# are not ignored. The pre-check certifies this state once; the passes copy it minutes later (--baseline skip means
# cargo-mutants never notices an edit in between: a failing test would count as "caught").
tree_fingerprint() {
  {
    git rev-parse HEAD
    git diff HEAD --binary
    git ls-files --others --exclude-standard -z | sort -z | xargs -0 -r sha256sum
  } 2>&1 | sha256sum
}

# Fails, and records the phase in tree.changed, when the checkout is not what the pre-check ran on.
tree_unchanged() {
  [ "$(tree_fingerprint)" = "$fingerprint" ] && return 0
  echo "$1" >"$run/tree.changed"
  return 1
}

# The pre-check: the workspace's tests in this checkout, before any mutant (replaces cargo-mutants' baseline, which
# only runs the mutated package's tests). Sets precheck_seconds; on a failure writes precheck.failed and returns 1.
precheck() {
  local test_args=(nextest run --workspace --no-fail-fast --status-level fail --final-status-level fail)
  [ "$ui" -eq 1 ] && test_args+=(--run-ignored all)
  if ! cargo nextest run --workspace --no-run >"$run/precheck-build.log" 2>&1; then
    echo build >"$run/precheck.failed"
    return 1
  fi
  local t0 status
  t0=$(date +%s)
  env "${ui_env[@]}" cargo "${test_args[@]}" >"$run/precheck.log" 2>&1
  status=$?
  precheck_seconds=$(( $(date +%s) - t0 ))
  if [ "$status" -ne 0 ]; then
    echo tests >"$run/precheck.failed"
    return 1
  fi
}

# Succeeds when a mutant pass 1 left uncaught sits in a crate other workspace crates depend on: only then do their
# tests matter for it (pass 2).
needs_pass2() {
  local meta line file pkg
  meta="$(cargo metadata --format-version 1 --no-deps --manifest-path "$ROOT/Cargo.toml")" || return 1
  while IFS= read -r line; do
    [ -n "$line" ] || continue
    file="${line%%:*}"
    pkg="$(printf '%s' "$meta" | jq -r --arg f "$ROOT/$file" '.packages[]
      | (.manifest_path | sub("Cargo.toml$"; "")) as $dir | select($f | startswith($dir)) | .name' | head -1)"
    [ -n "$pkg" ] || continue
    [ "$(with_dependents "$pkg" | grep -c .)" -gt 1 ] && return 0
  done < <(cat "$run/mutants.out/missed.txt" "$run/mutants.out/timeout.txt" 2>/dev/null)
  return 1
}

# One cargo-mutants pass: <name> <output dir> <log> <--test-workspace value>; returns its exit status.
mutants_pass() {
  echo "$1" >"$run/phase"
  env -u CARGO_TARGET_DIR "${ui_env[@]}" "${link_env[@]}" CARGO_PROFILE_DEV_DEBUG=0 TMPDIR="$copies" \
    cargo mutants --test-workspace="$4" --baseline skip --timeout "$timeout" --output "$2" "${args[@]}" "${pass_extra[@]}" \
    >"$3" 2>&1
}

runner() {
  local start status timeout pass_extra=("${iterate_first[@]}") fingerprint
  start=$(date +%s)
  fingerprint="$(tree_fingerprint)"
  echo "$BASHPID" >"$run/runner.pid"
  mkdir -p "$copies"
  echo precheck >"$run/phase"
  if precheck; then
    timeout=$(( precheck_seconds * 3 ))
    [ "$timeout" -ge 60 ] || timeout=60
    echo "precheck=${precheck_seconds}s timeout=${timeout}s" >"$run/precheck"
    mutants_pass "pass 1" "$run" "$run/log" false
    status=$?
    if { [ "$status" -eq 0 ] || [ "$status" -eq 2 ] || [ "$status" -eq 3 ]; } && needs_pass2; then
      if tree_unchanged "pass 1"; then
        # Pass 2 starts from pass 1's results, so --iterate retests only the mutants no test killed.
        mkdir -p "$run/pass2/mutants.out"
        for k in caught previously_caught; do
          [ -f "$run/mutants.out/$k.txt" ] && cp "$run/mutants.out/$k.txt" "$run/pass2/mutants.out/$k.txt"
        done
        cat "$run/mutants.out/unviable.txt" "$run/prev-unviable.txt" 2>/dev/null | sort -u \
          >"$run/pass2/mutants.out/unviable.txt"
        pass_extra=(--iterate)
        mutants_pass "pass 2" "$run/pass2" "$run/log2" true
        status=$?
        tree_unchanged "pass 2" || status=2
      else
        status=2
      fi
    else
      tree_unchanged "pass 1" || status=2
    fi
  else
    status=2
  fi
  echo "done" >"$run/phase"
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
