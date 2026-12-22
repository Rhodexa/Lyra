//! "Bit Bounce": a short chip / glitch hop tune that walks through the chip
//! and glitch hop presets of 2026-12-22. 110 BPM, A minor, Am – F – C – G,
//! about a minute. Every sound is a factory preset (instrument and effect)
//! with at most its level changed, so what you hear is what the menus give.
//!
//! * Intro: chip arps written as 16th notes, a toy piano.
//! * Build: gated chords, a chip snare roll, the power-up.
//! * Drop A: funk wah bass, the boing lead, plinks, octaves; tape stops on the bass.
//! * Drop B: the triplet talker, the scoop saw, steel drum, screech, lasers,
//!   the dive bomb; the lead rolls up at every 4th bar.
//! * Outro: the sung last note over an OPL choir, the downlifter.
//!
//! To hear it:
//!
//!     cargo run --release -p lyra-app --example bitbounce -- <out dir>
//!     cargo run --release -p lyra-app -- --render "<out dir>/Bit Bounce.lyra"

mod songkit;
use lyra_model::{ChannelId, Clip, EffectSlot, Note, Project, Scale};
use songkit::*;

const BPM: f64 = 110.0;
/// A minor has no sharps or flats.
const A_MINOR: &[(char, i32)] = &[];

/// A preset's parameters, by plugin id and preset name.
fn preset(id: &str, name: &str) -> Vec<f32> {
    lyra_catalog::presets_for(id)
        .into_iter()
        .find(|p| p.name == name)
        .unwrap_or_else(|| panic!("{id} has no preset {name}"))
        .params()
}

/// An effect from its preset.
fn fxp(id: &str, name: &str) -> EffectSlot {
    EffectSlot::new(id, preset(id, name))
}

fn n(start: u32, len: u32, key: i32, velocity: f32) -> Note {
    Note { start, len, key: key.clamp(0, 127) as u8, velocity: velocity.clamp(0.05, 1.0), bend: None }
}

/// Am – F – C – G: (bass root, triad from the root, major?).
const PROG: [(i32, [i32; 3], bool); 4] =
    [(45, [0, 3, 7], false), (41, [0, 4, 7], true), (48, [0, 4, 7], true), (43, [0, 4, 7], true)];

/// The boing lead's tune, 8 bars of 16ths (bars 4 and 8 leave room at the end).
const TUNE_A: [&str; 8] = [
    "e-.e-.a-g-e-.de-",
    "f-.f-.a-c'-a-.gf-",
    "e-.e-.g-c'-e'-.d'c'-",
    "d'---b---g---....",
    "e-.e-.a-g-e-.de-",
    "f-.f-.a-c'-f'-.e'c'-",
    "e'-.d'-.c'-g-c'-.d'e'-",
    "d'---c'-b-----....",
];

/// The scoop saw's tune: longer notes, gliding (played an octave down).
const TUNE_B: [&str; 8] = [
    "a'---g'-e'---c'-d'-e'-",
    "f'---e'-c'---a-c'---",
    "e'---d'-c'---g-c'-d'-",
    "d'-------b---g---",
    "a'---g'-e'---c'-d'-e'-",
    "f'---g'-a'---g'-f'---",
    "g'---e'-c'---d'-e'---",
    "d'-----------....",
];

fn tune(bars: &[&str], at: u32, shift: i32, vel: f32) -> Vec<Note> {
    parse(&bars.concat(), A_MINOR)
        .into_iter()
        .map(|t| n(at * BAR + t.step * STEP, t.len * STEP - 3, t.key + shift, vel))
        .collect()
}

/// The chord of `bar`, voiced as close to `center` as it goes.
fn chord(bar: u32, center: i32) -> Vec<i32> {
    let (root, tri, _) = PROG[bar as usize % 4];
    tri.iter()
        .map(|i| {
            let pc = (root + i).rem_euclid(12);
            center - 6 + (pc - (center - 6)).rem_euclid(12)
        })
        .collect()
}

/// Chords on `steps` of each bar, `len` steps long.
fn stabs(bars: u32, steps: &[u32], len: u32, center: i32, vel: f32) -> Vec<Note> {
    let mut v = Vec::new();
    for b in 0..bars {
        for &s in steps {
            v.extend(chord(b, center).into_iter().map(|k| n(b * BAR + s * STEP, len * STEP - 3, k, vel)));
        }
    }
    v
}

