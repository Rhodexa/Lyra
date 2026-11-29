# Spec: the piano roll, where it goes next

**Status (2026-11-26):** steps 1 and 2 are built (see below); 3 to 6 are
ideas we've agreed on, not designs yet. Each one gets designed in its own
session, with Rhodexa, before any code.

Where this came from: the roll's mouse handling has been good since M2, but
it got stuck because a note only knows `start, len, key, velocity`, and the
roll gave no help with the music itself. Rhodexa writes by ear and by
intervals, not music theory ("A means nothing to me but the base of a very
clever exponent"), so anything that helps should speak in **semitone
distances and in sound**, never in chord names or scale degrees.

## Built

1. **Small things** (da47139)
   - The velocity lane's seam drags (the splitter grip shows on it).
   - Velocity strokes reach every note they cross; **Shift+drag** draws a
     straight line and the notes under it follow it.
   - **Un-double** (context bar / F3): notes at the same moment that are
     the same note or octaves apart, keep the lowest or the highest. For
     MIDI files that double everything in octaves.
   - Interval tags (a thread and `+5` while dragging) were tried and taken
     out again: "fun, but more noise than tool".
2. **Typing: the roll as a text editor** (an experiment, `piano_roll/typing.rs`;
   keys listed at the top of that file). Enter starts it, Esc ends it.
   Why: Rhodexa is fast with a mouse, but on a laptop the touchpad is "a pain
   for anything music"; and they type code all day (Home/End, Ctrl+arrows,
   Shift-select). So keyboard editing borrows a code editor's grammar.
   How it got here, the same day: a tracker-style step input (5e71292) →
   hold-to-grow (intuitive, but you over/undershoot and wait a long time for
   long notes) → this: a caret, the typed notes stay selected so
   Alt+← → fixes their length right away, and that length carries to the
   next notes (like clicking a note with the mouse), so a chord progression
   is chord, chord, chord. Holding still grows notes, for feel.
   **Verdict (2026-11-26): it works.** "Really fun to use", "definitely
   better than the touchpad", not perfect yet; Rhodexa will live with it and
   collect its little bugs. **Parked as is** (not for lack of interest: to
   try other experiments). Known rough edges: ↑↓ moves notes silently;
   Space plays from the playhead, not the caret.

   **Typing, next round (Rhodexa's ideas, for later):** grow typing into
   *full keyboard editing*, Blender-style.
   - **A 2D cursor**: a caret with a pitch too (a cell, not just a line), moved
     with the arrows through steps and keys. **Shift+arrows grow a box select**
     from it, so you pick notes in context, anywhere, without the mouse.
   - On what's selected: Alt+← → length (as now), ↑↓ / Ctrl+↑↓ pitch, another
     combination for **velocity**.
   - **Deselect all like Blender**: Alt+A, or A twice (A isn't a note key).
   - **F3 as a command palette**: type to filter (un-double, duplicate, quantize,
     toggles like a future harmony shadow), Enter runs it. Everything in the
     context bar reachable by name.
   - Rhodexa: "it's a lot of keyboard mapping, but I really like the
     concept." Design the keymap as a whole before building (the code-editor
     and Blender habits must not collide with the note keys).

## Next

3. **Glides: a note's own bend** (2026-11-27). Hover a note: a dot past its
   right end; **pull it up or down**: the note arrives at that pitch by its
   end ("go to there by the end"); drag that dot sideways and it arrives
   earlier, then holds the new pitch to its end. The **left** dot works the
   same for where the note *starts* (a scoop into it from below or above):
   the note's own key stays the pitch it means (what MIDI export writes),
   and the bend is offsets from it, as CLAP's tuning expression is (a note
   born off its key gets that tuning with its note-on). Curves are quiet
   until hovered. Drawn as the pitch's path,
   with the arrival pitch written at the end; the start dot sets when the glide
   begins, the ring bends it (the automation curve, double-click =
   straight), right-click removes it. Only **Chrysalis** glides so far
   as a **CLAP-style note expression**: the engine draws the curve and sends
   the note's *tuning* (semitones) every block while it moves
   (`Event::NoteExpression`, `Expression::Tuning`); others play the note
   flat. No "glide" concept at the plugin interface (an early version had a
   `Glide` ramp event: a Lyra invention, replaced the same day). Per-note
   curves (5) will be more expressions through the same path. Code:
   `piano_roll/bends.rs`, `NoteBend` in the model, `bridge::bend_of`,
   `SeqBend` in the engine.
   **Why not links (tried first, same day):** linking a note *into the next
   one* made the glide depend on other notes, and with a gap it glided out
   of a note that had already ended. Rhodexa: "a glide is an articulation of
   the *current* note; the note might die or have silence in the middle."
   Joining notes without a new attack (a slur, legato) is a different
   articulation, for later. For Octavia it's *her* call: with look-ahead she
   sees a glide arriving at the next note's pitch and can choose to slur.
4. **Channel curves in the bottom lane**: mod wheel, expression, pitch bend,
   drawn like automation (points + bend rings), under the notes. The lane
   gets tabs (`tab_row`): VEL, then the curves. Octavia needs these the most
   ("one of the most demanding synths for mod wheels"); Fluttersine's mod
   wheel / bend / sustain aren't wired yet either (NOTES.md).
5. **Per-note curves** (Rhodexa's "notes as sub-splines"): a small curve
   inside a note, its time measured from the note's start, so it moves with
   the note. What CLAP calls note expressions. The most expressive option,
   but every synth must support it: after 3 and 4.
6. **Drum lanes**: a second view of the roll (a tab, not a window): one row
   per drum channel of the pattern, the roll's mouse and free lengths.
   Rhodexa writes beats in the roll, and each drum being its own channel
   means switching channels all the time.

## Smaller ideas, not scheduled

- Harmony shadow: tint the rows that blend with what the other channels play
  under the mouse. No names, just "these sound right here".
- Selection actions for the context bar: legato (stretch to the next note),
  chop, glue, strum, humanize, flip, fit to key, arpeggiate.
- A Paint tool tab (drag lays notes along the snap: hi-hats, basslines).
- Record from the typing keyboard or MIDI in real time, raw timing kept,
  quantised on output only.
