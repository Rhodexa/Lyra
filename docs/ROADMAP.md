# Roadmap

The one plan. What's next is grouped by **area**, one area per working
session; within an area, top to bottom is the order. Friction and wishes
arrive in [workshop/JOURNAL.md](../workshop/JOURNAL.md) first and land here
when they're planned. Everything built so far is at the end.

(2026-11-28: the hand-offs and intermediate notes that had their own plans,
the UI port's status, UI-NEEDS' "pass two", the piano-roll spec's next
steps, Octavia's integration leftovers, were folded in here.)

---

## The plan

### Next sessions (planned 2026-11-29)

The `!` items from the journal, grouped so each session stays in one space.
Root causes were looked up in the code first; files are named so a session
starts warm.

1. ~~**The library's preview**~~ done 2026-11-29: previews stop (Stop,
   Space, a second click) and the row lights only while one sounds; the
   song's own folder is the browser's first section. The flashing hint
   wasn't reproduced: deferred until Rhodexa sees it again (journal).
2. ~~**Dialogs that don't freeze Lyra**~~ done 2026-11-29: every dialog on
   its own thread, Lyra dimmed and saying so; they start in the song's
   folder (else the last one picked); the Starter Kit is found beside a
   packaged binary.
3. ~~**The arrangement's honesty**~~ done 2026-11-29: the pattern playhead
   (offset, rests when silent), the playhead in the overview bar and `F` to
   find it, "+n" for buried clips, deleting many patterns. Left for later:
   `~` insert / remove time (slide everything after the playhead).
4. ~~**The Sampler you can actually give a sound to**~~ first part done
   2026-11-29: dragged sounds say where they'll land, New sampler on
   right-click, the sampler's window shows its sound (drop one on it) and
   its start is a handle on the waveform. Built Lyra-side (a sound panel in
   the instrument window), not as a plugin editor: the sound belongs to the
   channel and the waveform code is the app's. Next: zoom on the waveform
   (ms-precise trims on long sounds), end and loop points, then the rest
   (loop modes, envelope, filter, glide) as they earn their place.
5. **Transport and reaching things**: tap BPM on the BPM LCD, then the
   journal wish *reaching both areas and their editors*, with the toolbar
   idea (F1/F2/F4).

After these, back to the areas below in their order.


### Audio for pictures: Lyra's original job

Editing dialogue and sound effects for an animation, end to end.

- [x] **The audio-clip editor, standardised** (2026-11-30): one waveform
      canvas (`wave_view`) for every tab, the tape drawn through it; the
      Editor tab is Clip (the destructive Editor becomes a third tab on the
      same view); ▶ ■ (and ●) in the header, the clip's Reverse and the
      tape's Clear / Append / Send beside them; plates that lay themselves
      out (knob groups and fields wrap into columns at small heights instead
      of disappearing); ■ stops a take. The Sampler gets its own pass later:
      it may become a built-in with a dedicated view (Rhodexa).
- [ ] **The Editor tab: destructive tools** (next; Rhodexa's idea; the arrangement stays
      non-destructive): select a range, then Silence it (clears the samples) or
      Collapse it (closes the gap); Invert selection; Normalize. Every edit is a
      new version of the file, so undo goes back.
      It's a third tab on the shared waveform view (`wave_view`); its tools
      go in the area's header as icons or short words.
- [ ] **Recorder: system audio** (what the computer plays: a video, a call),
      which matters more than the microphone. Then hearing the input live
      through the chosen insert while recording.
- [ ] **Video reference**: a very simple player, in phase with the
      arrangement, in its own area (a viewer, not an editor). Video or an
      image sequence, its sound optional. Only for watching while placing
      sound: no editing, and no exporting video, ever.
- [ ] **Sends**: one reverb for a whole scene, so every line sits in the same room.
- [ ] More waveform editing: split at the playhead, reverse; clips that follow tempo changes.
- [ ] Drag sound files in from the file manager (needs window drag-and-drop on Wayland).
- Idea, to decide: a ruler in frames or timecode for work against picture.

### Trust: things a newcomer hits first

- [ ] An audio page: output device, buffer size, a test tone (today only the
      system default and `LYRA_BUFFER`).
- [ ] Configurable chrome colours (the accent mint and gold): idea from 2026-11-29,
      needs `L_MINT`/`L_AMBER` to become runtime theme values. Not soon.

