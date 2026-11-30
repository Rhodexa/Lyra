# Notes: known limits and leftovers

Moved out of JOURNAL.md (2026-11-25) so the journal stays short. These are
things Claude noticed while building: what a feature leaves out on purpose,
what a song needed and didn't have. Nothing here is urgent. When one starts
to matter, it goes back into JOURNAL.md as friction or a wish.

- [ ] *(Deleting patterns, 2026-11-29)* A pattern's colour comes from its place in the list, so deleting one shifts the colours of every pattern after it (and their clips). Channels and audio clips store their colour; patterns could too. Rhodexa (2026-11-29): later, when clips take their colours automatically and store them as a setting.

- [ ] *(Octavia in Lyra, 2026-11-25)* The generic instrument editor cuts choice labels short: Octavia's Instrument and Patch read "CE…" and "AR…" in their dropdowns (the value under them is whole). Octavia gets her own faceplate soon, but other plugins with longer choices will hit it.

- [ ] *(Octavia in Lyra, 2026-11-25)* Plugins can report latency (`Plugin::latency`), but Lyra doesn't compensate it. Nothing built in needs it today (Octavia gets look-ahead instead); hosted CLAP plugins with latency will.

- [ ] *(from writing "Lyra Ascendant", 2026-11-19)* No automation yet. Risers had to be faked (an 8-second attack plus a 10-second filter-envelope attack on noise, and a supersaw gliding between overlapping notes). Synced LFOs now cover the wobble speeds; automation (M5, after CLAP) is still the real fix for risers and swells.

- [ ] *Chrysalis, first version (2026-11-19): what's left out or rough, on purpose:*
  - One imported WAV per channel: both oscillators can play it, but they can't each have their own. (A second file needs a real plugin-state blob; see ARCHITECTURE "Plugin parameters".)
  - "LFO n rate" in the matrix only moves Retrig and One-shot LFOs. A Free LFO is shared by every voice, so one voice can't speed it up.
  - If both oscillators FM each other, oscillator 2 hears oscillator 1 one block (≤ 32 samples) late.
  - The drive and the Sync / Mirror / Quantize warps alias a little (no oversampling), like the Drive effect. The tables themselves don't.
  - While a note glides, the band-limited copy changes every half octave with no crossfade: in theory a faint step in brightness at the very top.
  - The built-in tables take ~37 MB of memory, shared by every Chrysalis.
  - Macros have numbers, not names (names aren't numbers, so they'd need that same state blob).

- [ ] *(from writing "Dawnbreaker", 2026-11-20: the first song built on automation clips. They did every build-up: shared curves, several links, offsets and "hold after the clip" all behaved.)* What was missing:
  - **Sends.** Nine inserts each carry their own hall reverb because nothing can share one. That costs CPU, and the room isn't one room. (Roadmap M3: "Sends / sidechain".)
  - **Tempo automation.** A heroic ending wants to broaden (a ritardando into the last chord); tempo isn't a control yet.
  - **Chrysalis's vowel knob runs A–E–I–O–U.** Morphing "oo" to "ah" passes through "ee". Ordering it U–O–A–E–I (back of the mouth to front) would make every neighbour a natural glide: oo, oh, ah, eh, ee. Presets would need their vowels remapped (no file compat needed yet).
  - **Stem export is slow.** 14 stems took 174 s against 17 s for the mix, because every stem runs every instrument and only mutes the others. Skipping muted channels, or one pass that taps every channel, would make it about as fast as one render.

- [ ] *Lyra FM, notes from the port (behaviour kept from Fluttersine for now):*
  - Saw/pulse stop being band-limited while modulated, so some aliasing on bright FM patches.
  - An operator that becomes "used" while a note is held (raising a matrix cell) stays silent until the next note.
  - Mod wheel, pitch bend and sustain pedal aren't wired (Lyra's events don't have them yet). Chorus/delay from Fluttersine presets now belong in mixer effects.
  - The Ratio knob is continuous (FM Bell needs 5.19). The editor could snap to common ratios unless Alt is held.

- [ ] *(Gap borders, 2026-11-28; for the editor sessions)* The piano roll and the arrangement are laid out by `timeline::Frame` now (the layout block at the top of their `show`). Paint a cell's content with `ui.painter_at(frame.<cell>)`; nothing draws outside its cell any more. Left over: the arrangement's track headers still draw their own row lines (they could be surfaces one gap apart); at tick 0 the playhead's triangle is half clipped by the time cell (it used to spill onto the keys): the playhead redesign should hang its head inside.

- [ ] *(engine profiling, 2026-11-29)* How to measure: `lyra --profile song.lyra [--block N] [--paced]` (block times against their budget, where the time goes per instrument and mixer track, allocations on the audio thread) and `LYRA_AUDIO_LOG=1 lyra` (live: callback size, underruns, worst load each second). First numbers, 128-frame blocks (2.67 ms), CPU on the low-power profile:
  - Muffins flat out: average 12%, 99.9th 19%, worst 26%. Paced: average 31%, 99.9th 49%, worst 56%. Live (LYRA_AUDIO_LOG): worst load 40–64% each second, 88% right after starting, no underrun in 25 s.
  - Dawnbreaker flat out: average 17%, 99.9th 28%; Octavia Chords 21% and Lead Octavia 16% of all time, Chrysalis Choir 14%, then a reverb on each of 14 inserts (~1.6–2.6% each).
  - Rare single-block spikes to ~100% in a first run didn't repeat: the system, or memory touched for the first time, not a code path.
  - Only Octavia allocates while playing (8 and 6 times over Dawnbreaker).
  - *perf (2026-11-29), Dawnbreaker by function:* Octavia's `BowVoice::process` 21% and `Sound::hop` 11%; Lyra's Reverb 19% (14 copies); the engine itself 9%; Chrysalis's `osc_lookup` 15%; Fluttersine 3.5%. To profile: `CARGO_PROFILE_RELEASE_DEBUG=true cargo build --release -p lyra-app --target-dir target/prof`, then `perf record -F 1999 -- target/prof/release/lyra --profile song.lyra` and `perf report --stdio --no-children --sort symbol` (add `--symbols NAME --sort srcline` for lines).
  - *First fixes (a2930bc):* notes found by binary search instead of scanning the song every block; denormals flushed on the audio thread; the Reverb without a division per step, resting once its tail is over. Best of three renders: Dawnbreaker 20.3 → 17.1 s, Muffins 11.2 → 9.4 s. Output changes stay below −73 dB (a limiter at the master tips slightly differently when a reverb rests; the dropped tail itself is −140 dB).
  - *Octavia (37acfdf):* her overtones summed in eight independent lanes (one long chain before), the body's modes kept in columns and summed in eight running totals, no division in her delay lines, no allocation when planning double stops. Muffins renders bit-identical, Dawnbreaker within −116 dB. Her two instruments: 41% → 31% of Dawnbreaker's time; her slowest block 16.6% → ~5% of a block.
  - *Where it stands (both rounds, low-power profile):* best-of-three renders Dawnbreaker 20.3 → 15.0 s, Muffins 11.2 → 8.4 s. Paced like the sound card (`--paced`): Muffins average 31% → 22%, 99.9th 49% → 41%; Dawnbreaker average 35% → 31%, 99.9th 59% → 52%, worst 71%.

