#!/usr/bin/env bash
# test-app-drive.sh — tests app-drive.sh with a fake xdotool and a fake import (they record their arguments).
# shellcheck disable=SC2119  # make_fixture_repo without arguments
set -u
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

DRIVE="$SCRIPTS_SRC/app-drive.sh"
XDO_LOG="$WORK/xdo.log"
IMPORT_LOG="$WORK/import.log"

# A fake xdotool is as good as the real one for what the script relies on: it exits 0 and, like the real one, takes
# the whole command chain as arguments of one process. FAKE_XDO_FAIL=<subcommand> makes a call starting with it fail,
# FAKE_XDO_FAIL=<subcommand>:<n> only the n-th such call (counted in $XDO_LOG.<subcommand>).
fake_bin xdotool <<'FAKE'
#!/usr/bin/env bash
echo "DISPLAY=$DISPLAY $*" >>"$XDO_LOG"
fail_sub="${FAKE_XDO_FAIL%%:*}" fail_nth="${FAKE_XDO_FAIL#*:}"
if [ -n "$fail_sub" ] && [ "${1:-}" = "$fail_sub" ]; then
  [ "$fail_nth" = "$FAKE_XDO_FAIL" ] && exit 1
  echo x >>"$XDO_LOG.$1"
  [ "$(wc -l <"$XDO_LOG.$1")" -eq "$fail_nth" ] && exit 1
fi
exit 0
FAKE
# with_sleep_log <command…>: runs the command with a sleep that does not wait but writes "sleep <arg>" into $XDO_LOG,
# between the xdotool calls
mkdir -p "$WORK/sleep-log"
cat >"$WORK/sleep-log/sleep" <<'FAKE'
#!/usr/bin/env bash
echo "sleep $*" >>"$XDO_LOG"
FAKE
chmod +x "$WORK/sleep-log/sleep"
with_sleep_log() { PATH="$WORK/sleep-log:$PATH" "$@"; }
fake_bin import <<'FAKE'
#!/usr/bin/env bash
echo "DISPLAY=$DISPLAY $*" >>"$IMPORT_LOG"
exit 0
FAKE
export XDO_LOG IMPORT_LOG

# calls: the recorded xdotool calls, one per line, without the DISPLAY prefix
calls() { sed 's/^DISPLAY=:[0-9]* //' "$XDO_LOG" 2>/dev/null; }
fresh() { rm -f "$XDO_LOG" "$XDO_LOG".* "$IMPORT_LOG"; }
# ms_now: milliseconds since the epoch
ms_now() { echo $(($(date +%s%N) / 1000000)); }
expect_calls() { # <case> <expected calls, one per line>
  if [ "$(calls)" = "$2" ]; then pass "$1"; else fail "$1" "xdotool calls were: $(calls | tr '\n' '|'), wanted: $(printf '%s' "$2" | tr '\n' '|')"; fi
}

fresh
expect_exit "click: exit 0" 0 "$DRIVE" click 100 200
expect_calls "click: moves, then clicks" $'mousemove 100 200\nclick 1'
expect_out "click: echoes one line" "click 100 200"

fresh
expect_exit "dclick: exit 0" 0 "$DRIVE" dclick 5 6
expect_calls "dclick: moves, then clicks twice" $'mousemove 5 6\nclick --repeat 2 --delay 80 1'

fresh
APP_DRIVE_STEP_MS=1 expect_exit "drag: exit 0" 0 "$DRIVE" drag 10 20 90 100
expect_calls "drag: moves to the start, presses, moves in 8 steps, releases, one xdotool call each" $'mousemove 10 20\nmousedown 1\nmousemove 20 30\nmousemove 30 40\nmousemove 40 50\nmousemove 50 60\nmousemove 60 70\nmousemove 70 80\nmousemove 80 90\nmousemove 90 100\nmouseup 1'

fresh
APP_DRIVE_STEP_MS=100 with_sleep_log "$DRIVE" drag 10 20 90 100 >/dev/null 2>&1
expect_calls "drag: sleeps APP_DRIVE_STEP_MS after the press and after each move" "$(printf '%s\n' 'mousemove 10 20' 'mousedown 1' 'sleep 0.100' 'mousemove 20 30' 'sleep 0.100' 'mousemove 30 40' 'sleep 0.100' 'mousemove 40 50' 'sleep 0.100' 'mousemove 50 60' 'sleep 0.100' 'mousemove 60 70' 'sleep 0.100' 'mousemove 70 80' 'sleep 0.100' 'mousemove 80 90' 'sleep 0.100' 'mousemove 90 100' 'sleep 0.100' 'mouseup 1')"
n="$(calls | grep -c '^sleep 0.100$')"
if [ "$n" -eq 9 ]; then pass "drag: 9 sleeps"; else fail "drag: 9 sleeps" "$n sleeps"; fi

