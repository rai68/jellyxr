## What this changes

<!-- What does this pull request do, and why? Link the issue it fixes: "Fixes #123". -->

## How I tested it

<!-- What you ran and on what. Screenshots from `tools/xctl.py shot` are the easiest way to show UI changes. -->

- Device: <!-- Steam Frame / other ARM64 Linux / x86-64 Linux -->
- Tested:

## Checklist

- [ ] `cargo build --release` gives no warnings, and `cargo test --release` passes
- [ ] Everything works with the pointer alone (no keyboard needed, no "press X" text)
- [ ] No tokens or passwords in logs, URLs or command lines
- [ ] No blocking work on the GTK thread
- [ ] Memory impact checked if this loads images, buffers video or adds a dependency (`tools/memwatch.py`)
- [ ] Docs updated if users or developers will see a difference (README, docs/USAGE.md, DEVELOPMENT.md)
- [ ] Any watch state I changed on my server while testing has been restored (`tools/userdata.py`)

## AI assistance

- [ ] An AI assistant helped write this change, and I have run and tested it myself
