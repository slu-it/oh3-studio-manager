"""close_window.py DISPLAY WINDOW_ID: sends WM_DELETE_WINDOW to the window, as a window manager's close button does.

Used by run-app.sh --close (python3-xlib; setup-display.sh installs it). Exit 0 sent, 1 failed."""

import sys

from Xlib import X, display, protocol


def main() -> int:
    number, window_id = sys.argv[1], int(sys.argv[2], 0)
    conn = display.Display(":" + number)
    window = conn.create_resource_object("window", window_id)
    event = protocol.event.ClientMessage(
        window=window,
        client_type=conn.intern_atom("WM_PROTOCOLS"),
        data=(32, [conn.intern_atom("WM_DELETE_WINDOW"), X.CurrentTime, 0, 0, 0]),
    )
    window.send_event(event, event_mask=X.NoEventMask)
    conn.sync()
    return 0


if __name__ == "__main__":
    sys.exit(main())
