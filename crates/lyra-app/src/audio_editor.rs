//! The audio-clip editor: one audio clip, big.
//!
//! It shows the clip last clicked on the playlist (double-click one to open
//! it here): the whole file, with that clip's *window* onto it framed, and
//! that clip's own fades and gain on the frame. What every copy shares (the
//! source) is just the trim and a gain. None of it touches the file on disk:
//!
//! * **the frame** — this clip's window: drag it sideways to hear another
//!   part of the audio (the clip stays where it is on the playlist)
//! * **on the frame** — the dots are this clip's fades (drag sideways), the
//!   rings on their curves bend them (drag up and down: up = louder sooner),
//!   the ↕ in the middle is its gain (up/down, Shift = fine, double-click = 0 dB)
//! * **the white lines** — trim, for every copy: where in the file the audio
//!   starts and ends (drag them; outside them the file is drawn dim)
//! * **knobs** — the same, as numbers: this clip's, and every copy's gain ·
//!   **Reverse** — this clip plays its window backwards (its fade-in then
//!   sits at the frame's right end, where it starts)
//! * **ruler** — click to play the song from there (in this clip)
//! * **Shift+wheel** (or the wheel over the ruler) — zoom at the mouse ·
//!   **Ctrl+wheel** — sideways · **Alt+wheel** — waveform height ·
//!   **middle-drag** — pan · double-click a knob — back to its default

use crate::app::{Listening, UiState};
use crate::flex::{self, Grow, Px};
use crate::keys::Action;
use crate::recorder::Recorder;
use crate::samples::Samples;
use crate::theme::{self, cr, stroke};
use crate::timeline;
use crate::wave_view::{Sound, View, WaveView};
use crate::waveform::{self, End};
use crate::widgets;
use crate::widgets::Hint;
use egui::{pos2, vec2, Align2, Color32, CursorIcon, FontId, Pos2, Rect, RichText, Sense, StrokeKind, Ui};
use lyra_kit::gap;
use lyra_model::{AudioId, Clip, Fade, History, Project, Source};
use lyra_plugin::{Curve, ParamInfo};

// Ranges sized for voice work: every knob in Lyra turns 0.6% of its range per
// point dragged (Shift: finer), so a wide range feels fast.
const GAIN: ParamInfo = ParamInfo::new(0, "Gain", -24.0, 12.0, 0.0, "dB", Curve::Linear);
const FADE_IN: ParamInfo = ParamInfo::new(1, "Fade in", 0.001, 5.0, 0.005, "s", Curve::Exponential);
const FADE_OUT: ParamInfo = ParamInfo::new(3, "Fade out", 0.001, 5.0, 0.005, "s", Curve::Exponential);
const CURVE_IN: ParamInfo = ParamInfo::new(2, "Curve", -1.0, 1.0, 0.0, "", Curve::Linear);
const CURVE_OUT: ParamInfo = ParamInfo::new(4, "Curve", -1.0, 1.0, 0.0, "", Curve::Linear);

/// This clip's knobs: gain, then each fade's length and curve. Each group
/// is a column (a fade's length over its curve).
const CLIP_KNOBS: [&ParamInfo; 5] = [&GAIN, &FADE_IN, &CURVE_IN, &FADE_OUT, &CURVE_OUT];
/// Cell 5 isn't a knob: Reverse, a checkbox under Gain.
const CLIP_GROUPS: &[&[usize]] = &[&[0, 5], &[1, 2], &[3, 4]];
const REVERSE_CELL: usize = 5;

/// A knob's cell on a plate (its name and value under it), and the narrowest
/// a plate gets (its tag must fit).
const CELL_W: f32 = 88.0;
const PLATE_MIN_W: f32 = 84.0;
/// The right panel is never narrower than this (its tabs and ● ▶ ■).
const SIDE_MIN_W: f32 = 200.0;
const HANDLE_R: f32 = 10.0;
/// The trim lines can be grabbed this far to either side.
const TRIM_GRAB: f32 = 5.0;
/// Fades narrower than this show no curve ring.
const CURVE_MIN_W: f32 = 28.0;

#[derive(Default)]
enum Drag {
    #[default]
    None,
    /// A trim line: `end` = the right one.
    Trim {
        end: bool,
        orig: f64,
        anchor_x: f32,
    },
    /// This clip's fade length.
    Fade {
        clip: usize,
        end: End,
        orig: f32,
        anchor_x: f32,
    },
    /// This clip's fade curve.
    Tension {
        clip: usize,
        end: End,
        orig: f32,
        anchor_y: f32,
    },
    /// This clip's gain.
    Gain {
        clip: usize,
        orig: f32,
        anchor_y: f32,
    },
    /// The clip's window: slides its offset.
    Slide {
        clip: usize,
        orig: u32,
        anchor_x: f32,
    },
    Seek,
}