fresh
APP_DRIVE_STEP_MS=1 expect_exit "drag: distances not divisible by 8, one negative: exit 0" 0 "$DRIVE" drag 10 20 3 27
if [ "$(calls | grep '^mousemove' | tail -n 1)" = "mousemove 3 27" ]; then pass "drag: the last move reaches the end exactly"; else fail "drag: the last move reaches the end exactly" "calls: $(calls | tr '\n' '|')"; fi
if [ "$(calls | tail -n 2)" = $'mousemove 3 27\nmouseup 1' ]; then pass "drag: the release comes after the last move"; else fail "drag: the release comes after the last move" "calls: $(calls | tr '\n' '|')"; fi

fresh
APP_DRIVE_STEP_MS=1 expect_exit "drag: leading zeros are decimal: exit 0" 0 "$DRIVE" drag 08 09 16 17
expect_calls "drag: leading zeros are decimal: the moves" $'mousemove 8 9\nmousedown 1\nmousemove 9 10\nmousemove 10 11\nmousemove 11 12\nmousemove 12 13\nmousemove 13 14\nmousemove 14 15\nmousemove 15 16\nmousemove 16 17\nmouseup 1'

fresh
APP_DRIVE_STEP_MS=010 with_sleep_log "$DRIVE" drag 1 2 3 4 -- wait 0300 >/dev/null 2>&1
n="$(calls | grep -c '^sleep 0.010$')"
if [ "$n" -eq 9 ]; then pass "drag: APP_DRIVE_STEP_MS with a leading zero is decimal"; else fail "drag: APP_DRIVE_STEP_MS with a leading zero is decimal" "calls: $(calls | tr '\n' '|')"; fi
if calls | grep -qx 'sleep 0.300'; then pass "wait: milliseconds with a leading zero are decimal"; else fail "wait: milliseconds with a leading zero are decimal" "calls: $(calls | tr '\n' '|')"; fi

fresh
APP_DRIVE_STEP_MS=abc expect_exit "drag: APP_DRIVE_STEP_MS not a number: exit 3" 3 "$DRIVE" click 1 2 -- drag 1 2 3 4
expect_out_has "drag: APP_DRIVE_STEP_MS not a number: says so" "APP_DRIVE_STEP_MS: 'abc' is no number of milliseconds"
expect_calls "drag: APP_DRIVE_STEP_MS not a number: nothing runs" ""

fresh
FAKE_XDO_FAIL=mousedown expect_exit "drag: a failing press: exit 1" 1 "$DRIVE" drag 1 2 3 4
expect_out_has "drag: a failing press names the command" "app-drive: drag failed"

fresh
APP_DRIVE_STEP_MS=1 FAKE_XDO_FAIL=mousemove:3 expect_exit "drag: a move failing during the drag: exit 1" 1 "$DRIVE" drag 1 2 17 34
expect_out_has "drag: a move failing during the drag names the command" "app-drive: drag failed"
expect_calls "drag: a move failing during the drag releases the button after it" $'mousemove 1 2\nmousedown 1\nmousemove 3 6\nmousemove 5 10\nmouseup 1'

fresh
expect_exit "press: exit 0" 0 "$DRIVE" press 10 20 30 40
expect_calls "press: press and move in one call, no release" "mousemove 10 20 mousedown 1 mousemove 30 40"

fresh
expect_exit "release: exit 0" 0 "$DRIVE" release
expect_calls "release: button up" "mouseup 1"

fresh
expect_exit "key: exit 0" 0 "$DRIVE" key Tab ctrl+s
expect_calls "key: all keysyms in one call" "key Tab ctrl+s"
expect_out "key: echoes one line" "key Tab ctrl+s"

fresh
start="$(ms_now)"
expect_exit "hold: exit 0" 0 "$DRIVE" hold Shift_L 300
elapsed=$(($(ms_now) - start))
expect_calls "hold: key down, then key up" $'keydown Shift_L\nkeyup Shift_L'
if [ "$elapsed" -ge 300 ]; then pass "hold: keeps the key down for the time"; else fail "hold: keeps the key down for the time" "took ${elapsed} ms"; fi

