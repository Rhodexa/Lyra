//! # lyra-plugin
//!
//! The ONE interface every sound unit in Lyra implements: built-in drums,
//! synths, effects — and later, CLAP plugins wrapped to look the same.
//!
//! ## The real-time rule
//! [`Plugin::process`] runs on the audio thread. Treat it like an interrupt
//! handler on a microcontroller: it must never allocate memory, lock a mutex,
//! touch files, print, or wait on anything. Do all of that in `new()` or
//! `activate()`, which run on the UI thread.
//!
//! ## Parameters
//! Parameters are plain `f32`s in their *real* units (Hz, seconds, 0..1 ...).
//! A parameter's `id` equals its index in [`Plugin::params`], and projects
//! save knob values in that order, so **ids are forever**: a new parameter
//! goes at the *end* of the table (the editor's groups decide where it
//! shows), and a retired one keeps its slot. A plugin's `id` string is
//! forever too: saved projects find their instruments by it. The catalog's
//! `params.lock` test holds both to that.

/// Which note an event is about, like CLAP's `note_id`: the host numbers
/// every note it plays, and its on and off carry the same number, so two
/// notes on one key (or a forecast and the note itself, see
/// [`UpcomingNote`]) can't be confused. Notes the host can't number (played
/// live) carry [`NO_ID`]; match those by key.
pub type NoteId = u32;

/// "No id" (CLAP's -1): match the note by its key.
pub const NO_ID: NoteId = u32::MAX;

/// Something that happens to a plugin at a precise sample inside a block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    NoteOn {
        key: u8,
        velocity: f32,
        id: NoteId,
    },
    NoteOff {
        key: u8,
        id: NoteId,
    },
    /// Silence everything quickly (transport stop, choke groups, panic).
    AllNotesOff,
    /// A note expression, like CLAP's `CLAP_EVENT_NOTE_EXPRESSION`: one
    /// sounding note (`id`, its `key`) gets a new value for one of its own
    /// expressions. The host draws the curve and sends values as it goes
    /// (every block while it moves); the plugin follows them, smoothing.
    /// Every expression starts at its neutral value with each new note.
    /// Plugins that don't know an expression ignore it.
    NoteExpression {
        id: NoteId,
        key: u8,
        expression: Expression,
        value: f32,
    },
}

/// What a note expression changes (CLAP's note expression ids, with their
/// ranges and neutral values).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expression {
    /// Gain, 0..4 (linear; 1 neutral).
    Volume,
    /// 0 left, 0.5 centre (neutral), 1 right.
    Pan,
    /// Pitch offset in semitones, -120..120 (0 neutral). Bends drawn in the
    /// piano roll arrive as this.
    Tuning,
    /// 0..1 (0 neutral).
    Vibrato,
    /// 0..1.
    Expression,
    /// 0..1.
    Brightness,
    /// 0..1.
    Pressure,
}

impl Event {
    /// A note-on without an id (a live note).
    pub const fn note_on(key: u8, velocity: f32) -> Self {
        Self::NoteOn { key, velocity, id: NO_ID }
    }

    /// A note-off without an id (a live note).
    pub const fn note_off(key: u8) -> Self {
        Self::NoteOff { key, id: NO_ID }
    }
}

/// A note the host knows is coming: the `lyra.note-lookahead` extension
/// (see [`Plugin::note_lookahead`]). CLAP has no such thing, but allows
/// custom extensions; a plugin that needs one second of the future and
/// doesn't get it delays itself instead and says so ([`Plugin::latency`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UpcomingNote {
    /// Seconds from the first sample of this block to its start (at the
    /// current tempo). Under one block = it starts in this block, and its
    /// note-on is in this block's events too.
    pub start: f64,
    /// Seconds, at the current tempo.
    pub len: f64,
    pub key: u8,
    pub velocity: f32,
    /// The id its note-on and note-off will carry.
    pub id: NoteId,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimedEvent {
    /// Sample offset inside the current block (0 = first sample).
    pub offset: u32,
    pub event: Event,
}

/// A plugin as Lyra lists it: everything known about it before making one.
/// Each plugin crate exports its own entries (`PLUGINS`); `lyra-catalog`
/// gathers them.
pub struct PluginInfo {
    /// Stable id saved in project files. Never rename one.
    pub id: &'static str,
    pub name: &'static str,
    /// Instruments: melodic ones live in the piano roll, the others (drums)
    /// play one-shots. Effects: false.
    pub melodic: bool,
    pub params: &'static [ParamInfo],
    /// Editor layout (empty = one flat group).
    pub groups: &'static [ParamGroup],
    pub presets: &'static [Preset],
    /// Makes one. UI thread only (it allocates).
    pub create: fn() -> Box<dyn Plugin>,
}

/// A named starting point: its name, and the parameters (id, value) that
/// differ from the defaults.
pub type Preset = (&'static str, &'static [(usize, f32)]);

/// Decibels to a linear gain (0 dB = 1).
pub fn db_to_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// A linear gain to decibels (silence comes out as -120 dB, not -inf).
pub fn gain_to_db(gain: f32) -> f32 {
    20.0 * gain.max(1e-6).log10()
}