#[derive(Default)]
pub struct AudioEditor {
    drag: Drag,
    clicks: timeline::Clicks,
    /// The waveform views, one per tab (each keeps its own zoom).
    clip_view: WaveView,
    tape_view: WaveView,
    /// Which tab shows: the clip, or the scratch tape (Recorder).
    pub tab: AudioTab,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum AudioTab {
    /// The clip: its window onto the sound, fades, gain, trims (nothing
    /// touches the file).
    #[default]
    Clip,
    Recorder,
}

/// Which audio clip the editor shows: the current one, or the first.
pub fn current(p: &Project, st: &mut UiState) -> Option<usize> {
    let i = st.audio.and_then(|id| p.audio_index(id)).or(if p.audio.is_empty() { None } else { Some(0) })?;
    st.audio = Some(p.audio[i].id);
    Some(i)
}

/// The playlist clip last clicked, if it plays this audio.
fn context_clip(p: &Project, st: &UiState, id: AudioId) -> Option<usize> {
    st.clip.and_then(|c| p.clip_index(c)).filter(|&i| p.clips[i].audio() == Some(id))
}

/// Gain and fades as the knobs see them: [gain, in, in curve, out, out curve].
fn levels(c: &Clip) -> [f32; 5] {
    [c.gain, c.fade_in.len, c.fade_in.tension, c.fade_out.len, c.fade_out.tension]
}

fn set_level(c: &mut Clip, i: usize, v: f32) {
    let fade = |f: &mut Fade, len: bool| if len { f.len = v } else { f.tension = v };
    match i {
        0 => c.gain = v,
        1 => fade(&mut c.fade_in, true),
        2 => fade(&mut c.fade_in, false),
        3 => fade(&mut c.fade_out, true),
        _ => fade(&mut c.fade_out, false),
    }
}

/// What a plate of knobs did this frame.
struct PlateEdit {
    /// Take an undo step now (a knob was grabbed, or changed by wheel/click).
    checkpoint: bool,
    /// (which knob, new value).
    change: Option<(usize, f32)>,
    /// Where the groups' other cells are (indexes past the knobs: a
    /// checkbox, say), for the caller to fill.
    cells: Vec<Rect>,
}

/// This clip on screen: its window (in file seconds and as a frame) and
/// where its fades turn.
struct Frame {
    clip: usize,
    /// Window start and end, in file seconds.
    from: f64,
    to: f64,
    rect: Rect,
    /// Where the fade-in ends and the fade-out starts, on screen. A reversed
    /// clip plays from the frame's right end, so there they swap sides.
    x_in: f32,
    x_out: f32,
    handles_y: f32,
    /// The gain grip: the middle of the part of the frame on screen, so a
    /// clip wider than the view still has it in reach.
    gain_at: Pos2,
    reverse: bool,
}

impl Frame {
    fn new(v: &View, p: &Project, clip: usize, a: &lyra_model::Audio) -> Self {
        let c = &p.clips[clip];
        let spt = p.seconds_per_tick();
        let from = a.start + c.offset as f64 * spt;
        let room = crate::playlist::audio_room(p, c).unwrap_or(c.len);
        let to = from + c.len.min(room) as f64 * spt;
        let rect = Rect::from_min_max(pos2(v.x(from), v.wave.top() + 1.0), pos2(v.x(to), v.wave.bottom() - 1.0));
        let (fi, fo) = (c.fade_in.len as f64, c.fade_out.len as f64);
        let (x_in, x_out) = if c.reverse {
            (v.x(to - fi).max(rect.left()), v.x(from + fo).min(rect.right()))
        } else {
            (v.x(from + fi).min(rect.right()), v.x(to - fo).max(rect.left()))
        };
        let (l, r) = (rect.left().max(v.wave.left()), rect.right().min(v.wave.right()));
        let gain_at = pos2((l + r) * 0.5, rect.center().y);
        Frame { clip, from, to, rect, x_in, x_out, handles_y: rect.top() + 12.0, gain_at, reverse: c.reverse }
    }

    /// A fade's stretch on screen and the shape it has there: (from x, to x,
    /// drawn as a rise (In) or a fall (Out)). Mirrored for a reversed clip.
    fn span(&self, end: End) -> (f32, f32, End) {
        match (end, self.reverse) {
            (End::In, false) => (self.rect.left(), self.x_in, End::In),
            (End::Out, false) => (self.x_out, self.rect.right(), End::Out),
            (End::In, true) => (self.x_in, self.rect.right(), End::Out),
            (End::Out, true) => (self.rect.left(), self.x_out, End::In),
        }
    }

