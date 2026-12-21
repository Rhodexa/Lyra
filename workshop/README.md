# Workshop

How Lyra gets made. None of this is needed to use or build Lyra; it's here
because the process is part of the project, and it's all open anyway.

I use Lyra, write down whatever gets in the way, and Claude (Anthropic's AI
model) writes the code, session by session, from these notes. They're
written for that back-and-forth, so they say "you" and "me" a lot and
assume you were there last time.

| file | what |
|---|---|
| [JOURNAL.md](JOURNAL.md) | my friction and wishes from real use; planned ones land in the [roadmap](../docs/ROADMAP.md) |
| [DONE.md](DONE.md) | every journal item that got finished, with the commit that did it |
| [NOTES.md](NOTES.md) | known limits and leftovers noticed while building |
| [scripts/](scripts/) | small tools for the code sessions (e.g. `fill-missing-field.py`: add a new field to every hand-built struct literal; `profile.sh`: where the audio thread's time goes, by function and line, with perf; `audio-offset-to-seconds.py`: convert old songs' audio clips to the seconds-based window) |
| [design/](design/README.md) | the UI design drop-box: mockups, the HTML widget catalogs that are the visual spec, notes from the UI port |

For how Lyra itself is put together, read [docs/ARCHITECTURE.md](../docs/ARCHITECTURE.md).
Octavia keeps its own workshop in [plugins/octavia/workshop](../plugins/octavia/workshop).