/// The chip arps, played as notes: the chord's tones up and over the top
/// on every 16th, the way a tracker would write them.
fn arps(bars: u32, center: i32) -> Vec<Note> {
    let mut v = Vec::new();
    for b in 0..bars {
        let mut c = chord(b, center);
        c.sort();
        let run = [c[0], c[1], c[2], c[0] + 12];
        for s in 0..16 {
            v.push(n(b * BAR + s * STEP, STEP - 3, run[s as usize % 4], if s % 4 == 0 { 0.85 } else { 0.65 }));
        }
    }
    v
}

/// Roots and octaves on every 16th, under the chords.
fn octaves(bars: u32, center: i32) -> Vec<Note> {
    let mut v = Vec::new();
    for b in 0..bars {
        let root = chord(b, center)[0];
        for s in 0..16 {
            v.push(n(b * BAR + s * STEP, STEP - 3, root + 12 * (s as i32 % 2), 0.6));
        }
    }
    v
}

/// Funk bass, glitch hop style: root, an octave pop, a slide back.
fn funk_bass(bars: u32) -> Vec<Note> {
    // (step, length, up, velocity)
    const RIFF: [(u32, u32, i32, f32); 6] =
        [(0, 3, 0, 1.0), (3, 1, 12, 0.6), (6, 2, 0, 0.8), (8, 3, 0, 1.0), (11, 2, 12, 0.7), (14, 2, 10, 0.6)];
    let mut v = Vec::new();
    for b in 0..bars {
        let root = PROG[b as usize % 4].0;
        for &(s, len, up, vel) in &RIFF {
            v.push(n(b * BAR + s * STEP, len * STEP - 3, root + up, vel));
        }
    }
    v
}

/// The triplet talker: half bars held, the octave on the last 8th.
fn talker(bars: u32) -> Vec<Note> {
    let mut v = Vec::new();
    for b in 0..bars {
        let root = PROG[b as usize % 4].0;
        v.push(n(b * BAR, 6 * STEP - 3, root, 0.9));
        v.push(n(b * BAR + 6 * STEP, 2 * STEP - 3, root + 12, 0.8));
        v.push(n(b * BAR + 8 * STEP, 6 * STEP - 3, root, 0.9));
        v.push(n(b * BAR + 14 * STEP, 2 * STEP - 3, root + 12, 0.8));
    }
    v
}

/// Chord tones on the off-8ths, climbing and falling: plinks or steel drum.
fn sparkle(bars: u32, center: i32, vel: f32) -> Vec<Note> {
    let mut v = Vec::new();
    for b in 0..bars {
        let c = chord(b, center);
        let order = [c[0], c[1], c[2], c[0] + 12, c[2], c[1], c[0] + 12, c[2]];
        for (k, s) in (1..16).step_by(2).enumerate() {
            v.push(n(b * BAR + s * STEP, STEP - 3, order[k], vel * if k % 2 == 0 { 1.0 } else { 0.75 }));
        }
    }
    v
}

fn hits(bar: u32, steps: &[(u32, f32)]) -> Vec<Note> {
    steps.iter().map(|&(s, vel)| n(bar * BAR + s * STEP, STEP, 60, vel)).collect()
}

struct Kit {
    kick: ChannelId,
    snare: ChannelId,
    clap: ChannelId,
    hat: ChannelId,
    open: ChannelId,
}

/// Half-time glitch hop: kick on 1 and the "and" of 2, snare on 3, ghost
/// notes, 16th hats with an open one before each snare.
fn groove(k: &Kit, bars: u32) -> Vec<(ChannelId, Vec<Note>)> {
    let (mut kick, mut snare, mut clap, mut hat, mut open) = (vec![], vec![], vec![], vec![], vec![]);
    for b in 0..bars {
        let alt = b % 2 == 1;
        kick.extend(hits(b, if alt { &[(0, 1.0), (3, 0.7), (10, 0.9)] } else { &[(0, 1.0), (6, 0.8), (10, 0.9)] }));
        snare.extend(hits(b, &[(8, 1.0), (13, 0.25)]));
        clap.extend(hits(b, &[(8, 0.7)]));
        for s in 0..16 {
            if s % 8 != 7 {
                hat.extend(hits(
                    b,
                    &[(
                        s,
                        if s % 4 == 0 {
                            0.7
                        } else if s % 2 == 0 {
                            0.5
                        } else {
                            0.3
                        },
                    )],
                ));
            }
        }
        open.extend(hits(b, &[(7, 0.5), (15, 0.4)]));
    }
    vec![(k.kick, kick), (k.snare, snare), (k.clap, clap), (k.hat, hat), (k.open, open)]
}

