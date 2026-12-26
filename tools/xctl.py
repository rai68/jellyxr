#!/usr/bin/env python3
"""Drive and capture an X display, for testing JellyXR without touching the headset view.

Uses the display in $DISPLAY (normally a hidden Xvfb, see tools/test-session.sh).

  xctl.py shot FILE.png [X Y W H]   screenshot of the whole screen or a region
  xctl.py click X Y                 move the pointer there and left-click
  xctl.py move X Y                  move the pointer (hover)
  xctl.py scroll X Y N              scroll N steps at X,Y (positive = down, negative = up)
  xctl.py key NAME                  press and release a key (X keysym name, e.g. Escape, Return)

Input goes through the XTest extension, like a real mouse; screenshots come from GDK 3.
"""
import ctypes
import ctypes.util
import sys
import time

import gi

gi.require_version("Gdk", "3.0")
from gi.repository import Gdk  # noqa: E402

_x11 = ctypes.CDLL(ctypes.util.find_library("X11") or "libX11.so.6")
_xtst = ctypes.CDLL(ctypes.util.find_library("Xtst") or "libXtst.so.6")
_x11.XOpenDisplay.restype = ctypes.c_void_p
_x11.XOpenDisplay.argtypes = [ctypes.c_char_p]
_x11.XFlush.argtypes = [ctypes.c_void_p]
_x11.XCloseDisplay.argtypes = [ctypes.c_void_p]
_x11.XStringToKeysym.restype = ctypes.c_ulong
_x11.XStringToKeysym.argtypes = [ctypes.c_char_p]
_x11.XKeysymToKeycode.restype = ctypes.c_ubyte
_x11.XKeysymToKeycode.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
_xtst.XTestFakeMotionEvent.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_ulong]
_xtst.XTestFakeButtonEvent.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_int, ctypes.c_ulong]
_xtst.XTestFakeKeyEvent.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_int, ctypes.c_ulong]


def _display():
    d = _x11.XOpenDisplay(None)
    if not d:
        sys.exit("xctl: cannot open the display in $DISPLAY")
    return d


def move(d, x, y):
    _xtst.XTestFakeMotionEvent(d, -1, x, y, 0)
    _x11.XFlush(d)


def button(d, b):
    _xtst.XTestFakeButtonEvent(d, b, 1, 0)
    _x11.XFlush(d)
    time.sleep(0.05)
    _xtst.XTestFakeButtonEvent(d, b, 0, 0)
    _x11.XFlush(d)


def shot(path, region=None):
    root = Gdk.get_default_root_window()
    x, y, w, h = region or (0, 0, root.get_width(), root.get_height())
    pb = Gdk.pixbuf_get_from_window(root, x, y, w, h)
    if pb is None:
        sys.exit("xctl: screenshot failed")
    pb.savev(path, "png", [], [])


def main(argv):
    if len(argv) < 2:
        sys.exit(__doc__)
    cmd, args = argv[1], argv[2:]
    if cmd == "shot":
        shot(args[0], tuple(int(a) for a in args[1:5]) if len(args) >= 5 else None)
        return
    d = _display()
    try:
        if cmd == "click":
            move(d, int(args[0]), int(args[1]))
            time.sleep(0.05)
            button(d, 1)
        elif cmd == "move":
            move(d, int(args[0]), int(args[1]))
        elif cmd == "scroll":
            move(d, int(args[0]), int(args[1]))
            n = int(args[2])
            for _ in range(abs(n)):
                button(d, 5 if n > 0 else 4)  # X buttons 4/5 are wheel up/down
                time.sleep(0.02)
        elif cmd == "key":
            code = _x11.XKeysymToKeycode(d, _x11.XStringToKeysym(args[0].encode()))
            _xtst.XTestFakeKeyEvent(d, code, 1, 0)
            _xtst.XTestFakeKeyEvent(d, code, 0, 0)
            _x11.XFlush(d)
        else:
            sys.exit(__doc__)
    finally:
        _x11.XCloseDisplay(d)


if __name__ == "__main__":
    main(sys.argv)
