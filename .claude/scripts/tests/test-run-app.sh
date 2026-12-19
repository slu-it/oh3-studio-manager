#!/usr/bin/env bash
# test-run-app.sh — tests run-app.sh --seed and --close in a fixture repo with fake cargo, xdotool, python3 and a fake
# app (a script named like the real binary, so the `comm` check of --stop and --close sees an app process).
# shellcheck disable=SC2016,SC2119  # script text in single quotes; make_fixture_repo without arguments
set -u
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

repo="$(make_fixture_repo)"
RUN="$repo/.claude/scripts/run-app.sh"
LOG="$WORK/calls.log"
PIDS="$WORK/pids"
export LOG PIDS
: >"$PIDS"
on_exit 'for p in $(cat "$PIDS"); do kill "$p" 2>/dev/null; done'

# The display is not under test: setup-display.sh does nothing here.
printf '#!/usr/bin/env bash\necho "display=:${1:-90}"\n' >"$repo/.claude/scripts/setup-display.sh"
chmod +x "$repo/.claude/scripts/setup-display.sh"

# cargo: a build does nothing; the seed example logs its arguments and fails with FAKE_SEED_RC (default 0).
fake_bin cargo <<'FAKE'
#!/usr/bin/env bash
echo "cargo $*" >>"$LOG"
case "$1" in
  run) [ "${FAKE_SEED_RC:-0}" -eq 0 ] || { echo "seed boom"; exit "$FAKE_SEED_RC"; } ;;
esac
exit 0
FAKE
# xdotool: finds window 4242 (none with FAKE_NO_WINDOW=1) and logs the display it was asked on.
fake_bin xdotool <<'FAKE'
#!/usr/bin/env bash
echo "xdotool DISPLAY=$DISPLAY $*" >>"$LOG"
if [ "$1" = search ] && [ -z "${FAKE_NO_WINDOW:-}" ]; then echo 4242; fi
exit 0
FAKE
# python3 stands for lib/close_window.py: logs its arguments; FAKE_APP_PID is the process the "window manager" closes.
fake_bin python3 <<'FAKE'
#!/usr/bin/env bash
echo "python3 $*" >>"$LOG"
[ -n "${FAKE_APP_PID:-}" ] && kill "$FAKE_APP_PID"
exit 0
FAKE
# The fake app logs that it started, then idles (at most 30 s) and ends on SIGTERM.
mkdir -p "$CARGO_TARGET_DIR/debug"
# #!/bin/bash, not env: through env the process is named bash (comm), not like the script.
cat >"$CARGO_TARGET_DIR/debug/oh3-studio-manager" <<'FAKE'
#!/bin/bash
echo "app started" >>"$LOG"
trap 'exit 0' TERM
for _ in $(seq 1 150); do sleep 0.2; done
FAKE
chmod +x "$CARGO_TARGET_DIR/debug/oh3-studio-manager"

# start_app: starts the fake app in the background; sets APP_PID
start_app() {
  "$CARGO_TARGET_DIR/debug/oh3-studio-manager" &
  APP_PID=$!
  echo "$APP_PID" >>"$PIDS"
}
# note_pid: records the pid= line of the last run
note_pid() { sed -n 's/^pid=//p' "$WORK/out" >>"$PIDS"; }

# --- --seed
home="$WORK/home1"
: >"$LOG"
expect_exit "seed: exit 0" 0 "$RUN" --display 193 --home "$home" --seed everyday
note_pid
data="$home/.local/share/oh3-studio-manager"
if grep -qxF "cargo run -q -p oh3-storage --example seed -- --data $data --scenario everyday" "$LOG"; then
  pass "seed: runs the example into the run's data folder"
else
  fail "seed: runs the example into the run's data folder" "calls: $(tr '\n' '|' <"$LOG")"
fi
expect_out "seed: prints the data folder the example got" "data=$data"
if [ "$(grep -n -m1 '^cargo run' "$LOG" | cut -d: -f1)" -lt "$(grep -n -m1 '^app started' "$LOG" | cut -d: -f1)" ]; then
  pass "seed: runs before the app starts"