fn build() -> Project {
    let mut p = Project::default();
    p.bpm = BPM;
    p.swing = 0.25;
    p.key_root = 9; // A
    p.scale = Scale::Minor;
    p.master_volume = 1.0;

    const CH: &str = "lyra.chrysalis";
    const FM: &str = "lyra.fluttersine";
    let mut add = |name: &str, id: &str, preset_name: &str, volume: f32| {
        let c = p.add_channel(name, id, preset(id, preset_name));
        let i = p.channels.iter().position(|x| x.id == c).unwrap();
        p.channels[i].volume = volume;
        c
    };
    let kick = add("Kick", "lyra.kick", "Glitch hop thump", 0.9);
    let snare = add("Snare", "lyra.snare", "Big glitch hop snare", 0.85);
    let clap = add("Clap", "lyra.clap", "Tight", 0.6);
    let hat = add("Hat", "lyra.hihat", "Tick", 0.55);
    let open = add("Open hat", "lyra.hihat", "Open sizzle", 0.4);
    let chip_snare = add("Chip snare", FM, "Chip Snare", 1.4);
    let chip_hat = add("Chip hat", "lyra.hihat", "Chip noise hat", 0.45);
    let arp = add("Chip arp", "lyra.synth", "Chip Square Pluck", 0.75);
    let toy = add("Toy piano", FM, "Toy Piano", 0.6);
    let gated = add("Gated chords", CH, "Pad · Gated chords", 0.6);
    let power = add("Power-up", CH, "Chip · Power-up", 0.6);
    let coin = add("Coin", CH, "Chip · Coin", 0.7);
    let funk = add("Funk bass", CH, "Bass · Funk wah", 0.57);
    let boing = add("Boing", CH, "Lead · Boing", 0.75);
    let plink = add("Plink", CH, "Pluck · Plink", 0.9);
    let octave = add("Octaves", "lyra.synth", "Chip Square Pluck", 0.3);
    let talk = add("Talker", FM, "Triplet Talker", 1.25);
    let scoop = add("Scoop saw", CH, "Lead · Scoop saw", 0.7);
    let steel = add("Steel drum", FM, "Steel Drum", 0.8);
    let screech = add("Screech", CH, "Lead · Screech", 0.9);
    let laser = add("Laser", FM, "Laser Zap", 1.6);
    let pew = add("Pew", CH, "Chip · Pew", 0.9);
    let dive = add("Dive", CH, "Bass · Dive bomb", 0.8);
    let sing = add("Sing", CH, "Lead · Sing", 0.7);
    let choir = add("Choir", FM, "OPL Choir", 0.5);
    let down = add("Downlifter", CH, "FX · Downlifter", 0.5);

    // Mixer: 16 inserts for 27 channels, so related sounds share one; every
    // effect comes from its preset.
    let inserts: [(&str, &[ChannelId], Vec<EffectSlot>); 16] = [
        (
            "Drums",
            &[kick, snare, clap, hat, open],
            vec![fxp("lyra.compressor", "Punchy drums"), fxp("lyra.stutter", "Triplet stammer")],
        ),
        ("Chip drums", &[chip_snare, chip_hat], vec![]),
        ("Arps", &[arp], vec![fxp("lyra.drive", "Chip crunch: 8 bit, 16 kHz"), fxp("lyra.delay", "Chip echo 1/8")]),
        ("Toy piano", &[toy], vec![fxp("lyra.chorus", "Tape wobble"), fxp("lyra.reverb", "Small room")]),
        ("Gated", &[gated], vec![fxp("lyra.reverb", "Big hall")]),
        ("Chip FX", &[power, coin, pew], vec![fxp("lyra.delay", "Chip echo 1/8")]),
        (
            "Funk bass",
            &[funk],
            vec![
                fxp("lyra.eq", "Bass: cut the mud"),
                fxp("lyra.drive", "Bass grit"),
                fxp("lyra.stutter", "Tape stop (4 bars)"),
            ],
        ),
        ("Boing", &[boing], vec![fxp("lyra.delay", "Dotted 8th ping-pong"), fxp("lyra.reverb", "Small room")]),
        (
            "Sparkle",
            &[plink, steel],
            vec![fxp("lyra.delay", "Dotted 8th ping-pong"), fxp("lyra.reverb", "Bright plate")],
        ),
        ("Octaves", &[octave], vec![fxp("lyra.pump", "Glitch hop breath")]),
        ("Talker", &[talk, dive], vec![fxp("lyra.eq", "Bass: cut the mud")]),
        (
            "Scoop saw",
            &[scoop],
            vec![
                fxp("lyra.stutter", "Rising roll (4 bars)"),
                fxp("lyra.delay", "Dotted 8th ping-pong"),
                fxp("lyra.reverb", "Big hall"),
            ],
        ),
        ("Calls", &[screech, laser], vec![fxp("lyra.reverb", "Small room")]),
        ("Sing", &[sing], vec![fxp("lyra.delay", "Dub throw 1/4"), fxp("lyra.reverb", "Big hall")]),
        ("Choir", &[choir], vec![fxp("lyra.reverb", "Endless wash")]),
        ("Downlifter", &[down], vec![fxp("lyra.reverb", "Big hall")]),
    ];
    for (k, (name, channels, effects)) in inserts.into_iter().enumerate() {
        let t = k + 1;
        p.mixer[t].name = name.into();
        p.mixer[t].effects = effects;
        for c in p.channels.iter_mut().filter(|c| channels.contains(&c.id)) {
            c.mixer = t;
        }
    }
    p.mixer[0].effects = vec![fxp("lyra.compressor", "Glue"), fx("lyra.limiter", &[(0, 3.0), (1, -0.3), (2, 0.08)])];
    assert!(p.channels.iter().all(|c| c.mixer > 0), "every channel has its insert");

    let tracks = ["Drums", "Bass", "Lead", "Chords", "Sparkle", "FX"];
    for (t, name) in tracks.iter().enumerate() {
        p.tracks[t].name = (*name).into();
    }
    let (t_drums, t_bass, t_lead, t_chords, t_high, t_fx) = (0, 1, 2, 3, 4, 5);
    p.patterns.clear();
    let kit = Kit { kick, snare, clap, hat, open };
    let put = |p: &mut Project, track: usize, name: &str, at: u32, bars: u32, notes: Vec<(ChannelId, Vec<Note>)>| {
        let i = p.add_pattern();
        let pat = &mut p.patterns[i];
        pat.name = name.into();
        pat.min_length = bars * 16;
        for (ch, ns) in notes {
            pat.notes_mut(ch).extend(ns.into_iter().filter(|x| x.start < bars * BAR));
        }
        let id = pat.id;
        p.add_clip(Clip::of_pattern(id, track, at * BAR, bars * BAR));
    };

    // 1 · Intro (0–3): the arps, a toy piano, chip hats; a coin at the end.
    put(&mut p, t_high, "Arps", 0, 4, vec![(arp, arps(4, 74))]);
    put(&mut p, t_chords, "Toy chords", 0, 4, vec![(toy, stabs(4, &[0, 3, 6, 10], 2, 67, 0.7))]);
    let chip_hats: Vec<Note> =
        (0..4).flat_map(|b| (0..16).step_by(2).flat_map(move |s| hits(b, &[(s, 0.5)]))).collect();
    put(&mut p, t_drums, "Chip hats", 0, 4, vec![(chip_hat, chip_hats)]);
    put(&mut p, t_fx, "Coin", 3, 1, vec![(coin, vec![n(12 * STEP, 4 * STEP, 83, 0.9)])]);

    // 2 · Build (4–7): gated chords, the arps go on, a chip snare roll that
    // doubles every bar, the power-up into the drop.
    put(&mut p, t_chords, "Gated", 4, 4, vec![(gated, stabs(4, &[0], 16, 64, 0.8))]);
    put(&mut p, t_high, "Arps 2", 4, 4, vec![(arp, arps(4, 74))]);
    let mut roll = Vec::new();
    for b in 0..4u32 {
        let every = [4, 2, 1, 1][b as usize];
        for s in (0..16).step_by(every) {
            if b == 3 && s >= 8 {
                break;
            }
            roll.push(n(b * BAR + s * STEP, STEP, 60, 0.3 + 0.15 * b as f32 + 0.01 * s as f32));
        }
    }
    let build_kicks: Vec<Note> = (0..3).flat_map(|b| hits(b, &[(0, 0.8), (8, 0.8)])).collect();
    put(&mut p, t_drums, "Build", 4, 4, vec![(chip_snare, roll), (kick, build_kicks)]);
    put(&mut p, t_fx, "Power-up", 7, 1, vec![(power, vec![n(0, 8 * STEP, 69, 0.9)])]);

    // 3 · Drop A (8–15): funk bass, the boing lead, plinks, the octaves.
    put(&mut p, t_drums, "Groove", 8, 8, groove(&kit, 8));
    put(&mut p, t_bass, "Funk", 8, 8, vec![(funk, funk_bass(8))]);
    put(&mut p, t_lead, "Tune A", 8, 8, vec![(boing, tune(&TUNE_A, 0, -12, 0.9))]);
    put(&mut p, t_high, "Plinks", 8, 8, vec![(plink, sparkle(8, 84, 0.7))]);
    put(&mut p, t_chords, "Octaves", 8, 8, vec![(octave, octaves(8, 64))]);
    put(
        &mut p,
        t_fx,
        "Pews",
        8,
        8,
        vec![(pew, vec![n(3 * BAR + 12 * STEP, 2 * STEP, 84, 0.9), n(7 * BAR + 14 * STEP, 2 * STEP, 88, 0.9)])],
    );

    // 4 · Drop B (16–23): the talker, the scoop saw, steel drum, screech
    // calls, lasers, the dive bomb into the outro.
    put(&mut p, t_drums, "Groove 2", 16, 8, groove(&kit, 8));
    let mut talk_notes = talker(8);
    talk_notes.retain(|x| x.start < 7 * BAR + 8 * STEP);
    put(
        &mut p,
        t_bass,
        "Talk",
        16,
        8,
        vec![(talk, talk_notes), (dive, vec![n(7 * BAR + 8 * STEP, 8 * STEP, 57, 1.0)])],
    );
    put(&mut p, t_lead, "Tune B", 16, 8, vec![(scoop, tune(&TUNE_B, 0, -12, 0.9))]);
    put(&mut p, t_high, "Steel", 16, 8, vec![(steel, sparkle(8, 76, 0.8))]);
    put(&mut p, t_chords, "Gated 2", 16, 8, vec![(gated, stabs(8, &[0], 16, 64, 0.6))]);
    let calls = vec![
        n(3 * BAR + 12 * STEP, 4 * STEP, 69, 1.0),
        n(5 * BAR + 12 * STEP, 2 * STEP, 72, 1.0),
        n(5 * BAR + 14 * STEP, 2 * STEP, 76, 1.0),
    ];
    let zaps = vec![n(BAR + 14 * STEP, 2 * STEP, 84, 0.9), n(6 * BAR + 14 * STEP, 2 * STEP, 88, 0.9)];
    put(&mut p, t_fx, "Calls", 16, 8, vec![(screech, calls), (laser, zaps)]);

    // 5 · Outro (24–27): home on A, sung over the choir, falling away.
    put(
        &mut p,
        t_lead,
        "Last note",
        24,
        4,
        vec![(sing, vec![n(0, 2 * BAR, 76, 0.5), n(2 * BAR, 2 * BAR - 12, 81, 0.9)])],
    );
    put(
        &mut p,
        t_chords,
        "Choir",
        24,
        4,
        vec![(choir, chord(0, 64).into_iter().map(|k| n(0, 4 * BAR - 12, k, 0.7)).collect())],
    );
    put(&mut p, t_bass, "Last bass", 24, 2, vec![(funk, vec![n(0, 2 * BAR, 45, 1.0)])]);
    put(&mut p, t_drums, "Last hit", 24, 1, vec![(kick, hits(0, &[(0, 1.0)])), (clap, hits(0, &[(0, 0.6)]))]);
    put(&mut p, t_fx, "Down", 24, 4, vec![(down, vec![n(0, 4 * BAR - 12, 69, 0.8)])]);
    p
}

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    finish(&build(), &dir, "Bit Bounce");
}
