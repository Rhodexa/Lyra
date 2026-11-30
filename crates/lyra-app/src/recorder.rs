//! The Recorder: a scratch tape.
//!
//! One tape for the whole app, in memory. **Record** runs it, **Pause**
//! stops it (Record again carries on at the end), **Clear** throws it away.
//! Nothing is a file until you keep it: *Send to arranger* writes it as a
//! WAV and places a clip, *Append to clip* adds it to the end of the audio
//! clip that's open (as a new version of its file). Either one *moves* the
//! take: the tape is empty again afterwards, ready for the next. The tape and the song
//! know nothing about each other: play the song or don't, either way.
//!
//! **Wait for sound**: Record arms the tape, and it starts by itself when
//! the input gets louder than the threshold (the line on the meter). The
//! last [`PREROLL`] seconds before that come along, so the first soft
//! consonant isn't cut off.
//!
//! **Dry.** The tape keeps the raw input, untouched.
//!
//! **How the samples travel.** The input device's callback only pushes
//! samples into a lock-free FIFO. A small worker thread empties it every
//! few milliseconds onto the tape (behind a mutex the UI locks briefly to
//! draw), so nothing is lost while the window is hidden and the UI isn't
//! drawing. The input is open only while the Recorder tab is on screen or
//! the tape is running.
//!
//! **Safety copy.** Once a minute of recording has piled up, the worker
//! appends that minute to `$XDG_DATA_HOME/lyra/tape.wav` (one small write a
//! minute, never per press). Clear deletes it. If Lyra stops without
//! clearing, the next start puts that tape back.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// Seconds kept from before "wait for sound" fires.
pub const PREROLL: f32 = 0.3;
/// Frames summarised by one waveform column.
pub const PEAK_FRAMES: usize = 256;
/// Frames of new tape before the worker appends them to the safety file.
const SAFETY_SECONDS: usize = 60;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    /// Not taking anything (the tape may hold a paused recording).
    Stopped,
    /// Armed: starts by itself at the first sound over the threshold.
    Waiting,
    Recording,
}

/// The recording: stereo (a mono input fills both sides the same).
#[derive(Default)]
pub struct Tape {
    pub rate: u32,
    /// Whether the input had more than one channel (a mono input is written mono).
    pub stereo: bool,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    /// (lowest, highest) of every [`PEAK_FRAMES`] frames, both sides together.
    pub peaks: Vec<(f32, f32)>,
}

impl Tape {
    pub fn frames(&self) -> usize {
        self.left.len()
    }

    pub fn seconds(&self) -> f64 {
        self.frames() as f64 / self.rate.max(1) as f64
    }

    fn push(&mut self, l: f32, r: f32) {
        if self.left.len().is_multiple_of(PEAK_FRAMES) {
            self.peaks.push((f32::MAX, f32::MIN));
        }
        self.left.push(l);
        self.right.push(r);
        let p = self.peaks.last_mut().expect("pushed above");
        *p = (p.0.min(l.min(r)), p.1.max(l.max(r)));
    }

    fn clear(&mut self) {
        self.left.clear();
        self.right.clear();
        self.peaks.clear();
    }

    /// The tape as a sample, to play or to write.
    pub fn sample(&self) -> lyra_plugin::SampleData {
        lyra_plugin::SampleData { sample_rate: self.rate as f32, left: self.left.clone(), right: self.right.clone() }
    }
}

impl crate::waveform::Levels for Tape {
    /// Lowest and highest sample between frames `a` and `b`: from the summary
    /// for wide spans, from the samples themselves when zoomed in close.
    fn range(&self, a: f64, b: f64) -> Option<(f32, f32)> {
        let frames = self.frames();
        let (a, b) = (a.max(0.0), b.min(frames as f64));
        if a >= frames as f64 || b <= 0.0 || b < a {
            return None;
        }
        let (i0, i1) = (a as usize, (b.ceil() as usize).max(a as usize + 1).min(frames));
        let fold = |it: &mut dyn Iterator<Item = (f32, f32)>| {
            it.fold((f32::MAX, f32::MIN), |(lo, hi), (x, y)| (lo.min(x), hi.max(y)))
        };
        Some(if i1 - i0 >= PEAK_FRAMES * 2 {
            fold(&mut self.peaks[i0 / PEAK_FRAMES..i1.div_ceil(PEAK_FRAMES).min(self.peaks.len())].iter().copied())
        } else {
            fold(&mut (i0..i1).map(|i| (self.left[i].min(self.right[i]), self.left[i].max(self.right[i]))))
        })
    }
}

