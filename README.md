# JellyXR

A small, native [Jellyfin](https://jellyfin.org) client for the **Steam Frame** headset (and
other ARM64 Linux desktops). It's written in Rust with plain **GTK 4** widgets, has **no web
engine** (no Chromium, Electron or QtWebEngine), and plays video through **mpv**, drawn right
inside its own window.

- **Light:** about 30–60 MB of memory while browsing (26–44 MB in Low memory mode), against
  several hundred MB for web-based clients.
- **Made for VR:** big, dark, pointer-friendly controls. Everything works without a keyboard,
  including sign-in (Quick Connect).
- **Private by design:** only the server address, user ID and an access token are stored (file
  mode `0600`). The password is never saved or logged, and the token never appears in a URL or on
  a command line.

## Install

On the Frame, open a terminal (Desktop Mode → Konsole) and run:

```sh
curl -fsSL https://raw.githubusercontent.com/rai68/jellyxr/main/scripts/get-jellyxr.sh | sh
```

This downloads the latest [release](https://github.com/rai68/jellyxr/releases), checks its
SHA-256 checksum, and installs into your home folder: `~/.local/bin/jellyxr`, plus a menu entry
and icons. It also installs **mpv** from Flathub for your user if you don't have it yet. Nothing
system-wide is touched, so it survives SteamOS's read-only root filesystem and updates.

<details>
<summary>Prefer to look before you run it, or install by hand?</summary>

```sh
curl -fsSLO https://raw.githubusercontent.com/rai68/jellyxr/main/scripts/get-jellyxr.sh
less get-jellyxr.sh
sh get-jellyxr.sh                # options: --version 0.1.0, --no-mpv, --uninstall
```

Or download `jellyxr-<version>-linux-aarch64.tar.gz` from the releases page, unpack it, and run
`./install.sh` inside. To remove it: `sh get-jellyxr.sh --uninstall` (keeps your sign-in and
settings in `~/.config/jellyxr`).
</details>

To build from source instead, see [DEVELOPMENT.md](DEVELOPMENT.md).

## What it does

- Sign in with a password or **Quick Connect**.
- Home with **Continue Watching** (with a × to remove items, synced to the server), **Next Up**
  and your libraries; series → seasons → episodes; Previous / Next episode in the top bar.
- **Video inside the window** with a flat, see-through control bar that fades away, plus on-the-fly
  **quality** switching (server transcoding), and audio and subtitle menus.
- **Up Next** card with a countdown and autoplay of the next episode.
- **Settings:** interface and player size (25–200 %), custom pointer (style, colour, size),
  default quality, autoplay timing, **Memory use** (Low hides pictures) and an automatic video
  buffer that grows for VPN or internet servers, renderer and mpv options, and a debug panel.

See [docs/USAGE.md](docs/USAGE.md) for the details of each.

## Tested on

| | |
|---|---|
| Device | Valve **Steam Frame**: Qualcomm ARM64 (aarch64), Adreno 750 GPU (Mesa freedreno / Turnip) |
| OS | SteamOS 0.5.12 (build 20261214), read-only root filesystem, glibc 2.43 |
| Display | X11 (`DISPLAY=:0`) inside gamescope |
| Toolkit | GTK 4.20.3 (no libadwaita) |
| Player | mpv 0.42.0 from Flathub (`io.mpv.Mpv`, user install) |
| Server | Jellyfin 12.4.0 on the home network |

Release builds are made on GitHub's Ubuntu 24.04 ARM64 runners (GTK 4.14, glibc 2.39), and they
run on the Frame's newer GTK and glibc. Any ARM64 Linux with GTK ≥ 4.12, X11 and Flatpak should
work, but only the Frame has been tested. On x86-64, build from source.

## How it fits together

```
 ┌──────────────── JellyXR (one GTK 4 process) ────────────────┐
 │  pages, tiles, settings      ──HTTPS/HTTP (ureq, rustls)──▶  Jellyfin server
 │  poster cache (4 threads)    ~/.cache/jellyxr/images         │
 │  X11 child window ◀── mpv draws video here (--wid)           │
 │        ▲  JSON IPC (position, tracks, token in a header)     │
 └────────┼─────────────────────────────────────────────────────┘
          │
   flatpak run io.mpv.Mpv  +  data/jellyxr-bar.lua (the player controls, drawn by mpv)
```

| Part | What it is |
|---|---|
| `src/main.rs` | the window, pages (home, library, series, details), navigation, styling |
| `src/api.rs` | Jellyfin API client: sign-in, items, playback reports, transcoding URLs |
| `src/player.rs` | starts mpv, talks to it over IPC, reports progress, quality switching, Up Next |
| `src/videohost.rs` | the X11 child window mpv draws into |
| `src/settings.rs`, `src/settings_page.rs` | settings file and the profile/settings page |
| `src/images.rs` | background poster downloads and disk cache |
| `src/cursor.rs` | the custom pointers, drawn in code |
| `src/net.rs` | detects home network / VPN / internet for the Auto video buffer |
| `src/config.rs` | sign-in storage (`config.json`, `0600`) |
| `data/jellyxr-bar.lua` | the in-video control bar and menus (an mpv script) |
| `tools/` | test helpers: hidden test display, screenshots, clicks, memory, mpv IPC |
| `scripts/` | release packaging and the one-line installer |

## Contributing

Bug reports and pull requests are welcome. [DEVELOPMENT.md](DEVELOPMENT.md) explains how to
build, test (including taking screenshots of the app on a hidden display) and where things live.
Ideas that are waiting for someone are listed in [docs/feature-ideas.md](docs/feature-ideas.md).

## License

JellyXR is free software: you can redistribute it and/or modify it under the terms of the
GNU Affero General Public License as published by the Free Software Foundation, either
version 3 of the License, or (at your option) any later version. See [LICENSE](LICENSE).

It is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even
the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.

JellyXR is not affiliated with the Jellyfin project or Valve.