/// How a knob maps its 0..1 travel onto a parameter's range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curve {
    Linear,
    /// For frequencies and times: equal knob travel = equal *ratio*. `min` must be > 0.
    Exponential,
    /// For volumes (a linear gain, `min` 0): a console fader's feel,
    /// `gain = max × travel³`. Most of the travel is the range you mix in;
    /// with `max` = 2 (+6 dB), unity sits at 79 % and −20 dB near 37 %.
    /// Also for depths that matter most near zero (vibrato in cents).
    Fader,
}

/// A fader's travel (0..1) to a linear gain, for [`Curve::Fader`].
pub fn fader_gain(travel: f32, max: f32) -> f32 {
    let t = travel.clamp(0.0, 1.0);
    max * t * t * t
}

/// A linear gain to a fader's travel (0..1), for [`Curve::Fader`].
pub fn fader_travel(gain: f32, max: f32) -> f32 {
    (gain.max(0.0) / max).cbrt().min(1.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParamInfo {
    pub id: u32,
    pub name: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    /// "Hz", "s", "%", "pan", "st" (semitones), "gain" (linear, shown in dB),
    /// "#" (a whole number) or "" — display only.
    pub unit: &'static str,
    pub curve: Curve,
    /// Non-empty = a choice parameter: the value is an index into these labels.
    pub labels: &'static [&'static str],
}

impl ParamInfo {
    pub const fn new(
        id: u32,
        name: &'static str,
        min: f32,
        max: f32,
        default: f32,
        unit: &'static str,
        curve: Curve,
    ) -> Self {
        Self { id, name, min, max, default, unit, curve, labels: &[] }
    }

    /// A parameter that picks one of `labels` (value = index).
    pub const fn choice(id: u32, name: &'static str, labels: &'static [&'static str], default: u32) -> Self {
        Self {
            id,
            name,
            min: 0.0,
            max: (labels.len() - 1) as f32,
            default: default as f32,
            unit: "",
            curve: Curve::Linear,
            labels,
        }
    }

    pub fn is_choice(&self) -> bool {
        !self.labels.is_empty()
    }

    /// Real value -> knob position (0..1).
    pub fn to_normalized(&self, value: f32) -> f32 {
        let v = value.clamp(self.min, self.max);
        match self.curve {
            Curve::Linear => (v - self.min) / (self.max - self.min),
            Curve::Exponential => (v / self.min).ln() / (self.max / self.min).ln(),
            Curve::Fader => fader_travel(v, self.max),
        }
    }

    /// Knob position (0..1) -> real value.
    pub fn from_normalized(&self, n: f32) -> f32 {
        let n = n.clamp(0.0, 1.0);
        let v = match self.curve {
            Curve::Linear => self.min + n * (self.max - self.min),
            Curve::Exponential => self.min * (self.max / self.min).powf(n),
            Curve::Fader => fader_gain(n, self.max),
        };
        if self.is_choice() {
            v.round()
        } else {
            v
        }
    }

    /// True for parameters centred on zero (pan, detune...): knobs draw from the middle.
    pub fn is_bipolar(&self) -> bool {
        self.min < 0.0 && self.max > 0.0
    }

    /// Human-readable value, e.g. "1.20 kHz", "45 ms", "L 30".
    pub fn format(&self, v: f32) -> String {
        if self.is_choice() {
            let i = (v.round().max(0.0) as usize).min(self.labels.len() - 1);
            return self.labels[i].to_string();
        }
        match self.unit {
            "Hz" if v >= 1000.0 => format!("{:.2} kHz", v / 1000.0),
            "Hz" => format!("{v:.0} Hz"),
            "s" if v < 1.0 => format!("{:.0} ms", v * 1000.0),
            "s" => format!("{v:.2} s"),
            "%" => format!("{:.0}%", v * 100.0),
            "st" => format!("{v:+.0} st"),
            "ct" => format!("{v:+.0} ct"),
            "oct" => format!("{v:+.2} oct"),
            "dB" => format!("{v:+.1} dB"),
            "#" => format!("{:.0}", v.round()),
            // A linear gain, shown as what it does.
            "gain" if v <= 1e-5 => "−inf dB".to_string(),
            "gain" => format!("{:+.1} dB", gain_to_db(v)),
            "pan" if v.abs() < 0.01 => "Centre".to_string(),
            "pan" if v < 0.0 => format!("L {:.0}", -v * 100.0),
            "pan" => format!("R {:.0}", v * 100.0),
            "note" => {
                const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
                let k = v.round().clamp(0.0, 127.0) as i32;
                format!("{}{}", NAMES[k as usize % 12], k / 12 - 1)
            }
            _ => format!("{v:.2}"),
        }
    }
}

/// A titled run of parameters, for laying out an editor ("Filter": ids 6..11).
#[derive(Clone, Debug)]
pub struct ParamGroup {
    pub name: &'static str,
    pub ids: std::ops::Range<u32>,
}

/// Where the song is, given to plugins before each block (see [`Plugin::transport`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Transport {
    pub tempo: f64,
    pub playing: bool,
    /// Position at the start of this block, in ticks (96 per quarter note).
    pub position: f64,
}

/// Everything a plugin gets for one block of audio.
///
/// * **Instruments** must overwrite every sample of `out_l` / `out_r`.
/// * **Effects** process *in place*: the buffers arrive holding the input
///   signal, and the effect writes its result back into them.
pub struct ProcessContext<'a> {
    pub sample_rate: f32,
    /// Sorted by `offset`.
    pub events: &'a [TimedEvent],
    /// Output buffers (input too, for effects — see above).
    pub out_l: &'a mut [f32],
    pub out_r: &'a mut [f32],
}