### UI: pass two and the areas

The widgets are ported (spec: `workshop/design/catalog-next.html`). Next,
views built from them:

- [ ] **Gap borders everywhere** (catalog: "Construction: gap borders", settled 2026-11-28): panels are a frame
      in the ground colour holding borderless surfaces one gap apart; nobody draws lines. The tool is
      `lyra_kit::gap`; tabs, panel headers, plate tags and the audio editor use it. Next: the other views that
      still draw their own lines (mixer, rack, dialogs; the area header and track headers are done).
      Rule: every panel is a self-contained viewport; it paints only through its own `ui.painter()` (clipped
      to it). `ctx.layer_painter` is for things that float on purpose (drag ghost, drawers, hints) and the
      window's ground. The grip is the gap (lit only inside it).
- [ ] **Layout tools instead of hand placement.** ~116 hand-placed offsets in `lyra-app` (rect edge ± a number);
      worst: mixer (18, no flex), recorder plate (`y += row`), playlist track headers, app.rs. Move them to
      `flex` / `gap`. (Drawing coordinates inside timelines and widget internals are fine.)
- [ ] Side panels inside editors are resizable: a grip on the gap between the audio editor's plates and its
      waveform (the same grip as the docked panels' seams).
- [ ] The arrangement's track-name column: a grip to resize it by hand (it sizes itself to the longest name
      since 2026-11-28, 110–260 px, names cut with "…").
