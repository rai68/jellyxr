# Contributing to JellyXR

Thanks for helping! Bug reports, ideas, docs fixes and code are all welcome. Everyone taking part
is expected to follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## Reporting a bug or asking for a feature

Use the [issue forms](https://github.com/rai68/jellyxr/issues/new/choose). They ask for the
details that matter on a headset (device, SteamOS, Jellyfin and mpv versions). Most of these are
shown in JellyXR under **profile → Debug**.

- Search [existing issues](https://github.com/rai68/jellyxr/issues) first.
- For feature ideas, also check [docs/feature-ideas.md](docs/feature-ideas.md): your idea may
  already be written up there with notes on how to build it.
- Problems with the Jellyfin server itself belong in
  [jellyfin/jellyfin](https://github.com/jellyfin/jellyfin/issues).
- **Security problems** (for example, the access token leaking somewhere): please don't open a
  public issue. See [SECURITY.md](SECURITY.md), and use GitHub's
  [private vulnerability reporting](https://github.com/rai68/jellyxr/security/advisories/new)
  instead.
- **Never paste your access token, password or `~/.config/jellyxr/config.json`.** JellyXR doesn't
  print the token in its logs, but check what you paste anyway, and remove your server's address
  if you'd rather keep it private.

## Making a change

1. Read [DEVELOPMENT.md](DEVELOPMENT.md). It covers building, running a test copy on a hidden
   display, taking screenshots, and the code layout.
2. For anything bigger than a small fix, open an issue first, so we can agree on the approach
   before you spend time on it.
3. Fork, make a branch, and keep each pull request to one change.
4. Fill in the pull request template. Screenshots from `tools/xctl.py shot` are the easiest way to
   show a UI change.

### What a change needs

- `cargo build --release` with **no warnings**, and `cargo test --release` passing.
- **Works without a keyboard.** There's no keyboard in VR, so every action needs an on-screen
  control, and help text must not say "press X".
- **No secrets in logs, URLs or command lines.** The token goes in the `Authorization` header and
  reaches mpv over IPC. Don't store or log the password.
- **Nothing blocking on the GTK thread.** Use `ui.run(…)` for network or disk work.
- **Keep it light.** JellyXR's point is low memory use on the headset. Avoid new dependencies
  unless they clearly pay for themselves, and mention memory impact for anything that loads images
  or buffers video (`tools/memwatch.py`).
- **Match the surrounding style.** Scale sizes with `px()`, add settings with defaults so old
  settings files keep working, and keep user-facing text short and plain.
- Update [README.md](README.md), [docs/USAGE.md](docs/USAGE.md) or
  [DEVELOPMENT.md](DEVELOPMENT.md) if you change what users or developers see.
- If you tested only on a non-Frame device (another ARM64 board, or x86-64 Linux), say so. That's
  useful too.

### AI-assisted contributions

JellyXR itself was largely written with an AI assistant (see the README's AI disclaimer), so
AI-assisted contributions are fine. Please say so in the pull request, and make sure you've run
and tested the change yourself, so the AI's guesses get checked. Credit it in the commit with a
`Co-Authored-By:` line if your tool adds one.

## Licence

JellyXR is licensed under the [GNU AGPL v3 or later](LICENSE). By contributing, you agree that
your contribution is licensed under the same terms.
