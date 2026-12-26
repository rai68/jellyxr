#!/usr/bin/env python3
"""Watch JellyXR's and mpv's memory (PSS, the fair share of shared pages) while you use the app.

  memwatch.py [--pid PID] [SECONDS] [INTERVAL]      default: 60 s, sampled every 1 s

Without --pid it adds up every running JellyXR (and their mpv); with --pid only that copy, for
example the test copy from tools/test-session.sh status.

Prints one line per sample, then min / average / max for each. PSS counts shared libraries
once across processes, so JellyXR + mpv add up correctly. mpv is found through its
--input-ipc-server=…/jellyxr-<pid>.sock argument; the Flatpak sandbox (bwrap) is not counted.
"""
import os
import sys
import time


def pss_mb(pid):
    try:
        with open(f"/proc/{pid}/smaps_rollup") as f:
            for line in f:
                if line.startswith("Pss:"):
                    return int(line.split()[1]) / 1024
    except OSError:
        return None


def cmdline(pid):
    try:
        return open(f"/proc/{pid}/cmdline", "rb").read().split(b"\0")
    except OSError:
        return []


def find(only=None):
    jx, mpv = [], []
    for p in filter(str.isdigit, os.listdir("/proc")):
        c = cmdline(p)
        if not c:
            continue
        exe = os.path.basename(c[0].decode(errors="replace"))
        tag = f"jellyxr-{only}.sock".encode() if only else b"jellyxr-"
        if exe == "jellyxr" and (only is None or p == only):
            jx.append(p)
        elif exe == "mpv" and any(tag in a for a in c):
            mpv.append(p)
    return jx, mpv


def main(argv):
    only = None
    if argv[1:2] == ["--pid"]:
        only, argv = argv[2], argv[:1] + argv[3:]
    total = float(argv[1]) if len(argv) > 1 else 60
    step = float(argv[2]) if len(argv) > 2 else 1
    seen = {"jellyxr": [], "mpv": []}
    end = time.time() + total
    while time.time() < end:
        jx, mpv = find(only)
        j = sum(filter(None, map(pss_mb, jx)))
        m = sum(filter(None, map(pss_mb, mpv)))
        if jx:
            seen["jellyxr"].append(j)
        if mpv:
            seen["mpv"].append(m)
        print(f"{time.strftime('%H:%M:%S')}  jellyxr {j:6.1f} MB   mpv {m:6.1f} MB", flush=True)
        time.sleep(step)
    for name, v in seen.items():
        if v:
            print(f"{name:8} min {min(v):6.1f}  avg {sum(v) / len(v):6.1f}  max {max(v):6.1f} MB  ({len(v)} samples)")


if __name__ == "__main__":
    main(sys.argv)
