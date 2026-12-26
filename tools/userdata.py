#!/usr/bin/env python3
"""Save and restore your Jellyfin watch state (watched flag, resume point, play count) for items,
so tests that play or remove things can put everything back afterwards.

  userdata.py save FILE.json ITEM_ID...
  userdata.py restore FILE.json
  userdata.py resume FILE.json          save every item currently in Continue Watching

It signs in with the token JellyXR saved in ~/.config/jellyxr/config.json and never prints it.
Run "restore" even if a test failed half-way.
"""
import json
import os
import sys
import urllib.request

CFG = json.load(open(os.path.expanduser("~/.config/jellyxr/config.json")))
KEYS = ("Played", "PlaybackPositionTicks", "PlayCount", "LastPlayedDate", "IsFavorite")


def call(path, method="GET", body=None):
    req = urllib.request.Request(
        CFG["server"].rstrip("/") + path,
        method=method,
        data=json.dumps(body).encode() if body is not None else None,
        headers={
            "Authorization": f'MediaBrowser Client="JellyXR tools", Device="tools", DeviceId="jellyxr-tools", '
            f'Version="0", Token="{CFG["token"]}"',
            "Content-Type": "application/json",
        },
    )
    with urllib.request.urlopen(req) as r:
        t = r.read()
        return json.loads(t) if t else None


def userdata(item):
    return call(f"/UserItems/{item}/UserData?userId={CFG['user_id']}")


def save(path, ids):
    data = {i: userdata(i) for i in ids}
    json.dump(data, open(path, "w"), indent=1)
    for i, u in data.items():
        print(f"saved   {i}  played={u['Played']}  position={u['PlaybackPositionTicks'] / 1e7:.0f}s")


def restore(path):
    for i, u in json.load(open(path)).items():
        call(f"/UserItems/{i}/UserData?userId={CFG['user_id']}", "POST", {k: u.get(k) for k in KEYS})
        n = userdata(i)
        print(f"restored {i}  played={n['Played']}  position={n['PlaybackPositionTicks'] / 1e7:.0f}s")


def main(argv):
    if len(argv) < 3:
        sys.exit(__doc__)
    cmd, path = argv[1], argv[2]
    if cmd == "save":
        save(path, argv[3:])
    elif cmd == "resume":
        items = call(f"/UserItems/Resume?userId={CFG['user_id']}&limit=100")["Items"]
        save(path, [it["Id"] for it in items])
    elif cmd == "restore":
        restore(path)
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv)
