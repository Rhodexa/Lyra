//! Chrysalis's factory patches. Built once at startup by a small builder, so
//! a drawn LFO shape or a matrix route reads as one line.

use crate::curve::SHAPES;
use crate::params::{ft, p, DESTS, SOURCES};
use crate::table::TABLE_NAMES;
use lyra_dsp::SYNC_LABELS;
use lyra_plugin::Preset;
use std::sync::LazyLock;

/// (name, parameters that differ from the defaults).
pub static PRESETS: LazyLock<Vec<Preset>> = LazyLock::new(|| {
    vec![
        ("Init", &[][..]),
        ("Bass · Growl", growl()),
        ("Bass · Monster growl", monster_growl()),
        ("Bass · Metal growl", metal_growl()),
        ("Bass · Yoi", yoi()),
        ("Bass · Talking", talking_bass()),
        ("Bass · Wub", wub()),
        ("Bass · Glitch", glitch_bass()),
        ("Bass · Reese", reese()),
        ("Bass · Neuro reese", neuro_reese()),
        ("Lead · Supersaw", supersaw_lead()),
        ("Lead · Hero", hero_lead()),
        ("Lead · Chip", chip_lead()),
        ("Lead · Mega saw", mega_saw()),
        ("Pluck · Bright", pluck()),
        ("Pluck · Arp", arp_pluck()),
        ("Pluck · Glitch stab", glitch_stab()),
        ("Keys · Electric", electric_keys()),
        ("Keys · Synth piano", synth_piano()),
        ("Keys · Bells", bells()),
        ("Pad · Evolving", evolving_pad()),
        ("Pad · Warm", warm_pad()),
        ("Pad · Glass", glass_pad()),
        ("FX · Riser", riser()),
        // Chip and glitch hop (2026-12-22).
        ("Chip · Pew", pew()),
        ("Chip · Coin", coin()),
        ("Chip · Power-up", power_up()),
        ("Lead · Boing", boing()),
        ("Lead · Sing", sing()),
        ("Lead · Scoop saw", scoop_saw()),
        ("Lead · Screech", screech()),
        ("Bass · Funk wah", funk_wah()),
        ("Bass · Dive bomb", dive_bomb()),
        ("Bass · Gated chop", gated_chop()),
        ("Pad · Gated chords", gated_chords()),
        ("Pluck · Plink", plink()),
        ("FX · Downlifter", downlifter()),
    ]
});

fn index(list: &[&str], name: &str) -> f32 {
    list.iter().position(|x| *x == name).unwrap_or_else(|| panic!("no \"{name}\" in {list:?}")) as f32
}

/// A patch under construction: parameter changes, in order.
struct B {
    v: Vec<(usize, f32)>,
    slots: usize,
}

impl B {
    fn new() -> Self {
        B { v: Vec::new(), slots: 0 }
    }
    fn set(mut self, id: usize, x: f32) -> Self {
        self.v.push((id, x));
        self
    }
    fn table(self, o: usize, name: &str) -> Self {
        self.set(p::osc(o, p::TABLE), index(&TABLE_NAMES, name))
    }
    /// Octave as an offset (−3..3).
    fn octave(self, o: usize, oct: i32) -> Self {
        self.set(p::osc(o, p::OCTAVE), (oct + 3) as f32)
    }
    fn unison(self, o: usize, voices: usize, detune: f32, spread: f32) -> Self {
        self.set(p::osc(o, p::UNISON), (voices - 1) as f32)
            .set(p::osc(o, p::DETUNE), detune)
            .set(p::osc(o, p::SPREAD), spread)
    }
    fn filter(self, f: usize, kind: u8, cutoff: f32, reso: f32) -> Self {
        self.set(p::filter(f, p::F_ON), 1.0)
            .set(p::filter(f, p::F_TYPE), kind as f32)
            .set(p::filter(f, p::F_CUTOFF), cutoff)
            .set(p::filter(f, p::F_RESO), reso)
    }
    /// Envelope `e`: attack, decay, sustain, release.
    fn env(self, e: usize, a: f32, d: f32, s: f32, r: f32) -> Self {
        self.set(p::env(e, p::E_ATTACK), a)
            .set(p::env(e, p::E_DECAY), d)
            .set(p::env(e, p::E_SUSTAIN), s)
            .set(p::env(e, p::E_RELEASE), r)
    }
    /// LFO `l`: synced to `sync` (a `SYNC_LABELS` label; "Free" uses `hz`).
    fn lfo(self, l: usize, sync: &str, hz: f32) -> Self {
        self.set(p::lfo(l, p::L_SYNC), index(&SYNC_LABELS, sync)).set(p::lfo(l, p::L_RATE), hz)
    }
    fn lfo_mode(self, l: usize, mode: f32) -> Self {
        self.set(p::lfo(l, p::L_MODE), mode)
    }
    /// LFO `l`'s shape, as points (x, y, bend).
    fn shape(mut self, l: usize, pts: &[(f32, f32, f32)]) -> Self {
        self.v.push((p::lfo(l, p::L_POINTS), pts.len() as f32));
        for (k, &(x, y, b)) in pts.iter().enumerate() {
            self.v.push((p::point_x(l, k), x));
            self.v.push((p::point_y(l, k), y));
            self.v.push((p::point_bend(l, k), b));
        }
        self
    }
    fn preset_shape(self, l: usize, name: &str) -> Self {
        let pts = SHAPES.iter().find(|s| s.0 == name).unwrap_or_else(|| panic!("no shape {name}")).1;
        self.shape(l, pts)
    }
    /// The next free matrix slot: `source` → `dest` × `amount`.
    fn route(self, source: &str, dest: &str, amount: f32) -> Self {
        self.route_via(source, dest, amount, "Off")
    }
    fn route_via(mut self, source: &str, dest: &str, amount: f32, via: &str) -> Self {
        let k = self.slots;
        self.slots += 1;
        self.set(p::slot(k, p::S_SRC), index(&SOURCES, source))
            .set(p::slot(k, p::S_DEST), index(&DESTS, dest))
            .set(p::slot(k, p::S_AMT), amount)
            .set(p::slot(k, p::S_VIA), index(&SOURCES, via))
    }
    /// LFO `l` as held steps, evenly spaced over its cycle (`ys` in 0..1).
    fn steps(mut self, l: usize, ys: &[f32]) -> Self {
        let n = ys.len() as f32;
        let mut pts = Vec::new();
        for (k, &y) in ys.iter().enumerate() {
            pts.push((k as f32 / n, y, 0.0));
            pts.push(((k + 1) as f32 / n, y, 0.0));
        }
        // Neighbouring equal steps need no jump between them.
        pts.dedup_by(|b, a| a.1 == b.1 && a.0 == b.0);
        self = self.shape(l, &pts);
        self
    }
    /// A 16-step gate on LFO `l` over one bar, locked to the song: `pattern`
    /// has `x` for a sounding step and `.` for a silent one.
    fn gate(self, l: usize, pattern: &str) -> Self {
        let ys: Vec<f32> =
            pattern.chars().filter(|c| !c.is_whitespace()).map(|c| if c == 'x' { 0.0 } else { 1.0 }).collect();
        let src = SOURCES[1 + l];
        self.lfo(l, "1 bar", 0.25).steps(l, &ys).route(src, "Volume", -1.0)
    }
    /// The vibrato section: `cents` deep, `hz` fast, blooming in over `bloom` s.
    fn vibrato(self, cents: f32, hz: f32, bloom: f32) -> Self {
        self.set(p::VIB_DEPTH, cents).set(p::VIB_RATE, hz).set(p::VIB_BLOOM, bloom)
    }
    /// Macro `k` (1–4) → `dest` × `amount`.
    fn mac(self, k: usize, dest: &str, amount: f32) -> Self {
        self.route(&format!("Macro {k}"), dest, amount)
    }
    /// Macro `k` scales the route `source` → `dest`: how much of it you get.
    fn mac_via(self, k: usize, source: &str, dest: &str, amount: f32) -> Self {
        self.route_via(source, dest, amount, &format!("Macro {k}"))
    }
    /// Macro `k` fades in a tanh drive the patch doesn't otherwise have,
    /// turning the volume down as it goes so it isn't just louder.
    fn mac_drive(self, k: usize, drive: f32) -> Self {
        self.set(p::DIST_MODE, 1.0)
            .set(p::DIST_DRIVE, drive)
            .set(p::DIST_MIX, 0.0)
            .mac(k, "Drive mix", 1.0)
            .mac(k, "Volume", -0.45)
    }
    /// The last route swings both ways (Bi).
    fn bi(self) -> Self {
        let k = self.slots - 1;
        self.set(p::slot(k, p::S_BIPOLAR), 1.0)
    }
    fn mono(self, glide: f32) -> Self {
        self.set(p::MODE, 1.0).set(p::GLIDE, glide)
    }
    fn done(self) -> &'static [(usize, f32)] {
        Box::leak(self.v.into_boxed_slice())
    }
}

