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
- [ ] bug a pattern not on the timeline or not playing yet still shows a staff playing from the start, patterns clippy on the arranger not from their 0 tick show the staff playing from 0 despite playing further ahead in the arranger. might be related. 
- [ ] No way to delete patterns fast and in mass
- [ ] Lyra always opens the arbitrary folder Music.
- [ ] ! Folder dialogue bolcks main Window, making the system believe it stopped working (resposing) when in reality it is awaiting for the file picker
- [ ] *(from chat, 2026-11-28)* Testing dialogue, I had to add my library of dialogue lines to the global library by hand before I could use it. A project's own sounds should be reachable without that.
- [ ] ! Sampler is incomplete. Let's finish a proper sampler
- [ ] ! Tooltip flashes when the library is playing a preview
- [ ] ! Preview playback in library has no way to stop it (Should stop all sounds on Stop key)
- [ ] Warn quietly about overlaping clips on arranger (a quiet number showing how many clips are **HIDDEN** bahind another??)
- [ ] ! Cursor position preview on the viewport bar thumbnail
- [ ] Tap BPM
- [ ] ~ Slide any subsequent or prequent arrangement fordwards or backwards easily for splicing arrangements.

## Wishes
*Things you wish Lyra did.*
- [ ] *(from chat, 2026-11-23, later)* Sit down and make reaching both areas (top and bottom) and their editors easy, now that the toolbar only opens panels.


## Questions for Claude

- [ ]

---

## Noticed by Claude
*Only what needs you: a question or something to try. Claude's longer notes (known limits, leftovers) are in [NOTES.md](NOTES.md); finished items in [DONE.md](DONE.md).*

- [ ] **The Sampler: what does "proper" mean to you?** Today it plays one sample, pitched, with gain/root/tune/attack/release/start and one-shot or hold. My proposal for "finished", tell me what to cut or add:
  a waveform you drag start, end and loop points on · loop off / forward / ping-pong · reverse · an ADSR · a filter with its own envelope · velocity to volume and brightness · glide and pitch bend (note expressions) · mono and choke groups · root key detected from the sound.
  Later, if you want them: several samples across the keyboard (zones), and *chop*: one slice per key (for dialogue?).
- [ ] Remember sizes / zoom between runs? You'd rather Lyra remembered as little as possible (2026-11-22), so this waits until a size really bothers you. "Copy as code" in F12 and I'll make your numbers the defaults.
- [ ] Wheel-over-note changes velocity only while *hovering* a note. With a selection but no hover, the wheel still scrolls, otherwise you couldn't scroll while anything is selected. Tell me if you want it the other way. Re: we'll tackle this later
- [ ] The synths' logos moved with their editors: export Fluttersine's wordmark over `plugins/fluttersine/editor/assets/logo.png` and Chrysalis's emblem over `plugins/chrysalis/editor/assets/emblem.png` (live reload works as before).
- [x] KDE shows a generic "W" icon for Lyra: **Rhodexa, run `cargo run --release -- --install-desktop` once** and tell me if the taskbar shows the logo. Then the logo can leave the toolbar (your wish above).