else
  fail "seed: runs before the app starts" "calls: $(tr '\n' '|' <"$LOG")"
fi

: >"$LOG"
expect_exit "seed without --home: exit 0" 0 "$RUN" --display 193 --seed colours
note_pid
printed="$(sed -n 's/^data=//p' "$WORK/out")"
if [ -n "$printed" ] && grep -qxF "cargo run -q -p oh3-storage --example seed -- --data $printed --scenario colours" "$LOG"; then
  pass "seed without --home: seeds the throwaway home's data folder"
else
  fail "seed without --home: seeds the throwaway home's data folder" "data=$printed calls: $(tr '\n' '|' <"$LOG")"
fi

: >"$LOG"
FAKE_SEED_RC=2 expect_exit "seed failure: exit 4" 4 "$RUN" --display 193 --home "$WORK/home2" --seed everyday
expect_out_has "seed failure: names the scenario" "seeding 'everyday' failed"
expect_out_has "seed failure: prints the seed's output" "seed boom"
if grep -q '^app started' "$LOG"; then fail "seed failure: the app is not started" "calls: $(tr '\n' '|' <"$LOG")"; else pass "seed failure: the app is not started"; fi

: >"$LOG"
"$RUN" --display 193 --home "$WORK/home3" >"$WORK/out" 2>&1
note_pid
if grep -q '^cargo run' "$LOG"; then fail "no --seed: the example is not run" "calls: $(tr '\n' '|' <"$LOG")"; else pass "no --seed: the example is not run"; fi
expect_exit "--seed without a scenario: exit 3" 3 "$RUN" --seed

# --- --close
: >"$LOG"
sleep 30 &
other=$!
echo "$other" >>"$PIDS"
expect_exit "close of a process that is no app: exit 2" 2 "$RUN" --close "$other" --display 193
expect_out_has "close of a process that is no app: says so" "is not a running oh3-studio-manager"
if grep -q '^python3' "$LOG"; then fail "close of a process that is no app: sends nothing" "$(cat "$LOG")"; else pass "close of a process that is no app: sends nothing"; fi

: >"$LOG"
start_app
FAKE_APP_PID=$APP_PID expect_exit "close: exit 0 when the app exits" 0 "$RUN" --close "$APP_PID" --display 193
expect_out_has "close: says closed" "closed $APP_PID"
if grep -qE "^python3 .*/lib/close_window.py 193 4242$" "$LOG"; then pass "close: asks the window found on the display to close"; else fail "close: asks the window found on the display to close" "calls: $(tr '\n' '|' <"$LOG")"; fi
if grep -qE "^xdotool DISPLAY=:193 search --all --pid $APP_PID " "$LOG"; then pass "close: looks for the window on --display"; else fail "close: looks for the window on --display" "calls: $(tr '\n' '|' <"$LOG")"; fi

: >"$LOG"
start_app
RUN_APP_CLOSE_WAIT=1 expect_exit "close: exit 2 when the app does not exit" 2 "$RUN" --close "$APP_PID" --display 193
expect_out_has "close: says it did not exit" "did not exit after the close request"
# A killed process needs a moment to end: give it up to 1 s to disappear, then it must still be there.
for _ in $(seq 1 10); do kill -0 "$APP_PID" 2>/dev/null || break; sleep 0.1; done
if kill -0 "$APP_PID" 2>/dev/null; then pass "close: does not kill the app"; else fail "close: does not kill the app" "the process is gone"; fi

: >"$LOG"
FAKE_NO_WINDOW=1 expect_exit "close: exit 2 without a window" 2 "$RUN" --close "$APP_PID" --display 193
expect_out_has "close: says there is no window" "has no window"
if grep -q '^python3' "$LOG"; then fail "close without a window: sends nothing" "$(cat "$LOG")"; else pass "close without a window: sends nothing"; fi

expect_exit "close without a pid: exit 3" 3 "$RUN" --close
finish