/// Basic table: sine 0, triangle ⅓, saw ⅔, square 1.
const SAW: f32 = 2.0 / 3.0;

/// A growl that changes vowel on the 8ths: the growl table and a formant
/// filter moved by one synced LFO, through tanh. Macro 1 = grit.
fn growl() -> &'static [(usize, f32)] {
    B::new()
        .table(0, "Growl")
        .set(p::osc(0, p::POS), 0.2)
        .unison(0, 4, 0.15, 0.5)
        .set(p::osc(0, p::BLEND), 0.6)
        .set(p::osc(0, p::RAND), 0.2)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .set(p::osc(1, p::POS), SAW)
        .octave(1, -1)
        .unison(1, 1, 0.0, 0.0)
        .set(p::osc(1, p::LEVEL), 0.4)
        .set(p::SUB_ON, 1.0)
        .set(p::SUB_LEVEL, 0.6)
        .set(p::DIST_MODE, 1.0)
        .set(p::DIST_DRIVE, 0.45)
        .filter(0, ft::FORMANT, 1000.0, 0.4)
        .set(p::filter(0, p::F_VOWEL), 0.3)
        .set(p::filter(0, p::F_MIX), 0.7)
        .filter(1, ft::LOW24, 5000.0, 0.15)
        .env(0, 0.003, 0.5, 1.0, 0.1)
        .lfo(0, "1/8", 2.0)
        .shape(0, &[(0.0, 0.0, 0.5), (0.5, 1.0, -0.4)])
        .route("LFO 1", "Osc 1 position", 0.7)
        .route("LFO 1", "Filter 1 vowel", 0.6)
        .route("LFO 1", "Filter 2 cutoff", 0.25)
        .route("Macro 1", "Drive", 0.5)
        .route("Macro 1", "Filter 1 mix", 0.3)
        .set(p::VOLUME, 0.63)
        .mono(0.04)
        .mac(2, "Filter 1 vowel", 0.4)
        .mac(3, "LFO 1 rate", 0.25)
        .mac(4, "Sub level", 0.8)
        .done()
}

/// "Wah-yo-wa-oo" over a bar, restarted by every note: vowels table and
/// formant filter on one drawn LFO.
fn talking_bass() -> &'static [(usize, f32)] {
    B::new()
        .table(0, "Vowels")
        .set(p::osc(0, p::POS), 0.0)
        .unison(0, 2, 0.08, 0.3)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .set(p::osc(1, p::POS), 1.0)
        .octave(1, -1)
        .unison(1, 1, 0.0, 0.0)
        .set(p::osc(1, p::LEVEL), 0.35)
        .set(p::SUB_ON, 1.0)
        .set(p::SUB_LEVEL, 0.5)
        .set(p::DIST_MODE, 3.0)
        .set(p::DIST_DRIVE, 0.25)
        .set(p::DIST_MIX, 0.6)
        .filter(0, ft::FORMANT, 1000.0, 0.55)
        .set(p::filter(0, p::F_MIX), 0.8)
        .filter(1, ft::LOW12, 3500.0, 0.1)
        .env(0, 0.003, 0.5, 1.0, 0.12)
        .lfo(0, "1 bar", 1.0)
        .lfo_mode(0, 1.0)
        .shape(
            0,
            &[(0.0, 0.1, 0.4), (0.2, 0.9, -0.3), (0.35, 0.4, 0.0), (0.5, 0.8, 0.5), (0.7, 0.2, 0.0), (0.85, 1.0, -0.5)],
        )
        .route("LFO 1", "Osc 1 position", 0.9)
        .route("LFO 1", "Filter 1 vowel", 1.0)
        .set(p::VOLUME, 0.7)
        .mono(0.06)
        .mac(1, "LFO 1 rate", 0.25)
        .mac(2, "Drive", 0.45)
        .mac(3, "Filter 1 reso", 0.35)
        .mac(4, "Sub level", 0.8)
        .done()
}

/// Two detuned saw pairs beating against each other, a slow drift on the
/// cutoff and the detune.
fn reese() -> &'static [(usize, f32)] {
    B::new()
        .unison(0, 2, 0.35, 0.4)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .set(p::osc(1, p::POS), SAW)
        .unison(1, 2, 0.42, 0.4)
        .set(p::osc(1, p::FINE), 7.0)
        .set(p::osc(1, p::LEVEL), 0.6)
        .set(p::SUB_ON, 1.0)
        .set(p::SUB_LEVEL, 0.55)
        .set(p::DIST_MODE, 1.0)
        .set(p::DIST_DRIVE, 0.25)
        .set(p::DIST_MIX, 0.6)
        .filter(0, ft::LOW24, 900.0, 0.25)
        .set(p::filter(0, p::F_DRIVE), 0.3)
        .set(p::filter(0, p::F_KEY), 0.3)
        .env(0, 0.005, 0.6, 1.0, 0.15)
        .lfo(0, "Free", 0.25)
        .preset_shape(0, "Sine")
        .route("LFO 1", "Filter 1 cutoff", 0.15)
        .route("LFO 1", "Osc 2 detune", 0.15)
        .set(p::VOLUME, 0.21)
        .mono(0.05)
        .mac(1, "Osc 1 detune", 0.4)
        .mac(1, "Osc 2 detune", 0.4)
        .mac(2, "Filter 1 cutoff", 0.4)
        .mac(3, "Drive", 0.5)
        .mac_via(4, "LFO 1", "Filter 1 cutoff", 0.3)
        .done()
}