/// What the worker and the UI share.
pub struct Shared {
    pub tape: Tape,
    pub state: State,
    pub wait_for_sound: bool,
    /// The trigger level for "wait for sound", as a linear peak (0–1).
    pub threshold: f32,
    /// The input's peak level lately (decays), for the meter.
    pub level: f32,
    /// The last [`PREROLL`] seconds of input while waiting.
    preroll: VecDeque<(f32, f32)>,
    /// Frames of the tape already in the safety file.
    safe: usize,
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            tape: Tape::default(),
            state: State::Stopped,
            wait_for_sound: false,
            threshold: 0.06, // about -24 dBFS: a voice, not the room
            level: 0.0,
            preroll: VecDeque::new(),
            safe: 0,
        }
    }
}

impl Shared {
    /// Take a chunk of input (interleaved, `channels` wide, at `rate`).
    /// This is the whole state machine; it runs on the worker thread.
    pub fn take(&mut self, chunk: &[f32], channels: usize, rate: u32) {
        let ch = channels.max(1);
        if self.tape.frames() == 0 {
            (self.tape.rate, self.tape.stereo) = (rate, ch > 1);
        }
        let mut peak = 0.0f32;
        let keep = (PREROLL * rate as f32) as usize;
        for frame in chunk.chunks_exact(ch) {
            let (l, r) = (frame[0], if ch > 1 { frame[1] } else { frame[0] });
            peak = peak.max(l.abs()).max(r.abs());
            match self.state {
                State::Stopped => {}
                State::Waiting => {
                    if l.abs().max(r.abs()) >= self.threshold {
                        // Here it starts: the pre-roll first, then this frame on.
                        self.state = State::Recording;
                        for (pl, pr) in self.preroll.drain(..) {
                            self.tape.push(pl, pr);
                        }
                        self.tape.push(l, r);
                    } else {
                        self.preroll.push_back((l, r));
                        if self.preroll.len() > keep {
                            self.preroll.pop_front();
                        }
                    }
                }
                State::Recording => self.tape.push(l, r),
            }
        }
        // The meter falls back slowly, so short peaks stay readable.
        self.level = peak.max(self.level * 0.9);
    }

    pub fn record(&mut self) {
        self.preroll.clear();
        self.state = if self.wait_for_sound { State::Waiting } else { State::Recording };
    }

    pub fn pause(&mut self) {
        self.state = State::Stopped;
    }

    pub fn clear(&mut self) {
        self.tape.clear();
        self.preroll.clear();
        self.state = State::Stopped;
        self.safe = 0;
        let _ = std::fs::remove_file(safety_path());
    }
}

