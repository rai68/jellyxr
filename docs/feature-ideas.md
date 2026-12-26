# Feature ideas for JellyXR

Collected on 2026-12-26 from Jellyfin's GitHub issue trackers (open issues sorted by 👍) and the
official feature-vote board, then checked against what JellyXR already does. Nothing here is
implemented yet. Vote and 👍 counts are a snapshot from that day.

Effort is a rough guess: **S** = an evening, **M** = a few sessions, **L** = a project of its own.

Already covered by JellyXR, so not listed below: removing items from Continue Watching
(1754 votes, [Fider][fider]), Up Next / autoplay, Quick Connect sign-in, quality/bitrate switching,
playback stats, and keeping the access token out of URLs (compare core issue
[jellyfin#10808](https://github.com/jellyfin/jellyfin/issues/10808), "Copy Stream URL" leaking the key).

---

## Most worthwhile

### 1. Skip Intro / Skip Credits button — S
A "Skip intro" pill in the player while an intro segment plays, and the same for recaps and
credits.
- **Evidence:** One of the most asked-for features across Jellyfin clients. Jellyfin 10.10 added the
  Media Segments API so native clients can support it; a Jellyfin moderator notes that native clients
  have to add support themselves ([forum][introfaq]).
- **For JellyXR:** `api.credits_start()` already reads `/MediaSegments/{id}`; ask for `Intro`,
  `Recap` and `Preview` as well and show a button from the Lua overlay.
- **Catch:** a server only returns segments if a segment-provider plugin (for example Intro
  Skipper) is installed; the server JellyXR was tested against has none yet.

### 2. Remember audio and subtitle choices across episodes — S/M
If you pick Japanese audio + English subtitles in episode 1, episode 2 should start the same way,
and the user's language preferences from Jellyfin should be honoured.
- **Evidence:** jellyfin-desktop [#749](https://github.com/jellyfin/jellyfin-desktop/issues/749)
  (31 👍, default audio/subtitle language per series); Android TV
  [#5509](https://github.com/jellyfin/jellyfin-androidtv/issues/5509) (subtitles not carried to the
  next episode); jellyfin-web [#5168](https://github.com/jellyfin/jellyfin-web/issues/5168).
- **For JellyXR:** when Up Next loads the next episode, `player.rs` resets the audio to the first
  track and drops the subtitle choice. The user's `RememberAudioSelections` /
  `RememberSubtitleSelections` flags and `AudioLanguagePreference` /
  `SubtitleLanguagePreference` / `SubtitleMode` in `/Users/Me` are there to read. Match the next
  episode's tracks by language and title, not by index.

### 3. Trickplay thumbnails when scrubbing — M
A small preview picture above the seek bar while you drag or hover it.
- **Evidence:** Trickplay became part of the Jellyfin server in 10.9 and replaced the old Jellyscrub
  plugin ([forum][trickplay]).
- **For JellyXR:** servers 10.9+ generate trickplay images (the test server has them). Item field
  `Trickplay` describes the tile sheets; images are at `/Videos/{id}/Trickplay/{width}/{n}.jpg`.
  The hard part is showing them in mpv: the Lua overlay can only draw ASS, so this needs
  `overlay-add` with a raw BGRA file, or drawing the thumbnail from the GTK side.
- **Memory:** the tile sheets are small JPEGs, but skip this in Low memory mode.

### 4. Favourites / watchlist — S
A ♥ button on details pages and a "Favourites" row on Home.
- **Evidence:** "Watchlist (like Netflix)" has 1311 votes on [Fider][fider] (planned).
- **For JellyXR:** Jellyfin favourites already exist on the server.
  `POST/DELETE /UserFavoriteItems/{id}` toggles one; `/Items?isFavorite=true&recursive=true` lists
  them.

### 5. Pre-buffer the next episode during Up Next — M
Start fetching the next episode while the Up Next countdown runs, so it begins instantly.
- **Evidence:** "When 'Play next episode automatically' is selected, begin buffering the next
  episode", 224 votes on [Fider][fider].
- **For JellyXR:** append the next URL to mpv's playlist with `--prefetch-playlist=yes`, or warm
  up the transcode early when transcoding. Weigh it against the memory budget: skip it in Low mode.

### 6. Search, and browsing by genre — M
- **Evidence:** "Search by Tag/Genre", 262 votes on [Fider][fider].
- **For JellyXR:** there is no search at all yet. In VR there is no keyboard, so this needs an
  on-screen keyboard (a grid of big letter buttons), or a genre/letter picker that needs no typing.
  API: `/Items?searchTerm=…&recursive=true`, `/Genres?parentId=…`.

### 7. Load big libraries in pages — M
- **Evidence:** "Remove pagination/use lazy loading for library view", 1191 votes on [Fider][fider].
- **For JellyXR:** `api.children()` fetches a whole library in one request (165 movies was the
  memory peak at ~62 MB). Fetch 50 at a time with `startIndex`/`limit` as the grid scrolls. This
  helps memory and opening speed on large libraries.

---

## Player improvements

### 8. Subtitle timing and size buttons — S
"Subtitles −0.5 s / +0.5 s" and "Smaller / Bigger" in the subtitle menu.
- **Evidence:** the most-voted issue in the server repo is out-of-sync subtitles,
  [jellyfin#2547](https://github.com/jellyfin/jellyfin/issues/2547) (106 👍); also jellyfin-web
  [#4346](https://github.com/jellyfin/jellyfin-web/issues/4346) (36 👍),
  [#558](https://github.com/jellyfin/jellyfin-web/issues/558) (inconsistent size) and
  [#1425](https://github.com/jellyfin/jellyfin-web/issues/1425) (background box).
- **For JellyXR:** mpv `sub-delay`, `sub-scale` and `sub-back-color`. These are quick wins because
  there is no keyboard for mpv's own `z`/`x` keys.

### 9. Dual subtitles — S/M
Two subtitle tracks at once (for example, for language learning).
- **Evidence:** jellyfin-desktop [#482](https://github.com/jellyfin/jellyfin-desktop/issues/482),
  the top-voted open issue there (47 👍).
- **For JellyXR:** mpv `secondary-sid`; add a "Second subtitle" section to the subtitle menu.

### 10. Find subtitles online from the player — M
- **For JellyXR:** with the server's **Open Subtitles** plugin installed, a "Search online…" entry in the
  subtitle menu could call `/Items/{id}/RemoteSearch/Subtitles/{lang}` and then download the chosen
  one. It works only for accounts allowed to manage subtitles.

### 11. Playback speed — S
0.75× / 1× / 1.25× / 1.5× / 2× in the gear menu (mpv `speed`). This is common in other clients:
jellyfin-web [#3314](https://github.com/jellyfin/jellyfin-web/issues/3314) is a bug report about it.

### 12. Seek with the thumbstick or scroll wheel — S
- **Evidence:** jellyfin-desktop [#742](https://github.com/jellyfin/jellyfin-desktop/issues/742).
- **For JellyXR:** scrolling over the video or seek bar could seek ±10 s. On the Frame, the
  controller thumbsticks probably arrive as scroll events through Steam Input (needs checking).

### 13. Controller support — ?
- **Evidence:** jellyfin-desktop [#325](https://github.com/jellyfin/jellyfin-desktop/issues/325)
  and [#950](https://github.com/jellyfin/jellyfin-desktop/issues/950).
- **For JellyXR:** check what Steam Input sends from the Frame controllers (mouse, keys or gamepad).
  If it sends keys, map A = select/play, B = Back, and the D-pad to move focus between tiles (GTK
  focus already moves with the arrow keys).

---

## App and account

### 14. Watch history page — S
A "Recently watched" list.
- **Evidence:** "Watched History", 838 votes on [Fider][fider] (planned).
- **API:** `/Items?isPlayed=true&sortBy=DatePlayed&sortOrder=Descending&recursive=true`.

### 15. Switch profile without signing out — S/M
- **Evidence:** jellyfin-desktop [#1093](https://github.com/jellyfin/jellyfin-desktop/issues/1093).
- **For JellyXR:** keep several (server, user ID, token) entries in `config.json` (still 0600, still
  no passwords) and add a profile picker to the settings page.

### 16. Friendlier "server unreachable" screen — S
A clear "Can't reach your server" page with **Retry** and **Sign in to another server** buttons, for
example when the VPN is off.
- **Evidence:** jellyfin-mpv-shim [#410](https://github.com/jellyfin/jellyfin-mpv-shim/issues/410)
  (24 👍, "Reconnect to server"); jellyfin-desktop
  [#747](https://github.com/jellyfin/jellyfin-desktop/issues/747) (stuck if the previous server is
  down).
- **For JellyXR:** not tested yet. It's worth trying with the server off to see what currently
  happens.

### 17. Check: "Recently added" should play the *next* episode — check only
- jellyfin-web [#8496](https://github.com/jellyfin/jellyfin-web/issues/8496) (10 👍): playing a show
  from Recently Added starts the newest episode instead of the next unwatched one. Make sure JellyXR's
  series-level Play uses Next Up.

---

## Bigger projects (lower priority)

| Idea | Evidence | Notes |
|---|---|---|
| Offline downloads | 1834 + 825 votes on [Fider][fider]; desktop [#617](https://github.com/jellyfin/jellyfin-desktop/issues/617) | For travel. Needs storage management on the headset, plus syncing watched state back. **L** |
| HDR playback | desktop [#523](https://github.com/jellyfin/jellyfin-desktop/issues/523) (33 👍) | Depends on what gamescope and the Frame's panels can do; tone-mapping to SDR may be the realistic version. **L** |
| Screenshots | desktop [#532](https://github.com/jellyfin/jellyfin-desktop/issues/532) (21 👍) | mpv `screenshot`, saved to `~/Pictures`. **S**, low value. |
| Picture-in-picture | desktop [#576](https://github.com/jellyfin/jellyfin-desktop/issues/576) (14 👍) | In VR this means a small floating window; gamescope may not allow it. |
| Personal ratings | 464 votes on [Fider][fider] | Needs server support first (planned upstream). |
| SyncPlay (watch together) | 271 votes on [Fider][fider] for invite links | Jellyfin has a SyncPlay API; a sizeable protocol to implement. **L** |

[fider]: https://features.jellyfin.org/?view=most-wanted
[introfaq]: https://forum.jellyfin.org/t-key-event-listener-to-return-intro-outro-skip-functionality?pid=43879
[trickplay]: https://forum.jellyfin.org/t-features-not-working?pid=2534
