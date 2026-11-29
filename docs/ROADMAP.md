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

1. **The library's preview** (`browser.rs`, `app.rs`, engine `Preview`).
   The app never sends `Command::StopPreview`, and `previewing` is never
   cleared, so a preview can't be stopped and its row stays lit forever.
   Stop (button or key) silences it; clicking the playing row again stops
   it; the row lights only while it sounds. Then the hint that flashes
   while a preview plays (`widgets::Hint`: its hover timer restarts if a
   frame skips the hint). Then *a project's own sounds in the browser*
   (its `audio/` folder as a section above the library).
2. **Dialogs that don't freeze Lyra** (`files.rs`, 7 `rfd` calls, all
   blocking on the UI thread). Run them off the UI thread (rfd's async
   dialog or a thread + channel), with Lyra dimmed and showing *busy* while
   one is open. Start in the open project's folder, else the last folder
   used, not `~/Music/Lyra` every time. The Starter Kit's build-time path
   can go along (same file).
3. **The arrangement's honesty** (`app.rs` `pattern_position`, `timeline.rs`,
   `playlist.rs`, `pool.rs`).
   - The pattern playhead bug has two causes: `pattern_position` ignores
     the clip's `offset`, and when the pattern isn't playing the editor
     falls back to the *song* playhead (`local.unwrap_or(playhead)`). Fix:
     add the offset; draw no moving playhead when the pattern isn't sounding.
   - The playhead in the overview bar: a thin vertical line in the
     miniature, so you see where you are. Plus a key that slides the view
     to the playhead.
   - A quiet count of clips hidden behind others.
   - Select many patterns in the pool, delete from the context bar
     (today the pool only has *Clone*).
   - `~` Insert / remove time: slide everything after the playhead.
4. **The Sampler you can actually give a sound to** (Rhodexa, 2026-11-29: the
   essential part is that today you can't tell how to put a sound in it).
   Today the only ways in are hidden: drop a sample on a rack *name*, or
   double-click in the browser; the editor is the generated one, with no
   sample in sight. The host side exists already (`lyra_kit::Host`
   `sample` / `set_sample` / `load_sample`). Build its own editor crate on
   `lyra-kit` (`plugins/sampler/editor`), centred on the sound:
   - the waveform fills the editor; empty, it *is* the drop zone
     ("Drop a sound here"), and dropping from the browser onto it works;
   - the sample's name in the header with Load… (the non-blocking dialog
     from session 2) and ◀ ▶ to step through the sounds in its folder,
     hearing each one;
   - a take from the Recorder can go to a sampler (Send → Sampler);
   - the waveform view borrowed from the audio editor (same look, same
     handles): trim the start, so a late drum hit lands on the beat;
   - end / loop points dragged on the waveform, then the rest
     (loop modes, reverse, envelope, filter, glide, choke) as it earns
     its place. Probably 2 sessions; after session 2, which it needs.
5. **Transport and reaching things**: tap BPM on the BPM LCD, then the
   journal wish *reaching both areas and their editors*, with the toolbar
   idea (F1/F2/F4).

After these, back to the areas below in their order.


### Audio for pictures: Lyra's original job

Editing dialogue and sound effects for an animation, end to end.

- [ ] **The audio-clip editor, standardised**: it was the editor that started
      the UI cleanup and still isn't on the catalog's widgets and layout.
      The Recorder tab with it.
- [ ] **A project's own sounds without the global library**: a song's voice
      lines should be reachable from the browser without first adding them to
      the global library (the first friction from testing dialogue).
- [ ] **Recorder: system audio** (what the computer plays: a video, a call),
      which matters more than the microphone. Then hearing the input live
      through the chosen insert while recording.
- [ ] **Video reference**: a very simple player, in phase with the
      arrangement, in its own area (a viewer, not an editor). Video or an
      image sequence, its sound optional. Only for watching while placing
      sound: no editing, and no exporting video, ever.
- [ ] **Sends**: one reverb for a whole scene, so every line sits in the same room.
- [ ] **The destructive editor** (Rhodexa's idea; the arrangement stays
      non-destructive): select a range, then Silence it (clears the samples) or
      Collapse it (closes the gap); Invert selection; Normalize. Every edit is a
      new version of the file, so undo goes back.
- [ ] More waveform editing: split at the playhead, reverse; clips that follow tempo changes.
- [ ] Drag sound files in from the file manager (needs window drag-and-drop on Wayland).
- Idea, to decide: a ruler in frames or timecode for work against picture.

### Trust: things a newcomer hits first

- [ ] ! Opening or saving freezes the window (session 2) (the file dialog runs on the UI
      thread, so the desktop thinks Lyra hung).
- [ ] An audio page: output device, buffer size, a test tone (today only the
      system default and `LYRA_BUFFER`).
- [ ] Dialogs always open in `~/Music` (session 2).
- [ ] A pattern that isn't on the timeline, or a clip that doesn't start at the
      pattern's tick 0, shows its playhead from the pattern's start (session 3).
- [ ] Delete many patterns at once (session 3).
- [ ] The Starter Kit's path is fixed at build time: a packaged binary would lose it.
- [ ] Library previews can't be stopped, and the hint flashes while one plays (session 1).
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

- [ ] MIDI keyboard input (hardware).
- [ ] Mod wheel, pitch bend and sustain reach the synths (Fluttersine has them unwired).
- [ ] Editors can see the transport (`Host::playing()`, `Host::position()`): Octavia's LOG could print song time.
- [ ] Saving your own presets from a hand-made editor (the generic preset menu is hidden for them).
- [ ] CLAP hosting with plugin windows (third-party synths and effects), then latency compensation.
- [ ] Tempo automation; time signatures other than 4/4.
- [ ] Stem export as fast as one render (today every stem runs every instrument).
- [ ] Docs for writing Lyra/CLAP plugins.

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
chorus, drive) · WAV and stem export, `lyra --render` · Export data (MIDI,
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