    /// Where a fade's curve ring sits (None when the fade is too narrow).
    fn curve_mid(&self, end: End, tension: f32) -> Option<Pos2> {
        let (f0, f1, _) = self.span(end);
        (f1 - f0 >= CURVE_MIN_W).then(|| {
            pos2((f0 + f1) * 0.5, self.rect.bottom() - lyra_engine::fade_curve(0.5, tension) * self.rect.height())
        })
    }
}

/// What the mouse is over.
#[derive(Clone, Copy, PartialEq)]
enum Hover {
    Fade(End),
    Curve(End),
    Gain,
    Trim(bool),
    Window,
}

fn hover(v: &View, p: &Project, a: &lyra_model::Audio, frame: Option<&Frame>, pos: Pos2) -> Option<Hover> {
    if !v.wave.expand(HANDLE_R).contains(pos) {
        return None;
    }
    if let Some(f) = frame {
        let c = &p.clips[f.clip];
        let near = |at: Pos2| pos.distance(at) <= HANDLE_R;
        if near(pos2(f.x_in, f.handles_y)) {
            return Some(Hover::Fade(End::In));
        }
        if near(pos2(f.x_out, f.handles_y)) {
            return Some(Hover::Fade(End::Out));
        }
        if pos.distance(f.gain_at) <= HANDLE_R + 4.0 {
            return Some(Hover::Gain);
        }
        if f.curve_mid(End::In, c.fade_in.tension).is_some_and(near) {
            return Some(Hover::Curve(End::In));
        }
        if f.curve_mid(End::Out, c.fade_out.tension).is_some_and(near) {
            return Some(Hover::Curve(End::Out));
        }
    }
    let (t0, t1) = (v.x(a.start), v.x(a.end));
    if (pos.x - t0).abs() <= TRIM_GRAB {
        Some(Hover::Trim(false))
    } else if (pos.x - t1).abs() <= TRIM_GRAB {
        Some(Hover::Trim(true))
    } else if frame.is_some_and(|f| f.rect.x_range().contains(pos.x)) {
        Some(Hover::Window)
    } else {
        None
    }
}

impl AudioEditor {
    /// The editor's header row: the clip's name and how many copies play it.
    /// The header row, the editor area's own (the same in every tab): the
    /// sound it shows (name, copies) and where that sound goes: how loud, and
    /// into which mixer insert (or none).
    pub fn toolbar(&mut self, ui: &mut Ui, p: &mut Project, h: &mut History, st: &mut UiState) {
        let m = theme::m();
        let Some(i) = current(p, st) else { return };
        let a = &p.audio[i];
        let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 4.0, theme::channel_color(a.color));
        if let Some(r) = widgets::name_field(ui, &a.name, 160.0) {
            if r.first {
                h.checkpoint(p);
            }
            p.audio[i].name = r.text;
        }
        let id = p.audio[i].id;
        let copies = p.clips.iter().filter(|c| c.source == Source::Audio(id)).count();
        let file = crate::samples::path_for(&p.audio[i].sample);
        ui.label(RichText::new(format!("{copies}× on the playlist")).small().color(theme::TEXT_DIM))
            .hint(file.display().to_string());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Its insert (right to left: added first, so rightmost).
            let names: Vec<String> = p.mixer.iter().map(|t| t.name.clone()).collect();
            let size = vec2(m.control_h, m.control_h);
            let (mut r, picked) = widgets::insert_picker(ui, ("audio-send", id), size, &names, p.audio[i].mixer, true);
            let mut send = p.audio[i].mixer;
            if let Some(t) = picked {
                send = t;
                r.mark_changed();
            }
            let r = if ui.memory(|m| m.any_popup_open()) {
                r
            } else {
                r.hint("Where this sound plays in the mixer (M = master, – = nowhere: a guide you only see)")
            };
            if crate::rack::tracked(&r, h, p) {
                p.audio[i].mixer = send;
            }
            ui.label(RichText::new("SEND").small().color(theme::TEXT_DIM));
            ui.add_space(10.0);
            // How loud it goes there (every copy: the same fader as its row in the Audio rack).
            let mut volume = p.audio[i].volume;
            let color = theme::channel_color(p.audio[i].color);
            let r = widgets::knob(ui, &mut volume, &crate::rack::VOLUME, m.control_h, color);
            if crate::rack::tracked(&r, h, p) {
                p.audio[i].volume = volume;
            }
        });
    }

    /// The strip under the tabs: ● ▶ ■ at a size you can't miss. ● on the
    /// Clip tab goes to the Recorder, armed: it starts at the first sound.
    #[allow(clippy::too_many_arguments)]
    #[allow(clippy::too_many_arguments)]
    fn strip(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        b: f32,
        p: &Project,
        st: &mut UiState,
        rec: &mut Recorder,
        out: &mut Vec<Action>,
    ) {
        let m = theme::m();
        ui.painter().rect_filled(r, cr(0), theme::PANEL);
        let inner = r.shrink((r.height() - b) * 0.5);
        // What it is and does on the left; ▶ ■ ● at the right.
        let [info_r, play_r, stop_r, rec_r] = flex::row(inner, [Grow(1.0), Px(b), Px(b), Px(b)], 4.0);
        let recorder = self.tab == AudioTab::Recorder;
        let (state, secs) = {
            let s = rec.shared.lock().unwrap_or_else(|e| e.into_inner());
            (s.state, s.tape.seconds())
        };
        let running = state != crate::recorder::State::Stopped;
        let (icon, hint) = match (recorder, running) {
            (_, true) => (widgets::Icon::Pause, "Pause (Record again carries on at the end of the tape)"),
            (true, false) => (widgets::Icon::Record, "Record (carries on at the end of the tape)"),
            (false, false) => {
                (widgets::Icon::Record, "Record a take: opens the Recorder, waiting for you to start speaking")
            }
        };
        let lit = running.then_some(theme::L_PINK);
        if widgets::button_at(ui, rec_r, ui.id().with("rec"), widgets::Legend::Icon(icon), lit, hint).clicked() {
            let mut s = rec.shared.lock().unwrap_or_else(|e| e.into_inner());
            if running {
                s.pause();
            } else {
                if !recorder {
                    self.tab = AudioTab::Recorder;
                    s.wait_for_sound = true;
                }
                s.record();
            }
        }
        let what = match self.tab {
            AudioTab::Recorder => Some(Listening::Tape),
            AudioTab::Clip => current(p, st).map(|i| Listening::Clip(p.audio[i].id)),
        };
        let heard = st.listening.is_some_and(|(w, _)| Some(w) == what);
        let hint = if recorder { "Hear the tape" } else { "Hear this clip (its window), through its insert" };
        let play = widgets::Legend::Icon(widgets::Icon::Play);
        if widgets::button_at(ui, play_r, ui.id().with("listen"), play, heard.then_some(theme::L_MINT), hint).clicked()
        {
            out.push(if recorder { Action::ListenTape } else { Action::ListenClip });
        }
        let hint = "Stop: playing, and recording";
        if widgets::button_at(ui, stop_r, ui.id().with("stop"), widgets::Legend::Icon(widgets::Icon::Stop), None, hint)
            .clicked()
        {
            out.push(Action::StopListening);
            rec.shared.lock().unwrap_or_else(|e| e.into_inner()).pause(); // a take in progress stops too
        }
        // The tape's length and what it's doing (on the Recorder).
        if recorder {
            let status = match state {
                crate::recorder::State::Recording => "recording",
                crate::recorder::State::Waiting => "waiting…",
                crate::recorder::State::Stopped if secs > 0.0 => "paused",
                crate::recorder::State::Stopped => "empty",
            };
            let ink = if running { theme::ROSE } else { theme::TEXT_DIM };
            let at = info_r.left_center() + vec2(2.0, 0.0);
            let text = format!("{}  {status}", crate::recorder::clock(secs));
            ui.painter_at(info_r).text(at, Align2::LEFT_CENTER, text, FontId::monospace(m.text_small + 1.0), ink);
            if running {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(30));
            }
        }
    }

    /// The editor: the waveform view at the left; at the right the tabs
    /// (CLIP / RECORDER: two tools that work together, not modes), the strip
    /// with ● ▶ ■, and the tab's properties.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ui: &mut Ui,
        p: &mut Project,
        h: &mut History,
        st: &mut UiState,
        samples: &mut Samples,
        playhead: Option<f64>,
        out: &mut Vec<Action>,
        rec: &mut Recorder,
    ) {
        let m = theme::m();
        let size = ui.available_size().max(vec2(420.0, 120.0));
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        // Gap borders: the editor is one frame (its edges are the area's seams
        // and the header's line); waveform, tabs, strip and plates are
        // surfaces on it, one gap apart.
        let frame = gap::Frame::paint(ui.painter(), rect, theme::GROUND, 0.0);
        // The panel is as wide as its tab needs at this height (the Clip
        // tab's knobs widen instead of hiding). It sits at the right, so the
        // waveform's left edge and zoom stay put when the tab changes.
        // ● ▶ ■ big (M) when there's room, S when the editor is short.
        let key = if frame.inner.height() >= 240.0 { theme::SIZE_M } else { theme::SIZE_S };
        let (tabs_h, strip_h) = (m.control_h + gap::GAP, key + 12.0);
        let plates_h = frame.inner.height() - tabs_h - strip_h - gap::GAP;
        let side_w = match self.tab {
            AudioTab::Clip => plate_width(ui, CLIP_GROUPS, plates_h).max(SIDE_MIN_W),
            // Never more than about half the editor: its fields narrow instead.
            AudioTab::Recorder => {
                crate::recorder::plate_width(plates_h).min(frame.inner.width() * 0.55).max(SIDE_MIN_W)
            }
        };
        let [canvas, side] = flex::row(frame.inner, [Grow(1.0), Px(side_w)], gap::GAP);
        let [tabs_r, rest] = flex::col(side, [Px(tabs_h), Grow(1.0)], 0.0);
        let [strip_r, plates] = flex::col(rest, [Px(strip_h), Grow(1.0)], gap::GAP);
        let tabs = ["Clip", "Recorder"];
        if let Some(t) = widgets::tab_row(ui, tabs_r, &tabs, self.tab as usize, ui.id().with("audio-tabs")) {
            self.tab = if t == 0 { AudioTab::Clip } else { AudioTab::Recorder };
        }
        self.strip(ui, strip_r, key, p, st, rec, out);
        let what = match self.tab {
            AudioTab::Recorder => Some(Listening::Tape),
            AudioTab::Clip => current(p, st).map(|i| Listening::Clip(p.audio[i].id)),
        };
        let heard = st.listening.filter(|(w, _)| Some(*w) == what).map(|(_, at)| at);
        if self.tab == AudioTab::Recorder {
            let tracks: Vec<String> = p.mixer.iter().map(|t| t.name.clone()).collect();
            let can_append = current(p, st).is_some();
            crate::recorder::plate(ui, plates, rec, &tracks, can_append);
            self.show_tape(ui, canvas, rec, heard);
            return;
        }
        self.show_clip(ui, plates, canvas, p, h, st, samples, playhead, heard, out);
    }

    /// The tape in the waveform view: the same view as a clip's, growing
    /// from the left (at least ten seconds across), followed while it records.
    fn show_tape(&mut self, ui: &mut Ui, canvas: Rect, rec: &Recorder, heard: Option<f64>) {
        let tape = rec.shared.lock().unwrap_or_else(|e| e.into_inner());
        let t = &tape.tape;
        let recording = tape.state != crate::recorder::State::Stopped;
        let sound = Sound {
            key: u64::MAX,
            seconds: t.seconds(),
            sample_rate: t.rate.max(1) as f32,
            min_span: 10.0,
            follow: recording,
        };
        let shown = self.tape_view.begin(ui, canvas, &sound);
        let painter = ui.painter_at(canvas);
        if t.frames() == 0 {
            painter.text(
                shown.wave.center(),
                Align2::CENTER_CENTER,
                "A scratch tape: record, listen, then send it to the arranger or append it to a clip.",
                FontId::proportional(theme::m().text_small + 1.0),
                theme::TEXT_DIM,
            );
        } else {
            let end = shown.view.x(t.seconds());
            self.tape_view.paint_wave(&painter, &shown, t, t.rate as f32, theme::MINT, |x| (x < end).then_some(1.0));
        }
        self.tape_view.finish(ui, &shown, t.seconds(), heard);
    }

    /// The Clip tab: the clip's plates (this clip, every copy) in `plates`,
    /// its file in `canvas`.
    #[allow(clippy::too_many_arguments)]
    fn show_clip(
        &mut self,
        ui: &mut Ui,
        plates: Rect,
        canvas: Rect,
        p: &mut Project,
        h: &mut History,
        st: &mut UiState,
        samples: &mut Samples,
        playhead: Option<f64>,
        heard: Option<f64>,
        out: &mut Vec<Action>,
    ) {
        let m = theme::m();
        let Some(ai) = current(p, st) else {
            ui.painter().rect_filled(plates, cr(0), theme::PANEL);
            ui.painter().rect_filled(canvas, cr(0), theme::PANEL);
            ui.painter().text(
                canvas.center(),
                Align2::CENTER_CENTER,
                "Drop a sample from the browser onto an arrangement track to make an audio clip.",
                FontId::proportional(m.text),
                theme::TEXT_DIM,
            );
            return;
        };
        let rect = plates;

        // ── The plate: this clip's own gain, fades and direction ──
        let id = p.audio[ai].id;
        let clip = context_clip(p, st, id);
        let color = theme::channel_color(p.audio[ai].color);
        if let Some(ci) = clip {
            let vals = levels(&p.clips[ci]);
            let k = knob_plate(ui, rect, "THIS CLIP", "clip-knob", &CLIP_KNOBS, CLIP_GROUPS, &vals, color);
            if k.checkpoint {
                h.checkpoint(p);
            }
            if let Some((i, v)) = k.change {
                set_level(&mut p.clips[ci], i, v);
            }
            // Under Gain (the cell its group leaves): play the window backwards.
            if let Some(&c) = k.cells.get(REVERSE_CELL - CLIP_KNOBS.len()) {
                // Centred on its cell, level with the knobs' middles (it may be a
                // little wider than the cell: it overhangs evenly).
                let (d, _, _) = cell(ui, rect.height());
                let w = widgets::checkbox_width(ui, "Reverse");
                let at = Rect::from_center_size(pos2(c.center().x, c.top() + d * 0.5), vec2(w, m.control_h));
                let layout = egui::Layout::left_to_right(egui::Align::Center);
                let mut cell = ui.new_child(egui::UiBuilder::new().id_salt("reverse").max_rect(at).layout(layout));
                let mut on = p.clips[ci].reverse;
                let r = widgets::checkbox(&mut cell, &mut on, "Reverse").hint("Play this clip's window backwards");
                if r.changed() {
                    h.checkpoint(p);
                    p.clips[ci].reverse = on;
                }
            }
        } else {
            ui.painter().rect_filled(rect, cr(0), theme::PANEL);
            let top = rect.top() + widgets::plate_tag(ui, rect, "THIS CLIP") + 12.0;
            let text = "Click a copy of this sound on the arrangement to set its own gain, fades and direction.";
            let galley = ui.fonts(|f| {
                f.layout(text.into(), FontId::proportional(m.text_small), theme::TEXT_DIM, rect.width() - 16.0)
            });
            ui.painter_at(rect).galley(pos2(rect.left() + 8.0, top), galley, theme::TEXT_DIM);
        }

        // ── The waveform: the shared view; this tab adds the clip's things ──
        let Some(peaks) = samples.peaks(&p.audio[ai].sample) else {
            ui.painter().rect_filled(canvas, cr(0), theme::PANEL);
            ui.painter().text(
                canvas.center(),
                Align2::CENTER_CENTER,
                format!("Can't read {}", crate::samples::path_for(&p.audio[ai].sample).display()),
                FontId::proportional(m.text),
                theme::TEXT_DIM,
            );
            return;
        };
        let file_secs = peaks.frames() as f64 / peaks.sample_rate() as f64;
        let spt = p.seconds_per_tick();
        let sound = Sound {
            key: id as u64,
            seconds: file_secs,
            sample_rate: peaks.sample_rate(),
            min_span: 0.0,
            follow: false,
        };
        let shown = self.clip_view.begin(ui, canvas, &sound);
        let (v, ruler, wave) = (shown.view, shown.ruler, shown.wave);
        let timeline::Input { pos, pressed: pressed_p, down, hovering, mods, .. } = shown.input;
        let double = self.clicks.double(&shown.input);
        let pps = v.pps;
        let frame = clip.map(|ci| Frame::new(&v, p, ci, &p.audio[ai]));

        // ── Mouse ── (the view pans with the middle button itself)
        if hovering && pressed_p && !shown.panning {
            if let Some(pos) = pos {
                let a = &p.audio[ai];
                if ruler.contains(pos) {
                    self.drag = Drag::Seek;
                } else if let Some(hv) = hover(&v, p, a, frame.as_ref(), pos) {
                    h.checkpoint(p);
                    let c = frame.as_ref().map(|f| f.clip);
                    let fade =
                        |end| c.map(|ci| if end == End::In { p.clips[ci].fade_in } else { p.clips[ci].fade_out });
                    self.drag = match (hv, c) {
                        (Hover::Trim(end), _) => {
                            Drag::Trim { end, orig: if end { a.end } else { a.start }, anchor_x: pos.x }
                        }
                        (Hover::Gain, Some(ci)) if double => {
                            p.clips[ci].gain = 0.0;
                            Drag::None
                        }
                        (Hover::Gain, Some(ci)) => Drag::Gain { clip: ci, orig: p.clips[ci].gain, anchor_y: pos.y },
                        (Hover::Fade(end), Some(ci)) => {
                            Drag::Fade { clip: ci, end, orig: fade(end).map_or(0.0, |f| f.len), anchor_x: pos.x }
                        }
                        (Hover::Curve(end), Some(ci)) => {
                            Drag::Tension { clip: ci, end, orig: fade(end).map_or(0.0, |f| f.tension), anchor_y: pos.y }
                        }
                        (Hover::Window, Some(ci)) => {
                            Drag::Slide { clip: ci, orig: p.clips[ci].offset, anchor_x: pos.x }
                        }
                        _ => Drag::None,
                    };
                }
            }
        }
        if down {
            if let Some(pos) = pos {
                match &mut self.drag {
                    Drag::Trim { end, orig, anchor_x } => {
                        let a = &mut p.audio[ai];
                        let t = *orig + (pos.x - *anchor_x) as f64 / pps;
                        // At least 10 ms of sound; never outside the file.
                        if *end {
                            a.end = t.clamp(a.start + 0.01, file_secs);
                        } else {
                            a.start = t.clamp(0.0, a.end - 0.01);
                        }
                    }
                    Drag::Fade { clip, end, orig, anchor_x } => {
                        let span = frame.as_ref().map_or(0.0, |f| f.to - f.from);
                        let dx = (pos.x - *anchor_x) as f64 / pps;
                        // A fade on the left grows rightwards, on the right leftwards.
                        let left_side = frame.as_ref().is_none_or(|f| f.span(*end).2 == End::In);
                        let d = if left_side { dx } else { -dx };
                        let len = (*orig as f64 + d).clamp(0.0, span) as f32;
                        let c = &mut p.clips[*clip];
                        match end {
                            End::In => c.fade_in.len = len,
                            End::Out => c.fade_out.len = len,
                        }
                    }
                    Drag::Tension { clip, end, orig, anchor_y } => {
                        let area = frame.as_ref().map_or(wave, |f| f.rect);
                        let t = waveform::drag_tension(*orig, *anchor_y, pos.y, area);
                        let c = &mut p.clips[*clip];
                        match end {
                            End::In => c.fade_in.tension = t,
                            End::Out => c.fade_out.tension = t,
                        }
                    }
                    Drag::Gain { clip, orig, anchor_y } => {
                        // Up = louder, 0.1 dB per point (Shift: finer).
                        let per = if mods.shift { 0.02 } else { 0.1 };
                        p.clips[*clip].gain = (*orig - (pos.y - *anchor_y) * per).clamp(-60.0, 24.0);
                    }
                    Drag::Slide { clip, orig, anchor_x } => {
                        // Slide the window: the clip stays put on the playlist and
                        // plays another part of the audio (within the trim).
                        let c_len = p.clips[*clip].len as i64;
                        let max = ((p.audio[ai].length() / spt).floor() as i64 - c_len).max(0);
                        let d = ((pos.x - *anchor_x) as f64 / pps / spt).round() as i64;
                        p.clips[*clip].offset = (*orig as i64 + d).clamp(0, max) as u32;
                    }
                    Drag::Seek => {
                        if let Some(tick) = song_tick(p, id, clip, v.secs(pos.x), playhead, spt) {
                            out.push(Action::SongMode(true));
                            out.push(Action::Seek(tick));
                        }
                    }
                    Drag::None => {}
                }
            }
        } else {
            self.drag = Drag::None;
        }

        // Cursor feedback
        let frame = clip.map(|ci| Frame::new(&v, p, ci, &p.audio[ai]));
        let hv = match self.drag {
            Drag::None => pos.filter(|_| hovering).and_then(|pos| hover(&v, p, &p.audio[ai], frame.as_ref(), pos)),
            Drag::Trim { end, .. } => Some(Hover::Trim(end)),
            Drag::Fade { end, .. } => Some(Hover::Fade(end)),
            Drag::Tension { end, .. } => Some(Hover::Curve(end)),
            Drag::Gain { .. } => Some(Hover::Gain),
            Drag::Slide { .. } => Some(Hover::Window),
            _ => None,
        };
        match (hv, &self.drag) {
            (Some(Hover::Window), Drag::Slide { .. }) => ui.ctx().set_cursor_icon(CursorIcon::Grabbing),
            (Some(Hover::Window), _) => ui.ctx().set_cursor_icon(CursorIcon::Grab),
            (Some(Hover::Curve(_) | Hover::Gain), _) => ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical),
            (Some(_), _) => ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal),
            (None, _) if shown.panning => ui.ctx().set_cursor_icon(CursorIcon::Grabbing),
            _ => {}
        }

        // ── Paint ──
        let painter = ui.painter_at(canvas);
        let a = &p.audio[ai];
        let light = theme::channel_light(a.color);
        let (t0, t1) = (v.x(a.start), v.x(a.end));
        let trim = Rect::from_min_max(pos2(t0, wave.top()), pos2(t1, wave.bottom())).intersect(wave);
        painter.rect_filled(trim, cr(0), theme::mix(theme::PANEL, light.low, 0.24));
        painter.hline(trim.x_range(), wave.center().y, stroke(1.0, Color32::from_black_alpha(80)));
        let sr = peaks.sample_rate();
        let source_gain = a.volume;
        // The whole file dim; the trimmed part brighter; this clip's window
        // brightest, shaped by its own gain and fades.
        let view = &self.clip_view;
        view.paint_wave(&painter, &shown, &peaks, sr, theme::TEXT_DIM.gamma_multiply(0.45), |_| Some(source_gain));
        let in_trim = painter.with_clip_rect(trim);
        let trim_ink = if frame.is_some() { light.hi.gamma_multiply(0.45) } else { light.hi };
        view.paint_wave(&in_trim, &shown, &peaks, sr, trim_ink, |_| Some(source_gain));
        if let Some(f) = &frame {
            let c = &p.clips[f.clip];
            let hot = hv.is_some();
            painter.rect_filled(f.rect, cr(4), light.mid.gamma_multiply(if hot { 0.12 } else { 0.07 }));
            let inside = painter.with_clip_rect(f.rect.intersect(trim));
            let gain = source_gain * lyra_plugin::db_to_gain(c.gain);
            view.paint_wave(&inside, &shown, &peaks, sr, light.hi, |x| {
                let mut g = gain;
                for (end, fade) in [(End::In, c.fade_in), (End::Out, c.fade_out)] {
                    let (s0, s1, shape) = f.span(end);
                    if x >= s0 && x <= s1 {
                        g *= waveform::fade_gain(shape, x, s0, s1, fade.tension);
                    }
                }
                Some(g)
            });
            painter.rect_stroke(
                f.rect,
                cr(4),
                stroke(1.5, light.hi.gamma_multiply(if hv == Some(Hover::Window) { 1.0 } else { 0.7 })),
                StrokeKind::Inside,
            );
            // This clip's fades and gain, on its frame.
            let ink = light.hi.gamma_multiply(0.8);
            for (end, fade) in [(End::In, c.fade_in), (End::Out, c.fade_out)] {
                let (f0, f1, shape) = f.span(end);
                if f1 - f0 >= 3.0 {
                    waveform::paint_fade(&painter, f.rect, shape, f0, f1, fade.tension, ink, false);
                }
                if let Some(mid) = f.curve_mid(end, fade.tension) {
                    waveform::paint_tension(&painter, mid, light.hi, hv == Some(Hover::Curve(end)), waveform::LARGE);
                }
                let x = if end == End::In { f.x_in } else { f.x_out };
                waveform::paint_handle(
                    &painter,
                    pos2(x, f.handles_y),
                    light.hi,
                    hv == Some(Hover::Fade(end)),
                    waveform::LARGE,
                );
            }
            let gain_hot = hv == Some(Hover::Gain);
            waveform::paint_gain(&painter, f.gain_at, light.hi, gain_hot, waveform::LARGE);
            if gain_hot || c.gain != 0.0 {
                let text = format!("{:+.1} dB", c.gain);
                painter.text(
                    f.gain_at + vec2(12.0, 0.0),
                    Align2::LEFT_CENTER,
                    text,
                    FontId::monospace(m.text_small),
                    light.hi,
                );
            }
        }
        for (x, end) in [(t0, false), (t1, true)] {
            let hot = hv == Some(Hover::Trim(end));
            painter.vline(
                x,
                wave.y_range(),
                stroke(if hot { 2.0 } else { 1.5 }, if hot { theme::TEXT } else { theme::TEXT.gamma_multiply(0.7) }),
            );
        }
        // Where it is while you listen to it on its own, or where the song is
        // in this audio while a copy of it plays.
        let at = heard.or_else(|| playhead.and_then(|ph| file_position(p, id, ph, spt)));
        self.clip_view.finish(ui, &shown, file_secs, at);
        if !matches!(self.drag, Drag::None) {
            ui.ctx().request_repaint();
        }
    }
}