/// Decoded audio, ready to play: one buffer per side (a mono file has the
/// same samples in both). Shared between the UI and audio threads by `Arc`;
/// decoded on the UI thread, never on the audio thread.
#[derive(Debug, Default)]
pub struct SampleData {
    pub sample_rate: f32,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
}

impl SampleData {
    pub fn len(&self) -> usize {
        self.left.len()
    }
    pub fn is_empty(&self) -> bool {
        self.left.is_empty()
    }
    pub fn seconds(&self) -> f32 {
        self.len() as f32 / self.sample_rate.max(1.0)
    }
}

pub trait Plugin: Send {
    fn name(&self) -> &'static str;
    fn params(&self) -> &'static [ParamInfo];
    /// Optional layout hint for editors: named groups of parameter ids.
    fn groups(&self) -> &'static [ParamGroup] {
        &[]
    }
    fn set_param(&mut self, id: u32, value: f32);
    /// Called on the UI thread before the plugin is handed to the audio thread.
    fn activate(&mut self, sample_rate: f32);
    /// REAL-TIME. See the module docs.
    fn process(&mut self, ctx: ProcessContext<'_>);
    /// REAL-TIME. Tempo and song position, called right before `process`,
    /// for instruments and effects alike. Tempo-synced plugins (delays,
    /// sidechain pumps, synced LFOs) override this.
    fn transport(&mut self, _transport: Transport) {}
    /// Give the plugin a sample to play (samplers). Called on the UI thread,
    /// before the plugin goes to the audio thread. Others ignore it.
    fn set_sample(&mut self, _sample: std::sync::Arc<SampleData>) {}
    /// What the sound is doing, for the plugin's own editor (the playing
    /// wavetable frame, LFO playheads, live modulation…): an object the audio
    /// thread updates with atomics, never locks. Asked once, on the UI thread,
    /// when the plugin is made; the editor downcasts it. Most plugins have
    /// none. (A CLAP plugin's GUI talks to its DSP inside the plugin; this is
    /// the same thing for editors Lyra draws itself.)
    fn telemetry(&self) -> Option<std::sync::Arc<dyn std::any::Any + Send + Sync>> {
        None
    }
    /// Extension `lyra.note-lookahead`: how many seconds of upcoming notes
    /// this plugin wants to see (0, the default: none). Asked once, after
    /// `activate`, on the UI thread.
    fn note_lookahead(&self) -> f64 {
        0.0
    }
    /// REAL-TIME. Extension `lyra.note-lookahead`: for plugins that asked,
    /// called right before every `process` with every sequenced note
    /// starting within the look-ahead, in start order: a complete, fresh list
    /// each block (empty while stopped), so edits show up at once. It is a
    /// **forecast**: the events in `process` stay the truth. A forecast note
    /// can still be deleted before it starts, and live notes are never
    /// forecast.
    fn upcoming(&mut self, _notes: &[UpcomingNote]) {}
    /// `clap.latency`: how many samples late this plugin's output is (a
    /// plugin that needs look-ahead and isn't given it delays itself).
    /// Lyra doesn't compensate yet; it gives look-ahead instead.
    fn latency(&self) -> u32 {
        0
    }
}

/// Default values of a parameter list, in id order.
pub fn default_params(params: &[ParamInfo]) -> Vec<f32> {
    params.iter().map(|p| p.default).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fader_taper_round_trips_and_puts_unity_high() {
        for k in 0..=100 {
            let t = k as f32 / 100.0;
            assert!((fader_travel(fader_gain(t, 2.0), 2.0) - t).abs() < 1e-5, "travel {t}");
        }
        // With +6 dB at the top: unity at ~79 %, −20 dB at ~37 %, silence at 0.
        assert!((fader_travel(1.0, 2.0) - 0.7937).abs() < 1e-3);
        assert!((fader_travel(db_to_gain(-20.0), 2.0) - 0.3684).abs() < 1e-3);
        assert_eq!(fader_gain(0.0, 2.0), 0.0);
        let p = ParamInfo::new(0, "Volume", 0.0, 2.0, 1.0, "gain", Curve::Fader);
        assert_eq!(p.format(1.0), "+0.0 dB");
        assert_eq!(p.format(0.0), "−inf dB");
        assert_eq!(p.from_normalized(1.0), 2.0);
    }
}
