#!/usr/bin/env python3
"""Send one command to the mpv that a JellyXR instance is playing through, and print the reply.

  mpv-ipc.py [--pid PID] COMMAND...

COMMAND is mpv's JSON IPC command as separate words, for example:
  mpv-ipc.py get_property media-title
  mpv-ipc.py get_property time-pos
  mpv-ipc.py seek -30 absolute          (jump to 30 s before the end)
  mpv-ipc.py script-message jellyxr-upnext "S1 E2 · Test" 1000

Without --pid it uses the newest JellyXR socket. Numbers are sent as numbers.
"""
import glob
import json
import os
import socket
import sys


def find_socket(pid=None):
    base = os.environ.get("XDG_RUNTIME_DIR", f"/run/user/{os.getuid()}")
    pattern = f"jellyxr-{pid}.sock" if pid else "jellyxr-*.sock"
    socks = glob.glob(os.path.join(base, "app", "io.mpv.Mpv", pattern)) + glob.glob(os.path.join(base, pattern))
    if not socks:
        sys.exit("mpv-ipc: no JellyXR mpv socket found (is a video playing?)")
    return max(socks, key=os.path.getmtime)


def word(w):
    try:
        return json.loads(w) if w.lstrip("-").replace(".", "", 1).isdigit() else w
    except ValueError:
        return w


def main(argv):
    args = argv[1:]
    pid = None
    if args[:1] == ["--pid"]:
        pid, args = args[1], args[2:]
    if not args:
        sys.exit(__doc__)
    s = socket.socket(socket.AF_UNIX)
    s.connect(find_socket(pid))
    s.settimeout(5)
    s.sendall((json.dumps({"command": [word(a) for a in args], "request_id": 4242}) + "\n").encode())
    f = s.makefile("rb")
    while True:
        m = json.loads(f.readline())
        if m.get("request_id") == 4242:
            if m.get("error") != "success":
                sys.exit(f"mpv: {m.get('error')}")
            print(json.dumps(m.get("data")))
            return


if __name__ == "__main__":
    main(sys.argv)