/// The open input device and the worker emptying it.
struct Input {
    _stream: cpal::Stream,
    name: String,
    stop: Arc<AtomicBool>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Input {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

pub struct Recorder {
    pub shared: Arc<Mutex<Shared>>,
    /// The input device picked (None = the system's default).
    pub device: Option<String>,
    input: Option<Input>,
    /// Why the input couldn't open, if it couldn't.
    pub error: Option<String>,
    /// The start of a kept recording's file name ("Recording 2026-11-23 21.04").
    pub prefix: String,
    /// What the user asked for this frame (the app does the file work).
    pub ask: Option<Ask>,
    /// The input devices, listed once (asking the system is slow).
    device_list: Option<Vec<String>>,
    /// The mixer insert the tape plays into (0 = master): what you hear it
    /// through, and where a sent take plays.
    pub track: usize,
    /// The meter as drawn: eased, so it reads calmly.
    shown_level: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ask {
    /// Write the tape and place it on the arrangement.
    SendToArranger,
    /// Add the tape to the end of the open audio clip.
    Append,
}

impl Default for Recorder {
    fn default() -> Self {
        Self {
            shared: Arc::default(),
            device: None,
            input: None,
            error: None,
            prefix: "Recording".to_string(),
            ask: None,
            device_list: None,
            track: 0,
            shown_level: 0.0,
        }
    }
}

impl Recorder {
    /// Once per frame: open the input while the tab is shown or the tape is
    /// running, close it otherwise (the microphone is never open for nothing).
    pub fn poll(&mut self, tab_shown: bool) {
        let running = self.shared.lock().is_ok_and(|s| s.state != State::Stopped);
        let want = tab_shown || running;
        let name = self.device.clone().unwrap_or_default();
        if !want || self.input.as_ref().is_some_and(|i| i.name != name) {
            self.input = None; // closes the stream and stops the worker
        }
        if want && self.input.is_none() && self.error.is_none() {
            match open(self.device.as_deref(), self.shared.clone()) {
                Ok(input) => self.input = Some(input),
                Err(e) => {
                    self.error = Some(e);
                    self.shared.lock().unwrap_or_else(|e| e.into_inner()).pause();
                }
            }
        }
    }

    /// Pick another input device (only while the tape is empty: one tape, one rate).
    pub fn set_device(&mut self, name: Option<String>) {
        self.device = name;
        self.error = None;
    }

    /// The input devices there are, by name.
    pub fn devices() -> Vec<String> {
        cpal::default_host().input_devices().map(|d| d.filter_map(|d| d.name().ok()).collect()).unwrap_or_default()
    }

    /// At start: a tape left over from last time (Lyra stopped without Clear).
    pub fn recover(&mut self) -> Option<f64> {
        let data = crate::samples::decode(&safety_path()).ok()?;
        let mut s = self.shared.lock().ok()?;
        s.tape.rate = data.sample_rate as u32;
        s.tape.stereo = data.left != data.right;
        for (l, r) in data.left.iter().zip(&data.right) {
            s.tape.push(*l, *r);
        }
        s.safe = s.tape.frames();
        Some(s.tape.seconds())
    }
}

/// Where the safety copy lives.
fn safety_path() -> PathBuf {
    crate::files::data_dir().join("tape.wav")
}

/// Appends the tape's newest whole minute(s) to the safety file. Worker thread.
fn keep_safe(s: &mut Shared) {
    let rate = s.tape.rate.max(1) as usize;
    if s.tape.frames() - s.safe < SAFETY_SECONDS * rate {
        return;
    }
    let path = safety_path();
    let spec = spec(&s.tape);
    let writer = if s.safe > 0 && path.exists() {
        hound::WavWriter::append(&path)
    } else {
        let _ = std::fs::create_dir_all(crate::files::data_dir());
        hound::WavWriter::create(&path, spec)
    };
    let Ok(mut w) = writer else { return };
    let (from, to) = (s.safe, s.tape.frames());
    let ok = write_frames(&mut w, &s.tape, from, to).is_ok() && w.finalize().is_ok();
    if ok {
        s.safe = to;
    }
}

fn spec(t: &Tape) -> hound::WavSpec {
    hound::WavSpec {
        channels: if t.stereo { 2 } else { 1 },
        sample_rate: t.rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    }
}

fn write_frames<W: std::io::Write + std::io::Seek>(
    w: &mut hound::WavWriter<W>,
    t: &Tape,
    from: usize,
    to: usize,
) -> Result<(), hound::Error> {
    for i in from..to {
        w.write_sample(t.left[i])?;
        if t.stereo {
            w.write_sample(t.right[i])?;
        }
    }
    Ok(())
}

/// `old` with `tape` after it, at `old`'s sample rate (the tape is
/// resampled, linearly, if the two differ).
pub fn append(old: &lyra_plugin::SampleData, tape: &lyra_plugin::SampleData) -> lyra_plugin::SampleData {
    let ratio = tape.sample_rate as f64 / old.sample_rate.max(1.0) as f64;
    let frames = (tape.left.len() as f64 / ratio).floor() as usize;
    let at = |side: &[f32], i: usize| {
        let x = i as f64 * ratio;
        let k = x as usize;
        let f = (x - k as f64) as f32;
        let a = side.get(k).copied().unwrap_or(0.0);
        a + (side.get(k + 1).copied().unwrap_or(a) - a) * f
    };
    let mut out =
        lyra_plugin::SampleData { sample_rate: old.sample_rate, left: old.left.clone(), right: old.right.clone() };
    out.left.extend((0..frames).map(|i| at(&tape.left, i)));
    out.right.extend((0..frames).map(|i| at(&tape.right, i)));
    out
}

/// Writes `data` as a 32-bit float WAV (mono when both sides are the same).
pub fn write_wav(path: &std::path::Path, data: &lyra_plugin::SampleData) -> Result<(), String> {
    let tape = Tape {
        rate: data.sample_rate as u32,
        stereo: data.left != data.right,
        left: data.left.clone(),
        right: data.right.clone(),
        peaks: Vec::new(),
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("can't create {}: {e}", dir.display()))?;
    }
    let mut w =
        hound::WavWriter::create(path, spec(&tape)).map_err(|e| format!("can't write {}: {e}", path.display()))?;
    write_frames(&mut w, &tape, 0, tape.frames()).and_then(|_| w.finalize()).map_err(|e| e.to_string())
}

/// Opens an input device and starts the worker that fills the tape.
fn open(name: Option<&str>, shared: Arc<Mutex<Shared>>) -> Result<Input, String> {
    let host = cpal::default_host();
    let device = match name {
        Some(n) => host
            .input_devices()
            .map_err(|e| e.to_string())?
            .find(|d| d.name().ok().as_deref() == Some(n))
            .ok_or_else(|| format!("the input \"{n}\" isn't there"))?,
        None => host.default_input_device().ok_or("no input device (microphone) found")?,
    };
    let config = device.default_input_config().map_err(|e| format!("input: {e}"))?;
    let (channels, rate) = (config.channels() as usize, config.sample_rate().0);
    // Ten seconds of room: the worker empties it every few milliseconds.
    let (tx, mut rx) = rtrb::RingBuffer::<f32>::new(rate as usize * channels * 10);
    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => build::<f32>(&device, &config.into(), tx),
        cpal::SampleFormat::I16 => build::<i16>(&device, &config.into(), tx),
        cpal::SampleFormat::I32 => build::<i32>(&device, &config.into(), tx),
        cpal::SampleFormat::U16 => build::<u16>(&device, &config.into(), tx),
        other => Err(format!("input sample format {other:?} isn't supported")),
    }?;
    stream.play().map_err(|e| format!("input: {e}"))?;
    let stop = Arc::new(AtomicBool::new(false));
    let quit = stop.clone();
    let worker = std::thread::Builder::new()
        .name("lyra-recorder".into())
        .spawn(move || {
            let mut chunk = Vec::with_capacity(rate as usize * channels);
            while !quit.load(Relaxed) {
                chunk.clear();
                while let Ok(s) = rx.pop() {
                    chunk.push(s);
                }
                if let Ok(mut s) = shared.lock() {
                    s.take(&chunk, channels, rate);
                    keep_safe(&mut s);
                }
                std::thread::sleep(std::time::Duration::from_millis(8));
            }
        })
        .map_err(|e| e.to_string())?;
    let name = name.unwrap_or_default().to_string();
    Ok(Input { _stream: stream, name, stop, worker: Some(worker) })
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mut tx: rtrb::Producer<f32>,
) -> Result<cpal::Stream, String>
where
    T: cpal::SizedSample,
    f32: cpal::FromSample<T>,
{
    device
        .build_input_stream(
            config,
            // The input callback: only pushes (a full FIFO drops, never blocks).
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                for &s in data {
                    let _ = tx.push(<f32 as cpal::FromSample<T>>::from_sample_(s));
                }
            },
            |e| eprintln!("lyra: input: {e}"),
            None,
        )
        .map_err(|e| format!("input: {e}"))
}