- [ ] A padding checker (like `LYRA_CRAMPED`): text drawn closer than its padding to its surface's edge
      (the mixer's long names). Needs text to go through one helper that knows its box.
- [ ] Cramped buttons: `LYRA_CRAMPED=1` logs and outlines them. Today only "Wait for sound" (15 px short; the
      recorder's session).
- [ ] Reaching both areas and their editors easily, now that the toolbar only opens panels.
- [ ] Transport: play, stop, record, loop, and how they sit together.
- [ ] The BPM control (tap tempo? time signature?).
- [ ] Master volume with its meter.
- [ ] Oscilloscope / spectrum analyser.
- [ ] The light picker (channels have no colour picking yet).
- [ ] The instrument window's top bar in the plate language; rename "Lyra FM" to Fluttersine (one word in `lyra-dsp`).
- Deferred, not rejected: rounded docked panels (content must stay off the corners);
  the colour chip beside the LED doubling the track's colour.

### Piano roll

Spec: [specs/piano-roll.md](specs/piano-roll.md).

- [ ] Channel curves in the bottom lane (mod wheel, expression, pitch bend), under tabs with VEL.
- [ ] Per-note curves (note expressions, after the channel curves).
- [ ] Drum lanes: a second view, one row per drum channel.
- Smaller ideas: harmony shadow; context-bar actions (legato, chop, glue,
  strum, humanize, flip, fit to key, arpeggiate); a Paint tool; recording from
  the typing keyboard or MIDI with raw timing.

### Engine and plugins

**Performance** (measured with `lyra --profile`, see workshop/NOTES.md):
Dawnbreaker and Muffins underran live on the low-power profile; after two
rounds of optimisation (about 25% less CPU) they no longer do (Rhodexa,
2026-11-30). Paced like a sound card, Dawnbreaker's slowest blocks still take
over half their budget, so the margin is thin.

- [ ] A real-time priority for the audio thread (through rtkit, like other
      Linux audio apps): today it's a normal thread that anything can delay.
- [ ] Find the hot spots inside the plugins with a sampling profiler and make
      them cheaper. Done: the engine's note search and the Reverb (a2930bc),
      then Octavia (37acfdf): about 25% less CPU in all for Dawnbreaker and
      Muffins. Next: Chrysalis's oscillators.
- [x] Octavia allocated on the audio thread (her double stops' planning): no longer (37acfdf); `lyra --profile song --trace-allocs` says where any allocation comes from.
- [ ] Instruments in parallel: channels are independent until the mixer, and
      the engine uses one core of sixteen.
- [ ] Sends (in "Audio for pictures") also save CPU: one reverb instead of one per insert.

- [ ] MIDI keyboard input (hardware).
- [ ] Mod wheel, pitch bend and sustain reach the synths (Fluttersine has them unwired).
- [ ] Editors can see the transport (`Host::playing()`, `Host::position()`): Octavia's LOG could print song time.
- [ ] Saving your own presets from a hand-made editor (the generic preset menu is hidden for them).
- [ ] CLAP hosting with plugin windows (third-party synths and effects), then latency compensation.
- [ ] Tempo automation; time signatures other than 4/4.
- [ ] Stem export as fast as one render (today every stem runs every instrument).
- [ ] Docs for writing Lyra/CLAP plugins.
- [ ] A drawing library plugins can ask the host for (a waveform view, a
      ruler…) in `lyra-kit`, instead of "plugins can't use the views": they
      request the pieces they need (Rhodexa, 2026-11-30; a topic of its own).

### Sound

- [ ] Tune the drum sounds by ear.
- [ ] Chrysalis's vowels in mouth order (U–O–A–E–I), presets remapped.
- [ ] An organ waveform for organ basses.
- Octavia's own sound work lives in her journal: `plugins/octavia/workshop/JOURNAL.md`.

### Sharing

When Lyra is ready to show (no date): screenshots and a song of Rhodexa's in
the README, a first-run song, the manual brought up to date (it stops at
2026-11-18), a `v0.1.0` tag.

### Later

- Pipsqueak, the chip synth (`lyra.pipsqueak`, shelved: Fluttersine and
  Chrysalis cover chip sounds). Spec: [specs/chip-synth.md](specs/chip-synth.md)
- VST3 / LV2, JACK
- Theme packs from hand-made assets

Known limits that aren't planned yet are in [workshop/NOTES.md](../workshop/NOTES.md).

---

## Built so far

### M1: First beat
Workspace, plugin interface, real-time engine with FIFOs · synth drums (kick,
snare, clap, hi-hat, choke groups) · channel rack · transport (play/stop,
tempo, swing, position, beat lights, master meter) · typing keyboard as a
piano, undo/redo · measured audio underruns fixed (512-frame default, live
underrun monitor).

### M2: Patterns and melody
Lyra Synth (poly, unison ×7, sub, SVF filter + envelope, ADSR, presets) ·
held notes tracked by the engine, so notes never hang · piano roll (FL-style
mouse, chord stamp in key, scale highlight, velocity lane, ghosts; step input
and typing like a tracker; glides as a note's own bend, sent as CLAP-style
note expressions) · generated instrument editors · patterns (new / clone /
switch) · arrangement and song mode, on the shared timeline.

### M3: Keep it, mix it
Projects (`.lyra`, readable JSON, backup every 30 s and on quit, reopen the
last one) · mixer (master + 16 inserts, routing, 8 effect slots, meters) ·
built-in effects (EQ, filter, compressor, delay, reverb, pump, limiter,
chorus, drive with a sample-rate crusher, stutter, reverb with pre-delay, cuts, duck and freeze; factory presets for most) · WAV and stem export, `lyra --render` · Export data (MIDI,
song sheet, mix measurements, spectrogram) · Fluttersine (6-operator FM,
tabbed editor, LFOs, mod envelopes, mod slots, stereo) · Chrysalis
(wavetable: two table oscillators, warps, unison ×16, filters, 4 envelopes,
4 drawn LFOs, matrix, macros, its TABLE page).

### M4: Audio
Sampler (WAV + FLAC) · Starter Kit (65 CC0 one-shots) · browser in tabs
(Files with search and your own folders, Instruments, Effects) · audio clips
(shared like patterns, trims, fades with curves, gain, reverse) · audio stored
with the project (relative paths, Collect) · MIDI import and export · loop
regions (Shift+drag a ruler) · the context bar and F3 · the Recorder (scratch
tape, wait for sound with pre-roll, send or append) · the tape and clips
played on their own through a mixer insert · Lyra's icon on the desktop.

### M5: Plugins and automation
Automation clips (shared curves, several links, chase and hold, the
automation editor, Automate on any control) · the plugin kit (`lyra-kit`:
editors in their own crates) · Octavia (bowed strings with a performer: note
ids, look-ahead, her faceplate) · plugins laid out as `plugins/<name>/`.

### The UI port (2026-11-25)
Every widget from the settled catalog: buttons, mode switch, folder tabs,
dropdowns, list rows, text fields, LCDs and number pickers, scrollbars, hints,
dialogs, plates, meters, checkbox, splitter, busy, drop ghost; menus as LCD
drawers. Fluttersine and Chrysalis keep their own look.
