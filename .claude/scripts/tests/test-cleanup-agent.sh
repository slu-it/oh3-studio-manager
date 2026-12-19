#!/usr/bin/env bash
# test-cleanup-agent.sh — tests cleanup-agent.sh with real stand-in processes (executable scripts named like the
# tools, started with a given cwd and DISPLAY, blocked on a fifo) in a fixture repository. Displays 193-195 only:
# 93-99 belong to real agents' briefs. Every stand-in is stopped in on_exit.
# shellcheck disable=SC2016,SC2119,SC2317  # helpers are called indirectly
set -u
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

export CLEANUP_GRACE=1
# Safety net: the script looks only at the stand-ins' pids, so even a deliberately broken variant cannot touch a
# real process of the sandbox (a real cargo or Xvfb). standin() keeps it current.
export CLEANUP_ALLOW_PIDS=0
SI="$WORK/standins"
mkdir -p "$SI"
SI_PIDS=()
SI_NAMES=()
stop_standins() {
  local i
  for i in "${!SI_PIDS[@]}"; do
    # only a process we started and that still has the stand-in's name (the pid may have been reused)
    if [ "$(ps -o comm= -p "${SI_PIDS[$i]}" 2>/dev/null)" = "${SI_NAMES[$i]}" ]; then kill -KILL "${SI_PIDS[$i]}" 2>/dev/null; fi
  done
}
on_exit stop_standins

