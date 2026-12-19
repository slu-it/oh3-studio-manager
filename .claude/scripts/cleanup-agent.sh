#!/usr/bin/env bash
# cleanup-agent.sh — stops the leftovers of an implementer agent, and removes merged worktrees at round end.
#
# Usage:
#   cleanup-agent.sh --worktree <path> [--displays 93,94] [--dry-run]
#   cleanup-agent.sh --round-end [--include-locked] [--dry-run]
#
# --worktree: <path> must be exactly one level under <repo>/.claude/worktrees/ (after normalising; no .., not the
# folder itself; a path that no longer exists is fine), else exit 3. Finds the processes of the current user named
# cargo, cargo-nextest, cargo-mutants, rustc, ld, ld.lld, cc, oh3-studio-manager (ps cuts names to 15 characters:
# oh3-studio-mana) or Xvfb, or whose executable lies under the target dir (nextest test binaries: their names are
# oh3_core-<hash> or window_…), that belong to the agent:
#   - their cwd (/proc/<pid>/cwd) is inside <path>, or
#   - DISPLAY in /proc/<pid>/environ is one of --displays (:93 and :93.0 both), or
#   - (Xvfb) its arguments name one of the displays.
# Prints "stopped <pid> <name> (<why>)" per process: TERM, then KILL after $CLEANUP_GRACE seconds (default 5) if it
# is still alive. An Xvfb with a display is first stopped with setup-display.sh --stop N. Never selects by a command
# line pattern (that would match the caller's own shell). Refuses displays 90-92 (the main session's, lib/common.sh)
# before stopping anything. --dry-run prints "would stop …" lines and stops nothing.
# Last line: "cleanup-agent: OK (<n> stopped)" ("<n> would be stopped, dry run" with --dry-run).
#
# --round-end: refuses (exit 4) while a cargo, rustc or cargo-mutants process of this build runs (cwd inside this
# checkout, or CARGO_TARGET_DIR the one lib/common.sh selects: a cargo of another checkout does not count). Then,
# for every worktree under .claude/worktrees/ whose HEAD is an ancestor of master: git worktree remove (a locked one
# is kept unless --include-locked; a worktree with changes is skipped and listed) and git branch -d of its branch;
# worktrees with commits not in master are listed as kept, never removed. A lock is the only sign that an agent may
# still work in a worktree (the lock names the main claude process, which outlives the agent), so the main session
# passes --include-locked (unlock, then remove) only after every agent of the round has reported. Then git worktree
# prune and removal of target/sandbox-main. Lines: "removed <path> (<branch>)", "skipped (not clean): <path>",
# "kept (locked: <reason>): <path> (<branch>)", "kept (unmerged commits): <path> (<branch>)"; --dry-run prints
# "would remove …" and changes nothing.
# Last line: "cleanup-agent: OK (<r> removed, <k> kept)" ("<r> would be removed, <k> kept, dry run").
#
# Test binaries are recognised by the executable's place under the caller's CARGO_TARGET_DIR (else <repo>/target):
# a binary under another target dir is caught only by its cwd or its DISPLAY, if its name is not on the list.
# CLEANUP_ALLOW_PIDS (tests): when set, --worktree looks only at these pids (--round-end ignores it: its busy check
# must see every build).
# Exit codes: 0 OK, 3 usage error, refused display or path, 4 a build is running (--round-end).

set -u
shopt -s extglob
# shellcheck source=lib/common.sh
source "$(dirname "$0")/lib/common.sh"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
GRACE="${CLEANUP_GRACE:-5}"
ROOT_P="$(cd "$ROOT" && pwd -P)"

mode=""
wt=""
displays=()
dry=0
include_locked=0
usage() { echo "cleanup-agent: $1"; exit 3; }
while [ $# -gt 0 ]; do
  case "$1" in
    --worktree) mode=worktree; shift; wt="${1:-}"; [ -n "$wt" ] || usage "--worktree needs a path" ;;
    --round-end) round_end=1 ;;
    --displays) shift; [ -n "${1:-}" ] || usage "--displays needs a list like 93,94"; IFS=, read -r -a displays <<<"$1" ;;
    --dry-run) dry=1 ;;
    --include-locked) include_locked=1 ;;
    -h|--help) sed -n '2,/^$/p' "$0"; exit 0 ;;
    *) usage "unknown option $1" ;;
  esac
  shift
done
if [ "${round_end:-0}" -eq 1 ]; then
  [ -z "$mode" ] || usage "--round-end and --worktree do not go together"
  mode=round-end
