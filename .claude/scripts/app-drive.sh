#!/usr/bin/env bash
# app-drive.sh — mouse, keyboard and screenshots for the real app started by run-app.sh (Linux sandbox).
#
# Usage:
#   app-drive.sh [--display N] <command> [args] [-- <command> [args]]…
#       Default display: run-app's (DISPLAY_RUN_APP, lib/common.sh). The commands run in order; each echoes one
#       line. Coordinates are screen pixels.
#   click X Y             move, short pause, left click
#   dclick X Y            move, short pause, double click
#   drag X1 Y1 X2 Y2      a slow drag: move to X1 Y1, press, 8 moves toward X2 Y2, a pause of APP_DRIVE_STEP_MS
#                         (default 50) after the press and after each move, release; one xdotool call each, so the app
#                         sees the frames in between
#   press X1 Y1 X2 Y2     press and move in ONE xdotool call, no release (a "press and move within one frame" check)
#   release               release the left button
#   key <keysym>…         xdotool key names: Tab, Return, ctrl+s
#   hold <keysym> <ms>    key down, wait, key up (a held key)
#   type <text>           types the text (several words are joined with one space)
#   shot <file.png>       waits 0.8 s for frames, then run-app.sh --screenshot; prints screenshot=<file>
#   wait <ms>
# Numbers with leading zeros are decimal (08 is 8).
# Example: app-drive.sh --display 94 click 400 300 -- shot /tmp/a.png -- key Escape
#
# All commands are checked before the first one runs. Exit codes: 0 ok, 1 a command failed (named), 3 usage error.

set -u
here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=lib/common.sh
source "$here/lib/common.sh"
display="$DISPLAY_RUN_APP"

usage() { sed -n '2,23p' "$0"; }
die_usage() { echo "app-drive: $1" >&2; usage >&2; exit 3; }

is_number() { case "${1:-}" in ''|*[!0-9]*) return 1 ;; esac; }

if [ "${1:-}" = "--display" ]; then
  is_number "${2:-}" || die_usage "--display needs a number"
  display="$2"
  shift 2
fi
case "${1:-}" in -h|--help) usage; exit 0 ;; esac
[ $# -gt 0 ] || die_usage "no command"

# Split the arguments at `--` into segments, one per command, kept as ranges of "$@" (a text may hold any character,
# a newline too): segment i is the words from seg_from[i] on, seg_len[i] of them.
seg_from=()
seg_len=()
from=1
pos=1
for word in "$@"; do
  if [ "$word" = "--" ]; then
    seg_from+=("$from")
    seg_len+=("$((pos - from))")
    from=$((pos + 1))
  fi
  pos=$((pos + 1))
done
seg_from+=("$from")
seg_len+=("$((pos - from))")

# check_command <command> <argument count>: exits 3 unless the command exists and takes that many arguments.
check_command() {
  local name="$1" count="$2"
  case "$name" in
    click|dclick|hold|shot|wait)
      local want
      case "$name" in click|dclick|hold) want=2 ;; *) want=1 ;; esac
      [ "$count" -eq "$want" ] || die_usage "$name takes $want argument(s)" ;;
    drag|press) [ "$count" -eq 4 ] || die_usage "$name takes 4 arguments" ;;
    release) [ "$count" -eq 0 ] || die_usage "release takes no argument" ;;
    key|type) [ "$count" -ge 1 ] || die_usage "$name needs an argument" ;;
    *) die_usage "unknown command '$name'" ;;
  esac
}

for i in "${!seg_from[@]}"; do
  words=("${@:seg_from[i]:seg_len[i]}")
  [ "${#words[@]}" -gt 0 ] || die_usage "empty command"
  name="${words[0]}"
  check_command "$name" "$((${#words[@]} - 1))"
  case "$name" in
    click|dclick|drag|press) for n in "${words[@]:1}"; do is_number "$n" || die_usage "$name: '$n' is no pixel number"; done ;;&
    drag)
      is_number "${APP_DRIVE_STEP_MS:-50}" \
        || die_usage "APP_DRIVE_STEP_MS: '${APP_DRIVE_STEP_MS}' is no number of milliseconds" ;;
    hold) is_number "${words[2]}" || die_usage "hold: '${words[2]}' is no number of milliseconds" ;;
    wait) is_number "${words[1]}" || die_usage "wait: '${words[1]}' is no number of milliseconds" ;;
  esac
done

xd() { DISPLAY=":$display" xdotool "$@"; }
# seconds <ms>: milliseconds as seconds for sleep (10#: a leading zero is no octal number).
seconds() { printf '%d.%03d' "$((10#$1 / 1000))" "$((10#$1 % 1000))"; }
failed() { echo "app-drive: $1 failed" >&2; exit 1; }

for i in "${!seg_from[@]}"; do
  words=("${@:seg_from[i]:seg_len[i]}")
  name="${words[0]}"
  args=("${words[@]:1}")
  case "$name" in
    click)
      xd mousemove "${args[0]}" "${args[1]}" || failed click
      sleep 0.1
      xd click 1 || failed click ;;
    dclick)
      xd mousemove "${args[0]}" "${args[1]}" || failed dclick
      sleep 0.1
      xd click --repeat 2 --delay 80 1 || failed dclick ;;
    drag)
      # a slow drag: the app needs frames between the press, the moves and the release (one call moves nothing)
      step_s="$(seconds "${APP_DRIVE_STEP_MS:-50}")"
      x1=$((10#${args[0]})) y1=$((10#${args[1]})) x2=$((10#${args[2]})) y2=$((10#${args[3]}))
      xd mousemove "$x1" "$y1" || failed drag
      xd mousedown 1 || failed drag
      sleep "$step_s"
      for step in 1 2 3 4 5 6 7 8; do
        xd mousemove "$((x1 + (x2 - x1) * step / 8))" "$((y1 + (y2 - y1) * step / 8))" || { xd mouseup 1; failed drag; }
        sleep "$step_s"
      done
      xd mouseup 1 || failed drag ;;
    press)
      xd mousemove "${args[0]}" "${args[1]}" mousedown 1 mousemove "${args[2]}" "${args[3]}" || failed press ;;
    release) xd mouseup 1 || failed release ;;
    key) xd key "${args[@]}" || failed key ;;
    hold)
      xd keydown "${args[0]}" || failed hold
      sleep "$(seconds "${args[1]}")"
      xd keyup "${args[0]}" || failed hold ;;
    type) xd type -- "${args[*]}" || failed type ;;
    shot)
      sleep 0.8
      "$here/run-app.sh" --screenshot "${args[0]}" --display "$display" || failed shot ;;
    wait) sleep "$(seconds "${args[0]}")" ;;
  esac
  # shot prints its own line (screenshot=…).
  [ "$name" = shot ] || echo "${name}${args[*]:+ ${args[*]}}"
done