N=0
# standin <name> <cwd> [<display or "">] [<env assignment>] [<args>...]: starts a stand-in process, sets SP to its pid.
# With SI_EXE set, the script runs under that copy of bash, so the process is named after the copy and its
# executable is the copy (a nextest test binary under the target dir); <name> is then only the script's name.
standin() {
  local name="$1" cwd="$2" disp="${3:-}" extra="${4:-}" dir
  shift $(($# < 4 ? $# : 4))
  N=$((N + 1))
  dir="$SI/$N"
  mkdir -p "$dir"
  # #!/bin/bash, not env: through env the process is named bash, not like the tool
  cat >"$dir/$name" <<'S'
#!/bin/bash
[ -n "${STANDIN_IGNORE_TERM:-}" ] && trap '' TERM
[ -n "${STANDIN_TERM_MARK:-}" ] && trap 'echo term >"$STANDIN_TERM_MARK"; exit 0' TERM
[ -n "${STANDIN_RENAME_ON_USR1:-}" ] && trap 'echo -n renamed >/proc/self/comm' USR1
[ -n "${STANDIN_RENAME_ON_TERM:-}" ] && trap 'echo -n renamed >/proc/self/comm' TERM
echo $$ >"$0.pid"
exec 3<>"$0.fifo"
while [ "$SECONDS" -lt 300 ]; do read -r -t 5 -u 3; done
S
  chmod +x "$dir/$name"
  mkfifo "$dir/$name.fifo"
  # shellcheck disable=SC2086  # $extra is one NAME=value or empty
  local comm_name="${SI_EXE:+${SI_EXE##*/}}"
  comm_name="${comm_name:-$name}"
  if [ -n "${SI_ORPHAN:-}" ]; then
    # double fork: init reaps it when it dies, so ps shows nothing at all afterwards (as for a real orphaned Xvfb)
    # shellcheck disable=SC2086
    ( ( cd "$cwd" && exec env -u DISPLAY ${disp:+"DISPLAY=$disp"} ${extra:+"$extra"} "$dir/$name" "$@" ) & ) </dev/null >/dev/null 2>&1
    for _ in $(seq 1 100); do [ -s "$dir/$name.pid" ] && break; sleep 0.05; done
    SP="$(cat "$dir/$name.pid")"
  else
    ( cd "$cwd" && exec env -u DISPLAY ${disp:+"DISPLAY=$disp"} ${extra:+"$extra"} ${SI_EXE:+"$SI_EXE"} "$dir/$name" "$@" ) </dev/null >/dev/null 2>&1 &
    SP=$!
    disown "$SP"
  fi
  SI_PIDS+=("$SP")
  SI_NAMES+=("${comm_name:0:15}")
  export CLEANUP_ALLOW_PIDS="${SI_PIDS[*]}"
  # wait until exec has happened: the process carries the stand-in's name
  local i
  for i in $(seq 1 100); do
    [ "$(ps -o comm= -p "$SP" 2>/dev/null)" = "${comm_name:0:15}" ] && return 0
    sleep 0.05
  done
  echo "stand-in $name did not start" >&2
}
gone() { # <pid>: no such process, or a zombie awaiting our wait
  local st
  st="$(ps -o stat= -p "$1" 2>/dev/null)"
  [ -z "$st" ] || [ "${st#Z}" != "$st" ]
}
expect_gone() { if gone "$2"; then pass "$1"; else fail "$1" "pid $2 still runs"; fi; }
expect_alive() { if gone "$2"; then fail "$1" "pid $2 is gone"; else pass "$1"; fi; }

# new_case: a fresh fixture repo ($repo) with a worktree $wt under .claude/worktrees/ and a fake setup-display.sh.
new_case() {
  # stand-ins of earlier cases must not take part in this one
  stop_standins
  SI_PIDS=()
  SI_NAMES=()
  export CLEANUP_ALLOW_PIDS=0
  repo="$(cd "$(make_fixture_repo)" && pwd -P)"
  # The fake records its call; when $WORK/rename-pid exists it also makes that stand-in rename itself (SIGUSR1) and
  # waits until it has, like a pid reused between the scan and the stop.
  cat >"$repo/.claude/scripts/setup-display.sh" <<F
#!/usr/bin/env bash
echo "setup-display \$*" >>"$WORK/setup-display.log"
if [ -f "$WORK/kill-pid" ]; then
  k="\$(cat "$WORK/kill-pid")"
  kill -KILL "\$k"
  for _ in \$(seq 1 100); do [ -z "\$(ps -o comm= -p "\$k")" ] && break; sleep 0.05; done
fi
if [ -f "$WORK/rename-pid" ]; then
  p="\$(cat "$WORK/rename-pid")"
  kill -USR1 "\$p"
  for _ in \$(seq 1 100); do [ "\$(ps -o comm= -p "\$p")" != Xvfb ] && break; sleep 0.05; done
fi
exit 0
F
  rm -f "$WORK/setup-display.log"
  git -C "$repo" add -A
  git -C "$repo" commit -q -m "fake setup-display"
  wt="$repo/.claude/worktrees/agent-one"
  git -C "$repo" worktree add -q -b agent-one "$wt" master
  other="$WORK/elsewhere-$N"
  mkdir -p "$other"
  mkdir -p "$wt/crates/deep"
}
ca() { bash "$repo/.claude/scripts/cleanup-agent.sh" "$@"; }

# --- worktree mode: stopping
new_case
standin cargo "$wt"; in_wt=$SP
standin cargo "$wt/crates/deep"; in_deep=$SP
standin cargo "$other"; outside=$SP
expect_exit "worktree: stops stand-ins with their cwd in the worktree: exit 0" 0 ca --worktree "$wt"
expect_gone "worktree: cwd in the worktree root is stopped" "$in_wt"
expect_gone "worktree: cwd in a subdirectory is stopped" "$in_deep"
expect_alive "worktree: cwd elsewhere survives" "$outside"
expect_out "worktree: prints one line per process" "stopped $in_wt cargo (cwd in worktree)"
expect_last "worktree: last line counts" "cleanup-agent: OK (2 stopped)"

new_case
siblings="$repo/.claude/worktrees/agent-one-more"
mkdir -p "$siblings"
standin cargo "$siblings"; sibling=$SP
expect_exit "worktree: a sibling folder with the same name prefix: exit 0" 0 ca --worktree "$wt"
expect_alive "worktree: a sibling folder with the same name prefix survives" "$sibling"
expect_last "worktree: nothing to stop" "cleanup-agent: OK (0 stopped)"

new_case
names="cargo cargo-nextest cargo-mutants rustc ld ld.lld cc oh3-studio-manager Xvfb"
declare -A named
for n in $names; do standin "$n" "$wt"; named[$n]=$SP; done
standin editor "$wt"; editor=$SP
expect_exit "names: every tool name is handled: exit 0" 0 ca --worktree "$wt"
for n in $names; do expect_gone "names: $n is stopped" "${named[$n]}"; done
expect_alive "names: a process with another name survives" "$editor"
expect_last "names: count" "cleanup-agent: OK (9 stopped)"

new_case
standin cargo "$other" :193; on_193=$SP
standin cargo "$other" :194; on_194=$SP
standin cargo "$other" :195; on_195=$SP
standin cargo "$other" :193.0; on_193_screen=$SP
expect_exit "displays: stops by DISPLAY: exit 0" 0 ca --worktree "$wt" --displays 193,194
expect_gone "displays: DISPLAY=:193 is stopped" "$on_193"
expect_gone "displays: DISPLAY=:194 is stopped" "$on_194"
expect_gone "displays: DISPLAY=:193.0 is stopped" "$on_193_screen"
expect_alive "displays: DISPLAY=:195 survives" "$on_195"
expect_out "displays: names the display" "stopped $on_193 cargo (DISPLAY=:193)"

new_case
standin Xvfb "$other" "" "" :194 -screen 0 100x100x24; xvfb=$SP
standin Xvfb "$other" "" "" :195 -screen 0 100x100x24; xvfb_other=$SP
expect_exit "xvfb: stops a named display's server: exit 0" 0 ca --worktree "$wt" --displays 194
expect_gone "xvfb: its arguments name the display: stopped" "$xvfb"
expect_alive "xvfb: another display's server survives" "$xvfb_other"
expect_same_file() { if [ "$(cat "$2" 2>/dev/null)" = "$3" ]; then pass "$1"; else fail "$1" "$2 is '$(cat "$2" 2>/dev/null)', wanted '$3'"; fi; }
expect_out "xvfb: names the display" "stopped $xvfb Xvfb (display :194)"
expect_same_file "xvfb: setup-display.sh --stop is the way" "$WORK/setup-display.log" "setup-display --stop 194"

new_case
standin cargo "$other" "" "" :194; cargo_arg=$SP
expect_exit "xvfb: another tool with the display as an argument: exit 0" 0 ca --worktree "$wt" --displays 194
expect_alive "xvfb: only Xvfb is selected by its arguments" "$cargo_arg"

new_case
standin cargo "$wt"; stubborn=$SP
export STANDIN_IGNORE_TERM=1
standin cargo "$wt"; ignoring=$SP
unset STANDIN_IGNORE_TERM
expect_exit "kill: a process ignoring TERM is killed after the grace time: exit 0" 0 ca --worktree "$wt"
expect_gone "kill: the ordinary one is stopped" "$stubborn"
expect_gone "kill: the one ignoring TERM is stopped" "$ignoring"
expect_last "kill: count includes both" "cleanup-agent: OK (2 stopped)"

new_case
export STANDIN_TERM_MARK="$WORK/term-mark"
rm -f "$STANDIN_TERM_MARK"
standin cargo "$wt"; polite=$SP
unset STANDIN_TERM_MARK
# a long grace time: a process that stops on TERM must not be waited for
old_grace="$CLEANUP_GRACE"
export CLEANUP_GRACE=30
expect_exit "term: a process that stops on TERM is not waited for: exit 0" 0 timeout 15 bash "$repo/.claude/scripts/cleanup-agent.sh" --worktree "$wt"
export CLEANUP_GRACE="$old_grace"
expect_gone "term: the polite process is gone" "$polite"
expect_same_file "term: it got TERM first (its handler ran)" "$WORK/term-mark" term

# --- worktree mode: dry run and refusals
new_case
standin cargo "$wt"; dry=$SP
standin Xvfb "$other" "" "" :194; dry_x=$SP
expect_exit "dry run: exit 0" 0 ca --worktree "$wt" --displays 194 --dry-run
expect_alive "dry run: the process is still there" "$dry"
expect_alive "dry run: the server is still there" "$dry_x"
expect_out "dry run: lists what it would stop" "would stop $dry cargo (cwd in worktree)"
expect_out_lacks "dry run: says nothing was stopped" "stopped $dry"
if [ -e "$WORK/setup-display.log" ]; then fail "dry run: setup-display.sh is not called" "$(cat "$WORK/setup-display.log")"; else pass "dry run: setup-display.sh is not called"; fi
expect_last "dry run: last line" "cleanup-agent: OK (2 would be stopped, dry run)"

new_case
standin cargo "$other" :193; guarded=$SP
expect_exit "refuses display 90: exit 3" 3 ca --worktree "$wt" --displays 193,90
expect_out_has "refuses display 90: says which" "display 90"
expect_exit "refuses display 91: exit 3" 3 ca --worktree "$wt" --displays 91
expect_exit "refuses display 92: exit 3" 3 ca --worktree "$wt" --displays 92
expect_exit "accepts a display outside 90-92: exit 0" 0 ca --worktree "$wt" --displays 195
expect_alive "a refused call stops nothing, not even the allowed display" "$guarded"
expect_exit "refuses a display that is not a number: exit 3" 3 ca --worktree "$wt" --displays 19x
expect_exit "refuses no mode: exit 3" 3 ca
expect_exit "refuses --worktree without a path: exit 3" 3 ca --worktree
expect_exit "refuses an unknown option: exit 3" 3 ca --worktree "$wt" --bogus
expect_exit "refuses --round-end together with --worktree: exit 3" 3 ca --round-end --worktree "$wt"

# --- worktree mode: which paths are accepted
new_case
standin cargo "$wt"; keep=$SP
ca_in() { local d="$1"; shift; (cd "$d" && bash "$repo/.claude/scripts/cleanup-agent.sh" "$@"); }
expect_exit "path: . in the main checkout is refused: exit 3" 3 ca_in "$repo" --worktree .
expect_exit "path: the main checkout is refused: exit 3" 3 ca --worktree "$repo"
expect_exit "path: .claude/worktrees itself is refused: exit 3" 3 ca --worktree "$repo/.claude/worktrees"
expect_exit "path: .claude/worktrees/ with an empty id is refused: exit 3" 3 ca --worktree "$repo/.claude/worktrees/"
expect_exit "path: / is refused: exit 3" 3 ca --worktree /
expect_exit "path: a path with .. is refused: exit 3" 3 ca --worktree "$repo/.claude/worktrees/x/.."
expect_exit "path: an existing worktree/.. is refused: exit 3" 3 ca --worktree "$wt/.."
expect_exit "path: two levels deep is refused: exit 3" 3 ca --worktree "$wt/crates"
expect_exit "path: a folder outside the repository is refused: exit 3" 3 ca --worktree "$WORK"
expect_exit "path: a relative .. from inside the worktree is refused: exit 3" 3 ca_in "$wt" --worktree ..
expect_out_has "path: says why" "is not one folder under"
expect_alive "path: refusals stop nothing" "$keep"
expect_exit "path: a worktree that no longer exists is accepted: exit 0" 0 ca --worktree "$repo/.claude/worktrees/gone-already"
expect_alive "path: another worktree's id does not select this worktree's processes" "$keep"
expect_exit "path: a missing path with a trailing slash is normalised: exit 0" 0 ca --worktree "$repo/.claude/worktrees/gone-too/"
expect_exit "path: a missing relative path is resolved against the cwd: exit 0" 0 ca_in "$repo/.claude/worktrees" --worktree gone-three
expect_exit "path: a missing relative path outside the worktrees folder is refused: exit 3" 3 ca_in "$repo" --worktree gone-four
expect_exit "path: a trailing slash is normalised: exit 0" 0 ca --worktree "$wt/"
expect_gone "path: with the trailing slash the worktree's process is stopped" "$keep"
new_case
standin cargo "$wt"; keep=$SP
expect_exit "path: a relative path from inside .claude/worktrees: exit 0" 0 ca_in "$repo/.claude/worktrees" --worktree agent-one
expect_gone "path: a relative path is resolved against the cwd" "$keep"

# --- worktree mode: nextest test binaries (executable under the target dir)
new_case
mkdir -p "$CARGO_TARGET_DIR/debug/deps" "$WORK/bin2"
test_bin="$CARGO_TARGET_DIR/debug/deps/oh3_core-0123456789abcdef"
cp /bin/bash "$test_bin"
foreign_bin="$WORK/bin2/oh3_core-0123456789abcdef"
cp /bin/bash "$foreign_bin"
SI_EXE="$test_bin" standin runner "$wt"; bin_in_wt=$SP
SI_EXE="$test_bin" standin runner "$other"; bin_elsewhere=$SP
SI_EXE="$foreign_bin" standin runner "$wt"; bin_foreign=$SP
SI_EXE="$test_bin" standin runner "$other" :193; bin_display=$SP
expect_exit "exe: test binaries under the target dir: exit 0" 0 ca --worktree "$wt" --displays 193
expect_gone "exe: a test binary with its cwd in the worktree is stopped" "$bin_in_wt"
expect_gone "exe: a test binary on the agent's display is stopped" "$bin_display"
expect_alive "exe: a test binary elsewhere, on no given display, survives" "$bin_elsewhere"
expect_alive "exe: an unknown binary outside the target dir survives" "$bin_foreign"
expect_out_has "exe: names the process by its cut name" "oh3_core-012345 (cwd in worktree)"

new_case
mkdir -p "$CARGO_TARGET_DIR/debug"
cp /bin/bash "$CARGO_TARGET_DIR/debug/cargo"
SI_EXE="$CARGO_TARGET_DIR/debug/cargo" standin runner "$wt"; named_and_exe=$SP
expect_exit "exe: a process matching both ways, dry run: exit 0" 0 ca --worktree "$wt" --dry-run
expect_last "exe: a process matching both ways is listed once" "cleanup-agent: OK (1 would be stopped, dry run)"
expect_exit "exe: a process matching by name and by executable: exit 0" 0 ca --worktree "$wt"
expect_gone "exe: a process matching by name and by executable is stopped" "$named_and_exe"
expect_last "exe: a process matching both ways is counted once" "cleanup-agent: OK (1 stopped)"
if [ "$(grep -c "^stopped $named_and_exe " "$WORK/out")" -eq 1 ]; then pass "exe: a process matching both ways is not reported twice"; else fail "exe: a process matching both ways is not reported twice" "output: $(tr '\n' ';' <"$WORK/out")"; fi

# --- worktree mode: setup-display.sh --stop already stopped the server
new_case
SI_ORPHAN=1 standin Xvfb "$other" "" "" :194; gone_x=$SP
echo "$gone_x" >"$WORK/kill-pid"
expect_exit "stopped by setup-display: exit 0" 0 ca --worktree "$wt" --displays 194
rm -f "$WORK/kill-pid"
expect_out "stopped by setup-display: a server that is already gone counts as stopped" "stopped $gone_x Xvfb (display :194)"
expect_last "stopped by setup-display: it is counted" "cleanup-agent: OK (1 stopped)"

# --- worktree mode: the process changed its name before the stop
new_case
standin Xvfb "$other" "" "STANDIN_RENAME_ON_USR1=1" :194; renamer=$SP
echo "$renamer" >"$WORK/rename-pid"
expect_exit "renamed: exit 0" 0 ca --worktree "$wt" --displays 194
rm -f "$WORK/rename-pid"
expect_alive "renamed: a process whose name changed since the scan is not stopped" "$renamer"
expect_out "renamed: says so" "skipped $renamer Xvfb (its name changed: not the process selected)"
expect_last "renamed: it is not counted" "cleanup-agent: OK (0 stopped)"
kill -KILL "$renamer" 2>/dev/null

new_case
standin cargo "$wt" "" "STANDIN_RENAME_ON_TERM=1"; renamer2=$SP
expect_exit "renamed after TERM: exit 0" 0 ca --worktree "$wt"
expect_alive "renamed after TERM: a process whose name changed before the KILL is not killed" "$renamer2"
expect_out "renamed after TERM: says so" "skipped $renamer2 cargo (its name changed: not the process selected)"
kill -KILL "$renamer2" 2>/dev/null

expect_exit "refuses --displays without a list: exit 3" 3 ca --worktree "$wt" --displays
expect_exit "refuses --displays with an empty list: exit 3" 3 ca --worktree "$wt" --displays ""

# --- round end
rounds_repo() { # a fixture with: merged (clean), merged-dirty, merged-locked, unmerged worktrees
  # stand-ins of earlier cases would count as running builds (same target dir)
  stop_standins
  SI_PIDS=()
  SI_NAMES=()
  export CLEANUP_ALLOW_PIDS=0
  new_case
  git -C "$repo" worktree remove "$wt"
  git -C "$repo" branch -q -D agent-one
  local b
  for b in merged dirty locked unmerged; do
    git -C "$repo" worktree add -q -b "wt-$b" "$repo/.claude/worktrees/$b" master
  done
  outside_wt="$WORK/outside-$((++N))"
  git -C "$repo" worktree add -q -b wt-outside "$outside_wt" master
  echo x >"$repo/.claude/worktrees/dirty/scratch.txt"
  git -C "$repo" worktree lock --reason "claude agent x (pid 1 start 2)" "$repo/.claude/worktrees/locked"
  echo u >"$repo/.claude/worktrees/unmerged/u.txt"
  git -C "$repo/.claude/worktrees/unmerged" add -A
  git -C "$repo/.claude/worktrees/unmerged" commit -q -m "unmerged work"
  mkdir -p "$repo/target/sandbox-main"
}
branches() { git -C "$repo" branch --format='%(refname:short)' | sort | tr '\n' ' '; }
rounds_repo
expect_exit "round end: exit 0" 0 ca --round-end
expect_out "round end: removes a merged worktree" "removed $repo/.claude/worktrees/merged (wt-merged)"
expect_out "round end: keeps a locked worktree and says why" "kept (locked: claude agent x (pid 1 start 2)): $repo/.claude/worktrees/locked (wt-locked)"
expect_out "round end: lists the dirty one as skipped" "skipped (not clean): $repo/.claude/worktrees/dirty"
expect_out "round end: lists the unmerged one as kept" "kept (unmerged commits): $repo/.claude/worktrees/unmerged (wt-unmerged)"
expect_no_file() { if [ -e "$2" ]; then fail "$1" "$2 exists"; else pass "$1"; fi; }
expect_no_file "round end: the merged worktree is gone" "$repo/.claude/worktrees/merged"
expect_alive_dir() { if [ -d "$2" ]; then pass "$1"; else fail "$1" "$2 is gone"; fi; }
expect_alive_dir "round end: the locked worktree stays" "$repo/.claude/worktrees/locked"
expect_alive_dir "round end: the dirty worktree stays" "$repo/.claude/worktrees/dirty"
expect_alive_dir "round end: the unmerged worktree stays" "$repo/.claude/worktrees/unmerged"
if [ "$(branches)" = "master wt-dirty wt-locked wt-outside wt-unmerged " ]; then pass "round end: only the removed worktrees' branches are deleted"; else fail "round end: only the removed worktrees' branches are deleted" "branches: $(branches)"; fi
expect_alive_dir "round end: a merged worktree outside .claude/worktrees stays" "$outside_wt"
expect_no_file "round end: target/sandbox-main is removed" "$repo/target/sandbox-main"
if git -C "$repo" worktree list | grep -q '/merged '; then fail "round end: the worktree list is pruned" "worktrees: $(git -C "$repo" worktree list | tr '\n' ';')"; else pass "round end: the worktree list is pruned"; fi
expect_last "round end: last line" "cleanup-agent: OK (1 removed, 3 kept)"

rounds_repo
expect_exit "round end --include-locked: exit 0" 0 ca --round-end --include-locked
expect_out "round end --include-locked: removes the locked worktree" "removed $repo/.claude/worktrees/locked (wt-locked)"
expect_no_file "round end --include-locked: the locked worktree is gone" "$repo/.claude/worktrees/locked"
if [ "$(branches)" = "master wt-dirty wt-outside wt-unmerged " ]; then pass "round end --include-locked: the locked one's branch is deleted"; else fail "round end --include-locked: the locked one's branch is deleted" "branches: $(branches)"; fi
expect_alive_dir "round end --include-locked: the dirty worktree still stays" "$repo/.claude/worktrees/dirty"
expect_alive_dir "round end --include-locked: the unmerged worktree still stays" "$repo/.claude/worktrees/unmerged"
expect_last "round end --include-locked: last line" "cleanup-agent: OK (2 removed, 2 kept)"

rounds_repo
expect_exit "round end dry run: exit 0" 0 ca --round-end --dry-run
expect_out "round end dry run: lists what it would remove" "would remove $repo/.claude/worktrees/merged (wt-merged)"
expect_alive_dir "round end dry run: nothing removed" "$repo/.claude/worktrees/merged"
expect_alive_dir "round end dry run: target/sandbox-main stays" "$repo/target/sandbox-main"
if [ "$(branches)" = "master wt-dirty wt-locked wt-merged wt-outside wt-unmerged " ]; then pass "round end dry run: no branch deleted"; else fail "round end dry run: no branch deleted" "branches: $(branches)"; fi
expect_last "round end dry run: last line" "cleanup-agent: OK (1 would be removed, 3 kept, dry run)"
expect_exit "round end dry run --include-locked: exit 0" 0 ca --round-end --include-locked --dry-run
expect_out "round end dry run --include-locked: lists the locked one" "would remove $repo/.claude/worktrees/locked (wt-locked)"
expect_alive_dir "round end dry run --include-locked: it is not removed" "$repo/.claude/worktrees/locked"
if git -C "$repo" worktree list | grep -q 'locked$'; then pass "round end dry run --include-locked: it stays locked"; else fail "round end dry run --include-locked: it stays locked" "worktrees: $(git -C "$repo" worktree list | tr '\n' ';')"; fi

rounds_repo
standin cargo "$other"; allowed_out=$SP
export CLEANUP_ALLOW_PIDS=0
expect_exit "round end: the allow list of the tests does not hide a running cargo: exit 4" 4 ca --round-end
expect_out_has "round end: the allow list does not hide it, names the process" "$allowed_out"
kill -KILL "$allowed_out" 2>/dev/null
rounds_repo
git -C "$repo" worktree add -q -b wt-locked2 "$repo/.claude/worktrees/locked2" master
git -C "$repo" worktree lock "$repo/.claude/worktrees/locked2"
expect_exit "round end: a lock without a reason: exit 0" 0 ca --round-end --dry-run
expect_out "round end: a lock without a reason is said so" "kept (locked: no reason given): $repo/.claude/worktrees/locked2 (wt-locked2)"

rounds_repo
standin cargo "$other"; building=$SP
expect_exit "round end: refuses while a cargo of this build runs: exit 4" 4 ca --round-end
expect_out_has "round end: names the process" "$building"
expect_alive_dir "round end: refused, nothing removed" "$repo/.claude/worktrees/merged"
kill -KILL "$building" 2>/dev/null
standin cargo "$other" "" "CARGO_TARGET_DIR=$WORK/another-target"; foreign=$SP
expect_exit "round end: a cargo of another target dir does not block: exit 0" 0 ca --round-end
expect_alive "round end: and is left alone" "$foreign"
rounds_repo
standin rustc "$repo/.claude/worktrees/unmerged" "" "CARGO_TARGET_DIR=$WORK/another-target"; in_tree=$SP
expect_exit "round end: a rustc working inside the checkout blocks: exit 4" 4 ca --round-end
rounds_repo
standin cargo-mutants "$other"; mutants=$SP
expect_exit "round end: cargo-mutants blocks: exit 4" 4 ca --round-end
kill -KILL "$mutants" "$in_tree" 2>/dev/null

rounds_repo
git -C "$repo" worktree add -q -b wt-stale "$repo/.claude/worktrees/stale" master
rm -rf "$repo/.claude/worktrees/stale"
expect_exit "round end: a worktree whose folder is gone: exit 0" 0 ca --round-end
expect_last "round end: a worktree whose folder is gone is not counted" "cleanup-agent: OK (1 removed, 3 kept)"
if git -C "$repo" worktree list | grep -q 'stale'; then fail "round end: a worktree whose folder is gone is pruned" "worktrees: $(git -C "$repo" worktree list | tr '\n' ';')"; else pass "round end: a worktree whose folder is gone is pruned"; fi

rounds_repo
chmod a-w "$repo/.claude/worktrees"
expect_exit "round end: a failing git worktree remove does not stop the run: exit 0" 0 ca --round-end
chmod u+w "$repo/.claude/worktrees"
expect_out "round end: a failing git worktree remove is reported" "skipped (git worktree remove failed): $repo/.claude/worktrees/merged"
expect_last "round end: a failing git worktree remove counts as kept" "cleanup-agent: OK (0 removed, 4 kept)"
rounds_repo
git -C "$repo" checkout -q -b side HEAD~1
expect_exit "round end: a branch git refuses to delete: exit 0" 0 ca --round-end
expect_out "round end: a branch git refuses to delete is reported" "branch wt-merged not deleted"

finish