/// A knob's diameter, its cell's height and whether the value shows under
/// its name: the large knob, the small one when not even one line of large
/// ones fits, and the small one with its name only (the value is in its
/// hint) when the editor is at its shortest.
fn cell(ui: &Ui, height: f32) -> (f32, f32, bool) {
    let m = theme::m();
    let room = height - plate_head(ui) - 4.0;
    let large = m.knob_large + 2.0 * m.text_small + 12.0;
    let small = m.knob_small + 2.0 * m.text_small + 8.0;
    if room >= large {
        (m.knob_large, large, true)
    } else if room >= small {
        (m.knob_small, small, true)
    } else {
        (m.knob_small, m.knob_small + m.text_small + 6.0, false)
    }
}

/// Where a plate's knobs go when `lines_fit` lines of knobs fit: each group
/// (a fade's length over its curve) is a column; groups stand side by side;
/// a group taller than the plate folds into the next column, so at one line
/// everything sits in a row. Returns how many cells wide the plate is and
/// each knob's (column, line).
fn plate_layout(groups: &[&[usize]], lines_fit: usize) -> (usize, Vec<(usize, usize)>) {
    let lines = lines_fit.max(1);
    let n = groups.iter().map(|g| g.len()).sum();
    let mut at = vec![(0, 0); n];
    let mut x = 0;
    for g in groups {
        for (j, &k) in g.iter().enumerate() {
            at[k] = (x + j / lines, j % lines);
        }
        x += g.len().div_ceil(lines);
    }
    (x, at)
}