/// A bright pluck: a saw-to-square with a pulse an octave up, and a filter
/// envelope that snaps shut.
fn pluck() -> &'static [(usize, f32)] {
    B::new()
        .set(p::osc(0, p::POS), 0.8)
        .unison(0, 3, 0.12, 0.8)
        .set(p::osc(0, p::RAND), 0.3)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .table(1, "Pulse")
        .set(p::osc(1, p::POS), 0.4)
        .octave(1, 1)
        .set(p::osc(1, p::LEVEL), 0.35)
        .filter(0, ft::LOW24, 400.0, 0.3)
        .set(p::filter(0, p::F_KEY), 0.5)
        .env(0, 0.001, 0.45, 0.0, 0.3)
        .env(1, 0.001, 0.25, 0.0, 0.2)
        .set(p::env(1, p::E_D_CURVE), 0.6)
        .route("Env 2", "Filter 1 cutoff", 0.55)
        .mac_via(1, "Env 2", "Filter 1 cutoff", 0.3)
        .mac(2, "Filter 1 reso", 0.45)
        .mac(3, "Osc 1 detune", 0.4)
        .mac(4, "Osc 2 level", 1.0)
        .done()
}

/// Nine saws plus five an octave up, wide open; a vibrato that fades in.
fn supersaw_lead() -> &'static [(usize, f32)] {
    B::new()
        .unison(0, 9, 0.5, 1.0)
        .set(p::osc(0, p::BLEND), 0.8)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .set(p::osc(1, p::POS), SAW)
        .octave(1, 1)
        .unison(1, 5, 0.4, 0.8)
        .set(p::osc(1, p::LEVEL), 0.35)
        .filter(0, ft::LOW12, 9000.0, 0.1)
        .env(0, 0.008, 0.4, 0.85, 0.35)
        .vibrato(18.0, 5.5, 0.6)
        .set(p::VOLUME, 0.45)
        .mono(0.04)
        .mac(1, "Osc 1 detune", 0.35)
        .mac(1, "Osc 2 detune", 0.35)
        .mac(2, "Vibrato depth", 0.35)
        .mac(3, "Osc 2 level", 1.0)
        .mac_drive(4, 0.5)
        .done()
}

/// Two tables drifting at three unrelated slow rates; it never repeats.
fn evolving_pad() -> &'static [(usize, f32)] {
    B::new()
        .table(0, "Sweep")
        .set(p::osc(0, p::POS), 0.3)
        .unison(0, 6, 0.25, 1.0)
        .set(p::osc(0, p::LEVEL), 0.6)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .table(1, "Vowels")
        .set(p::osc(1, p::POS), 0.5)
        .unison(1, 4, 0.2, 1.0)
        .set(p::osc(1, p::FINE), -5.0)
        .set(p::osc(1, p::LEVEL), 0.45)
        .set(p::NOISE_ON, 1.0)
        .set(p::NOISE_COLOR, -0.4)
        .set(p::NOISE_LEVEL, 0.08)
        .filter(0, ft::LOW12, 4000.0, 0.15)
        .env(0, 1.8, 1.0, 1.0, 2.5)
        .set(p::env(0, p::E_A_CURVE), 0.3)
        .lfo(0, "Free", 0.06)
        .preset_shape(0, "Sine")
        .lfo(1, "Free", 0.09)
        .preset_shape(1, "Triangle")
        .lfo(2, "Free", 0.13)
        .preset_shape(2, "Sine")
        .route("LFO 1", "Osc 1 position", 0.5)
        .route("LFO 2", "Osc 2 position", 0.6)
        .route("LFO 3", "Filter 1 cutoff", 0.15)
        .mac(1, "Filter 1 cutoff", 0.35)
        .mac(2, "LFO 1 rate", 0.3)
        .mac(2, "LFO 2 rate", 0.3)
        .mac(2, "LFO 3 rate", 0.3)
        .mac(3, "Noise level", 1.0)
        .mac(4, "Osc 1 detune", 0.4)
        .done()
}

// ───────────────────────────── more basses ─────────────────────────────

/// A growl table phase-modulated by a sine (FM warp), folded, through a
/// formant filter: LFO 1 moves the table, the vowel and the FM together on
/// the 8ths; a random LFO jumps the second filter. Macro 1 = grit, 2 = FM.
fn monster_growl() -> &'static [(usize, f32)] {
    B::new()
        .table(0, "Growl")
        .set(p::osc(0, p::POS), 0.3)
        .unison(0, 3, 0.1, 0.4)
        .set(p::osc(0, p::RAND), 0.1)
        .set(p::osc(0, p::WARP_MODE), 6.0)
        .set(p::osc(0, p::WARP), 0.3)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .set(p::osc(1, p::POS), 0.0)
        .unison(1, 1, 0.0, 0.0)
        .set(p::osc(1, p::LEVEL), 0.0)
        .set(p::SUB_ON, 1.0)
        .set(p::SUB_LEVEL, 0.6)
        .set(p::DIST_MODE, 3.0)
        .set(p::DIST_DRIVE, 0.5)
        .set(p::DIST_MIX, 0.8)
        .filter(0, ft::FORMANT, 1000.0, 0.5)
        .set(p::filter(0, p::F_MIX), 0.8)
        .filter(1, ft::LOW24, 4500.0, 0.2)
        .env(0, 0.002, 0.5, 1.0, 0.08)
        .lfo(0, "1/8", 2.0)
        .shape(0, &[(0.0, 0.0, 0.6), (0.45, 1.0, -0.4), (0.7, 0.35, 0.0)])
        .lfo(1, "1/16", 4.0)
        .set(p::lfo_style(1), 1.0)
        .route("LFO 1", "Osc 1 position", 0.6)
        .route("LFO 1", "Filter 1 vowel", 0.8)
        .route("LFO 1", "Osc 1 warp", 0.4)
        .route("LFO 2", "Filter 2 cutoff", 0.25)
        .route("Macro 1", "Drive", 0.45)
        .route("Macro 2", "Osc 1 warp", 0.5)
        .set(p::VOLUME, 0.79)
        .mono(0.03)
        .mac(3, "LFO 1 rate", 0.25)
        .mac(4, "Filter 2 cutoff", 0.35)
        .done()
}

/// Hard sync swept on the 8ths into a comb tuned to the note: a metallic
/// scream, clipped hard.
fn metal_growl() -> &'static [(usize, f32)] {
    B::new()
        .set(p::osc(0, p::POS), SAW)
        .unison(0, 2, 0.12, 0.3)
        .set(p::osc(0, p::WARP_MODE), 3.0)
        .set(p::osc(0, p::WARP), 0.2)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .table(1, "Digital")
        .set(p::osc(1, p::POS), 0.4)
        .set(p::osc(1, p::LEVEL), 0.4)
        .unison(1, 1, 0.0, 0.0)
        .set(p::SUB_ON, 1.0)
        .set(p::SUB_LEVEL, 0.5)
        .set(p::DIST_MODE, 2.0)
        .set(p::DIST_DRIVE, 0.4)
        .filter(0, ft::COMB_PLUS, 220.0, 0.6)
        .set(p::filter(0, p::F_KEY), 1.0)
        .set(p::filter(0, p::F_MIX), 0.5)
        .filter(1, ft::LOW24, 6000.0, 0.15)
        .env(0, 0.002, 0.5, 1.0, 0.08)
        .lfo(0, "1/8", 2.0)
        .shape(0, &[(0.0, 0.0, 0.7), (0.6, 1.0, -0.6)])
        .route("LFO 1", "Osc 1 warp", 0.7)
        .route("LFO 1", "Filter 2 cutoff", 0.2)
        .set(p::VOLUME, 0.2)
        .mono(0.03)
        .mac(1, "Drive", 0.4)
        .mac(2, "Filter 1 mix", 0.5)
        .mac_via(3, "LFO 1", "Osc 1 warp", 0.3)
        .mac(4, "LFO 1 rate", 0.25)
        .done()
}