// ── The Recorder tab ──
//
// It lives in the audio-clip editor, on the editor's own layout: the tabs
// and ▶ ■ at the top left stay put, the plate below them holds the
// recorder's controls, the waveform view shows the tape. The header carries
// what you do with a take: its name, Append, Send.

use crate::flex;
use crate::theme;
use crate::widgets::Hint;
use crate::widgets::{self, Icon, Legend};
use egui::{pos2, vec2, Align, Align2, FontId, Layout, Rect, Sense, Ui, UiBuilder};

/// A child ui laid out left to right inside `r`.
fn inside<R>(ui: &mut Ui, r: Rect, salt: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut child =
        ui.new_child(UiBuilder::new().id_salt(salt).max_rect(r).layout(Layout::left_to_right(Align::Center)));
    add(&mut child)
}

/// "1:04.3"
pub fn clock(secs: f64) -> String {
    format!("{}:{:04.1}", (secs / 60.0) as u32, secs % 60.0)
}

/// The header's left part: the take's name, how long the tape is and what
/// it's doing. (Its actions and ● go on the right: [`actions`], [`record_button`].)
pub fn header(ui: &mut Ui, rec: &mut Recorder) {
    let m = theme::m();
    let (secs, state, has_tape) = {
        let s = rec.shared.lock().unwrap_or_else(|e| e.into_inner());
        (s.tape.seconds(), s.state, s.tape.frames() > 0)
    };
    widgets::text_field(ui, &mut rec.prefix, 160.0, "recorder-prefix", "Take name")
        .hint("A kept take is called this, plus the date and time");
    let status = match state {
        State::Recording => "recording",
        State::Waiting => "waiting for a sound…",
        State::Stopped if has_tape => "paused",
        State::Stopped => "empty",
    };
    let ink = if state == State::Stopped { theme::TEXT_DIM } else { theme::ROSE };
    ui.label(egui::RichText::new(format!("{}  {status}", clock(secs))).monospace().size(m.text_small + 1.0).color(ink));
    if state != State::Stopped {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(30));
    }
}

