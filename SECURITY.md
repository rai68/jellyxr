# Security policy

## Supported versions

JellyXR is a small project, so only the **latest release** gets security fixes. If you're on an
older version, update first: re-run the installer from the README, or `./install.sh` from a new
checkout.

## Reporting a problem

**Please don't open a public issue for security problems.** Report them privately through GitHub:

**https://github.com/rai68/jellyxr/security/advisories/new**

Only the maintainer can see the report. Please include:

- what the problem is and what an attacker could do with it
- steps to reproduce, or a proof of concept
- the JellyXR version (profile → Debug), your device and OS version
- whether you've told anyone else

**Don't include real access tokens or passwords**, yours or anyone else's. If a token has been
exposed, sign out of JellyXR (which ends that session on the server). You can also remove the
device under your Jellyfin server's Dashboard → Devices.

This is a volunteer, one-person project, so replies are best effort. You'll get an acknowledgement
when the report has been read. Once a fix is released, the advisory is published, with credit to
you if you'd like it.

## What counts

In scope:

- the access token or password leaking: into logs, URLs, process command lines, other users'
  files, the poster cache, or crash output
- `~/.config/jellyxr/config.json` or its folder getting looser permissions than `0600` / `0700`
- the connection to the server being downgraded or not checked (TLS handling in the HTTP client)
- the installer (`scripts/get-jellyxr.sh`) or release packages installing something other than
  the published, checksummed release
- anything a malicious Jellyfin server or media file can make JellyXR do beyond showing and playing
  media (for example, running commands or writing files outside its cache)
- the mpv control socket being reachable by other users

Not in scope (please report these upstream):

- bugs in the Jellyfin server: [jellyfin/jellyfin](https://github.com/jellyfin/jellyfin/security)
- bugs in mpv or its Flatpak: [mpv-player/mpv](https://github.com/mpv-player/mpv)
- bugs in GTK or SteamOS itself

## How JellyXR handles secrets

- It stores only the server URL, user ID and access token, in `~/.config/jellyxr/config.json`
  (mode `0600`, folder `0700`). The password is used once to sign in, and is never stored or
  logged. Quick Connect avoids typing it at all.
- The token is sent in the `Authorization` header, never in a URL.
- mpv starts with no credentials on its command line. The token is handed to it over its private
  IPC socket in `$XDG_RUNTIME_DIR` (only your user can open it).
- Release packages are built by GitHub Actions from the tagged source and published with a SHA-256
  checksum, which the installer checks before installing.