fresh
expect_exit "type: exit 0" 0 "$DRIVE" type hello world
expect_calls "type: the words joined by a space, after --" "type -- hello world"

fresh
"$DRIVE" type $'Zeile 1\nZeile 2' -- key Tab >"$WORK/out" 2>&1
expect_calls "type: a text with a line break is typed whole" $'type -- Zeile 1\nZeile 2\nkey Tab'

fresh
start="$(ms_now)"
expect_exit "shot: exit 0" 0 "$DRIVE" shot "$WORK/a.png"
elapsed=$(($(ms_now) - start))
expect_out "shot: prints screenshot=<file>" "screenshot=$WORK/a.png"
if grep -qxF "DISPLAY=:91 -window root $WORK/a.png" "$IMPORT_LOG"; then pass "shot: takes the root window of display 91"; else fail "shot: takes the root window of display 91" "import calls: $(cat "$IMPORT_LOG" 2>/dev/null)"; fi
if [ "$elapsed" -ge 800 ]; then pass "shot: waits 0.8 s for frames first"; else fail "shot: waits 0.8 s for frames first" "took ${elapsed} ms"; fi

fresh
start="$(ms_now)"
expect_exit "wait: exit 0" 0 "$DRIVE" wait 300
elapsed=$(($(ms_now) - start))
if [ "$elapsed" -ge 300 ]; then pass "wait: sleeps the milliseconds"; else fail "wait: sleeps the milliseconds" "took ${elapsed} ms"; fi
expect_out "wait: echoes one line" "wait 300"

fresh
"$DRIVE" key Tab >/dev/null 2>&1
if grep -q '^DISPLAY=:91 ' "$XDO_LOG"; then pass "display: 91 by default"; else fail "display: 91 by default" "$(cat "$XDO_LOG" 2>/dev/null)"; fi
# the default is run-app's display from lib/common.sh, not a number of its own
fresh
fixture="$(make_fixture_repo)"
sed -i 's/^DISPLAY_RUN_APP=91$/DISPLAY_RUN_APP=77/' "$fixture/.claude/scripts/lib/common.sh"
"$fixture/.claude/scripts/app-drive.sh" key Tab >/dev/null 2>&1
if grep -q '^DISPLAY=:77 ' "$XDO_LOG"; then pass "display: the default is DISPLAY_RUN_APP of lib/common.sh"; else fail "display: the default is DISPLAY_RUN_APP of lib/common.sh" "$(cat "$XDO_LOG" 2>/dev/null)"; fi
fresh
"$DRIVE" --display 94 key Tab >/dev/null 2>&1
if grep -q '^DISPLAY=:94 ' "$XDO_LOG"; then pass "display: --display N is used"; else fail "display: --display N is used" "$(cat "$XDO_LOG" 2>/dev/null)"; fi
fresh
"$DRIVE" --display 94 shot "$WORK/b.png" >/dev/null 2>&1
if grep -q '^DISPLAY=:94 ' "$IMPORT_LOG"; then pass "display: --display N reaches the screenshot"; else fail "display: --display N reaches the screenshot" "$(cat "$IMPORT_LOG" 2>/dev/null)"; fi

fresh
expect_exit "chain: exit 0" 0 "$DRIVE" click 1 2 -- key Tab -- release
expect_calls "chain: the commands run in order" $'mousemove 1 2\nclick 1\nkey Tab\nmouseup 1'
expect_out "chain: one echo line per command (last)" "release"
expect_out "chain: one echo line per command (first)" "click 1 2"

fresh
FAKE_XDO_FAIL=mousemove expect_exit "failing xdotool: exit 1" 1 "$DRIVE" drag 1 2 3 4 -- key Tab
expect_out_has "failing xdotool: names the command" "app-drive: drag failed"
expect_calls "failing xdotool: stops the chain" "mousemove 1 2"

fresh
expect_exit "unknown command: exit 3" 3 "$DRIVE" jump 1 2
expect_out_has "unknown command: names it and prints the usage" "unknown command 'jump'"
expect_out_has "unknown command: prints the usage" "Usage:"

fresh
expect_exit "bad chain: exit 3" 3 "$DRIVE" click 1 2 -- jump
expect_calls "bad chain: nothing runs before the whole chain is checked" ""

fresh
expect_exit "wrong argument count: exit 3" 3 "$DRIVE" click 1
expect_exit "no pixel number: exit 3" 3 "$DRIVE" click a b
expect_exit "no command: exit 3" 3 "$DRIVE"
expect_exit "trailing --: exit 3" 3 "$DRIVE" key Tab --
finish