/// "Yoi": a vowel sweep from ee to ah and back on every beat, restarted by
/// each note.
fn yoi() -> &'static [(usize, f32)] {
    B::new()
        .table(0, "Vowels")
        .set(p::osc(0, p::POS), 0.5)
        .unison(0, 2, 0.1, 0.3)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .set(p::osc(1, p::POS), SAW)
        .octave(1, -1)
        .unison(1, 1, 0.0, 0.0)
        .set(p::osc(1, p::LEVEL), 0.4)
        .set(p::SUB_ON, 1.0)
        .set(p::SUB_LEVEL, 0.55)
        .set(p::DIST_MODE, 1.0)
        .set(p::DIST_DRIVE, 0.4)
        .filter(0, ft::FORMANT, 1100.0, 0.55)
        .set(p::filter(0, p::F_MIX), 0.85)
        .env(0, 0.002, 0.5, 1.0, 0.1)
        .lfo(0, "1/4", 2.0)
        .lfo_mode(0, 1.0)
        .shape(0, &[(0.0, 0.05, 0.5), (0.55, 1.0, -0.4), (0.8, 0.6, 0.0)])
        .route("LFO 1", "Filter 1 vowel", -0.5)
        .route("LFO 1", "Osc 1 position", 0.5)
        .route("LFO 1", "Filter 1 cutoff", 0.2)
        .set(p::filter(0, p::F_VOWEL), 0.5)
        .set(p::VOLUME, 1.0)
        .mono(0.05)
        .mac(1, "Drive", 0.4)
        .mac(2, "LFO 1 rate", 0.25)
        .mac(3, "Filter 1 reso", 0.35)
        .mac(4, "Sub level", 0.8)
        .done()
}

/// The classic wobble: a resonant low-pass opening on the beat. Macro 1
/// doubles the wobble's speed.
fn wub() -> &'static [(usize, f32)] {
    B::new()
        .unison(0, 2, 0.15, 0.3)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .set(p::osc(1, p::POS), 1.0)
        .octave(1, -1)
        .unison(1, 1, 0.0, 0.0)
        .set(p::osc(1, p::LEVEL), 0.6)
        .set(p::SUB_ON, 1.0)
        .set(p::SUB_LEVEL, 0.55)
        .set(p::DIST_MODE, 1.0)
        .set(p::DIST_DRIVE, 0.3)
        .filter(0, ft::LOW24, 300.0, 0.45)
        .set(p::filter(0, p::F_DRIVE), 0.3)
        .env(0, 0.002, 0.5, 1.0, 0.1)
        .lfo(0, "1/4", 2.0)
        .lfo_mode(0, 1.0)
        .preset_shape(0, "Sine")
        .route("LFO 1", "Filter 1 cutoff", 0.7)
        .route("Macro 1", "LFO 1 rate", 0.25)
        .set(p::VOLUME, 0.2)
        .mono(0.04)
        .mac(2, "Filter 1 reso", 0.4)
        .mac(3, "Filter 1 cutoff", 0.25)
        .mac_via(4, "LFO 1", "Filter 1 cutoff", 0.3)
        .done()
}

/// Glitch hop: a crushed digital table jumping to a random frame and a
/// random brightness on every 16th.
fn glitch_bass() -> &'static [(usize, f32)] {
    B::new()
        .table(0, "Digital")
        .set(p::osc(0, p::POS), 0.3)
        .unison(0, 2, 0.08, 0.3)
        .set(p::SUB_ON, 1.0)
        .set(p::SUB_LEVEL, 0.5)
        .set(p::DIST_MODE, 4.0)
        .set(p::DIST_DRIVE, 0.35)
        .set(p::DIST_MIX, 0.5)
        .filter(0, ft::LOW24, 1800.0, 0.35)
        .env(0, 0.002, 0.25, 0.6, 0.08)
        .lfo(0, "1/16", 4.0)
        .set(p::lfo_style(0), 1.0)
        .route("LFO 1", "Osc 1 position", 0.8)
        .route("LFO 1", "Filter 1 cutoff", 0.35)
        .set(p::VOLUME, 0.34)
        .mono(0.02)
        .mac(1, "Drive", 0.6)
        .mac(2, "LFO 1 rate", 0.25)
        .mac(3, "Filter 1 cutoff", 0.35)
        .mac(4, "Sub level", 0.8)
        .done()
}

/// A reese with teeth: one saw phase-modulates the other, a negative comb
/// hollows it out, and the whole thing breathes over two beats.
fn neuro_reese() -> &'static [(usize, f32)] {
    B::new()
        .unison(0, 2, 0.3, 0.4)
        .set(p::osc(0, p::WARP_MODE), 6.0)
        .set(p::osc(0, p::WARP), 0.2)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .set(p::osc(1, p::POS), SAW)
        .unison(1, 2, 0.36, 0.4)
        .set(p::osc(1, p::FINE), 9.0)
        .set(p::osc(1, p::LEVEL), 0.55)
        .set(p::SUB_ON, 1.0)
        .set(p::SUB_LEVEL, 0.5)
        .set(p::DIST_MODE, 1.0)
        .set(p::DIST_DRIVE, 0.35)
        .filter(0, ft::COMB_MINUS, 110.0, 0.5)
        .set(p::filter(0, p::F_KEY), 1.0)
        .set(p::filter(0, p::F_MIX), 0.4)
        .filter(1, ft::LOW24, 1500.0, 0.2)
        .env(0, 0.004, 0.5, 1.0, 0.15)
        .lfo(0, "1/2", 1.0)
        .preset_shape(0, "Sine")
        .route("LFO 1", "Osc 1 warp", 0.3)
        .route("LFO 1", "Filter 2 cutoff", 0.25)
        .set(p::VOLUME, 0.21)
        .mono(0.05)
        .mac(1, "Osc 1 warp", 0.5)
        .mac(2, "Filter 1 mix", 0.5)
        .mac(3, "Filter 2 cutoff", 0.35)
        .mac(4, "LFO 1 rate", 0.25)
        .done()
}

// ───────────────────────────── more leads ─────────────────────────────

/// Big, bright and sweet: seven saws with a pulse an octave up, a
/// vibrato that fades in, glide between held notes.
fn hero_lead() -> &'static [(usize, f32)] {
    B::new()
        .unison(0, 7, 0.32, 0.9)
        .set(p::osc(0, p::BLEND), 0.85)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .table(1, "Pulse")
        .set(p::osc(1, p::POS), 0.25)
        .octave(1, 1)
        .unison(1, 3, 0.15, 0.6)
        .set(p::osc(1, p::LEVEL), 0.35)
        .filter(0, ft::LOW12, 7000.0, 0.15)
        .env(0, 0.004, 0.6, 0.8, 0.35)
        .vibrato(22.0, 5.8, 0.45)
        .set(p::VOLUME, 0.42)
        .mono(0.06)
        .mac(1, "Osc 1 detune", 0.4)
        .mac(2, "Vibrato depth", 0.35)
        .mac(3, "Osc 2 level", 1.0)
        .mac_drive(4, 0.5)
        .done()
}

