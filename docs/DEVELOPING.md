# Developing Lyra

```bash
cargo run --release          # the app
cargo test --workspace       # everything, Octavia's renderer included
cargo octavia …              # Octavia's command-line renderer (see plugins/octavia)
```

How the code is laid out: [ARCHITECTURE.md](ARCHITECTURE.md) for Lyra itself,
[plugins/README.md](../plugins/README.md) for the built-in plugins.

The code isn't rustfmt-clean: don't run `cargo fmt` on the whole workspace,
format only the files you change (`rustfmt --edition 2021 <file>` picks up
the repo's `rustfmt.toml`).

## Without a window

* `lyra --render song.lyra [out.wav] [--stems dir]`: render a song, no window, no sound card.
* `lyra --export-data song.lyra [folder]`: MIDI, notes, chords and mix measurements.

## Developer switches

Environment variables for testing and screenshots:

`LYRA_BUFFER=512` (audio ring size) · `LYRA_SILENT=1` · `LYRA_PLAY=1` ·
`LYRA_OPEN=piano,mixer,steps,audio,editor,design` · `LYRA_ZOOM=1.3` · `LYRA_SCREENSHOT=out.png` (+ `LYRA_SCREENSHOT_FRAMES=n`) ·
`LYRA_SCRIPT="wait 30; move 71 134; down; move 71 110; up"` (synthetic input for UI tests). See `crates/lyra-app/src/devtools.rs`.
