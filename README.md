# Lyra

A little free DAW for Linux.

<!-- SCREENSHOT: the whole app with a song open. -->

**Hay there!**

So, I wanted to edit a few lines of dialogue, add the sound of a door opening and put some reverb on it. I couldn't quite get comfortable with the software I tried, so I thought I'd make something of my own.

Things got a little out of hand.

Lyra is now a whole DAW, apparently. It borrows quite a few ideas from other software I like, along with a few oddities of its own. Somewhere along the way I even managed to make some music with it!

<!-- AUDIO / VIDEO: a song made in Lyra. -->

There's still a lot of work to do, but I thought it was about time I let other people play with it.

It's free, it's open source, and if you find something interesting in it, all the better. Make some noise, break things, have fun. :3

Oh, and those original dialogue files? Still waiting.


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

I don't know Rust. I do, however, have a rather long list of opinions about how things should work, and experience in C-style code

I design Lyra, try to make things with it, complain about whatever gets in my way, and figure out how I'd rather have it work. Claude (Anthropic's AI model) does the programming. We go back and forth quite a bit.

A good portion of Lyra's development starts with me trying to use it and going "Wait, why can't I do this?"

If you're curious about the process, our working notes and my ever-growing journal of annoyances, ideas and wishes are in [workshop/](workshop/README.md).

Lyra is part of Rhodune! Lab, my little corner of the world where I make things that occasionally work. :3


## License

Dual-licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
Contributions are accepted under the same terms.
