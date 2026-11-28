# Lyra

A small, free DAW for Linux, made by an artist who just wanted to edit some sound.

<!-- SCREENSHOT: the whole app with a song open (arrangement + piano roll). -->

Howdy! Lyra started with a tiny job: a few lines of dialogue, a
door opening, a bit of reverb. None of the tools I tried felt comfortable
for it, so I started making my own… and it got slightly out of hand. It's a
whole DAW now, with patterns, a piano roll, a mixer and a few instruments of
its own, and I've made real songs in it, music and dialogue cut together.

It borrows ideas from software I like, it's very much a work in progress,
and I'm sharing it in case it's useful to you too. Poke around, make
something, and tell me what breaks.

<!-- AUDIO / VIDEO: a song made in Lyra, and Octavia playing. -->

## What's in it

* **Arrangement** with pattern, audio and automation clips: trim, slide, cut,
  per-clip fades and gain.
* **Piano roll**, **audio clip editor**, **automation editor**, **mixer** and
  **step sequencer**: two editor areas, each showing whichever one you pick.
* **Recorder**: a scratch tape you can record, audition, and then send to
  the arrangement or append to a clip. It can wait for sound to start.
* **MIDI** import and export, **WAV** export (whole song or stems).
* Projects are plain JSON. Audio paths are relative to the project, and
  *Collect* copies everything into the project's folder.
* A **Starter Kit** of 65 CC0 drum and percussion one-shots.

### Instruments and effects

| | |
|---|---|
| **Octavia** | a modelled cello and violin, with a player that picks bowings, fingerings and articulations from the notes ahead |
| **Chrysalis** | wavetable synth |
| **Fluttersine** | six-operator FM synth |
| **Lyra Synth** | subtractive synth (saw/square, supersaw, filter, envelopes) |
| **Sampler** | one sample across the keyboard |
| **Drums** | synthesized kick, snare, clap and hi-hat |
| **Effects** | EQ, filter, compressor, delay, reverb, pump |

All built in. There's no hosting of external plugins yet (CLAP is planned).

## Status

Pre-alpha, version 0.1.0. It works well enough to make real songs with, but:

* **Linux only, by choice.** It's made for Wayland desktops. There are no
  plans for Windows or macOS.
* **No releases yet:** build it from source (below).
* **Project files can break between versions.** The format still changes
  freely, with no upgrade path for old files.
* No external plugins yet, and no audio input monitoring through effects.

## Build and run

You need Rust ([rustup.rs](https://rustup.rs)), a C compiler and the ALSA headers:

| distro | packages |
|---|---|
| Fedora | `sudo dnf install gcc alsa-lib-devel` |
| Debian, Ubuntu | `sudo apt install build-essential libasound2-dev pkg-config` |
| Arch | `sudo pacman -S base-devel alsa-lib` (not tested yet) |

```bash
git clone https://github.com/Rhodexa/Lyra.git
cd Lyra
cargo run --release
```

The first build takes a few minutes. To give Lyra its icon in the taskbar and
the app menu, run once (and again if the binary moves):

```bash
cargo run --release -- --install-desktop
```

## Read more

* [Controls](docs/CONTROLS.md): every key and mouse gesture
* [The illustrated manual](docs/manual/index.html) (open it in a browser; behind the app, last updated 2026-11-18)
* [Architecture](docs/ARCHITECTURE.md) and [Developing](docs/DEVELOPING.md)
* [Plugins](plugins/README.md): how the built-in instruments are organised
* [Roadmap](docs/ROADMAP.md)

## How it's made

I'm an artist, not a Rust programmer. I design Lyra, test it by making
things with it, and decide what it should do; Claude, Anthropic's AI model,
writes the code. Our working notes, including my journal of friction and
wishes that decides what gets built next, are in [workshop/](workshop/README.md).
Lyra is part of Rhodune! Lab, my little studio of art, audio and homemade tools.

## License

Dual-licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
Contributions are accepted under the same terms.
