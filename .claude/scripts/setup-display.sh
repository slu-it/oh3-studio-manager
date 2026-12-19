#!/usr/bin/env bash
# setup-display.sh — makes Xvfb display :N usable for window tests and real-app runs (Linux sandbox only).
#
# Usage:
#   setup-display.sh [N]        install missing tools, then start display :N (default 90) with openbox, or repair it
#                               if its lock exists but the server does not answer. Prints "display=:N".
#   setup-display.sh --install  only install the tools (apt): Xvfb, openbox, xdotool, ImageMagick (import),
#                               xdpyinfo, python3-xlib (run-app.sh --close), Mesa software renderers (GL llvmpipe, Vulkan lavapipe)
#   setup-display.sh --stop N   stop display :N and its window manager
#
# Display numbers: see lib/common.sh (agents use the number from their brief).
# Software rendering: the scripts export LIBGL_ALWAYS_SOFTWARE=1; wgpu picks lavapipe or GL (ADR 0004).
#
# Exit codes: 0 display ready (or installed/stopped), 1 install failed, 2 display did not come up, 3 usage error.

set -u

pkgs=(xvfb openbox xdotool imagemagick x11-utils python3-xlib mesa-vulkan-drivers libgl1-mesa-dri libegl1 libvulkan1
  libxkbcommon-x11-0 libxcursor1 libxrandr2 libxi6 fonts-dejavu-core)

install_tools() {
  local missing=()
  for p in "${pkgs[@]}"; do
    dpkg-query -W -f='${Status}' "$p" 2>/dev/null | grep -q "install ok installed" || missing+=("$p")
  done
  [ "${#missing[@]}" -eq 0 ] && return 0
  echo "setup-display: installing ${missing[*]}"
  if ! { sudo apt-get update -qq >/dev/null \
      && sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq "${missing[@]}" >/dev/null; }; then
    echo "setup-display: apt install FAILED"
    return 1
  fi
}

answers() { DISPLAY=":$1" timeout 3 xdpyinfo >/dev/null 2>&1; }

logdir="${TMPDIR:-/tmp}/oh3-displays"
mkdir -p "$logdir"

# Kills the process in pid file $1 if its command name is $2 (never matches by command line: that can hit the
# caller's own shell).
kill_pidfile() {
  local file="$1" comm="$2" pid
  [ -f "$file" ] || return 0
  pid="$(cat "$file")"
  if [ "$(ps -o comm= -p "$pid" 2>/dev/null)" = "$comm" ]; then kill "$pid" 2>/dev/null; fi
  rm -f "$file"
}

stop_display() {
  local n="$1" pid
  kill_pidfile "$logdir/openbox-$n.pid" openbox
  kill_pidfile "$logdir/xvfb-$n.pid" Xvfb
  # An Xvfb started elsewhere: its pid is in the X lock file.
  if [ -f "/tmp/.X$n-lock" ]; then
    pid="$(tr -d ' ' < "/tmp/.X$n-lock" 2>/dev/null)"  # may vanish when the Xvfb killed above exits
    if [ "$(ps -o comm= -p "$pid" 2>/dev/null)" = "Xvfb" ]; then kill "$pid" 2>/dev/null; fi
  fi
  rm -f "/tmp/.X$n-lock" "/tmp/.X11-unix/X$n"
}

case "${1:-}" in
  --install) install_tools; exit $? ;;
  --stop) [ -n "${2:-}" ] || exit 3; stop_display "$2"; echo "setup-display: stopped :$2"; exit 0 ;;
  -h|--help) sed -n '2,16p' "$0"; exit 0 ;;
esac
n="${1:-90}"
case "$n" in ''|*[!0-9]*) echo "setup-display: display must be a number"; exit 3 ;; esac

install_tools || exit 1

if answers "$n"; then
  echo "display=:$n"
  exit 0
fi
if [ -e "/tmp/.X$n-lock" ]; then
  echo "setup-display: :$n is stale (lock without a server), repairing"
  stop_display "$n"
fi

nohup Xvfb ":$n" -screen 0 1600x1000x24 -nolisten tcp >"$logdir/xvfb-$n.log" 2>&1 &
echo $! > "$logdir/xvfb-$n.pid"
for _ in $(seq 1 50); do
  answers "$n" && break
  sleep 0.2
done
if ! answers "$n"; then
  echo "setup-display: Xvfb :$n did not come up; log: $logdir/xvfb-$n.log"
  exit 2
fi
# A window manager: without one, new windows and dialogs get no focus.
DISPLAY=":$n" nohup openbox --sm-disable >"$logdir/openbox-$n.log" 2>&1 &
echo $! > "$logdir/openbox-$n.pid"
echo "display=:$n"