/// A square lead from a game console: pulse width wobbling, a crisp octave
/// above, a little crush, vibrato that fades in.
fn chip_lead() -> &'static [(usize, f32)] {
    B::new()
        .table(0, "Pulse")
        .set(p::osc(0, p::POS), 0.0)
        .unison(0, 1, 0.0, 0.0)
        .set(p::osc(0, p::RAND), 0.0)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .table(1, "Pulse")
        .set(p::osc(1, p::POS), 0.6)
        .octave(1, 1)
        .unison(1, 1, 0.0, 0.0)
        .set(p::osc(1, p::LEVEL), 0.25)
        .set(p::osc(1, p::PAN), 0.3)
        .set(p::DIST_MODE, 4.0)
        .set(p::DIST_DRIVE, 0.15)
        .set(p::DIST_MIX, 0.3)
        .env(0, 0.001, 0.2, 0.85, 0.12)
        .lfo(0, "Free", 6.0)
        .preset_shape(0, "Triangle")
        .route("LFO 1", "Osc 1 position", 0.3)
        .vibrato(25.0, 6.5, 0.3)
        .set(p::VOLUME, 0.32)
        .mono(0.035)
        .mac(1, "Osc 1 position", 0.45)
        .mac(2, "Vibrato depth", 0.4)
        .mac(3, "Drive", 0.6)
        .mac(4, "Osc 2 level", 1.0)
        .done()
}

/// Sixteen saws and sixteen more an octave up, wide as it gets.
fn mega_saw() -> &'static [(usize, f32)] {
    B::new()
        .unison(0, 16, 0.45, 1.0)
        .set(p::osc(0, p::BLEND), 0.9)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .set(p::osc(1, p::POS), SAW)
        .octave(1, 1)
        .unison(1, 16, 0.4, 1.0)
        .set(p::osc(1, p::LEVEL), 0.4)
        .filter(0, ft::HIGH12, 150.0, 0.1)
        .env(0, 0.01, 0.5, 1.0, 0.5)
        .set(p::VOLUME, 0.4)
        .mac(1, "Osc 1 detune", 0.4)
        .mac(1, "Osc 2 detune", 0.4)
        .mac(2, "Filter 1 cutoff", 0.5)
        .mac(3, "Osc 2 level", 1.0)
        .mac_drive(4, 0.5)
        .done()
}

// ───────────────────────────── plucks, keys, pads ─────────────────────────────

/// Short and sparkly for arpeggios: five saws and an FM bell an octave up,
/// a filter that snaps shut.
fn arp_pluck() -> &'static [(usize, f32)] {
    B::new()
        .unison(0, 5, 0.2, 0.8)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .table(1, "FM")
        .set(p::osc(1, p::POS), 0.25)
        .octave(1, 1)
        .set(p::osc(1, p::LEVEL), 0.3)
        .filter(0, ft::LOW24, 600.0, 0.25)
        .set(p::filter(0, p::F_KEY), 0.5)
        .env(0, 0.001, 0.35, 0.0, 0.25)
        .env(1, 0.001, 0.18, 0.0, 0.2)
        .set(p::env(1, p::E_D_CURVE), 0.7)
        .route("Env 2", "Filter 1 cutoff", 0.6)
        .set(p::VOLUME, 0.8)
        .mac_via(1, "Env 2", "Filter 1 cutoff", 0.3)
        .mac(2, "Osc 2 level", 1.0)
        .mac(3, "Filter 1 reso", 0.45)
        .mac(4, "Osc 1 detune", 0.4)
        .done()
}

/// A glitchy chord stab: pulse and FM, short, its colour re-rolled on every
/// 32nd while it rings.
fn glitch_stab() -> &'static [(usize, f32)] {
    B::new()
        .table(0, "Pulse")
        .set(p::osc(0, p::POS), 0.6)
        .unison(0, 3, 0.15, 0.7)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .table(1, "FM")
        .set(p::osc(1, p::POS), 0.5)
        .octave(1, 1)
        .set(p::osc(1, p::LEVEL), 0.35)
        .set(p::DIST_MODE, 4.0)
        .set(p::DIST_DRIVE, 0.25)
        .set(p::DIST_MIX, 0.4)
        .filter(0, ft::LOW24, 1200.0, 0.3)
        .env(0, 0.001, 0.18, 0.0, 0.15)
        .env(1, 0.001, 0.12, 0.0, 0.1)
        .lfo(0, "1/32", 8.0)
        .lfo_mode(0, 1.0)
        .set(p::lfo_style(0), 1.0)
        .route("Env 2", "Filter 1 cutoff", 0.5)
        .route("LFO 1", "Osc 1 position", 0.5)
        .route("LFO 1", "Osc 2 position", 0.4)
        .set(p::VOLUME, 0.5)
        .mac(1, "Drive", 0.6)
        .mac(2, "LFO 1 rate", 0.25)
        .mac_via(3, "Env 2", "Filter 1 cutoff", 0.3)
        .mac(4, "Filter 1 reso", 0.4)
        .done()
}

/// An electric piano: a soft FM tine over a sine, brighter the harder you
/// play, fading over a couple of seconds.
fn electric_keys() -> &'static [(usize, f32)] {
    B::new()
        .table(0, "FM")
        .set(p::osc(0, p::POS), 0.12)
        .unison(0, 2, 0.05, 0.5)
        .set(p::osc(0, p::RAND), 0.0)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .set(p::osc(1, p::POS), 0.0)
        .unison(1, 1, 0.0, 0.0)
        .set(p::osc(1, p::RAND), 0.0)
        .set(p::osc(1, p::LEVEL), 0.6)
        .filter(0, ft::LOW12, 6000.0, 0.1)
        .set(p::filter(0, p::F_KEY), 0.6)
        .env(0, 0.002, 1.6, 0.25, 0.45)
        .set(p::env(0, p::E_D_CURVE), 0.7)
        .route("Velocity", "Osc 1 position", 0.35)
        .set(p::VOLUME, 0.5)
        .mac(1, "Osc 1 position", 0.3)
        .lfo(0, "Free", 4.0)
        .preset_shape(0, "Sine")
        .mac_via(2, "LFO 1", "Pan", 0.7)
        .bi()
        .mac_drive(3, 0.45)
        .mac(4, "Filter 1 cutoff", 0.3)
        .done()
}

/// A synth piano: a struck triangle-saw with an organ octave above, the
/// filter opening with how hard you play and closing as the note dies.
fn synth_piano() -> &'static [(usize, f32)] {
    B::new()
        .set(p::osc(0, p::POS), 0.45)
        .unison(0, 2, 0.04, 0.5)
        .set(p::osc(0, p::RAND), 0.0)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .table(1, "Organ")
        .set(p::osc(1, p::POS), 0.3)
        .octave(1, 1)
        .set(p::osc(1, p::LEVEL), 0.35)
        .set(p::osc(1, p::RAND), 0.0)
        .filter(0, ft::LOW12, 900.0, 0.1)
        .set(p::filter(0, p::F_KEY), 0.8)
        .env(0, 0.001, 2.5, 0.0, 0.5)
        .set(p::env(0, p::E_D_CURVE), 0.75)
        .env(1, 0.001, 0.8, 0.0, 0.4)
        .route_via("Env 2", "Filter 1 cutoff", 0.55, "Velocity")
        .set(p::VOLUME, 0.6)
        .mac(1, "Filter 1 cutoff", 0.35)
        .mac(2, "Osc 2 level", 1.0)
        .mac(3, "Osc 1 detune", 0.35)
        .mac_drive(4, 0.45)
        .done()
}

