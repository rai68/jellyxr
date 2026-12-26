# JellyXR

A small, lightweight [Jellyfin](https://jellyfin.org) client for VR desktops, built
for the Steam Frame (SteamOS, ARM64, gamescope). It uses plain **GTK4** widgets
(Rust + gtk4-rs). There is **no web engine** (no Chromium, Electron or QtWebEngine),
and playback uses **mpv** as a hidden engine.

- About **30–55 MB PSS** while browsing (see *Memory* below).
- Big, dark, laser-pointer-friendly UI. Everything works without a keyboard.

## Features

- Sign in with username/password or **Quick Connect** (no typing in VR).
- Home: Continue Watching, Next Up, Libraries.
- Library grid with posters. Only visible tiles are created, and posters are cached
  on disk in `~/.cache/jellyxr/images`.
- Series → seasons → episodes, and a details page with Resume / Play from start /
  Mark watched.
- **Video plays inside the JellyXR window**, with flat, translucent controls over the
  video (gradients fading into the picture): seek bar with buffered range,
  ↺10 / play-pause / 30↻, and subtitle and audio icons that open a track list.
  A slim top bar shows only Back and the title. Both bars disappear when the
  pointer leaves the window or rests for 3 s, leaving just the picture. The window
  takes the video's shape while playing, so there are no extra black bars.
- Watch progress is reported to Jellyfin (start, every 10 s, pause/unpause, stop),
  and items are marked played at the end, so Continue Watching stays in sync.
- Back: the **◀ Back** button, Escape, Alt+Left, BackSpace or the mouse back button.

## Requirements

- GTK 4.12+ development files, gcc, pkg-config, Rust (`rustup`, user install is fine).
- mpv from Flathub: `flatpak install --user flathub io.mpv.Mpv`

## Build and install (user-level, no root)

```sh
./install.sh
```

This builds `cargo build --release` and installs:

- `~/.local/bin/jellyxr`
- `~/.local/share/applications/jellyxr.desktop` (`StartupWMClass=io.github.jellyxr`)
- icons in `~/.local/share/icons/hicolor/`

## Profile & settings

Tap your avatar (top right) for the profile page:

- **Interface**: interface size and player-controls size (25–200 %).
- **Playback**: default quality (Original, or 20 / 10 / 6 / 4 / 2 / 1 Mbps, which the
  server transcodes), play inside JellyXR, hardware decoding.
- **Advanced**: GTK renderer (software / OpenGL / Vulkan, needs a restart; there's a
  restart button), mpv video output, extra mpv options, poster cache, reset.
- **Pointer**: dot, ring, arrow or the system pointer, in 8 colours and 3 sizes.
- **Debug**: mpv playback statistics overlay; versions and live memory use.
- **Sign out**.

To drop something from Continue Watching, point at its tile and tap the × in the
corner, or use "Remove from Continue Watching" on its page. This clears the saved
position on the server, so it disappears in every Jellyfin app.

Settings live in `~/.config/jellyxr/settings.json` (no secrets). In the player, the
⚙ icon switches quality on the fly; while transcoding, the speaker list shows the
file's audio tracks and text subtitles are added from the server.

## Privacy and security

- `~/.config/jellyxr/config.json` (mode `0600`, directory `0700`) stores **only** the
  server URL, user ID and access token. The password is never stored or logged.
- The token is sent in the `Authorization` header and never appears in URLs. mpv is
  started idle, and the token is handed to it over its private IPC socket
  (`$XDG_RUNTIME_DIR/app/io.mpv.Mpv/`), so it never shows up on a command line (`ps`).

## How playback works

JellyXR creates a plain X11 child window inside its own window and starts
`flatpak run io.mpv.Mpv --wid=<that window>`. GTK4 itself cannot embed other windows,
but X11 can. mpv decodes and draws the video there. Its own on-screen controller is
off, and `data/jellyxr-bar.lua` draws JellyXR's control bar instead. JellyXR talks to
mpv over JSON IPC for position, pause and stop.

Defaults for this hardware (Adreno 750, no VA-API):
`--hwdec=no --vo=gpu --gpu-api=opengl --gpu-context=x11egl`, plus
`DISABLE_GAMESCOPE_WSI=1` for the embedded case. Otherwise gamescope's Vulkan layer
sends the frames past X11, and the embedded window stays empty.

Environment overrides:

| Variable | Effect |
|---|---|
| `JELLYXR_MPV_ARGS="--vo=… …"` | replace the video output options |
| `JELLYXR_EMBED=0` | use a separate mpv window (with an in-app control bar) |
| `GSK_RENDERER=gl` | use GTK's GPU renderer instead of the software one |

## Memory

GTK's GPU renderers cost a lot on this GPU: Vulkan 217 MB RSS, GL 156 MB. JellyXR uses
the software (cairo) renderer and `GDK_DISABLE=gl,vulkan`, so the GPU drivers are never
loaded. It limits glibc to 2 malloc arenas and returns freed memory to the system
(`malloc_trim`) after a page closes, so it does not stay at its peak.

Measured (PSS) in a scripted session against a real server:

| Situation | JellyXR |
|---|---|
| Home, idle | ~31 MB |
| Library grid, 165 posters scrolled | ~62 MB (peak) |
| Settings page open | ~51 MB |
| Back on Home afterwards | ~35 MB |

During playback mpv is a separate process. For 1080p H.264 (14 Mbps, software decoding)
it used ~255 MB PSS with a 96 MB read-ahead buffer and ~195 MB with the default 48 MB
buffer (Settings → Advanced → Video buffer).

**Video buffer: Auto** (default) picks the size each time a video starts, from how the
server is reached and the **Memory use** setting:

| | Low | Balanced | High |
|---|---|---|---|
| Home network (private address, direct) | 32 MB | 48 MB | 96 MB |
| VPN (tunnel interface, Tailscale) or internet | 64 MB | 96 MB | 192 MB |

A fixed size (Small / Normal / Large / Huge) ignores both. **Low** memory also hides all
pictures (tiles show title, episode number and series), uses 4 decoder threads, and
measured ~26 MB on Home and ~44 MB in a scrolled 165-movie library (vs ~31 / ~62). In the headset the whole mpv process,
including GPU buffers, used ~350 MB with the old 96 MB buffer.

## License

JellyXR is free software: you can redistribute it and/or modify it under the terms of the
GNU Affero General Public License as published by the Free Software Foundation, either
version 3 of the License, or (at your option) any later version. See [LICENSE](LICENSE).

It is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even
the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.

## Up Next and episode navigation

Near the end of an episode an **Up Next** card appears in the player (bottom right) with the
next episode's name and a countdown: **Play now** skips the wait, **Cancel** lets the episode
end and closes the player as before. When the countdown runs out the next episode plays in the
same player window, and the finished one is marked watched on the server. The card appears
30 seconds before the end by default (15/30/45/60 in Settings → Playback), or when the credits
start if your server marks them (Jellyfin media segments). **Countdown** (5–30 s, default 30) sets how long the card counts down before the next episode
starts; it follows the video, so pausing pauses it, and if the episode ends first the next one
starts then. Autoplay can be switched off there.

On an episode's page the top bar has **Previous** (after Home) and **Next** (before the profile
picture). They replace the page in place, so Back still returns to where you came from, and they
hide at the first or last episode.
