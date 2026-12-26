#!/usr/bin/env python3
"""Save the current X pointer image as a PNG (what gamescope will draw), via XFixes.

  cursor-shot.py FILE.png [SCALE]

Ordinary screenshots never include the pointer, so use this to check JellyXR's custom cursors.
SCALE (default 4) enlarges the image with nearest-neighbour so single pixels are visible.
"""
import ctypes
import ctypes.util
import sys

import gi

gi.require_version("GdkPixbuf", "2.0")
from gi.repository import GdkPixbuf, GLib  # noqa: E402


class XFixesCursorImage(ctypes.Structure):
    _fields_ = [
        ("x", ctypes.c_short), ("y", ctypes.c_short),
        ("width", ctypes.c_ushort), ("height", ctypes.c_ushort),
        ("xhot", ctypes.c_ushort), ("yhot", ctypes.c_ushort),
        ("cursor_serial", ctypes.c_ulong),
        ("pixels", ctypes.POINTER(ctypes.c_ulong)),  # one ARGB value per unsigned long
        ("atom", ctypes.c_ulong), ("name", ctypes.c_char_p),
    ]


def main(argv):
    if len(argv) < 2:
        sys.exit(__doc__)
    scale = int(argv[2]) if len(argv) > 2 else 4
    x11 = ctypes.CDLL(ctypes.util.find_library("X11") or "libX11.so.6")
    xf = ctypes.CDLL(ctypes.util.find_library("Xfixes") or "libXfixes.so.3")
    x11.XOpenDisplay.restype = ctypes.c_void_p
    x11.XOpenDisplay.argtypes = [ctypes.c_char_p]
    xf.XFixesGetCursorImage.restype = ctypes.POINTER(XFixesCursorImage)
    xf.XFixesGetCursorImage.argtypes = [ctypes.c_void_p]
    d = x11.XOpenDisplay(None)
    if not d:
        sys.exit("cursor-shot: cannot open the display in $DISPLAY")
    img = xf.XFixesGetCursorImage(d).contents
    w, h = img.width, img.height
    data = bytearray()
    for i in range(w * h):
        p = img.pixels[i] & 0xFFFFFFFF
        a, r, g, b = p >> 24, (p >> 16) & 255, (p >> 8) & 255, p & 255
        if a:  # XFixes gives premultiplied alpha
            r, g, b = (min(255, c * 255 // a) for c in (r, g, b))
        data += bytes((r, g, b, a))
    pb = GdkPixbuf.Pixbuf.new_from_bytes(GLib.Bytes.new(bytes(data)), GdkPixbuf.Colorspace.RGB, True, 8, w, h, w * 4)
    pb = pb.scale_simple(w * scale, h * scale, GdkPixbuf.InterpType.NEAREST)
    pb.savev(argv[1], "png", [], [])
    print(f"{w}x{h} cursor, hotspot ({img.xhot},{img.yhot}), name {img.name.decode() if img.name else '-'}")


if __name__ == "__main__":
    main(sys.argv)