/// A plate's top row: its tag.
fn plate_head(ui: &Ui) -> f32 {
    widgets::plate_tag_height(ui)
}

/// How many knob lines fit in a plate `height` tall (under its top row).
fn lines_fit(ui: &Ui, height: f32) -> usize {
    ((height - plate_head(ui) - 4.0) / cell(ui, height).1).floor().max(1.0) as usize
}

/// How wide a plate of `groups` is at `height`.
fn plate_width(ui: &Ui, groups: &[&[usize]], height: f32) -> f32 {
    let (cols, _) = plate_layout(groups, lines_fit(ui, height));
    (cols as f32 * CELL_W).max(PLATE_MIN_W)
}

/// A plate of knobs laid out by [`plate_layout`]: `knobs` and `vals` in the
/// same order, `groups` indexing them.
#[allow(clippy::too_many_arguments)]
fn knob_plate(
    ui: &mut Ui,
    area: Rect,
    title: &str,
    salt: &str,
    knobs: &[&ParamInfo],
    groups: &[&[usize]],
    vals: &[f32],
    color: Color32,
) -> PlateEdit {
    let m = theme::m();
    ui.painter().rect_filled(area, cr(0), theme::PANEL);
    widgets::plate_tag(ui, area, title);
    let top = area.top() + plate_head(ui) + 4.0;
    let (cols, at) = plate_layout(groups, lines_fit(ui, area.height()));
    // Even columns across the plate, so a lone knob sits centred.
    let (d, cell_h, with_value) = cell(ui, area.height());
    let cell = vec2(area.width() / cols.max(1) as f32, cell_h);
    let place = |k: usize| {
        let (col, line) = at[k];
        Rect::from_min_size(pos2(area.left() + col as f32 * cell.x, top + line as f32 * cell.y), cell)
    };
    let cells = (knobs.len()..at.len()).map(place).collect();
    let mut edit = PlateEdit { checkpoint: false, change: None, cells };
    for (k, &info) in knobs.iter().enumerate() {
        let r = place(k);
        let mut v = vals[k];
        let knob = Rect::from_center_size(pos2(r.center().x, r.top() + d * 0.5), vec2(d, d));
        let resp = widgets::knob_at(ui, ui.id().with((salt, k)), knob, &mut v, info, color);
        // Same rule as `rack::tracked`: one undo step per grab, or per click/wheel change.
        edit.checkpoint |= resp.drag_started() || (resp.changed() && !resp.dragged());
        if resp.changed() {
            edit.change = Some((k, v));
        }
        let painter = ui.painter_at(area);
        let y = knob.bottom() + 4.0;
        painter.text(
            pos2(r.center().x, y),
            Align2::CENTER_TOP,
            info.name,
            FontId::proportional(m.text_small),
            theme::TEXT,
        );
        if with_value {
            let value = info.format(v);
            let at = pos2(r.center().x, y + m.text_small + 2.0);
            painter.text(at, Align2::CENTER_TOP, value, FontId::proportional(m.text_small), theme::TEXT_DIM);
        }
    }
    edit
}

