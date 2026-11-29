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
- [ ] Tap BPM
- [ ] ~ Slide any subsequent or prequent arrangement fordwards or backwards easily for splicing arrangements.
- [ ] ~ Reset native knobs to default positions
- [ ] Bug? Piano roll no longer renders ghost notes

## Wishes
*Things you wish Lyra did.*
- [ ] *(from chat, 2026-11-23, later)* Sit down and make reaching both areas (top and bottom) and their editors easy, now that the toolbar only opens panels.
- [ ] Mouse pointer vertical bar could be much dimmer/transparent
- [ ] Alternate darkness (very subtle) each measure
- [ ] Support other combinations besides 4/4
- [ ] Reference metronome (soft beeps?) 

## Questions for Claude

- [ ]

---

## Noticed by Claude
*Only what needs you: a question or something to try. Claude's longer notes (known limits, leftovers) are in [NOTES.md](NOTES.md); finished items in [DONE.md](DONE.md).*

- [ ] Remember sizes / zoom between runs? You'd rather Lyra remembered as little as possible (2026-11-22), so this waits until a size really bothers you. "Copy as code" in F12 and I'll make your numbers the defaults. Re: Eventually
- [ ] Wheel-over-note changes velocity only while *hovering* a note. With a selection but no hover, the wheel still scrolls, otherwise you couldn't scroll while anything is selected. Tell me if you want it the other way. Re: we'll tackle this later
- [x] KDE shows a generic "W" icon for Lyra: **Rhodexa, run `cargo run --release -- --install-desktop` once** and tell me if the taskbar shows the logo. Then the logo can leave the toolbar (your wish above).


SCRATCH MESSAGE:
Oh, now i get it!

Well.. i was just trying to save code. They are for different purposes anyway, so they do have different requirements. It's just a bit silly to have so many different waveform painting widgets.

Well... the sampler is turning into a very nice proper instrument. It might end up needing ADSR, and smarter ways to keymap the pitch besides just playing faster or slower. Maybe having an automatic tuning tool, like selecting a point and letting the software determine the possible frequency offset from the keyboard, or centering/normalizing the frequencies across the entire sample, addind different starting points or bookmarks a simple knob or controller could access directly in quantized form so you can collect fun pieces to sample, like those memes sampling videos of dogs lmao. Scope creep? ABSOLUTELY
That means it can absolutely get its own waveform view.

The kit can be expanded in case different built-in synths start sharing bootstrap machinery. And that important to note too. That we are allowed to modify/expand the kit.