fi
[ -n "$mode" ] || usage "usage: cleanup-agent.sh --worktree <path> [--displays 93,94] [--dry-run] | --round-end [--dry-run]"

if [ "$mode" = worktree ]; then
  # exactly one level under <repo>/.claude/worktrees/, normalised
  wt_norm="$wt"
  if [ -d "$wt" ]; then
    wt_norm="$(cd "$wt" && pwd -P)"
  else
    case "$wt" in /*) ;; *) wt_norm="$PWD/$wt" ;; esac
    while [ "${wt_norm%/}" != "$wt_norm" ]; do wt_norm="${wt_norm%/}"; done
  fi
  # what is left after the prefix has no slash exactly for <repo>/.claude/worktrees/<id>: the folder itself, a deeper
  # path, a path with .. (resolved above, or still in the rest) and anything outside keep a slash
  rest="${wt_norm#"$ROOT_P"/.claude/worktrees/}"
  if [[ "$rest" == */* ]]; then
    usage "refused: $wt is not one folder under $ROOT_P/.claude/worktrees/"
  fi
  wt="$wt_norm"
fi

for d in "${displays[@]}"; do
  case "$d" in ''|*[!0-9]*) usage "display '$d' is not a number" ;; esac
  case "$d" in
    "$DISPLAY_VERIFY"|"$DISPLAY_RUN_APP"|"$DISPLAY_FULL_BUILD") usage "refused: display $d belongs to the main session" ;;
  esac
done

alive() { # a zombie (killed, not yet reaped by its parent) is gone
  local st
  st="$(ps -o stat= -p "$1" 2>/dev/null)"
  [ -n "$st" ] && [ "${st#Z}" = "$st" ]
}

TARGET_P="$(cd "$TARGET_DIR" 2>/dev/null && pwd -P || echo "$TARGET_DIR")"