/// The copy of audio clip `id` the song is in now, or else the first one.
fn clip_for(p: &Project, id: AudioId, playhead: Option<f64>) -> Option<&lyra_model::Clip> {
    let mine = || p.clips.iter().filter(move |c| c.source == Source::Audio(id));
    playhead
        .and_then(|ph| mine().find(|c| (c.start as f64..c.end() as f64).contains(&ph)))
        .or_else(|| mine().min_by_key(|c| c.start))
}

/// Seconds into the file the song is at, while a copy of clip `id` plays.
fn file_position(p: &Project, id: AudioId, playhead: f64, spt: f64) -> Option<f64> {
    let c = clip_for(p, id, Some(playhead)).filter(|c| (c.start as f64..c.end() as f64).contains(&playhead))?;
    let a = p.audio(id)?;
    Some(a.start + (c.offset as f64 + playhead - c.start as f64) * spt)
}

/// The song position that plays file second `secs`: in this clip (when one
/// is picked), else in the copy playing now, or the first; if it reaches it.
fn song_tick(p: &Project, id: AudioId, clip: Option<usize>, secs: f64, playhead: Option<f64>, spt: f64) -> Option<f64> {
    let c = clip.map(|i| &p.clips[i]).or_else(|| clip_for(p, id, playhead))?;
    let a = p.audio(id)?;
    let tick = c.start as f64 + (secs - a.start) / spt - c.offset as f64;
    (c.start as f64..c.end() as f64).contains(&tick).then_some(tick)
}

#[cfg(test)]
mod tests {
    #[test]
    fn plates_widen_instead_of_losing_knobs() {
        let groups = super::CLIP_GROUPS;
        // Two lines or more: Gain over Reverse, then each fade over its curve.
        for lines in [2, 3] {
            let (cols, at) = super::plate_layout(groups, lines);
            assert_eq!(cols, 3);
            assert_eq!(at, vec![(0, 0), (1, 0), (1, 1), (2, 0), (2, 1), (0, 1)]);
        }
        // One line: all of them in a row (Reverse right after Gain).
        let (cols, at) = super::plate_layout(groups, 1);
        assert_eq!(cols, 6);
        assert_eq!(at, vec![(0, 0), (2, 0), (3, 0), (4, 0), (5, 0), (1, 0)]);
    }
}