/// What you do with a take (in a right-to-left header): send it to the
/// arranger, append it to the open clip, or clear the tape.
pub fn actions(ui: &mut Ui, rec: &mut Recorder, can_append: bool) {
    let (state, has_tape) = {
        let s = rec.shared.lock().unwrap_or_else(|e| e.into_inner());
        (s.state, s.tape.frames() > 0)
    };
    let usable = has_tape && state == State::Stopped;
    let hint = "Write the tape as a file and place it on the arrangement, at the playhead (the tape empties)";
    if widgets::button(ui, Legend::Text("Send to arranger"), None, hint).clicked() && usable {
        rec.ask = Some(Ask::SendToArranger);
    }
    let hint = if can_append {
        "Add the tape to the end of the open audio clip, as a new version of its file (undo goes back; the tape empties)"
    } else {
        "Open an audio clip first (on the arrangement) to append the tape to it"
    };
    if widgets::button(ui, Legend::Text("Append to clip"), None, hint).clicked() && usable && can_append {
        rec.ask = Some(Ask::Append);
    }
    // Clear stands apart from keeping the take, so it's not hit by mistake.
    ui.add_space(16.0);
    if widgets::button(ui, Legend::Text("Clear"), None, "Throw the tape away").clicked() {
        rec.shared.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}

/// ● record / ❚❚ pause (Record again carries on at the end of the tape).
pub fn record_button(ui: &mut Ui, rec: &mut Recorder) {
    let mut s = rec.shared.lock().unwrap_or_else(|e| e.into_inner());
    let running = s.state != State::Stopped;
    let (icon, hint) = if running {
        (Icon::Pause, "Pause (Record again carries on at the end)")
    } else {
        (Icon::Record, "Record (carries on at the end of the tape)")
    };
    if widgets::button(ui, Legend::Icon(icon), running.then_some(theme::L_PINK), hint).clicked() {
        if running {
            s.pause();
        } else {
            s.record();
        }
    }
}

/// The input meter's column at the plate's right (meter and its margins).
const METER_COLUMN: f32 = 30.0;

/// The plate under the tabs: where the tape listens, where it
/// plays and how a take starts, and the input meter (slim, at the right edge).
pub fn plate(ui: &mut Ui, r: Rect, rec: &mut Recorder, tracks: &[String]) {
    let m = theme::m();
    ui.painter().rect_filled(r, theme::cr(0), theme::PANEL);
    let meter = Rect::from_min_max(pos2(r.right() - 22.0, r.top() + 8.0), pos2(r.right() - 8.0, r.bottom() - 8.0));
    let body = Rect::from_min_max(r.min + vec2(8.0, 6.0), pos2(r.right() - METER_COLUMN, r.bottom() - 6.0));
    let (has_tape, running, level, threshold, wait) = {
        let s = rec.shared.lock().unwrap_or_else(|e| e.into_inner());
        (s.tape.frames() > 0, s.state != State::Stopped, s.level, s.threshold, s.wait_for_sound)
    };
    // Three fields, a caps label above each control: where it listens, where
    // it plays, and how a take starts. They stack down the plate and, when
    // the height runs out, wrap into another column (like the Clip tab's knobs).
    let field_h = m.text_small + 3.0 + m.control_h;
    let lines = (((body.height() + 8.0) / (field_h + 8.0)).floor() as usize).clamp(1, 3);
    let cols = 3usize.div_ceil(lines);
    let columns = flex::even_row(body, cols, 10.0);
    let cell = |i: usize| {
        let c = columns[i / lines];
        Rect::from_min_size(pos2(c.left(), c.top() + (i % lines) as f32 * (field_h + 8.0)), vec2(c.width(), field_h))
    };
    let [input_f, plays_f, start_f] = [cell(0), cell(1), cell(2)];
    let control = |f: Rect| Rect::from_min_max(pos2(f.left(), f.bottom() - m.control_h), f.max);
    let fits = |f: Rect| f.bottom() <= body.bottom() + 1.0;
    if fits(input_f) {
        widgets::field_label(ui, input_f.min, "INPUT");
        let f = control(input_f);
        inside(ui, f, "device", |ui| {
            ui.add_enabled_ui(!has_tape && !running, |ui| {
                let list = rec.device_list.get_or_insert_with(Recorder::devices).clone();
                let mut rows = vec![widgets::DropRow::text("The system's input")];
                rows.extend(list.iter().map(|n| widgets::DropRow::text(n.as_str())));
                let at = rec.device.as_ref().and_then(|d| list.iter().position(|n| n == d)).map_or(0, |i| i + 1);
                let hint = "Where the tape listens: the system's input is whatever your desktop's sound settings pick (clear the tape to change it)";
                if let Some(i) = widgets::dropdown(ui, "recorder-device", f.width(), &rows, at, true, hint) {
                    rec.set_device(if i == 0 { None } else { Some(list[i - 1].clone()) });
                }
            });
        });
    }
    if fits(plays_f) {
        widgets::field_label(ui, plays_f.min, "PLAYS INTO");
        let f = control(plays_f);
        inside(ui, f, "track", |ui| {
            let name = |t: usize| tracks.get(t).cloned().unwrap_or_else(|| widgets::insert_label(t));
            let rows: Vec<_> = (0..tracks.len()).map(|t| widgets::DropRow::text(name(t))).collect();
            let hint = "The mixer insert you hear the tape through (its effects too); a sent take plays there";
            if let Some(i) = widgets::dropdown(ui, "recorder-track", f.width(), &rows, rec.track, true, hint) {
                rec.track = i;
            }
        });
    }
    if fits(start_f) {
        widgets::field_label(ui, start_f.min, "START");
        let hint = "Wait for sound: Record waits until the input is louder than the gold line on the meter, then \
                    starts (with the moment just before, so the first sound isn't cut off)";
        let lit = wait.then_some(theme::L_AMBER);
        let label = Legend::Text("Wait for sound");
        if widgets::button_at(ui, control(start_f), ui.id().with("wait"), label, lit, hint).clicked() {
            let mut s = rec.shared.lock().unwrap_or_else(|e| e.into_inner());
            s.wait_for_sound ^= true;
            if s.state == State::Waiting && !s.wait_for_sound {
                s.state = State::Recording;
            }
        }
    }
    if let Some(e) = &rec.error {
        ui.painter().text(body.left_bottom(), Align2::LEFT_BOTTOM, e, FontId::proportional(m.text_small), theme::ROSE);
    }

    // The meter: eased (it rises quickly and falls slowly), in calm colours.
    rec.shown_level = if level > rec.shown_level {
        rec.shown_level + (level - rec.shown_level) * 0.35
    } else {
        rec.shown_level * 0.94
    };
    // Eased (calm), drawn as the standard meter with one bar (the input is mono).
    let frac = widgets::meter_fraction(rec.shown_level);
    widgets::meter(ui, ui.id().with("input-meter"), meter, &[rec.shown_level], true);
    if frac > 0.0 {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(40));
    }
    if wait {
        // The "wait for sound" level: drag it up and down.
        let y = meter.bottom() - widgets::meter_fraction(threshold) * meter.height();
        let resp = ui.interact(meter.expand2(vec2(6.0, 4.0)), ui.id().with("threshold"), Sense::drag());
        if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.dragged()) {
            let f = ((meter.bottom() - pos.y) / meter.height()).clamp(0.02, 1.0);
            rec.shared.lock().unwrap_or_else(|e| e.into_inner()).threshold = lyra_plugin::db_to_gain(f * 60.0 - 60.0);
        }
        ui.painter().hline(meter.expand2(vec2(3.0, 0.0)).x_range(), y, theme::stroke(2.0, theme::GOLD));
        resp.hint(format!("Starts above {:.0} dB: drag", lyra_plugin::gain_to_db(threshold)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_pause_record_carries_on() {
        let mut s = Shared::default();
        s.record();
        s.take(&[0.1, 0.2, 0.3], 1, 1000);
        s.pause();
        s.take(&[0.9, 0.9], 1, 1000); // not taken while paused
        s.record();
        s.take(&[0.4], 1, 1000);
        assert_eq!(s.tape.left, vec![0.1, 0.2, 0.3, 0.4]);
        assert!(!s.tape.stereo);
    }

    #[test]
    fn waiting_starts_at_the_first_sound_with_the_preroll() {
        let mut s = Shared { wait_for_sound: true, threshold: 0.5, ..Default::default() };
        s.record();
        assert_eq!(s.state, State::Waiting);
        // 1000 frames a second: the pre-roll keeps 300 of the quiet ones.
        let quiet: Vec<f32> = (0..1000).map(|i| i as f32 * 1e-5).collect();
        s.take(&quiet, 1, 1000);
        assert_eq!(s.tape.frames(), 0, "nothing yet");
        s.take(&[0.8, 0.2], 1, 1000);
        assert_eq!(s.state, State::Recording);
        assert_eq!(s.tape.frames(), 300 + 2, "the pre-roll, then the sound");
        assert_eq!(s.tape.left[300], 0.8);
        assert!((s.tape.left[0] - 700.0 * 1e-5).abs() < 1e-7, "the pre-roll is the latest 0.3 s");
    }

    #[test]
    fn appending_matches_the_clip_rate() {
        let data = |rate: f32, n: usize, v: f32| lyra_plugin::SampleData {
            sample_rate: rate,
            left: vec![v; n],
            right: vec![v; n],
        };
        let joined = append(&data(48_000.0, 100, 0.1), &data(24_000.0, 50, 0.5));
        assert_eq!(joined.sample_rate, 48_000.0);
        assert_eq!(joined.left.len(), 200, "half the rate: twice the frames");
        assert_eq!((joined.left[99], joined.left[150]), (0.1, 0.5));
    }

    #[test]
    fn stereo_input_and_peaks() {
        let mut s = Shared::default();
        s.record();
        let frames: Vec<f32> = (0..600).flat_map(|i| [i as f32 / 600.0, -0.5]).collect();
        s.take(&frames, 2, 48_000);
        assert!(s.tape.stereo);
        assert_eq!(s.tape.frames(), 600);
        assert_eq!(s.tape.peaks.len(), 3, "a column per 256 frames");
        assert_eq!(s.tape.peaks[0].0, -0.5);
    }
}
