#!/usr/bin/env bash
# run-app.sh — starts the real app for a check, isolated from the user's settings and data (Linux sandbox).
#
# Usage:
#   run-app.sh [--theme dark|light] [--lang de|en] [--release] [--display N] [--home DIR] [--seed SCENARIO]
#       Builds, starts the app on Xvfb :N (default 91) with a throwaway HOME and XDG dirs (or DIR, to reuse a home
#       or plant data in it first), waits for its window and prints: pid= display= home= log= data=
#       --seed SCENARIO plants data first: runs `cargo run -p oh3-storage --example seed` (everyday, colours,
#       staffing, long; see its header) into the data folder. A seed failure prints its output and exits 4; a home
#       that is seeded already is refused by the seed itself.
#   run-app.sh --screenshot FILE [--display N]   screenshot of the whole display (look at it with Read)
#   run-app.sh --stop PID                        stops the app (only if PID is an oh3-studio-manager process)
#   run-app.sh --close PID [--display N]         closes its window the way a window manager's close button does
#       (WM_DELETE_WINDOW), so eframe saves its settings, and waits up to 10 s (RUN_APP_CLOSE_WAIT) for the process
#       to exit: exit 0 if it did, 2 if not (it is not killed) or if PID is no app process or has no window.
#
# Workarounds applied here, so no check forgets them: WAYLAND_DISPLAY is unset (the sandbox advertises a Wayland
# socket without a compositor, and winit would pick it), LIBGL_ALWAYS_SOFTWARE=1, LANG from --lang (default de).
# Input: `DISPLAY=:N xdotool ...`. The data folder is $home/.local/share/oh3-studio-manager.
#
# Exit codes: 0 ok, 1 build failed, 2 display or window did not come up (app log tail printed; with --close: not
# closed), 3 usage error, 4 the seed failed.

set -u
self="$(cd "$(dirname "$0")" && pwd)/$(basename "$0")" # the script cd's away from a relative $0
# shellcheck source=lib/common.sh
source "$(dirname "$0")/lib/common.sh"
cd "$ROOT" || exit 3

BIN_NAME=oh3-studio-manager
display="$DISPLAY_RUN_APP"
theme=""
lang=de
profile=debug
home=""
seed=""
action=run
arg=""
while [ $# -gt 0 ]; do
  case "$1" in
    --theme) shift; theme="${1:-}" ;;
    --lang) shift; lang="${1:-}" ;;
    --release) profile=release ;;
    --display) shift; display="${1:-}" ;;
    --home) shift; home="${1:-}" ;;
    --seed) shift; seed="${1:-}"; [ -n "$seed" ] || { echo "run-app: --seed needs a scenario"; exit 3; } ;;
    --close) action=close; shift; arg="${1:-}" ;;
    --screenshot) action=screenshot; shift; arg="${1:-}" ;;
    --stop) action=stop; shift; arg="${1:-}" ;;
    -h|--help) sed -n '2,/^$/p' "$self"; exit 0 ;;
    *) echo "run-app: unknown argument $1"; exit 3 ;;
  esac
  shift
done

case "$action" in
  screenshot)
    [ -n "$arg" ] || exit 3
    DISPLAY=":$display" import -window root "$arg" && echo "screenshot=$arg"
    exit $?
    ;;
  stop)
    [ -n "$arg" ] || exit 3
    # `comm` is cut to 15 characters.
    if [ "$(ps -o comm= -p "$arg" 2>/dev/null)" = "${BIN_NAME:0:15}" ]; then
      kill "$arg" && echo "run-app: stopped $arg"
    else
      echo "run-app: $arg is not a running $BIN_NAME"
    fi
    exit 0
    ;;
  close)
    [ -n "$arg" ] || exit 3
    if [ "$(ps -o comm= -p "$arg" 2>/dev/null)" != "${BIN_NAME:0:15}" ]; then
      echo "run-app: $arg is not a running $BIN_NAME"
      exit 2
    fi
    window="$(DISPLAY=":$display" xdotool search --all --pid "$arg" --name '^OH3 Studio Manager$' 2>/dev/null | head -1)"
    if [ -z "$window" ]; then
      echo "run-app: $arg has no window on :$display"
      exit 2
    fi
    python3 "$ROOT/.claude/scripts/lib/close_window.py" "$display" "$window" || { echo "run-app: could not send the close request"; exit 2; }
    # Up to $RUN_APP_CLOSE_WAIT seconds (default 10), polled every 0.1 s; a zombie has exited.
    for _ in $(seq 1 $(( ${RUN_APP_CLOSE_WAIT:-10} * 10 ))); do
      state="$(ps -o stat= -p "$arg" 2>/dev/null)"
      case "$state" in ""|Z*) echo "run-app: closed $arg"; exit 0 ;; esac
      sleep 0.1
    done
    echo "run-app: $arg did not exit after the close request"
    exit 2
    ;;
esac

case "$lang" in de) locale=de_DE.UTF-8 ;; en) locale=en_US.UTF-8 ;; *) echo "run-app: --lang de|en"; exit 3 ;; esac
case "$theme" in ""|dark|light) ;; *) echo "run-app: --theme dark|light"; exit 3 ;; esac

build_args=(build --bin "$BIN_NAME")
[ "$profile" = release ] && build_args+=(--release)
if ! cargo "${build_args[@]}" >"$LOG_DIR/run-app-build.log" 2>&1; then
  tail -20 "$LOG_DIR/run-app-build.log"
  exit 1
fi

"$ROOT/.claude/scripts/setup-display.sh" "$display" >/dev/null || { echo "run-app: display :$display failed"; exit 2; }

stamp="$(date +%Y%m%d-%H%M%S)"
[ -n "$home" ] || home="$LOG_DIR/run-app-$stamp/home"
mkdir -p "$home"
data="$home/.local/share/oh3-studio-manager"
if [ -n "$seed" ]; then
  if ! seed_out="$(cargo run -q -p oh3-storage --example seed -- --data "$data" --scenario "$seed" 2>&1)"; then
    echo "run-app: seeding '$seed' failed:"
    echo "$seed_out"
    exit 4
  fi
fi
log="$LOG_DIR/run-app-$stamp.log"

env -u WAYLAND_DISPLAY \
  DISPLAY=":$display" HOME="$home" \
  XDG_DATA_HOME="$home/.local/share" XDG_CONFIG_HOME="$home/.config" XDG_CACHE_HOME="$home/.cache" \
  XDG_STATE_HOME="$home/.local/state" \
  LANG="$locale" LC_ALL="$locale" LIBGL_ALWAYS_SOFTWARE=1 OH3_THEME="$theme" \
  RUST_LOG="${RUST_LOG:-info,wgpu_core=warn,wgpu_hal=warn}" \
  nohup "$TARGET_DIR/$profile/$BIN_NAME" >"$log" 2>&1 &
pid=$!

window=""
for _ in $(seq 1 100); do
  window="$(DISPLAY=":$display" xdotool search --all --pid "$pid" --name '^OH3 Studio Manager$' 2>/dev/null | head -1)"
  [ -n "$window" ] && break
  kill -0 "$pid" 2>/dev/null || break
  sleep 0.2
done
if [ -z "$window" ]; then
  echo "run-app: no window appeared; app log tail:"
  tail -20 "$log"
  kill "$pid" 2>/dev/null
  exit 2
fi
# Let the first frames render before anyone screenshots.
sleep 1
echo "pid=$pid"
echo "display=:$display"
echo "home=$home"
echo "data=$data"
echo "log=$log"
echo "window=$window"
