# Developing JellyXR

This covers building, running, testing (including how to take screenshots of the app and click
through it without touching the headset view), how the code is laid out, and how releases are
made. For what the app does, see [README.md](README.md) and [docs/USAGE.md](docs/USAGE.md).

## Build

You need Rust (a user install via [rustup](https://rustup.rs) is fine), a C toolchain, pkg-config
and the GTK 4 (≥ 4.12) development files.

| System | Setup |
|---|---|
| Steam Frame (SteamOS) | GTK's headers are already in the image. Install Rust with rustup into `~/.cargo`, since nothing can be installed system-wide. |
| Ubuntu / Debian | `sudo apt install build-essential pkg-config libgtk-4-dev` + rustup |
| Arch | `sudo pacman -S base-devel gtk4` + rustup |

For playback you also need mpv from Flathub: `flatpak install --user flathub io.mpv.Mpv`.

```sh
cargo build --release          # → target/release/jellyxr
cargo test --release           # unit tests (network classification, …)
./install.sh                   # build and install to ~/.local (bin, menu entry, icons)
./install.sh --uninstall
```

If `cargo` isn't on your `PATH` (as in some non-login shells on the Frame), use
`~/.cargo/bin/cargo`; `install.sh` already does this.

## Run

```sh
target/release/jellyxr         # logs go to the terminal (stderr)
```

GTK allows one copy per D-Bus session: launching a second copy just raises the first. That's
why the test setup below gives its copy its own D-Bus session.

Environment variables for experiments:

| Variable | Effect |
|---|---|
| `JELLYXR_MPV_ARGS="--vo=… …"` | replace mpv's video-output options |
| `JELLYXR_EMBED=0` | play in a separate mpv window instead of inside JellyXR |
| `GSK_RENDERER=gl` / `vulkan` | use a GPU renderer for GTK (default: software `cairo`, see Memory) |

## Testing on a hidden display

You don't want test clicks landing in the app you're using in the headset, and in VR you can't
easily take a screenshot. So tests run a **second copy of JellyXR on an invisible X server**
(Xvfb), and everything is driven from scripts in `tools/`. You see it only as PNG files.

```sh
cargo build --release
tools/test-session.sh start          # Xvfb :77 (1600×1000) + target/release/jellyxr on it
export DISPLAY=:77
tools/xctl.py shot /tmp/home.png     # screenshot of the whole hidden screen
tools/xctl.py click 1235 40          # tap the profile avatar (window is 1280×820 at 0,0)
tools/xctl.py scroll 640 400 5       # scroll down 5 steps over the page (negative = up)
tools/xctl.py move 640 400           # hover, e.g. to reveal the × on a tile
tools/xctl.py shot /tmp/part.png 0 0 1280 120     # just a region: x y width height
tools/test-session.sh stop           # closes its mpv, stops it and Xvfb, restores settings
```

How it works:
- `test-session.sh` starts `Xvfb :77 -nolisten tcp`, then
  `DISPLAY=:77 dbus-run-session -- target/release/jellyxr`. Its own D-Bus session keeps GTK from
  handing it over to the JellyXR you have open. It backs up `~/.config/jellyxr/settings.json`
  first, and `stop` puts it back (with `0600`), so experiments with settings don't stick.
- `xctl.py` sends **real pointer input through the XTest extension** (the same path a mouse uses,
  so hover, click and scroll behave as in the headset). It takes screenshots of the X root window
  with GDK 3. It needs only Python 3 with PyGObject, which SteamOS has.
- Ordinary screenshots never include the pointer. To check the custom cursors, use
  `tools/cursor-shot.py /tmp/cursor.png` (XFixes, scaled 4× so pixels are visible).
- Coordinates: the JellyXR window opens at the top-left, 1280×820, header bar about 80 px tall.
  Take a screenshot, find what you want to press, and click its centre. After each action,
  `sleep` a moment for pages to load before the next screenshot.

To look at a screenshot from the headset, open the PNG in any image viewer, or ask the agent or
tool you're working with to read it.

### Testing playback

The test copy really plays (mpv runs headless on Xvfb, with software rendering, so it can play
slower than real time). Drive mpv directly over its IPC socket with `tools/mpv-ipc.py`:

```sh
tools/test-session.sh status                       # shows the test copy's pid
tools/mpv-ipc.py --pid PID get_property media-title
tools/mpv-ipc.py --pid PID get_property duration
tools/mpv-ipc.py --pid PID seek -35 absolute       # jump to 35 s before the end → Up Next card
tools/mpv-ipc.py --pid PID set_property pause true
tools/mpv-ipc.py --pid PID script-message jellyxr-upnext "S1 E2 · Test" 9999   # show the card by hand
```

Always pass `--pid` with the test copy's pid, so you never steer the video you're watching.

**The test copy uses your real sign-in, so plays, "watched" marks and Continue Watching removals
happen on your server.** Save the watch state of the items you'll touch, and restore it afterwards
(even if the test failed):

```sh
tools/userdata.py resume /tmp/cw.json          # everything in Continue Watching
tools/userdata.py save /tmp/ep.json ITEM_ID…   # specific items (IDs are in the item URLs/API)
tools/userdata.py restore /tmp/cw.json
```

### Measuring memory

```sh
tools/memwatch.py --pid PID 120 1    # 2 minutes, every second: JellyXR and its mpv, then min/avg/max
tools/memwatch.py 600 5              # all running JellyXR copies, e.g. your real session while watching
```

It reports **PSS**: each process's fair share of shared pages, so JellyXR + mpv add up correctly.
RSS over-counts shared GTK libraries. Script the steps you want to measure (home, scroll a big
library, open settings, go back) with `xctl.py` while `memwatch.py` runs.

Reference numbers (Frame, software renderer): Home ~31 MB, 165-poster grid ~62 MB, back on Home
~35 MB. mpv playing 1080p H.264 at 14 Mbps with software decoding: ~195 MB with the 48 MB buffer.

### Rules of thumb

- **Never kill the JellyXR you're using while it plays.** mpv is its child, and killing JellyXR
  orphans mpv. Test with the hidden copy instead; `test-session.sh stop` closes the test mpv
  first.
- **No keyboard in VR.** Every feature needs an on-screen control; don't write help text like
  "press q".
- **Never print or log the access token or the password.** The token goes in the `Authorization`
  header (`MediaBrowser Token="…"`), never in a URL, and reaches mpv over IPC
  (`http-header-fields`), never on its command line.

## Code layout

| File | Role |
|---|---|
| `src/main.rs` | `Ui`: window, header bar, page stack and history (`push`, `back`, `new_page`), all pages (home, library grid, series, season, details), tiles, CSS, memory trimming, `main()` |
| `src/settings_page.rs` | the profile and settings page (`Ui::open_settings`) |
| `src/settings.rs` | `Settings` (serde, `settings.json`), option lists, mpv arguments, Auto buffer |
| `src/api.rs` | Jellyfin REST client (blocking `ureq`): auth, Quick Connect, items, images, playback reports, transcoding |
| `src/player.rs` | one playback session: starts mpv, IPC loop, progress reports, quality switching, Up Next / autoplay |
| `src/videohost.rs` | creates the X11 child window that mpv draws into (`--wid`) |
| `src/images.rs` | poster downloads (4 worker threads) and disk cache |
| `src/cursor.rs` | pointer images drawn with signed-distance shapes |
| `src/net.rs` | home network / VPN / internet detection (`/proc/net/route`, interface types) |
| `src/config.rs` | `config.json` (server, user ID, token), written `0600` |
| `data/jellyxr-bar.lua` | mpv script that draws the in-video controls with ASS and sends choices back |

### Conventions

- **Nothing blocking on the GTK thread.** Network calls go through `ui.run(work, done)`: `work`
  runs on a worker thread (`gio::spawn_blocking`) and `done` back on the GTK thread. Errors such as
  an expired sign-in are handled there.
- **Sizes scale with the interface size setting.** Use `px(n)` for pixel sizes in code. In the
  `CSS` string, px values are scaled by `scaled_css()`.
- **New settings:** add a field to `Settings` with a default in `impl Default`. Thanks to
  `#[serde(default)]`, old `settings.json` files keep working. Then add a row in
  `settings_page.rs` with `row(…)`, `choice(…)` or a `gtk::Switch`, and save it through
  `ui.change(|s| …)`.
- **Player ↔ overlay messages** go through mpv `script-message`s:
  - JellyXR → Lua: `jellyxr-info <source_bitrate> <bitrate> <audio-json>`, `jellyxr-show`,
    `jellyxr-upnext <title> <deadline>`, `jellyxr-upnext-hide`
  - Lua → JellyXR (they arrive as IPC `client-message` events): `jellyxr-quality <bitrate>`,
    `jellyxr-audio <index>`, `jellyxr-next`, `jellyxr-upnext-cancel`
- The Lua script is compiled into the binary (`include_str!`) and written next to mpv's socket at
  play time, so after changing it, rebuild.
- Keep dependencies few: currently gtk4, gdk4-x11, serde/serde_json, ureq (rustls) and
  async-channel.

### How playback works

JellyXR creates a plain X11 child window inside its own window and runs
`flatpak run io.mpv.Mpv --wid=<window> --idle=once --input-ipc-server=…`. GTK 4 can't embed
other windows, but X11 can. mpv starts idle; JellyXR then sends it the auth header, start
position and URL over IPC, so the token never appears in `ps`. mpv's own controller is off, and
`data/jellyxr-bar.lua` draws JellyXR's controls.

Defaults for the Frame (Adreno 750, no VA-API): `--hwdec=no --vo=gpu --gpu-api=opengl
--gpu-context=x11egl`, plus `DISABLE_GAMESCOPE_WSI=1` when embedded. Without it, gamescope's
Vulkan layer sends frames past X11 and the embedded window stays empty.

Quality changes stop the old server transcode (`DELETE /Videos/ActiveEncodings`), then reload at
the same position with a new HLS URL. Up Next loads the next episode into the same mpv
(`--keep-open=yes`), after reporting the finished one as stopped and played.

### Memory notes

GTK's GPU renderers cost a lot on this GPU (Vulkan ~217 MB RSS, GL ~156 MB), so JellyXR defaults
to the software renderer with `GDK_DISABLE=gl,vulkan`, and the GPU drivers are never loaded in
JellyXR's process. It sets glibc to 2 malloc arenas, and calls `malloc_trim` after pages close
(`trim_memory_soon`), so memory drops back after a big library grid.

## Releases (GitHub Actions)

`.github/workflows/ci.yml` runs on every push and pull request. On GitHub's **ARM64 Ubuntu
24.04** runner it installs `libgtk-4-dev`, runs `cargo test`, builds with `scripts/package.sh`,
and uploads `jellyxr-<version>-linux-aarch64.tar.gz` (+ `.sha256`) as a build artifact you can
download from the run's page.

To publish a release:

```sh
# 1. bump the version in Cargo.toml (e.g. 0.2.0), then:
cargo build --release              # updates Cargo.lock
git commit -am "Release 0.2.0"
git tag v0.2.0
git push origin main v0.2.0
```

The tag triggers the same build plus a `release` job that creates the GitHub release with the
package and checksum, and auto-generated notes. The job fails if the tag and the `Cargo.toml`
version don't match. `scripts/get-jellyxr.sh` always installs the newest release.

You can build the same package locally with `scripts/package.sh` (output in `dist/`), and test
the installer against it without downloading, into a throwaway prefix:

```sh
JELLYXR_TARBALL=$PWD/dist/jellyxr-0.1.0-linux-aarch64.tar.gz PREFIX=/tmp/jx-test \
  sh scripts/get-jellyxr.sh --no-mpv
```

The release binary links dynamically against the system GTK, so it needs GTK ≥ 4.12 and a glibc
at least as new as the build machine's (2.39). SteamOS has both.
