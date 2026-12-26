# Using JellyXR

Everything works with the headset's pointer alone: there is no keyboard in VR, so every action has
an on-screen button.

## Signing in

Enter your server address, then either sign in with your username and password or use
**Quick Connect**: JellyXR shows a short code, and you approve it in another Jellyfin app (for
example on your phone: Settings → Quick Connect), so you don't have to type a password.

Only the server address, your user ID and an access token are kept, in
`~/.config/jellyxr/config.json` (readable only by you). The password is never stored.

## Home and browsing

- **Continue Watching**, **Next Up** and your **libraries**. Tap a tile to open it.
- To drop something from Continue Watching, point at its tile and tap the **×** in its top-left
  corner, or use **Remove from Continue Watching** on its page. This clears the saved position on
  the server, so it disappears in every Jellyfin app.
- Series → seasons → episodes. An episode's page has **Play / Resume**, **Play from start**,
  **Mark watched** and **Go to series**. Its top bar has **Previous** (after Home) and **Next**
  (before your profile picture). These swap the page in place, so **Back** still returns to where
  you came from.
- Back: the **‹ Back** button (or Escape, Alt+Left, BackSpace, or the mouse back button).

## The player

Video plays inside the JellyXR window. The controls fade out when the pointer rests for 3 seconds
or leaves the window, leaving only the picture.

- Bottom: seek bar (with the buffered range), **↺10**, play/pause, **30↻**, and on the right the
  ⚙ quality menu, subtitles and audio.
- **⚙ Quality** switches on the fly between Original and 20 / 10 / 6 / 4 / 2 / 1 Mbps (the server
  transcodes). While transcoding, the audio list shows the file's own tracks and text subtitles are
  added from the server.
- Top: **‹ Back** and the title.
- Watch progress is reported to Jellyfin (start, every 10 s, pause, stop), and an episode watched
  to the end is marked played.

### Up Next

Near the end of an episode an **Up Next** card appears (bottom right) with the next episode and a
countdown: **Play now** skips the wait, and **Cancel** lets this episode end and closes the
player. When the countdown runs out, the next episode plays in the same window.

- **Show Up Next** (15/30/45/60 s, default 30): how long before the end the card appears, or when
  the credits start if your server marks them (Jellyfin media segments).
- **Countdown** (5–30 s, default 30): once the card is up, how long until the next episode starts.
  It follows the video, so pausing pauses it. If the episode ends first, the next one starts then.
- **Autoplay next episode** switches it all off.

## Profile and settings

Tap your avatar (top right).

| Section | Settings |
|---|---|
| **Interface** | interface size and player-controls size (25–200 %) |
| **Pointer** | dot, ring, arrow or the system pointer; 8 colours; small / medium / large |
| **Playback** | default quality; autoplay, Show Up Next, Countdown; play inside JellyXR; hardware decoding |
| **Advanced** | GTK renderer (software / OpenGL / Vulkan, with a restart button); mpv video output; video buffer; memory use; extra mpv options; poster cache; reset all |
| **Debug** | mpv playback statistics overlay; versions, live memory use, file paths |

**Sign out** is at the bottom. Settings are kept in `~/.config/jellyxr/settings.json` (no
secrets).

### Memory use and video buffer

**Video buffer: Auto** (the default) picks the read-ahead size each time a video starts, from how
the server is reached and the **Memory use** setting:

| | Low | Balanced | High |
|---|---|---|---|
| Home network (private address, direct route) | 32 MB | 48 MB | 96 MB |
| VPN (tunnel interface, Tailscale) or internet | 64 MB | 96 MB | 192 MB |

mpv also keeps a third of that behind the playback position for quick rewinds. A fixed size (Small
32 / Normal 48 / Large 96 / Huge 192 MB) ignores both.

**Low** memory also **hides all pictures** (posters, episode images and backdrops): tiles show the
series, a bigger episode title and the episode number instead. It also uses 4 decoder threads. This
measured ~26 MB on Home and ~44 MB in a scrolled 165-movie library, against ~31 / ~62 MB on
Balanced.
