# Lyra journal

Your scratchpad for wishes and friction. Write it however it comes out:
half sentences, typos, "ugh" are all fine. Claude reads this before choosing
what to work on and folds the items into the plan when the time is right.

**Little marks (optional):**
`!` it really hurts · `?` not sure if it's me or Lyra · `~` someday, no rush
no marks would default to not urgent or 'coding teams judges'

---

## Friction
*Things that feel wrong, slow, confusing, ugly, or make you stop playing.*
// - [ ] ? bug or missing?
- [ ] Sampler: next, loop points and zooming in on the start (giving it a sound and trimming the start are done, 2026-11-29)
- [ ] ! Tooltip flashes when the library is playing a preview
  *(2026-11-29: not reproduced with scripted input. Rhodexa saw it at the very bottom of the library, at low opacity, while a preview played; maybe not the tooltip. Deferred until seen again.)*
- [ ] ~ Slide any subsequent or prequent arrangement fordwards or backwards easily for splicing arrangements.
- [ ] ~ Reset native knobs to default positions
  *(2026-12-21, Claude: every knob I found already resets on double-click: Lyra's (rack, toolbar, mixer) and the plugin editors' (Fluttersine, Chrysalis, Octavia). Which knob didn't, or did you mean a different way to reset (e.g. a right-click, or all of a plugin's knobs at once)?)*
- [ ] Bug? Piano roll no longer renders ghost notes
  *(2026-12-21, Claude: they draw for me, from the same pattern (dim bars in other channels' colours; View menu → "Show other channels"). Were you expecting notes from other patterns playing at the same time in the song? Those never showed: a pattern only knows its own notes.)*

## Wishes
*Things you wish Lyra did.*
- [ ] *(from chat, 2026-11-23, later)* Sit down and make reaching both areas (top and bottom) and their editors easy, now that the toolbar only opens panels.
- [ ] Support other combinations besides 4/4
- [ ] Reference metronome (soft beeps?) 
- [ ] ~ Find BPM?
- [ ] Switch for System Audio as recording source

## Questions for Claude

- [ ]

---

## Noticed by Claude
*Only what needs you: a question or something to try. Claude's longer notes (known limits, leftovers) are in [NOTES.md](NOTES.md); finished items in [DONE.md](DONE.md).*

- [ ] Remember sizes / zoom between runs? You'd rather Lyra remembered as little as possible (2026-11-22), so this waits until a size really bothers you. "Copy as code" in F12 and I'll make your numbers the defaults. Re: Eventually
- [ ] Wheel-over-note changes velocity only while *hovering* a note. With a selection but no hover, the wheel still scrolls, otherwise you couldn't scroll while anything is selected. Tell me if you want it the other way. Re: we'll tackle this later
- [x] KDE shows a generic "W" icon for Lyra: **Rhodexa, run `cargo run --release -- --install-desktop` once** and tell me if the taskbar shows the logo. Then the logo can leave the toolbar (your wish above).



