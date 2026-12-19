#!/usr/bin/env bash
# test-app-drive.sh — tests app-drive.sh with a fake xdotool and a fake import (they record their arguments).
set -u
# shellcheck source=lib.sh
source "$(dirname "$0")/lib.sh"

DRIVE="$SCRIPTS_SRC/app-drive.sh"
XDO_LOG="$WORK/xdo.log"
IMPORT_LOG="$WORK/import.log"

# A fake xdotool is as good as the real one for what the script relies on: it exits 0 and, like the real one, takes
# the whole command chain as arguments of one process. FAKE_XDO_FAIL=<subcommand> makes a call starting with it fail.
fake_bin xdotool <<'FAKE'
#!/usr/bin/env bash
echo "DISPLAY=$DISPLAY $*" >>"$XDO_LOG"
[ "${1:-}" = "${FAKE_XDO_FAIL:-}" ] && exit 1
exit 0
FAKE
fake_bin import <<'FAKE'
#!/usr/bin/env bash
echo "DISPLAY=$DISPLAY $*" >>"$IMPORT_LOG"
exit 0
FAKE
export XDO_LOG IMPORT_LOG

# calls: the recorded xdotool calls, one per line, without the DISPLAY prefix
calls() { sed 's/^DISPLAY=:[0-9]* //' "$XDO_LOG" 2>/dev/null; }
fresh() { rm -f "$XDO_LOG" "$IMPORT_LOG"; }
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
expect_exit "drag: exit 0" 0 "$DRIVE" drag 10 20 30 40
expect_calls "drag: press, move and release in one call" "mousemove 10 20 mousedown 1 mousemove 30 40 mouseup 1"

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
expect_calls "failing xdotool: stops the chain" "mousemove 1 2 mousedown 1 mousemove 3 4 mouseup 1"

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