/// Bells: a bright FM frame with a sine two octaves up, ringing long.
fn bells() -> &'static [(usize, f32)] {
    B::new()
        .table(0, "FM")
        .set(p::osc(0, p::POS), 0.6)
        .unison(0, 2, 0.04, 0.6)
        .set(p::osc(0, p::RAND), 0.0)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .set(p::osc(1, p::POS), 0.0)
        .octave(1, 2)
        .set(p::osc(1, p::LEVEL), 0.25)
        .set(p::osc(1, p::RAND), 0.0)
        .env(0, 0.001, 3.0, 0.0, 1.5)
        .set(p::env(0, p::E_D_CURVE), 0.7)
        .set(p::VOLUME, 0.45)
        .mac(1, "Osc 1 position", 0.35)
        .mac(2, "Osc 2 level", 1.0)
        .mac(3, "Osc 1 detune", 0.4)
        .done()
}

/// A warm analog pad: seven saws and a square below, a low-pass breathing
/// slowly, the detune drifting.
fn warm_pad() -> &'static [(usize, f32)] {
    B::new()
        .unison(0, 7, 0.22, 1.0)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .set(p::osc(1, p::POS), 1.0)
        .octave(1, -1)
        .unison(1, 3, 0.15, 0.8)
        .set(p::osc(1, p::LEVEL), 0.35)
        .filter(0, ft::LOW12, 1800.0, 0.15)
        .env(0, 0.9, 1.0, 1.0, 1.8)
        .set(p::env(0, p::E_A_CURVE), 0.3)
        .lfo(0, "Free", 0.12)
        .preset_shape(0, "Sine")
        .lfo(1, "Free", 0.07)
        .set(p::lfo_style(1), 2.0)
        .route("LFO 1", "Filter 1 cutoff", 0.15)
        .route("LFO 2", "Osc 1 detune", 0.15)
        .set(p::VOLUME, 0.4)
        .mac(1, "Filter 1 cutoff", 0.4)
        .mac(2, "Osc 1 detune", 0.4)
        .mac(3, "Filter 1 reso", 0.4)
        .mac_via(4, "LFO 1", "Filter 1 cutoff", 0.3)
        .done()
}

/// Glass: organ and sweep tables high and clean, wandering at random.
fn glass_pad() -> &'static [(usize, f32)] {
    B::new()
        .table(0, "Organ")
        .set(p::osc(0, p::POS), 0.7)
        .unison(0, 5, 0.15, 1.0)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .table(1, "Sweep")
        .set(p::osc(1, p::POS), 0.8)
        .octave(1, 1)
        .unison(1, 3, 0.12, 1.0)
        .set(p::osc(1, p::LEVEL), 0.3)
        .filter(0, ft::HIGH12, 300.0, 0.1)
        .env(0, 1.2, 1.0, 1.0, 2.5)
        .set(p::env(0, p::E_A_CURVE), 0.3)
        .lfo(0, "Free", 0.15)
        .set(p::lfo_style(0), 2.0)
        .lfo(1, "Free", 0.11)
        .set(p::lfo_style(1), 2.0)
        .route("LFO 1", "Osc 1 position", 0.3)
        .route("LFO 2", "Osc 2 position", 0.3)
        .set(p::VOLUME, 0.72)
        .mac(1, "Filter 1 cutoff", 0.4)
        .mac(2, "Osc 2 level", 1.0)
        .mac(3, "Osc 1 detune", 0.4)
        .mac(4, "Filter 1 reso", 0.5)
        .done()
}

/// A build-up: noise and a sweep table rising for four bars (a one-shot
/// LFO), up an octave and wide open by the end.
fn riser() -> &'static [(usize, f32)] {
    B::new()
        .table(0, "Sweep")
        .set(p::osc(0, p::POS), 0.0)
        .unison(0, 7, 0.3, 1.0)
        .set(p::NOISE_ON, 1.0)
        .set(p::NOISE_COLOR, 0.4)
        .set(p::NOISE_LEVEL, 0.35)
        .filter(0, ft::LOW12, 500.0, 0.3)
        .env(0, 0.1, 1.0, 1.0, 1.0)
        .lfo(0, "4 bars", 0.25)
        .lfo_mode(0, 2.0)
        .preset_shape(0, "Ramp up")
        .route("LFO 1", "Osc 1 position", 1.0)
        .route("LFO 1", "Filter 1 cutoff", 0.75)
        .route("LFO 1", "Pitch", 0.5)
        .route("LFO 1", "Noise level", 0.8)
        .set(p::VOLUME, 0.35)
        .mac(1, "LFO 1 rate", 0.25)
        .mac(2, "Osc 1 detune", 0.4)
        .mac(3, "Filter 1 reso", 0.4)
        .done()
}

// ───────────────────────────── chip and glitch hop ─────────────────────────────

/// Pew: starts two octaves up and falls in a blink, crushed. Lasers,
/// enemy shots, a glitchy accent on the snare.
fn pew() -> &'static [(usize, f32)] {
    B::new()
        .table(0, "Pulse")
        .set(p::osc(0, p::POS), 0.5)
        .unison(0, 1, 0.0, 0.0)
        .set(p::osc(0, p::RAND), 0.0)
        .set(p::DIST_MODE, 4.0)
        .set(p::DIST_DRIVE, 0.35)
        .set(p::DIST_MIX, 0.6)
        .env(0, 0.001, 0.25, 0.0, 0.08)
        .env(1, 0.001, 0.14, 0.0, 0.1)
        .set(p::env(1, p::E_D_CURVE), 0.4)
        .route("Env 2", "Pitch", 1.0)
        .set(p::VOLUME, 0.8)
        .mac(1, "Drive", 0.4)
        .mac(2, "Osc 1 position", 0.4)
        .done()
}

/// The pickup chime: the note, then a fourth above a 16th later, ringing out.
fn coin() -> &'static [(usize, f32)] {
    B::new()
        .table(0, "Pulse")
        .set(p::osc(0, p::POS), 0.0)
        .unison(0, 1, 0.0, 0.0)
        .set(p::osc(0, p::RAND), 0.0)
        .env(0, 0.001, 0.6, 0.0, 0.25)
        .set(p::env(0, p::E_D_CURVE), 0.3)
        .lfo(0, "1/8", 4.0)
        .lfo_mode(0, 2.0)
        .shape(0, &[(0.0, 0.0, 0.0), (0.5, 0.0, 0.0), (0.5, 1.0, 0.0), (1.0, 1.0, 0.0)])
        .route("LFO 1", "Pitch", 5.0 / 24.0)
        .set(p::VOLUME, 0.8)
        .mac(1, "Osc 1 position", 0.45)
        .done()
}

/// Up a major chord's two octaves in half a beat and hold the top, wobbling:
/// level up, extra life, the drop is coming.
fn power_up() -> &'static [(usize, f32)] {
    B::new()
        .table(0, "Pulse")
        .set(p::osc(0, p::POS), 0.3)
        .unison(0, 1, 0.0, 0.0)
        .set(p::osc(0, p::RAND), 0.0)
        .set(p::DIST_MODE, 4.0)
        .set(p::DIST_DRIVE, 0.2)
        .set(p::DIST_MIX, 0.4)
        .env(0, 0.001, 1.0, 0.7, 0.2)
        .lfo(0, "1/2", 1.0)
        .lfo_mode(0, 2.0)
        .steps(0, &[0.0, 4.0 / 24.0, 7.0 / 24.0, 0.5, 16.0 / 24.0, 19.0 / 24.0, 1.0, 1.0])
        .route("LFO 1", "Pitch", 1.0)
        .lfo(1, "Free", 7.0)
        .preset_shape(1, "Triangle")
        .route("LFO 2", "Pitch", 0.012)
        .set(p::slot(1, p::S_BIPOLAR), 1.0)
        .set(p::VOLUME, 0.45)
        .mac(1, "Drive", 0.6)
        .mac(2, "Osc 1 position", 0.4)
        .done()
}