# processes <name pattern, a case pattern> [exe]: "<pid> <comm>" lines of the current user's processes with such a
# name; with "exe" also those whose executable lies under the target dir (nextest test binaries).
processes() {
  local pid comm exe
  while read -r pid comm; do
    if [ "$mode" = worktree ] && [ -n "${CLEANUP_ALLOW_PIDS+x}" ] && [[ " $CLEANUP_ALLOW_PIDS " != *" $pid "* ]]; then continue; fi
    # shellcheck disable=SC2254  # the pattern is meant to expand
    case "$comm" in $1) echo "$pid $comm"; continue ;; esac
    if [ "${2:-}" = exe ]; then
      exe="$(readlink "/proc/$pid/exe" 2>/dev/null)"
      [[ "$exe" == "$TARGET_P"/* ]] && echo "$pid $comm"
    fi
  done < <(ps -u "$(id -u)" -o pid=,comm=)
}

env_of() { tr '\0' '\n' <"/proc/$1/environ" 2>/dev/null | sed -n "s/^$2=//p" | head -n 1; }

in_dir() { # <dir> <path>: is the path the dir or below it?
  [ "$2" = "$1" ] || [[ "$2" == "$1"/* ]]
}

# stop_pid <pid> <name it had when selected>: TERM, KILL after the grace time; a process whose name changed since
# (the pid was reused) is left alone. Returns 1 then. A process that is already gone (setup-display.sh --stop took
# its server down) counts as stopped.
stop_pid() {
  local i
  alive "$1" || return 0
  [ "$(ps -o comm= -p "$1" 2>/dev/null)" = "$2" ] || return 1
  kill -TERM "$1" 2>/dev/null
  for ((i = 0; i < GRACE * 10; i++)); do
    alive "$1" || return 0
    sleep 0.1
  done
  [ "$(ps -o comm= -p "$1" 2>/dev/null)" = "$2" ] || return 1
  kill -KILL "$1" 2>/dev/null
  return 0
}

if [ "$mode" = worktree ]; then
  n=0
  while read -r pid comm; do
    why=""
    xdisplay=""
    cwd="$(readlink "/proc/$pid/cwd" 2>/dev/null)"
    cwd="${cwd% (deleted)}"
    if [ -n "$cwd" ] && in_dir "$wt" "$cwd"; then why="cwd in worktree"; fi
    if [ -z "$why" ] && [ "${#displays[@]}" -gt 0 ]; then
      disp="$(env_of "$pid" DISPLAY)"
      disp="${disp#:}"
      disp="${disp%%.*}"
      for d in "${displays[@]}"; do
        if [ -n "$disp" ] && [ "$disp" = "$d" ]; then why="DISPLAY=:$d"; fi
      done
      if [ -z "$why" ] && [ "$comm" = Xvfb ]; then
        while IFS= read -r arg; do
          for d in "${displays[@]}"; do
            if [ "$arg" = ":$d" ]; then why="display :$d"; xdisplay="$d"; fi
          done
        done < <(tr '\0' '\n' <"/proc/$pid/cmdline" 2>/dev/null)
      fi
    fi
    [ -n "$why" ] || continue
    n=$((n + 1))
    if [ "$dry" -eq 1 ]; then
      echo "would stop $pid $comm ($why)"
      continue
    fi
    if [ -n "$xdisplay" ]; then "$SCRIPT_DIR/setup-display.sh" --stop "$xdisplay" >/dev/null 2>&1; fi
    if stop_pid "$pid" "$comm"; then
      echo "stopped $pid $comm ($why)"
    else
      echo "skipped $pid $comm (its name changed: not the process selected)"
      n=$((n - 1))
    fi
  done < <(processes '@(cargo|cargo-nextest|cargo-mutants|rustc|ld|ld.lld|cc|oh3-studio-mana|Xvfb)' exe)
  if [ "$dry" -eq 1 ]; then echo "cleanup-agent: OK ($n would be stopped, dry run)"; else echo "cleanup-agent: OK ($n stopped)"; fi
  exit 0
fi

# --- round end
busy=""
while read -r pid comm; do
  cwd="$(readlink "/proc/$pid/cwd" 2>/dev/null)"
  if { [ -n "$cwd" ] && in_dir "$ROOT_P" "$cwd"; } || [ "$(env_of "$pid" CARGO_TARGET_DIR)" = "$TARGET_DIR" ]; then
    busy="$busy $pid($comm)"
  fi
done < <(processes '@(cargo|rustc|cargo-mutants)')
if [ -n "$busy" ]; then
  echo "cleanup-agent: refused: still running:$busy"
  exit 4
fi

removed=0
kept=0
verb=removed
[ "$dry" -eq 1 ] && verb="would remove"
path=""
head=""
branch=""
locked=""
handle() {
  [ -n "$path" ] || return 0
  [ -d "$path" ] || return 0 # a folder removed by hand: worktree prune drops its entry
  case "$path" in "$ROOT_P"/.claude/worktrees/*) ;; *) return 0 ;; esac
  if [ -n "$locked" ] && [ "$include_locked" -eq 0 ]; then
    echo "kept (locked: ${locked#locked }): $path (${branch:-detached})"
    kept=$((kept + 1))
  elif ! git -C "$ROOT" merge-base --is-ancestor "$head" master 2>/dev/null; then
    echo "kept (unmerged commits): $path (${branch:-detached})"
    kept=$((kept + 1))
  elif [ -n "$(git -C "$path" status --short 2>/dev/null)" ]; then
    echo "skipped (not clean): $path"
    kept=$((kept + 1))
  else
    if [ "$dry" -eq 0 ]; then
      git -C "$ROOT" worktree unlock "$path" >/dev/null 2>&1
      git -C "$ROOT" worktree remove "$path" >/dev/null 2>&1 || { echo "skipped (git worktree remove failed): $path"; kept=$((kept + 1)); return 0; }
      if [ -n "$branch" ]; then git -C "$ROOT" branch -d "$branch" >/dev/null 2>&1 || echo "branch $branch not deleted"; fi
    fi
    echo "$verb $path (${branch:-detached})"
    removed=$((removed + 1))
  fi
}
while IFS= read -r line; do
  case "$line" in
    "worktree "*) handle; path="${line#worktree }"; head=""; branch=""; locked="" ;;
    "locked"*) locked="$line"; [ "$locked" = locked ] && locked="locked no reason given" ;;
    "HEAD "*) head="${line#HEAD }" ;;
    "branch "*) branch="${line#branch refs/heads/}" ;;
  esac
done < <(git -C "$ROOT" worktree list --porcelain; echo)
handle
if [ "$dry" -eq 0 ]; then
  git -C "$ROOT" worktree prune
  rm -rf "$ROOT/target/sandbox-main"
fi
if [ "$dry" -eq 1 ]; then
  echo "cleanup-agent: OK ($removed would be removed, $kept kept, dry run)"
else
  echo "cleanup-agent: OK ($removed removed, $kept kept)"
fi
