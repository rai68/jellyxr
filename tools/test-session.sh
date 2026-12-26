#!/bin/sh
# Run a test copy of JellyXR on a hidden X display, next to (not instead of) the one you use.
#
#   tools/test-session.sh start     back up settings, start Xvfb :77 and target/release/jellyxr on it
#   tools/test-session.sh stop      close its mpv, stop it and Xvfb, put your settings back
#   tools/test-session.sh status    show what is running
#
# Then drive it with  DISPLAY=:77 tools/xctl.py click X Y  /  shot FILE.png  etc.
#
# The test copy uses your real sign-in (~/.config/jellyxr/config.json), so anything it plays or
# changes happens on your server: save watch state first with tools/userdata.py.
# It runs inside its own D-Bus session so GTK doesn't hand it over to the JellyXR you have open.
set -eu
cd "$(dirname "$0")/.."
ROOT=$(pwd)
BIN="$ROOT/target/release/jellyxr"
NUM="${JELLYXR_TEST_DISPLAY:-77}"
SIZE="${JELLYXR_TEST_SIZE:-1600x1000}"
STATE="${XDG_RUNTIME_DIR:-/tmp}/jellyxr-test"
SETTINGS="$HOME/.config/jellyxr/settings.json"

pid_alive() { [ -n "${1:-}" ] && kill -0 "$1" 2>/dev/null; }
app_pid() {
    # the jellyxr started by our dbus-run-session (never the one you use)
    [ -f "$STATE/dbus.pid" ] && pgrep -P "$(cat "$STATE/dbus.pid")" -f "^$BIN" | head -1 || true
}

start() {
    [ -x "$BIN" ] || { echo "build first: cargo build --release" >&2; exit 1; }
    if pid_alive "$(cat "$STATE/xvfb.pid" 2>/dev/null || true)"; then
        echo "already running (DISPLAY=:$NUM); use stop first" >&2; exit 1
    fi
    mkdir -p "$STATE"
    if [ -f "$SETTINGS" ]; then cp -p "$SETTINGS" "$STATE/settings.json.bak"; else rm -f "$STATE/settings.json.bak"; fi
    Xvfb ":$NUM" -screen 0 "${SIZE}x24" -nolisten tcp >"$STATE/xvfb.log" 2>&1 &
    echo $! >"$STATE/xvfb.pid"
    sleep 1.5
    DISPLAY=":$NUM" dbus-run-session -- "$BIN" >"$STATE/jellyxr.log" 2>&1 &
    echo $! >"$STATE/dbus.pid"
    sleep 1
    echo "JellyXR test copy started on DISPLAY=:$NUM ($SIZE). Log: $STATE/jellyxr.log"
    echo "Settings backed up to $STATE/settings.json.bak"
}

stop() {
    app=$(app_pid)
    if [ -n "$app" ]; then
        # ask its mpv to quit first, so it isn't orphaned
        sock=$(ls "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"/app/io.mpv.Mpv/jellyxr-"$app".sock 2>/dev/null || true)
        [ -n "$sock" ] && python3 -I tools/mpv-ipc.py --pid "$app" quit >/dev/null 2>&1 && sleep 2
        kill "$app" 2>/dev/null || true
    fi
    for f in dbus xvfb; do
        p=$(cat "$STATE/$f.pid" 2>/dev/null || true)
        pid_alive "$p" && kill "$p" 2>/dev/null || true
        rm -f "$STATE/$f.pid"
    done
    if [ -f "$STATE/settings.json.bak" ]; then
        cp -p "$STATE/settings.json.bak" "$SETTINGS" && chmod 600 "$SETTINGS"
        echo "Settings restored."
    fi
    echo "Stopped."
}

status() {
    x=$(cat "$STATE/xvfb.pid" 2>/dev/null || true)
    if pid_alive "$x"; then echo "Xvfb :$NUM running (pid $x)"; else echo "Xvfb not running"; fi
    a=$(app_pid)
    if [ -n "$a" ]; then echo "JellyXR test copy running (pid $a)"; else echo "JellyXR test copy not running"; fi
}

case "${1:-}" in
    start) start ;;
    stop) stop ;;
    status) status ;;
    *) sed -n '2,13p' "$0"; exit 1 ;;
esac