/// A rubber band: every note springs up from an octave below, overshoots, wobbles
/// into tune, and its vowel goes "oy" on the way. Bouncy, cartoonish.
fn boing() -> &'static [(usize, f32)] {
    // Bipolar pitch, ±12 st: y = ½ + semitones / 24.
    let st = |s: f32| 0.5 + s / 24.0;
    B::new()
        .table(0, "Vowels")
        .set(p::osc(0, p::POS), 0.2)
        .unison(0, 2, 0.06, 0.4)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .table(1, "Pulse")
        .set(p::osc(1, p::POS), 0.2)
        .unison(1, 1, 0.0, 0.0)
        .set(p::osc(1, p::LEVEL), 0.45)
        .filter(0, ft::FORMANT, 1200.0, 0.4)
        .set(p::filter(0, p::F_MIX), 0.6)
        .env(0, 0.002, 0.5, 0.75, 0.12)
        .lfo(0, "Free", 2.6)
        .lfo_mode(0, 2.0)
        .shape(
            0,
            &[
                (0.0, st(-12.0), 0.5),
                (0.25, st(3.0), -0.3),
                (0.45, st(-1.2), 0.3),
                (0.65, st(0.4), 0.0),
                (1.0, st(0.0), 0.0),
            ],
        )
        .route("LFO 1", "Pitch", 0.5)
        .set(p::slot(0, p::S_BIPOLAR), 1.0)
        .vibrato(25.0, 5.8, 0.5)
        .route("LFO 1", "Filter 1 vowel", 0.8)
        .route("LFO 1", "Osc 1 position", 0.5)
        .set(p::VOLUME, 1.0)
        .mono(0.05)
        .set(p::GLIDE_MODE, 1.0)
        .mac_via(1, "LFO 1", "Pitch", 0.25)
        .bi()
        .mac(2, "Filter 1 vowel", 0.4)
        .mac(3, "Vibrato depth", 0.35)
        .mac(4, "Filter 1 mix", 0.4)
        .done()
}

/// A voice without words: vowel table through a formant filter, "ah" when
/// soft and "ee" when hard, sliding between notes, vibrato blooming late.
fn sing() -> &'static [(usize, f32)] {
    B::new()
        .table(0, "Vowels")
        .set(p::osc(0, p::POS), 0.35)
        .unison(0, 3, 0.1, 0.6)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .set(p::osc(1, p::POS), SAW)
        .unison(1, 1, 0.0, 0.0)
        .set(p::osc(1, p::LEVEL), 0.3)
        .filter(0, ft::FORMANT, 1000.0, 0.5)
        .set(p::filter(0, p::F_VOWEL), 0.25)
        .set(p::filter(0, p::F_MIX), 0.85)
        .filter(1, ft::LOW12, 7000.0, 0.1)
        .env(0, 0.03, 0.6, 0.9, 0.3)
        .vibrato(30.0, 5.2, 0.6)
        .route("Velocity", "Filter 1 vowel", 0.55)
        .route("Velocity", "Osc 1 position", 0.4)
        .route_via("LFO 1", "Filter 1 vowel", 0.08, "Env 2")
        .set(p::VOLUME, 1.9)
        .mono(0.09)
        .mac(1, "Filter 1 vowel", 0.5)
        .mac(2, "Vibrato depth", 0.35)
        .mac(3, "Osc 1 position", 0.4)
        .mac(4, "Osc 2 level", 1.0)
        .done()
}

/// Big festival saw that scoops up into every note from a semitone below and
/// always glides: the sound of a lead that's "singing" the melody.
fn scoop_saw() -> &'static [(usize, f32)] {
    B::new()
        .unison(0, 7, 0.28, 0.9)
        .set(p::osc(0, p::BLEND), 0.8)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .table(1, "Pulse")
        .set(p::osc(1, p::POS), 0.0)
        .octave(1, -1)
        .unison(1, 1, 0.0, 0.0)
        .set(p::osc(1, p::LEVEL), 0.4)
        .filter(0, ft::LOW24, 3000.0, 0.2)
        .set(p::filter(0, p::F_KEY), 0.4)
        .env(0, 0.003, 0.5, 0.85, 0.25)
        .env(1, 0.001, 0.4, 0.3, 0.3)
        .env(2, 0.001, 0.09, 0.0, 0.1)
        .set(p::env(2, p::E_D_CURVE), 0.0)
        .route("Env 2", "Filter 1 cutoff", 0.35)
        .route("Env 3", "Pitch", -1.5 / 24.0)
        .vibrato(18.0, 6.0, 0.35)
        .set(p::VOLUME, 0.4)
        .mono(0.08)
        .set(p::GLIDE_MODE, 1.0)
        .mac_via(1, "Env 3", "Pitch", -2.5 / 24.0)
        .mac(2, "Vibrato depth", 0.35)
        .mac(3, "Filter 1 cutoff", 0.35)
        .mac(4, "Osc 1 detune", 0.35)
        .done()
}

/// A dubstep screech: hard sync tearing up and down on triplet 16ths, the
/// note itself rising an octave as it starts, clipped hard. Macro 1 = rip.
fn screech() -> &'static [(usize, f32)] {
    B::new()
        .set(p::osc(0, p::POS), SAW)
        .unison(0, 3, 0.18, 0.6)
        .set(p::osc(0, p::WARP_MODE), 3.0)
        .set(p::osc(0, p::WARP), 0.35)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .table(1, "Growl")
        .set(p::osc(1, p::POS), 0.7)
        .set(p::osc(1, p::LEVEL), 0.35)
        .set(p::DIST_MODE, 2.0)
        .set(p::DIST_DRIVE, 0.55)
        .filter(0, ft::BAND, 2500.0, 0.45)
        .set(p::filter(0, p::F_MIX), 0.6)
        .env(0, 0.002, 0.4, 0.9, 0.1)
        .env(1, 0.12, 0.2, 1.0, 0.1)
        .set(p::env(1, p::E_A_CURVE), -0.6)
        .lfo(0, "1/16 T", 6.0)
        .lfo_mode(0, 1.0)
        .shape(0, &[(0.0, 0.0, 0.5), (0.5, 1.0, 0.5), (1.0, 0.0, 0.0)])
        .route("LFO 1", "Osc 1 warp", 0.5)
        .route("LFO 1", "Filter 1 cutoff", 0.3)
        .route("Env 2", "Pitch", 0.5)
        .route("Macro 1", "Osc 1 warp", 0.4)
        .route("Macro 1", "Drive", 0.3)
        .set(p::VOLUME, 0.25)
        .mono(0.03)
        .mac(2, "LFO 1 rate", 0.25)
        .mac(3, "Filter 1 cutoff", 0.3)
        .mac(4, "Vibrato depth", 0.5)
        .done()
}

