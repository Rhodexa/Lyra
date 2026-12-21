#!/usr/bin/env python3
"""Move audio clips' window start from ticks to seconds (2026-12-21).

Audio clips used to say where they start in their audio with `offset`, in
ticks, so changing the tempo slid the sound under them. They now use `from`,
in seconds. Lyra keeps no upgrade code, so old songs are converted once with
this script, at the tempo they were saved with.

    python3 workshop/scripts/audio-offset-to-seconds.py ~/Music/Lyra/*.lyra

Each changed file is first copied to `<name>.lyra.before-seconds`. Files with
nothing to convert are left alone. Pattern and automation clips keep `offset`.
"""

import json
import shutil
import sys

PPQ = 96  # ticks per quarter note (lyra_model::TICKS_PER_STEP * 4)


def convert(path):
    with open(path) as f:
        doc = json.load(f)
    project = doc["project"]
    seconds_per_tick = 60.0 / (max(project.get("bpm", 120.0), 1.0) * PPQ)
    changed = 0
    for clip in project.get("clips", []):
        if "audio" in clip and clip.get("offset", 0) > 0:
            clip["from"] = clip.pop("offset") * seconds_per_tick
            changed += 1
    if changed:
        shutil.copy2(path, path + ".before-seconds")
        with open(path, "w") as f:
            json.dump(doc, f, indent=2, ensure_ascii=False)
    print(f"{changed:3} audio clips  {path}")


for p in sys.argv[1:]:
    convert(p)