/// Glitch hop's funk bass: every note says "dwow", the filter swelling open
/// and falling back, wider the harder you play; slides between tied notes.
fn funk_wah() -> &'static [(usize, f32)] {
    B::new()
        .set(p::osc(0, p::POS), 0.85)
        .unison(0, 2, 0.06, 0.2)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .set(p::osc(1, p::POS), SAW)
        .octave(1, -1)
        .unison(1, 1, 0.0, 0.0)
        .set(p::osc(1, p::LEVEL), 0.45)
        .set(p::SUB_ON, 1.0)
        .set(p::SUB_LEVEL, 0.5)
        .set(p::DIST_MODE, 1.0)
        .set(p::DIST_DRIVE, 0.3)
        .filter(0, ft::LOW12, 220.0, 0.6)
        .set(p::filter(0, p::F_KEY), 0.5)
        .env(0, 0.002, 0.4, 0.8, 0.08)
        .env(1, 0.035, 0.28, 0.1, 0.12)
        .set(p::env(1, p::E_A_CURVE), 0.3)
        .route_via("Env 2", "Filter 1 cutoff", 0.55, "Velocity")
        .route("Env 2", "Filter 1 cutoff", 0.15)
        .set(p::VOLUME, 0.22)
        .mono(0.05)
        .mac_via(1, "Env 2", "Filter 1 cutoff", 0.3)
        .mac(2, "Filter 1 reso", 0.2)
        .mac(3, "Drive", 0.5)
        .mac(4, "Sub level", 0.8)
        .done()
}

/// Holds its growl for a beat, then dives an octave like a plane falling out
/// of the sky. Long notes end in a crash; short ones never get there.
fn dive_bomb() -> &'static [(usize, f32)] {
    B::new()
        .table(0, "Growl")
        .set(p::osc(0, p::POS), 0.45)
        .unison(0, 3, 0.12, 0.4)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .set(p::osc(1, p::POS), 1.0)
        .octave(1, -1)
        .unison(1, 1, 0.0, 0.0)
        .set(p::osc(1, p::LEVEL), 0.4)
        .set(p::SUB_ON, 1.0)
        .set(p::SUB_LEVEL, 0.5)
        .set(p::DIST_MODE, 3.0)
        .set(p::DIST_DRIVE, 0.4)
        .set(p::DIST_MIX, 0.6)
        .filter(0, ft::LOW24, 2500.0, 0.3)
        .env(0, 0.002, 0.5, 1.0, 0.1)
        .lfo(0, "1/2", 1.0)
        .lfo_mode(0, 2.0)
        .shape(0, &[(0.0, 0.0, 0.0), (0.5, 0.0, -0.7), (1.0, 1.0, 0.0)])
        .route("LFO 1", "Pitch", -0.5)
        .route("LFO 1", "Osc 1 position", 0.5)
        .route("LFO 1", "Filter 1 cutoff", -0.2)
        .set(p::VOLUME, 0.35)
        .mono(0.03)
        .mac(1, "Drive", 0.45)
        .mac(2, "Filter 1 cutoff", 0.3)
        .mac(3, "Osc 1 position", 0.4)
        .mac_via(4, "LFO 1", "Pitch", -0.5)
        .done()
}

/// A bass that plays its own rhythm: one held note comes out as a syncopated
/// 16th groove (locked to the bar), the steps alternating dark and bright.
fn gated_chop() -> &'static [(usize, f32)] {
    B::new()
        .table(0, "Digital")
        .set(p::osc(0, p::POS), 0.2)
        .unison(0, 2, 0.06, 0.3)
        .set(p::SUB_ON, 1.0)
        .set(p::SUB_SHAPE, 1.0)
        .set(p::SUB_LEVEL, 0.45)
        .set(p::DIST_MODE, 1.0)
        .set(p::DIST_DRIVE, 0.35)
        .filter(0, ft::LOW24, 900.0, 0.35)
        .env(0, 0.002, 0.5, 1.0, 0.06)
        .gate(0, "x.xx .x.x x..x .xx.")
        .lfo(1, "1/8", 2.0)
        .preset_shape(1, "Square")
        .route("LFO 2", "Filter 1 cutoff", 0.25)
        .route("LFO 2", "Osc 1 position", 0.4)
        .set(p::VOLUME, 0.32)
        .mono(0.0)
        .mac(1, "Filter 1 cutoff", 0.4)
        .mac(2, "Drive", 0.5)
        .mac(3, "LFO 2 rate", 0.25)
        .mac(4, "Sub level", 0.8)
        .done()
}

/// Held chords that come out chopped into a bouncy 16th pattern, locked to
/// the bar: wide saws, the gate's edges soft enough not to click.
fn gated_chords() -> &'static [(usize, f32)] {
    B::new()
        .unison(0, 7, 0.25, 1.0)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .table(1, "Pulse")
        .set(p::osc(1, p::POS), 0.3)
        .octave(1, 1)
        .unison(1, 3, 0.15, 1.0)
        .set(p::osc(1, p::LEVEL), 0.3)
        .filter(0, ft::LOW12, 6000.0, 0.15)
        .filter(1, ft::HIGH12, 180.0, 0.1)
        .env(0, 0.005, 1.0, 1.0, 0.3)
        .gate(0, "x.xx x.x. xx.x x.xx")
        .set(p::VOLUME, 0.35)
        .mac(1, "Osc 1 detune", 0.4)
        .mac(2, "Osc 2 level", 1.0)
        .mac_drive(3, 0.5)
        .done()
}

/// Glassy plinks that land somewhere new in the stereo field every time: an
/// FM frame through a comb tuned to the note, gone in a blink.
fn plink() -> &'static [(usize, f32)] {
    B::new()
        .table(0, "FM")
        .set(p::osc(0, p::POS), 0.55)
        .unison(0, 1, 0.0, 0.0)
        .set(p::osc(0, p::RAND), 0.0)
        .set(p::osc(1, p::OSC_ON), 1.0)
        .set(p::osc(1, p::POS), 0.0)
        .octave(1, 2)
        .unison(1, 1, 0.0, 0.0)
        .set(p::osc(1, p::LEVEL), 0.35)
        .filter(0, ft::COMB_PLUS, 440.0, 0.7)
        .set(p::filter(0, p::F_KEY), 1.0)
        .set(p::filter(0, p::F_MIX), 0.5)
        .env(0, 0.001, 0.22, 0.0, 0.18)
        .set(p::env(0, p::E_D_CURVE), 0.8)
        .route("Random", "Pan", 0.9)
        .set(p::slot(0, p::S_BIPOLAR), 1.0)
        .route("Random", "Osc 1 position", 0.3)
        .set(p::VOLUME, 0.7)
        .mac(1, "Filter 1 mix", 0.5)
        .mac(2, "Filter 1 reso", 0.3)
        .mac(3, "Osc 1 position", 0.4)
        .done()
}

/// The opposite of the riser: falls three octaves over two bars, its wave
/// bending and filtering away. The breath before a drop.
fn downlifter() -> &'static [(usize, f32)] {
    B::new()
        .table(0, "Sweep")
        .set(p::osc(0, p::POS), 1.0)
        .unison(0, 7, 0.3, 1.0)
        .set(p::osc(0, p::WARP_MODE), 1.0)
        .set(p::NOISE_ON, 1.0)
        .set(p::NOISE_COLOR, 0.3)
        .set(p::NOISE_LEVEL, 0.3)
        .filter(0, ft::LOW12, 12_000.0, 0.25)
        .env(0, 0.005, 1.0, 1.0, 0.8)
        .lfo(0, "2 bars", 0.5)
        .lfo_mode(0, 2.0)
        .shape(0, &[(0.0, 0.0, -0.5), (1.0, 1.0, 0.0)])
        .route("LFO 1", "Pitch", -1.0)
        .route("LFO 1", "Filter 1 cutoff", -0.6)
        .route("LFO 1", "Osc 1 warp", 0.6)
        .route("LFO 1", "Osc 1 position", -0.8)
        .route("LFO 1", "Noise level", -0.8)
        .set(p::VOLUME, 0.35)
        .mac(1, "Osc 1 warp", 0.4)
        .mac(2, "Noise level", 1.0)
        .done()
}
