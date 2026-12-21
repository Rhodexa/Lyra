//! The piano roll: edit one channel's notes in the current pattern.
//!
//! Mouse grammar ("it knows what you mean", FL-style):
//! * **click empty** — place a note (or a whole chord, see *Stamp*) with the
//!   length you used last; keep holding to drag it into place
//! * **drag a note** — move · **drag its right end** (a generous zone that reaches a
//!   little past the note) — resize · **Shift+drag** — duplicate
//! * clicking a note also makes its length the new default length
//! * **right-drag** — erase · **Ctrl+drag** — box select (Shift adds)
//! * **Alt** — no snap. Once a drag has gone unsnapped it *stays* unsnapped,
//!   so letting go of Alt a moment early never re-snaps your note.
//! * **wheel** — scroll · **Shift+wheel** — zoom time · **Ctrl+wheel** — sideways ·
//!   **Alt+wheel** — zoom pitch · **middle-drag** — pan · **wheel over a note** —
//!   its velocity (the whole selection's, if the note is selected)
//! * while playing, placing/moving notes stays silent (no preview over the music)
//! * **double right-click a ghost note** — switch to that channel
//! * overview bar (very top) — drag the thumb to pan, drag its ends to zoom
//! * ruler — click/drag to move the playhead · keyboard (left) — click to listen
//! * velocity lane — drag to paint · **Shift+drag** — draw a straight line (the
//!   notes under it follow it) · the seam above it — drag to make it taller
//!
//! **Typing** (Enter, or the TYPE button): edit from the keyboard like code in
//! a text editor, for laptops without a mouse. See `typing.rs`.
//!
//! Keys (when this window was clicked last): Delete, Ctrl+A, Ctrl+C/X/V (paste
//! lands under the mouse, or at the playhead),
//! Ctrl+D or Ctrl+B (duplicate after), Ctrl+Q (quantize), ↑↓ semitone,
//! Ctrl+↑↓ octave, ←→ nudge by snap, Ctrl+←→ by a beat, Esc.

use crate::keys::Action;
use crate::theme::{self, cr, stroke};
use crate::timeline::{self, Input, Overview, OverviewDrag, RowView, TimeView, VBar, VDrag, Wheel};
use crate::widgets;
use egui::{pos2, vec2, Align2, Color32, CursorIcon, FontId, Pos2, Rect, Sense, StrokeKind, Ui};
use lyra_model::{theory, ChannelId, Chord, History, Note, Project, Scale, TICKS_PER_BAR, TICKS_PER_STEP};

/// The velocity lane's starting height, and the least it can be.
mod bends;
mod typing;

const LANE_H: f32 = 56.0;
const LANE_MIN: f32 = 32.0;
/// The gap between the grid and the lane: the seam you drag to resize it.
const BEAT: u32 = TICKS_PER_STEP * 4;

pub const SNAPS: [(&str, u32); 7] =
    [("Free", 1), ("¼ step", 6), ("½ step", 12), ("Step", 24), ("½ beat", 48), ("Beat", 96), ("Bar", 384)];

enum Drag {
    None,
    /// Moving `originals`; `lead` = the note under the mouse (it's the one that snaps).
    Move {
        anchor_tick: f32,
        anchor_key: i32,
        originals: Vec<(usize, Note)>,
        lead: usize,
        free: bool,
    },
    /// A bend's arrival dot (or a note's "pull me" dot): where and when the
    /// note arrives.
    BendTo {
        note: usize,
        free: bool,
    },
    /// A bend's start dot: when its glide starts.
    BendStart {
        note: usize,
        free: bool,
    },
    /// A bend's ring: its shape.
    BendShape {
        note: usize,
        orig: f32,
        anchor_y: f32,
    },
    Resize {
        anchor_tick: f32,
        originals: Vec<(usize, Note)>,
        lead: usize,
        free: bool,
    },
    Select {
        from: Pos2,
        base: Vec<usize>,
    },
    Erase,
    /// Painting velocities; `last` = where the mouse was, so a fast stroke
    /// still reaches every note it crossed.
    Velocity {
        last: Pos2,
    },
    /// Shift+drag in the lane: a straight line from `from`; `before` = every
    /// note's velocity when it started (notes the line leaves go back).
    VelLine {
        from: Pos2,
        before: Vec<f32>,
    },
    /// The seam above the lane; `grab` = mouse distance from the lane's top.
    Lane {
        grab: f32,
    },
    Seek,
    /// Shift+drag on the ruler: drawing a loop region from `anchor` (ticks).
    /// `moved` false at release = it was a Shift+click, which clears the loop.
    Loop {
        anchor: f32,
        moved: bool,
    },
    Audition,
    /// The overview bar (pan or zoom), shared with the playlist.
    Overview(OverviewDrag),
    /// The vertical bar beside the grid (scroll or zoom the keys).
    VBar(VDrag),
    /// Middle mouse: grab the canvas and move it.
    Hand {
        last: Pos2,
    },
}

pub struct PianoRoll {
    /// Horizontal view: tick at the left edge, pixels per tick.
    time: TimeView,
    /// Key value at the top edge (fractional = smooth scrolling).
    view_top: f32,
    row_h: f32,
    /// The velocity lane's height (not remembered between runs).
    lane_h: f32,
    pub snap: u32,
    pub chord: Chord,
    pub show_scale: bool,
    pub show_ghosts: bool,
    selection: Vec<usize>,
    /// The loop region (pattern ticks), if one is drawn; see `timeline::loop_span`.
    pub looped: Option<(u32, u32)>,
    /// F was pressed: slide the view to the playhead on the next frame.
    reveal: bool,
    /// Default lengths for new notes: [drum channels, melodic channels].
    last_len: [u32; 2],
    last_vel: f32,
    /// The bend shape new bends get: the last one shaped, or of the last
    /// bent note clicked (like the length).
    last_tension: f32,
    clipboard: Vec<Note>,
    drag: Drag,
    audition: Option<u8>,
    /// (pattern, channel) being edited — selection resets when it changes.
    editing: Option<(usize, ChannelId)>,
    melodic: bool,
    /// Transport is running: note previews stay quiet.
    playing: bool,
    /// Where the mouse is over the grid (tick), for paste-at-mouse.
    hover_tick: Option<f32>,
    /// A MIDI file dropped on the grid, and the tick: the app reads it into
    /// the instrument being edited (and reports trouble).
    pub dropped_midi: Option<(std::path::PathBuf, u32)>,
    playhead: f64,
    /// Typing (keyboard editing), while it's on.
    typing: Option<typing::Typing>,
}

impl Default for PianoRoll {
    fn default() -> Self {
        Self {
            time: TimeView { scroll: 0.0, ppt: 0.9 },
            view_top: 76.0,
            row_h: theme::Metrics::DEFAULT.row_h,
            lane_h: LANE_H,
            snap: TICKS_PER_STEP,
            chord: Chord::Single,
            show_scale: true,
            show_ghosts: true,
            selection: Vec::new(),
            looped: None,
            reveal: false,
            last_len: [TICKS_PER_STEP, TICKS_PER_STEP * 2],
            last_vel: 0.8,
            last_tension: 0.0,
            clipboard: Vec::new(),
            drag: Drag::None,
            audition: None,
            editing: None,
            melodic: true,
            playing: false,
            hover_tick: None,
            dropped_midi: None,
            playhead: 0.0,
            typing: None,
        }
    }
}

/// Screen ↔ music coordinates for one frame.
#[derive(Clone, Copy)]
struct View {
    grid: Rect,
    scroll_x: f32,
    ppt: f32,
    view_top: f32,
    row_h: f32,
}

impl View {
    fn x(&self, tick: f32) -> f32 {
        self.grid.left() + (tick - self.scroll_x) * self.ppt
    }
    fn tick(&self, x: f32) -> f32 {
        (x - self.grid.left()) / self.ppt + self.scroll_x
    }
    /// Top edge of a key's row.
    fn y(&self, key: u8) -> f32 {
        self.grid.top() + (self.view_top - (key as f32 + 1.0)) * self.row_h
    }
    fn key(&self, y: f32) -> i32 {
        (self.view_top - (y - self.grid.top()) / self.row_h).floor() as i32
    }
    fn note_rect(&self, n: &Note) -> Rect {
        let y = self.y(n.key);
        Rect::from_min_max(pos2(self.x(n.start as f32), y), pos2(self.x((n.start + n.len) as f32), y + self.row_h))
    }
}

fn hit(view: &View, notes: &[Note], pos: Pos2) -> Option<usize> {
    (0..notes.len()).rev().find(|&i| view.note_rect(&notes[i]).contains(pos))
}

/// A note whose right end is under the mouse: inside the note's last
/// `edge_grab` points, or up to `edge_reach` points past it (same row).
fn edge_hit(view: &View, notes: &[Note], pos: Pos2) -> Option<usize> {
    let m = theme::m();
    (0..notes.len()).rev().find(|&i| {
        let r = view.note_rect(&notes[i]);
        let grab = m.edge_grab.min(r.width() * 0.45); // short notes stay movable
        (r.top()..r.bottom()).contains(&pos.y) && pos.x >= r.right() - grab && pos.x <= r.right() + m.edge_reach
    })
}

impl PianoRoll {
    /// Scroll so the channel's notes are in view (called when the roll opens).
    pub fn frame_notes(&mut self, notes: &[Note]) {
        if let Some(top) = notes.iter().map(|n| n.key).max() {
            self.view_top = top as f32 + 8.0;
        }
        self.time.scroll = 0.0;
    }

    fn sanitize(&mut self, pat: usize, ch: ChannelId, len: usize, melodic: bool) {
        if self.editing != Some((pat, ch)) {
            if self.editing.is_some_and(|(was, _)| was != pat) {
                self.looped = None; // a loop belongs to its pattern
            }
            self.editing = Some((pat, ch));
            self.selection.clear();
            self.drag = Drag::None;
        }
        self.melodic = melodic;
        self.selection.retain(|&i| i < len);
    }

    fn default_len(&self) -> u32 {
        self.last_len[self.melodic as usize]
    }

    fn set_default_len(&mut self, len: u32) {
        self.last_len[self.melodic as usize] = len;
    }

    /// The selected notes of (pattern, channel), if the roll is showing them.
    fn selected<'a>(&self, p: &'a Project, pat: usize, ch: usize) -> Vec<&'a Note> {
        let id = p.channels[ch].id;
        if self.editing != Some((pat, id)) {
            return Vec::new();
        }
        let notes = p.patterns[pat].notes(id);
        self.selection.iter().filter_map(|&i| notes.get(i)).collect()
    }

    /// The bars an export of "these bars" covers: the loop region, else the
    /// whole bars the selected notes are in.
    fn bars(&self, p: &Project, pat: usize, ch: usize) -> Option<(u32, u32)> {
        if let Some(range) = self.looped {
            return Some(range);
        }
        let sel = self.selected(p, pat, ch);
        let from = sel.iter().map(|n| n.start).min()?;
        let to = sel.iter().map(|n| n.start + n.len).max()?;
        Some((from / TICKS_PER_BAR * TICKS_PER_BAR, to.div_ceil(TICKS_PER_BAR).max(1) * TICKS_PER_BAR))
    }

    /// What the context bar (and F3) offers here right now.
    pub fn context(&self, p: &Project, pat: usize, ch: usize) -> Vec<(Action, String)> {
        let mut out = Vec::new();
        if !self.selected(p, pat, ch).is_empty() {
            out.push((Action::ExportNotesMidi, "Export notes as MIDI".to_string()));
        }
        if let Some((a, b)) = self.bars(p, pat, ch) {
            out.push((Action::ExportBarsMidi, format!("Export {} as MIDI", crate::midi::bars_label(a, b))));
        }
        out.push((Action::ExportPatternMidi, "Export pattern as MIDI".to_string()));
        // Only offered when there's something to un-double (MIDI files love octave doubling).
        let id = p.channels[ch].id;
        if self.editing == Some((pat, id)) {
            let notes = p.patterns[pat].notes(id);
            let among = (!self.selection.is_empty()).then_some(&self.selection[..]);
            let n = doubled(notes, among, false).len();
            if n > 0 {
                let s = if n == 1 { "" } else { "s" };
                out.push((Action::Undouble { keep_high: false }, format!("Remove {n} double{s}, keep lowest")));
                out.push((Action::Undouble { keep_high: true }, format!("Remove {n} double{s}, keep highest")));
            }
        }
        if self.looped.is_some() {
            out.push((Action::ClearLoop, "Clear loop".to_string()));
        }
        out
    }

    /// The MIDI an export action asks for (None: nothing to export).
    pub fn midi_export(&self, a: Action, p: &Project, pat: usize, ch: usize) -> Option<crate::midi::Export> {
        use crate::midi::{bars_label, section, Export};
        let pattern = &p.patterns[pat];
        let every = |from: u32, to: u32| {
            p.channels.iter().map(move |c| (c.name.clone(), section(pattern.notes(c.id), from, to))).collect::<Vec<_>>()
        };
        match a {
            Action::ExportNotesMidi => {
                // From the bar the first note is in, so the notes keep their place in the beat.
                let sel: Vec<Note> = self.selected(p, pat, ch).into_iter().cloned().collect();
                let from = sel.iter().map(|n| n.start).min()? / TICKS_PER_BAR * TICKS_PER_BAR;
                let to = sel.iter().map(|n| n.start + n.len).max()?;
                let name = format!("{} {}", pattern.name, p.channels[ch].name);
                Export::new(name, to - from, [(p.channels[ch].name.clone(), section(&sel, from, to))])
            }
            Action::ExportBarsMidi => {
                let (from, to) = self.bars(p, pat, ch)?;
                Export::new(format!("{} {}", pattern.name, bars_label(from, to)), to - from, every(from, to))
            }
            Action::ExportPatternMidi => {
                let len = pattern.play_length() * TICKS_PER_STEP;
                Export::new(pattern.name.clone(), len, every(0, len))
            }
            _ => None,
        }
    }

    /// Keyboard commands routed here by the app. Returns true if handled.
    pub fn action(&mut self, a: Action, p: &mut Project, h: &mut History, pat: usize, ch: usize) -> bool {
        let id = p.channels[ch].id;
        let len = p.patterns[pat].notes(id).len();
        let melodic = lyra_catalog::info(&p.channels[ch].instrument).is_some_and(|i| i.melodic);
        self.sanitize(pat, id, len, melodic);
        let snap = self.snap;
        if a == Action::ToggleTyping {
            self.toggle_typing();
            return true;
        }
        if a == Action::FindPlayhead {
            self.reveal = true;
            return true;
        }
        if self.typing.is_some() && self.typing_action(a, p, h, pat, id) {
            return true;
        }
        match a {
            Action::SelectAll => self.selection = (0..len).collect(),
            Action::Deselect => self.selection.clear(),
            Action::Copy | Action::Cut if !self.selection.is_empty() => {
                let notes = p.patterns[pat].notes(id);
                self.clipboard = self.selection.iter().map(|&i| notes[i].clone()).collect();
                if a == Action::Cut {
                    return self.action(Action::Delete, p, h, pat, ch);
                }
            }
            Action::Paste if !self.clipboard.is_empty() => {
                // Lands under the mouse if it's over the grid, else at the playhead;
                // keeps the copied rhythm and pitches. Comes in selected, ready to drag.
                h.checkpoint(p);
                // (Typing: at the caret, which then moves past what was pasted.)
                let at = self.hover_tick.unwrap_or(self.playhead as f32).max(0.0) as u32;
                let at = self.typing.as_ref().map_or((at / snap) * snap, |t| t.caret);
                let first = self.clipboard.iter().map(|n| n.start).min().unwrap_or(0);
                let end = self.clipboard.iter().map(|n| n.start + n.len).max().unwrap_or(first);
                if let Some(t) = &mut self.typing {
                    (t.caret, t.follow) = (at + end - first, true);
                }
                let notes = p.patterns[pat].notes_mut(id);
                let base = notes.len();
                notes.extend(self.clipboard.iter().map(|n| Note { start: n.start - first + at, ..n.clone() }));
                self.selection = (base..notes.len()).collect();
            }
            Action::Delete | Action::Backspace if !self.selection.is_empty() => {
                h.checkpoint(p);
                let sel = std::mem::take(&mut self.selection);
                remove_notes(p.patterns[pat].notes_mut(id), sel);
            }
            Action::Duplicate if !self.selection.is_empty() => {
                h.checkpoint(p);
                let notes = p.patterns[pat].notes_mut(id);
                let first = self.selection.iter().map(|&i| notes[i].start).min().unwrap_or(0);
                let last = self.selection.iter().map(|&i| notes[i].start + notes[i].len).max().unwrap_or(0);
                let shift = (last - first).div_ceil(BEAT).max(1) * BEAT; // keep the groove: whole beats
                let base = notes.len();
                for &i in &self.selection {
                    let mut n = notes[i].clone();
                    n.start += shift;
                    notes.push(n);
                }
                self.selection = (base..notes.len()).collect();
            }
            Action::Quantize => {
                h.checkpoint(p);
                let notes = p.patterns[pat].notes_mut(id);
                let all: Vec<usize> = (0..notes.len()).collect();
                let targets = if self.selection.is_empty() { &all } else { &self.selection };
                for &i in targets {
                    notes[i].start = timeline::snap(notes[i].start as f32, snap) as u32;
                }
            }
            Action::Undouble { keep_high } => {
                let notes = p.patterns[pat].notes(id);
                let among = (!self.selection.is_empty()).then_some(&self.selection[..]);
                let gone = doubled(notes, among, keep_high);
                if gone.is_empty() {
                    return true;
                }
                h.checkpoint(p);
                // What stays selected stays selected (indices shift down past the removed ones).
                let kept: Vec<usize> = self
                    .selection
                    .iter()
                    .filter(|i| !gone.contains(i))
                    .map(|&i| i - gone.iter().filter(|&&g| g < i).count())
                    .collect();
                remove_notes(p.patterns[pat].notes_mut(id), gone);
                self.selection = kept;
            }
            Action::Arrow { dx, dy, big, .. } if !self.selection.is_empty() => {
                h.checkpoint(p);
                let notes = p.patterns[pat].notes_mut(id);
                let dk = dy * if big { 12 } else { 1 };
                let dt = dx as i64 * if big { BEAT as i64 } else { snap as i64 };
                let ok = self.selection.iter().all(|&i| {
                    let k = notes[i].key as i32 + dk;
                    (0..=127).contains(&k) && notes[i].start as i64 + dt >= 0
                });
                if ok {
                    for &i in &self.selection {
                        notes[i].key = (notes[i].key as i32 + dk) as u8;
                        notes[i].start = (notes[i].start as i64 + dt) as u32;
                    }
                }
            }
            _ => return false,
        }
        true
    }

    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ui: &mut Ui,
        p: &mut Project,
        h: &mut History,
        pat: usize,
        ch: usize,
        playhead: f64,
        playing: bool,
        live_keys: &[u8],
        out: &mut Vec<Action>,
    ) {
        let ch_id = p.channels[ch].id;
        let color = theme::channel_color(p.channels[ch].color);
        let melodic = lyra_catalog::info(&p.channels[ch].instrument).is_some_and(|i| i.melodic);
        self.sanitize(pat, ch_id, p.patterns[pat].notes(ch_id).len(), melodic);
        self.playing = playing;
        self.playhead = playhead;
        let m = theme::m();

        // ── Layout ──
        let size = ui.available_size().max(vec2(320.0, 220.0));
        // Hover only: the editor reads the mouse itself, and a sensing canvas would
        // win egui's hit test over the docked panels' resize edges.
        let (rect, _resp) = ui.allocate_exact_size(size, Sense::hover());
        // The frame (gap borders): overview, ruler + grid, keys, the bar, the
        // velocity lane; one gap apart. The lane keeps a few rows of grid above it.
        let fixed = m.overview_h + m.ruler_h + 2.0 * lyra_kit::gap::GAP;
        let lane_max = (rect.height() - fixed - 4.0 * self.row_h).max(LANE_MIN);
        self.lane_h = self.lane_h.clamp(LANE_MIN, lane_max);
        let frame = timeline::Frame::layout(rect, m.keys_w, Some(self.lane_h));
        let (overview_r, ruler, grid, keys_r) = (frame.overview, frame.ruler, frame.grid, frame.heads);
        let vel = frame.lane.unwrap_or(grid);
        let vbar_lock = match self.drag {
            Drag::VBar(d) => Some(d.span()),
            _ => None,
        };
        let vbar = VBar { rect: frame.vbar, lock: vbar_lock };

        let input = timeline::Input::read(ui, rect);
        let Input {
            pos,
            pressed: pressed_p,
            pressed_right: pressed_s,
            pressed_middle: pressed_m,
            down,
            mods,
            hovering,
            ..
        } = input;
        let double_r = ui.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Secondary));
        let pattern_ticks = (p.patterns[pat].play_length() * TICKS_PER_STEP) as f32;
        let overview_lock = match self.drag {
            Drag::Overview(d) => Some(d.span()),
            _ => None,
        };
        let overview = Overview { rect: overview_r, area: grid, lock: overview_lock, content: pattern_ticks };
        if std::mem::take(&mut self.reveal) {
            // F: the playhead a quarter of the way in, so you see what's coming.
            self.time.scroll = (playhead as f32 - self.time.visible(grid) * 0.25).max(0.0);
        }
        let over_bars = pos.is_some_and(|p| overview_r.contains(p) || vbar.rect.contains(p));

        // ── Wheel ──
        if hovering && over_bars {
            // Wheel over a scrollbar zooms its axis, anchored at the top-left edge.
            if pos.is_some_and(|p| overview_r.contains(p)) {
                overview.wheel_zoom(&mut self.time, input.wheel.y, 0.08, 8.0);
            } else {
                let mut rv = self.rows(grid);
                vbar.wheel_zoom(&mut rv, input.wheel.y, grid.height() / 36.0, grid.height() / 6.0);
                self.set_rows(rv, grid);
            }
        } else if hovering {
            let view = self.view(grid);
            let hovered_note =
                pos.filter(|p| grid.contains(*p)).and_then(|pos| hit(&view, p.patterns[pat].notes(ch_id), pos));
            match timeline::wheel(&input, ruler) {
                Wheel::ZoomTime { factor, at } => self.zoom_time(factor, at, grid),
                Wheel::ZoomRows { factor, at } => {
                    // Pitch zoom, keeping the key under the mouse in place.
                    let anchor = self.view_top - (at - grid.top()) / self.row_h;
                    self.row_h = (self.row_h * factor).clamp(6.0, 36.0);
                    self.view_top = anchor + (at - grid.top()) / self.row_h;
                }
                Wheel::Scroll { y, .. } if y != 0.0 && hovered_note.is_some() && !mods.command => {
                    // Wheel over a note: velocity (of the selection, if that note is in it).
                    let i = hovered_note.unwrap_or(0);
                    h.checkpoint(p);
                    let targets = if self.selection.contains(&i) { self.selection.clone() } else { vec![i] };
                    let notes = p.patterns[pat].notes_mut(ch_id);
                    for t in targets {
                        notes[t].velocity = (notes[t].velocity - y.signum() * 0.05).clamp(0.05, 1.0);
                    }
                }
                Wheel::Scroll { x, y } => {
                    self.time.scroll += x / self.time.ppt;
                    self.view_top -= y / self.row_h; // rows count down from the top key
                }
                Wheel::None => {}
            }
        }
        let rows = grid.height() / self.row_h;
        self.view_top = self.view_top.clamp(rows.min(128.0), 128.0);
        self.time.scroll = self.time.scroll.max(0.0);
        // Typing: a held key grows its notes; the caret stays in view.
        if self.typing_frame(p.bpm, p, pat, ch_id) {
            ui.ctx().request_repaint();
        }
        self.typing_follow(grid, p.patterns[pat].notes(ch_id));
        let view = self.view(grid);
        self.hover_tick = pos.filter(|p| hovering && grid.contains(*p)).map(|p| view.tick(p.x));
        // A MIDI file from the browser: its notes land where it's dropped (on the grid).
        if let Some(tick) = self.hover_tick {
            if egui::DragAndDrop::has_payload_of_type::<crate::midi::MidiDrag>(ui.ctx()) {
                let at = timeline::snap(tick.max(0.0), self.snap).max(0.0) as u32;
                let x = view.x(at as f32);
                drop_line(ui, x, grid);
                if ui.input(|i| i.pointer.any_released()) {
                    if let Some(d) = egui::DragAndDrop::take_payload::<crate::midi::MidiDrag>(ui.ctx()) {
                        self.dropped_midi = Some((d.0.clone(), at));
                    }
                }
            }
        }

        // Double-click a bend's ring: a straight glide again.
        if hovering && ui.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary)) {
            if let Some(pos) = pos {
                if let Some(bends::Part::Ring(i)) = bends::hit(&view, p.patterns[pat].notes(ch_id), pos) {
                    h.checkpoint(p);
                    if let Some(b) = &mut p.patterns[pat].notes_mut(ch_id)[i].bend {
                        b.tension = 0.0;
                        self.last_tension = 0.0;
                    }
                }
            }
        }

        // Double right-click on a ghost note: jump to the channel it belongs to.
        if let (true, true, Some(pos)) = (hovering && double_r, self.show_ghosts, pos) {
            if grid.contains(pos) && hit(&view, p.patterns[pat].notes(ch_id), pos).is_none() {
                let ghost_owner = p.channels.iter().enumerate().find(|(i, c)| {
                    *i != ch
                        && lyra_catalog::info(&c.instrument).is_some_and(|inst| inst.melodic)
                        && hit(&view, p.patterns[pat].notes(c.id), pos).is_some()
                });
                if let Some((i, _)) = ghost_owner {
                    out.push(Action::SelectChannel(i));
                }
            }
        }

        // ── Mouse ──
        let (scale, root) = (p.scale, p.key_root);
        if hovering && pressed_m {
            if let Some(pos) = pos {
                self.drag = Drag::Hand { last: pos };
            }
        } else if hovering && (pressed_p || pressed_s) {
            if let Some(pos) = pos {
                self.press(
                    pos,
                    pressed_p,
                    mods,
                    &view,
                    (&overview, &vbar),
                    ruler,
                    keys_r,
                    vel,
                    pattern_ticks,
                    p,
                    h,
                    pat,
                    ch_id,
                    scale,
                    root,
                    out,
                );
            }
        }
        if down {
            if let Some(pos) = pos {
                // Held at or past an edge while moving, resizing or selecting:
                // the view scrolls, and the drag follows (a note goes up an
                // octave by holding it at the top edge).
                let horizontal = matches!(self.drag, Drag::Move { .. } | Drag::Resize { .. } | Drag::Select { .. });
                let vertical = matches!(self.drag, Drag::Move { .. } | Drag::Select { .. });
                if horizontal {
                    let egui::Vec2 { x: dx, y: dy } = timeline::edge_pan_2d(pos, grid, input.dt, vertical);
                    if dx != 0.0 || dy != 0.0 {
                        let (scroll0, top0) = (self.time.scroll, self.view_top);
                        self.time.scroll = (self.time.scroll + dx / self.time.ppt).max(0.0);
                        self.view_top = (self.view_top - dy / self.row_h).clamp(rows.min(128.0), 128.0);
                        // A rubber band keeps its anchor on the music, not on the screen.
                        if let Drag::Select { from, .. } = &mut self.drag {
                            from.x -= (self.time.scroll - scroll0) * self.time.ppt;
                            from.y += (self.view_top - top0) * self.row_h;
                        }
                        ui.ctx().request_repaint();
                    }
                }
                let view = self.view(grid);
                self.drag_to(pos, mods, &view, vel, (&overview, &vbar), p, pat, ch_id, out);
            }
        } else if !matches!(self.drag, Drag::None) {
            if let Some(k) = self.audition.take() {
                out.push(Action::NoteOff(k));
            }
            if matches!(self.drag, Drag::Loop { moved: false, .. }) {
                self.looped = None; // Shift+click: no loop
            }
            if let Drag::BendTo { note, .. } | Drag::BendStart { note, .. } = self.drag {
                // Both ends let go on the note's own row: no bend.
                if let Some(n) = p.patterns[pat].notes_mut(ch_id).get_mut(note) {
                    if n.bend.is_some_and(|b| b.semitones == 0 && b.begin == 0) {
                        n.bend = None;
                    }
                }
            }
            self.drag = Drag::None;
        }

        // Cursor feedback
        let on_seam = matches!(self.drag, Drag::Lane { .. })
            || (matches!(self.drag, Drag::None) && hovering && pos.is_some_and(|p| seam(grid, vel).contains(p)));
        if on_seam {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
        } else if let (true, Some(pos), Drag::None) =
            (hovering && grid.contains(pos.unwrap_or_default()), pos, &self.drag)
        {
            let notes = p.patterns[pat].notes(ch_id);
            if let Some(part) = bends::hit(&view, notes, pos) {
                ui.ctx().set_cursor_icon(match part {
                    bends::Part::Start(_) => CursorIcon::Move,
                    bends::Part::End(_) => CursorIcon::Move,
                    bends::Part::Ring(_) => CursorIcon::ResizeVertical,
                    bends::Part::Curve(_) => CursorIcon::Default,
                });
            } else if bends::grip_hit(&view, notes, pos).is_some() {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
            } else if edge_hit(&view, notes, pos).is_some() {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
            } else if hit(&view, notes, pos).is_some() {
                ui.ctx().set_cursor_icon(CursorIcon::Grab);
            }
        } else if matches!(
            self.drag,
            Drag::Move { .. }
                | Drag::Hand { .. }
                | Drag::Overview(OverviewDrag::Pan { .. })
                | Drag::VBar(VDrag::Pan { .. })
        ) {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        } else if matches!(self.drag, Drag::VBar(VDrag::Edge { .. })) {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
        } else if matches!(self.drag, Drag::Resize { .. } | Drag::Overview(OverviewDrag::Edge { .. })) {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }

        // ── Paint ──
        let view = self.view(grid); // the drag may have scrolled or zoomed
                                    // Each cell paints only inside itself.
        frame.paint(ui.painter(), rect);
        let on_grid = ui.painter_at(grid);
        let on_time = ui.painter_at(frame.time);
        let play = playhead as f32;
        self.paint_grid(&on_grid, &view, pattern_ticks, scale, root);
        self.paint_typing_under(&on_grid, &view, color);
        self.paint_notes(&on_grid, &view, p, pat, ch, color, playing.then_some(playhead));
        let mouse = pos.filter(|p| hovering && grid.contains(*p));
        self.paint_bends(&on_grid, &view, p.patterns[pat].notes(ch_id), theme::shade(color, 1.15), mouse);
        self.paint_typing_over(&on_time, &view, ruler, color);
        if let (Drag::Select { from, .. }, Some(pos)) = (&self.drag, pos) {
            timeline::paint_rubber_band(&on_grid, *from, pos);
        }
        let painter = ui.painter_at(overview_r);
        // A tiny silhouette of the channel's notes, so you can see where things are.
        overview.paint(&painter, &self.time, matches!(self.drag, Drag::Overview(_)), Some((play, playing)), || {
            for n in p.patterns[pat].notes(ch_id) {
                let x0 = overview.x_of(&self.time, n.start as f32);
                let x1 = overview.x_of(&self.time, (n.start + n.len) as f32);
                let y = overview_r.center().y;
                painter.rect_filled(
                    Rect::from_min_max(pos2(x0, y - 1.0), pos2(x1.max(x0 + 1.0), y + 1.0)),
                    cr(0),
                    color.gamma_multiply(0.5),
                );
            }
        });
        vbar.paint(&ui.painter_at(frame.vbar), &self.rows(grid), matches!(self.drag, Drag::VBar(_)));
        // Playhead: a bright line while playing, a dim marker (where Play starts) when stopped.
        timeline::paint_ruler(&on_time, &self.time, ruler, pattern_ticks, Some((play, playing)), grid);
        if let Some(range) = self.looped {
            timeline::paint_loop(&on_time, &self.time, ruler, grid, range);
        }
        if let Some(pos) = pos.filter(|p| hovering && (grid.contains(*p) || ruler.contains(*p))) {
            timeline::paint_cursor(&on_time, pos.x, ruler, grid);
        }
        let sounding: Vec<u8> = if playing {
            p.patterns[pat]
                .notes(ch_id)
                .iter()
                .filter(|n| (n.start as f64..(n.start + n.len) as f64).contains(&playhead))
                .map(|n| n.key)
                .collect()
        } else {
            Vec::new()
        };
        self.paint_keys(&ui.painter_at(keys_r), &view, keys_r, color, live_keys, &sounding, scale, root);
        self.paint_velocity(&ui.painter_at(vel), &view, vel, p, pat, ch_id, color);
        if let (Drag::VelLine { from, .. }, Some(pos)) = (&self.drag, pos) {
            // The ruler you're drawing with: a thin line with a dot at each end.
            let to = pos2(pos.x, pos.y.clamp(vel.top() + 2.0, vel.bottom() - 2.0));
            let from = pos2(from.x, from.y.clamp(vel.top() + 2.0, vel.bottom() - 2.0));
            let lane = ui.painter_at(vel);
            lane.line_segment([from, to], stroke(1.5, theme::TEXT));
            for end in [from, to] {
                lane.circle_filled(end, 3.0, theme::TEXT);
            }
        }
        // The lane's grip (the same one as the panels' seams).
        if let Some(gap) = frame.lane_gap {
            let state = match (on_seam, matches!(self.drag, Drag::Lane { .. })) {
                (_, true) => widgets::Grip::Dragged,
                (true, false) => widgets::Grip::Hot,
                (false, false) => widgets::Grip::Idle,
            };
            widgets::gap_grip(ui.ctx(), ui.layer_id(), gap, state);
        }
    }

    fn view(&self, grid: Rect) -> View {
        View { grid, scroll_x: self.time.scroll, ppt: self.time.ppt, view_top: self.view_top, row_h: self.row_h }
    }

    /// Zoom the time axis by `factor`, keeping the tick under screen-x `anchor_x` still.
    fn zoom_time(&mut self, factor: f32, anchor_x: f32, grid: Rect) {
        self.time.zoom_at(grid, factor, anchor_x, 0.08, 8.0);
    }

    /// The keys as rows for the vertical bar: row 0 is key 127 at the top.
    fn rows(&self, grid: Rect) -> RowView {
        RowView { start: 128.0 - self.view_top, visible: grid.height() / self.row_h, total: 128.0 }
    }

    /// Apply a vertical-bar change (scroll and/or row height).
    fn set_rows(&mut self, rv: RowView, grid: Rect) {
        self.row_h = (grid.height() / rv.visible.max(1.0)).clamp(6.0, 36.0);
        self.view_top = 128.0 - rv.start;
    }

    /// The piano roll's controls; the area draws them on its header row.
    pub fn toolbar(&mut self, ui: &mut Ui, p: &mut Project, h: &mut History, color: Color32, ch: usize) {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 4.0, color);
            ui.label(egui::RichText::new(&p.channels[ch].name).strong());
            ui.add_space(10.0);

            ui.label(egui::RichText::new("snap").small().color(theme::TEXT_DIM));
            let snap_name = SNAPS.iter().find(|s| s.1 == self.snap).map_or("?", |s| s.0);
            let _ = snap_name;
            let rows: Vec<_> = SNAPS.iter().map(|(n, _)| widgets::DropRow::text(*n)).collect();
            let at = SNAPS.iter().position(|s| s.1 == self.snap).unwrap_or(0);
            if let Some(i) = widgets::dropdown(ui, "pr-snap", 96.0, &rows, at, false, "") {
                self.snap = SNAPS[i].1;
            }

            ui.label(egui::RichText::new("stamp").small().color(theme::TEXT_DIM));
            let rows: Vec<_> = Chord::ALL.iter().map(|c| widgets::DropRow::text(c.name())).collect();
            let at = Chord::ALL.iter().position(|c| *c == self.chord).unwrap_or(0);
            let hint = "What one click places. 'In key' chords always fit the song's key.";
            if let Some(i) = widgets::dropdown(ui, "pr-chord", 130.0, &rows, at, false, hint) {
                self.chord = Chord::ALL[i];
            }

            // The song's key: root and scale, dropdowns like the rest.
            ui.label(egui::RichText::new("key").small().color(theme::TEXT_DIM));
            let (mut root, mut scale) = (p.key_root, p.scale);
            let rows: Vec<_> = theory::NOTE_NAMES.iter().map(|n| widgets::DropRow::text(*n)).collect();
            if let Some(i) =
                widgets::dropdown(ui, "pr-root", 56.0, &rows, root as usize, false, "The song's key: its root note")
            {
                root = i as u8;
            }
            let rows: Vec<_> = Scale::ALL.iter().map(|s| widgets::DropRow::text(s.name())).collect();
            let at = Scale::ALL.iter().position(|s| *s == scale).unwrap_or(0);
            if let Some(i) = widgets::dropdown(ui, "pr-scale", 130.0, &rows, at, false, "The song's key: its scale") {
                scale = Scale::ALL[i];
            }
            if (root, scale) != (p.key_root, p.scale) {
                h.checkpoint(p);
                p.key_root = root;
                p.scale = scale;
            }
            let lit = self.typing.is_some().then_some(theme::L_MINT);
            let hint = "Type notes from the keyboard, like code (Enter starts, Esc ends): \
                        ← → caret, Ctrl jumps notes, Shift selects, Alt+← → length, ↑↓ pitch, \
                        Backspace / Delete, Home / End, Ctrl+V pastes at the caret.";
            if widgets::button(ui, widgets::Legend::Text("TYPE"), lit, hint).clicked() {
                self.toggle_typing();
            }
            // View options: a menu drawer with toggles.
            let resp = widgets::bare_button(ui, "VIEW", false, "What the piano roll shows");
            let rows = [
                widgets::DropRow::toggle("Shade notes outside the key", self.show_scale),
                widgets::DropRow::toggle("Show other channels (ghost notes)", self.show_ghosts),
            ];
            match widgets::menu_drawer(ui, &resp, "pr-view", 300.0, &rows) {
                Some(0) => self.show_scale = !self.show_scale,
                Some(1) => self.show_ghosts = !self.show_ghosts,
                _ => {}
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn press(
        &mut self,
        pos: Pos2,
        primary: bool,
        mods: egui::Modifiers,
        view: &View,
        (overview, vbar): (&Overview, &VBar),
        ruler: Rect,
        keys_r: Rect,
        vel: Rect,
        pattern_ticks: f32,
        p: &mut Project,
        h: &mut History,
        pat: usize,
        ch_id: ChannelId,
        scale: Scale,
        root: u8,
        out: &mut Vec<Action>,
    ) {
        let free = mods.alt;
        let snap = if free { 1 } else { self.snap };
        if primary && seam(view.grid, vel).contains(pos) {
            self.drag = Drag::Lane { grab: pos.y - vel.top() };
        } else if view.grid.contains(pos) {
            h.checkpoint(p);
            let notes = p.patterns[pat].notes_mut(ch_id);
            if !primary {
                self.selection.clear();
                // Right-click a bend: gone. A note: erase it (and keep erasing).
                if let Some(
                    bends::Part::Start(i) | bends::Part::End(i) | bends::Part::Ring(i) | bends::Part::Curve(i),
                ) = bends::hit(view, notes, pos)
                {
                    notes[i].bend = None;
                    return;
                }
                if let Some(i) = hit(view, notes, pos) {
                    notes.remove(i);
                }
                self.drag = Drag::Erase;
                return;
            }
            match bends::hit(view, notes, pos) {
                Some(bends::Part::End(note)) => {
                    self.drag = Drag::BendTo { note, free };
                    return;
                }
                Some(bends::Part::Start(note)) => {
                    self.drag = Drag::BendStart { note, free };
                    return;
                }
                Some(bends::Part::Ring(note)) => {
                    let orig = notes[note].bend.map_or(0.0, |b| b.tension);
                    self.drag = Drag::BendShape { note, orig, anchor_y: pos.y };
                    return;
                }
                _ => {}
            }
            if let Some((note, after)) = bends::grip_hit(view, notes, pos) {
                self.drag = if after { Drag::BendTo { note, free } } else { Drag::BendStart { note, free } };
                return;
            }
            if mods.command {
                let base = if mods.shift { self.selection.clone() } else { Vec::new() };
                self.drag = Drag::Select { from: pos, base };
                return;
            }
            let anchor_tick = view.tick(pos.x);
            let anchor_key = view.key(pos.y);
            let edge = edge_hit(view, notes, pos);
            match edge.or_else(|| hit(view, notes, pos)) {
                Some(i) => {
                    if !self.selection.contains(&i) {
                        self.selection = vec![i];
                    }
                    let (len, velocity) = (notes[i].len, notes[i].velocity);
                    let near_edge = edge.is_some();
                    let mut lead_i = i;
                    if mods.shift && !near_edge {
                        // Duplicate the selection; drag the copies.
                        let base = notes.len();
                        let at = self.selection.iter().position(|&j| j == i).unwrap_or(0);
                        for &j in &self.selection {
                            let n = notes[j].clone();
                            notes.push(n);
                        }
                        self.selection = (base..notes.len()).collect();
                        lead_i = self.selection[at];
                    }
                    let originals: Vec<(usize, Note)> = self.selection.iter().map(|&j| (j, notes[j].clone())).collect();
                    let lead = originals.iter().position(|(j, _)| *j == lead_i).unwrap_or(0);
                    let key = notes[lead_i].key;
                    self.set_default_len(len); // "use this length from now on"
                    self.last_vel = velocity;
                    if let Some(b) = notes[lead_i].bend {
                        self.last_tension = b.tension;
                    }
                    if near_edge {
                        self.drag = Drag::Resize { anchor_tick, originals, lead, free };
                    } else {
                        self.preview(key, out);
                        self.drag = Drag::Move { anchor_tick, anchor_key, originals, lead, free };
                    }
                }
                None => {
                    // Place a note — or a whole chord — and keep dragging it.
                    let key = anchor_key.clamp(0, 127) as u8;
                    let start = (anchor_tick.max(0.0) as u32 / snap) * snap;
                    let (len, velocity) = (self.default_len(), self.last_vel);
                    let base = notes.len();
                    for k in self.chord.keys(key, scale, root) {
                        notes.push(Note { start, len, key: k, velocity, bend: None });
                    }
                    self.selection = (base..notes.len()).collect();
                    let originals = self.selection.iter().map(|&j| (j, notes[j].clone())).collect();
                    let first = notes[base].key;
                    self.preview(first, out);
                    self.drag = Drag::Move { anchor_tick, anchor_key, originals, lead: 0, free };
                }
            }
        } else if overview.rect.contains(pos) && primary {
            self.drag = Drag::Overview(overview.press(&mut self.time, pos));
        } else if vbar.rect.contains(pos) && primary {
            let mut rv = self.rows(view.grid);
            self.drag = Drag::VBar(vbar.press(&mut rv, pos));
            self.set_rows(rv, view.grid);
        } else if ruler.contains(pos) && primary && mods.shift {
            self.drag = Drag::Loop { anchor: view.tick(pos.x), moved: false };
        } else if ruler.contains(pos) && primary {
            // The piano roll's ruler is about *this pattern*: hear it from here.
            // (In song mode the app finds where this pattern plays in the song.)
            let tick = view.tick(pos.x).clamp(0.0, pattern_ticks - 1.0);
            out.push(Action::SeekPattern(tick as f64));
            self.drag = Drag::Seek;
            self.typing_seek(tick);
        } else if keys_r.contains(pos) && primary {
            let key = view.key(pos.y).clamp(0, 127) as u8;
            self.audition(key, out);
            self.drag = Drag::Audition;
        } else if vel.contains(pos) && primary {
            h.checkpoint(p);
            if mods.shift {
                let before = p.patterns[pat].notes(ch_id).iter().map(|n| n.velocity).collect();
                self.drag = Drag::VelLine { from: pos, before };
            } else {
                self.drag = Drag::Velocity { last: pos };
                // Paint where it was pressed, too.
                self.drag_to_velocity(pos, pos, view, vel, p, pat, ch_id);
            }
        }
    }

    /// A note preview while editing — silent while the song is playing.
    fn preview(&mut self, key: u8, out: &mut Vec<Action>) {
        if !self.playing {
            self.audition(key, out);
        }
    }

    fn audition(&mut self, key: u8, out: &mut Vec<Action>) {
        if self.audition == Some(key) {
            return;
        }
        if let Some(prev) = self.audition.take() {
            out.push(Action::NoteOff(prev));
        }
        out.push(Action::NoteOn(key));
        self.audition = Some(key);
    }

    #[allow(clippy::too_many_arguments)]
    fn drag_to(
        &mut self,
        pos: Pos2,
        mods: egui::Modifiers,
        view: &View,
        vel: Rect,
        (overview, vbar): (&Overview, &VBar),
        p: &mut Project,
        pat: usize,
        ch_id: ChannelId,
        out: &mut Vec<Action>,
    ) {
        let mut drag = std::mem::replace(&mut self.drag, Drag::None);
        let pattern_ticks = (p.patterns[pat].play_length() * TICKS_PER_STEP) as f32;
        let notes = p.patterns[pat].notes_mut(ch_id);
        match &mut drag {
            Drag::Move { anchor_tick, anchor_key, originals, lead, free } => {
                *free |= mods.alt; // latch: once free, free until the mouse is released
                let snap = if *free { 1 } else { self.snap };
                let lead_note = &originals[*lead].1;
                let start = lead_note.start as f32;
                let to = timeline::drag_to_grid(start, *anchor_tick, view.tick(pos.x), view.ppt, snap);
                let snapped = to.unwrap_or(start).max(0.0);
                let min_start = originals.iter().map(|(_, n)| n.start).min().unwrap_or(0) as i64;
                let dt = (snapped as i64 - lead_note.start as i64).max(-min_start);
                let (lo, hi) = originals
                    .iter()
                    .fold((127i32, 0i32), |(lo, hi), (_, n)| (lo.min(n.key as i32), hi.max(n.key as i32)));
                let dk = (view.key(pos.y) - *anchor_key).clamp(-lo, 127 - hi);
                for (i, n) in originals.iter() {
                    if let Some(note) = notes.get_mut(*i) {
                        note.start = (n.start as i64 + dt) as u32;
                        note.key = (n.key as i32 + dk) as u8;
                    }
                }
                let key = (lead_note.key as i32 + dk) as u8;
                self.preview(key, out);
            }
            Drag::Resize { anchor_tick, originals, lead, free } => {
                *free |= mods.alt;
                let snap = if *free { 1 } else { self.snap };
                let lead_note = &originals[*lead].1;
                let to = timeline::drag_to_grid(lead_note.len as f32, *anchor_tick, view.tick(pos.x), view.ppt, snap);
                let new_len = to.map_or(lead_note.len as i64, |t| t.max(snap as f32) as i64);
                let dl = new_len - lead_note.len as i64;
                for (i, n) in originals.iter() {
                    if let Some(note) = notes.get_mut(*i) {
                        note.len = (n.len as i64 + dl).max(snap.min(n.len) as i64) as u32;
                    }
                }
                if to.is_some() {
                    self.set_default_len(new_len as u32);
                }
            }
            Drag::Select { from, base } => {
                let r = Rect::from_two_pos(*from, pos);
                let mut sel = base.clone();
                sel.extend((0..notes.len()).filter(|&i| view.note_rect(&notes[i]).intersects(r) && !base.contains(&i)));
                self.selection = sel;
            }
            Drag::Erase => {
                if let Some(i) = hit(view, notes, pos) {
                    notes.remove(i);
                }
            }
            Drag::BendTo { note, free } => {
                *free |= mods.alt;
                self.drag_bend_to(view, notes, *note, pos, *free);
            }
            Drag::BendStart { note, free } => {
                *free |= mods.alt;
                self.drag_bend_start(view, notes, *note, pos, *free);
            }
            Drag::BendShape { note, orig, anchor_y } => {
                Self::drag_bend_shape(view, notes, *note, *orig, *anchor_y, pos.y);
                if let Some(b) = notes.get(*note).and_then(|n| n.bend) {
                    self.last_tension = b.tension;
                }
            }
            Drag::Velocity { last } => {
                let from = std::mem::replace(last, pos);
                self.drag = drag;
                self.drag_to_velocity(from, pos, view, vel, p, pat, ch_id);
                return;
            }
            Drag::VelLine { from, before } => {
                // Notes between the ends sit on the line; the rest keep (or get back) their own.
                let (a, b) = (from.x.min(pos.x), from.x.max(pos.x));
                for (i, n) in notes.iter_mut().enumerate() {
                    let x = view.x(n.start as f32);
                    let mine = self.selection.is_empty() || self.selection.contains(&i);
                    n.velocity = match before.get(i) {
                        Some(_) if mine && (a - 4.0..=b + 4.0).contains(&x) => line_value(*from, pos, x, vel),
                        Some(&v) => v,
                        None => n.velocity,
                    };
                }
                self.last_vel = lane_value(pos.y, vel);
            }
            Drag::Lane { grab } => {
                self.lane_h = vel.bottom() - (pos.y - *grab); // clamped in `show`
            }
            Drag::Seek => out.push(Action::SeekPattern(view.tick(pos.x).clamp(0.0, pattern_ticks - 1.0) as f64)),
            Drag::Loop { anchor, moved } => {
                let tick = view.tick(pos.x).clamp(0.0, pattern_ticks);
                *moved |= (tick - *anchor).abs() * view.ppt >= 3.0;
                if *moved {
                    let step = if mods.alt { 1 } else { self.snap };
                    self.looped = Some(timeline::loop_span(*anchor, tick, step));
                }
            }
            Drag::Audition => {
                let key = view.key(pos.y).clamp(0, 127) as u8;
                self.audition(key, out);
            }
            Drag::Overview(od) => overview.drag(&mut self.time, *od, pos, TICKS_PER_STEP as f32 * 2.0, 8.0),
            Drag::VBar(vd) => {
                let mut rv = self.rows(view.grid);
                vbar.drag(&mut rv, *vd, pos, view.grid.height() / 36.0, view.grid.height() / 6.0);
                self.set_rows(rv, view.grid);
            }
            Drag::Hand { last } => {
                let d = pos - *last;
                self.time.scroll = (self.time.scroll - d.x / self.time.ppt).max(0.0);
                self.view_top += d.y / self.row_h;
                *last = pos;
            }
            Drag::None => {}
        }
        self.drag = drag;
    }

    /// A velocity stroke from `a` to `b`: every note it crossed takes the
    /// stroke's height where it crossed it.
    #[allow(clippy::too_many_arguments)]
    fn drag_to_velocity(
        &mut self,
        a: Pos2,
        b: Pos2,
        view: &View,
        vel: Rect,
        p: &mut Project,
        pat: usize,
        ch_id: ChannelId,
    ) {
        let (lo, hi) = (a.x.min(b.x) - 4.0, a.x.max(b.x) + 4.0);
        for (i, n) in p.patterns[pat].notes_mut(ch_id).iter_mut().enumerate() {
            let x = view.x(n.start as f32);
            if (lo..=hi).contains(&x) && (self.selection.is_empty() || self.selection.contains(&i)) {
                n.velocity = line_value(a, b, x, vel);
            }
        }
        self.last_vel = lane_value(b.y, vel);
    }

    fn paint_grid(&self, painter: &egui::Painter, v: &View, pattern_ticks: f32, scale: Scale, root: u8) {
        let g = v.grid;
        painter.rect_filled(g, cr(0), theme::ROLL_WHITE_ROW);
        let lo = v.key(g.bottom()).max(0);
        let hi = v.key(g.top()).min(127);
        for key in lo..=hi {
            let key = key as u8;
            let y = v.y(key);
            let row = Rect::from_min_max(pos2(g.left(), y), pos2(g.right(), y + v.row_h));
            let in_scale = !self.show_scale || scale.contains(root, key);
            let fill = match (theory::is_black(key), in_scale) {
                (_, false) => Some(theme::ROLL_OUT_ROW),
                (true, true) => Some(theme::ROLL_BLACK_ROW),
                (false, true) => None,
            };
            if let Some(f) = fill {
                painter.rect_filled(row, cr(0), f);
            }
            if self.show_scale && key % 12 == root % 12 {
                painter.rect_filled(row, cr(0), theme::MINT.gamma_multiply(0.05));
            }
            let line = if key.is_multiple_of(12) { theme::LINE } else { theme::LINE.gamma_multiply(0.45) };
            painter.hline(g.x_range(), y + v.row_h, stroke(1.0, line));
        }

        crate::timeline::shade_bars(painter, g, |t| v.x(t));
        // Vertical lines: steps faint, beats stronger, bars strongest — all dark.
        let first = (v.scroll_x / TICKS_PER_STEP as f32).floor().max(0.0) as u32;
        let last = (v.tick(g.right()) / TICKS_PER_STEP as f32).ceil() as u32;
        let step_px = TICKS_PER_STEP as f32 * v.ppt;
        for s in first..=last {
            let t = s * TICKS_PER_STEP;
            let x = v.x(t as f32);
            let (alpha, show) = if t.is_multiple_of(TICKS_PER_BAR) {
                (1.0, true)
            } else if t.is_multiple_of(BEAT) {
                (0.6, step_px * 4.0 >= 8.0)
            } else {
                (0.28, step_px >= 7.0)
            };
            if show {
                painter.vline(x, g.y_range(), stroke(1.0, theme::LINE.gamma_multiply(alpha)));
            }
        }
        // Beyond the pattern's end: dimmed.
        let end = v.x(pattern_ticks);
        if end < g.right() {
            painter.rect_filled(
                Rect::from_min_max(pos2(end.max(g.left()), g.top()), g.right_bottom()),
                cr(0),
                Color32::from_black_alpha(90),
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_notes(
        &self,
        painter: &egui::Painter,
        v: &View,
        p: &Project,
        pat: usize,
        ch: usize,
        color: Color32,
        playhead: Option<f64>,
    ) {
        let pattern = &p.patterns[pat];
        if self.show_ghosts {
            // Ghosts: other melodic channels' notes, so you can write around them.
            for (other_i, other) in p.channels.iter().enumerate() {
                let melodic = lyra_catalog::info(&other.instrument).is_some_and(|i| i.melodic);
                if other_i == ch || !melodic {
                    continue;
                }
                let c = theme::channel_color(other.color);
                for n in pattern.notes(other.id) {
                    let r = v.note_rect(n).shrink2(vec2(0.5, 1.5));
                    painter.rect_filled(r, cr(1), c.gamma_multiply(0.13));
                }
            }
        }
        for (i, n) in pattern.notes(p.channels[ch].id).iter().enumerate() {
            let r = v.note_rect(n).shrink2(vec2(0.5, 0.5));
            let selected = self.selection.contains(&i);
            let playing = playhead.is_some_and(|t| (n.start as f64..(n.start + n.len) as f64).contains(&t));
            // Flat keys: a dark recess outline, a flat fill in the channel's
            // light (softer notes dimmer), brighter while sounding. Selected
            // notes get a white ring outside the dark one, which reads on any
            // note colour and on the grid.
            let mut fill = theme::shade(color, 0.6 + 0.4 * n.velocity);
            if playing {
                fill = theme::shade(fill, 1.12);
            }
            // Slightly see-through, so notes that overlap (or hide each other) show.
            painter.rect_filled(r, cr(3), theme::KEY_RECESS.gamma_multiply(0.9));
            painter.rect_filled(r.shrink(1.0), cr(2), fill.gamma_multiply(0.78));
            if selected {
                painter.rect_stroke(r, cr(3), stroke(1.5, theme::TEXT), StrokeKind::Outside);
            }
            if r.width() > 30.0 && v.row_h >= 10.0 {
                painter.text(
                    r.left_center() + vec2(4.0, 0.0),
                    Align2::LEFT_CENTER,
                    theory::note_name(n.key),
                    FontId::proportional(9.0),
                    theme::key_ink(true),
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_keys(
        &self,
        painter: &egui::Painter,
        v: &View,
        r: Rect,
        color: Color32,
        live: &[u8],
        sounding: &[u8],
        scale: Scale,
        root: u8,
    ) {
        painter.rect_filled(r, cr(0), theme::KEY_WHITE);
        let lo = v.key(r.bottom()).max(0);
        let hi = v.key(r.top()).min(127);
        for key in lo..=hi {
            let key = key as u8;
            let y = v.y(key);
            let row = Rect::from_min_max(pos2(r.left(), y), pos2(r.right(), y + v.row_h));
            let lit = live.contains(&key) || sounding.contains(&key) || self.audition == Some(key);
            if theory::is_black(key) {
                let black = Rect::from_min_max(row.min, pos2(r.left() + r.width() * 0.62, row.max.y));
                painter.rect_filled(black, cr(0), if lit { color } else { theme::KEY_BLACK });
            } else {
                if lit {
                    painter.rect_filled(row, cr(0), color);
                }
                if matches!(key % 12, 0 | 5) {
                    painter.hline(r.x_range(), y + v.row_h, stroke(1.0, theme::KEY_EDGE));
                    // B|C and E|F seams
                }
            }
            if self.show_scale && !scale.contains(root, key) && !theory::is_black(key) && !lit {
                painter.rect_filled(row, cr(0), Color32::from_black_alpha(40));
            }
            if key.is_multiple_of(12) {
                painter.text(
                    pos2(r.right() - 4.0, y + v.row_h * 0.5),
                    Align2::RIGHT_CENTER,
                    theory::note_name(key),
                    FontId::proportional(8.5),
                    theme::KEY_BLACK,
                );
            }
        }
        painter.vline(r.right() - 0.5, r.y_range(), stroke(1.0, theme::LINE));
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_velocity(
        &self,
        painter: &egui::Painter,
        v: &View,
        r: Rect,
        p: &Project,
        pat: usize,
        ch_id: ChannelId,
        color: Color32,
    ) {
        painter.rect_filled(r, cr(2), theme::INSET);
        for (i, n) in p.patterns[pat].notes(ch_id).iter().enumerate() {
            let x = v.x(n.start as f32);
            if x < r.left() || x > r.right() {
                continue;
            }
            let top = r.bottom() - n.velocity * (r.height() - 4.0);
            let c = if self.selection.contains(&i) { theme::TEXT } else { color };
            painter.vline(x + 0.5, top..=r.bottom(), stroke(1.5, c.gamma_multiply(0.8)));
            painter.circle_filled(pos2(x + 0.5, top), 2.5, c);
        }
    }
}

/// How far apart two notes' starts may be and still count as "the same
/// moment" when un-doubling (a played MIDI file is never exact).
const DOUBLE_SLACK: u32 = TICKS_PER_STEP / 4;

/// The notes to remove when un-doubling (indices, ascending): among the notes
/// `among` (or all), those starting at the same moment that are the same note
/// or an octave or more apart. Of each such group the lowest stays (or the
/// highest); of exact copies, the longest.
fn doubled(notes: &[Note], among: Option<&[usize]>, keep_high: bool) -> Vec<usize> {
    let mut idx: Vec<usize> = among.map_or_else(|| (0..notes.len()).collect(), <[usize]>::to_vec);
    idx.retain(|&i| i < notes.len());
    idx.sort_by_key(|&i| notes[i].start);
    let mut gone = Vec::new();
    let mut at = 0;
    while at < idx.len() {
        // One moment: every note within the slack of the first one.
        let t0 = notes[idx[at]].start;
        let end = idx[at..].iter().position(|&i| notes[i].start > t0 + DOUBLE_SLACK).map_or(idx.len(), |k| at + k);
        let mut moment = idx[at..end].to_vec();
        // Best first: lowest (or highest) key, then the longest.
        moment.sort_by_key(|&i| {
            let k = notes[i].key as i32;
            (if keep_high { -k } else { k }, std::cmp::Reverse(notes[i].len))
        });
        let mut kept_classes = [false; 12];
        for i in moment {
            let class = &mut kept_classes[notes[i].key as usize % 12];
            if *class {
                gone.push(i);
            }
            *class = true;
        }
        at = end;
    }
    gone.sort_unstable();
    gone
}

/// Remove notes by index (any order).
fn remove_notes(notes: &mut Vec<Note>, mut gone: Vec<usize>) {
    gone.sort_unstable_by(|a, b| b.cmp(a));
    gone.dedup();
    for i in gone {
        notes.remove(i);
    }
}

/// The seam between the grid and the velocity lane, a little taller than
/// drawn so it's easy to catch.
fn seam(grid: Rect, vel: Rect) -> Rect {
    Rect::from_min_max(pos2(grid.left(), grid.bottom() - 3.0), pos2(grid.right(), vel.top() + 3.0))
}

/// A height in the lane as a velocity.
fn lane_value(y: f32, lane: Rect) -> f32 {
    ((lane.bottom() - y) / (lane.height() - 4.0)).clamp(0.05, 1.0)
}

/// The velocity the line `a`–`b` gives at screen-x `x`.
fn line_value(a: Pos2, b: Pos2, x: f32, lane: Rect) -> f32 {
    let t = if (b.x - a.x).abs() < 0.5 { 1.0 } else { ((x - a.x) / (b.x - a.x)).clamp(0.0, 1.0) };
    lane_value(a.y + (b.y - a.y) * t, lane)
}

/// Where a dropped file will land: a bright line down the grid.
fn drop_line(ui: &Ui, x: f32, grid: Rect) {
    ui.painter().vline(x, grid.y_range(), stroke(2.0, theme::MINT));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undouble_keeps_one_note_per_pitch_per_moment() {
        let n = |start, len, key| Note { start, len, key, velocity: 0.8, bend: None };
        let notes = [
            n(0, 96, 48),  // C3: kept (lowest)
            n(0, 96, 60),  // C4: an octave double
            n(2, 96, 72),  // C5: double too, a hair late
            n(0, 96, 64),  // E4: a different note, stays
            n(96, 48, 50), // a copy pair: the longer one stays
            n(96, 96, 50),
            n(192, 96, 62), // alone in its moment
        ];
        assert_eq!(doubled(&notes, None, false), vec![1, 2, 4]);
        assert_eq!(doubled(&notes, None, true), vec![0, 1, 4]);
        // Only among the selection: C3 and C5 selected, C4 left alone.
        assert_eq!(doubled(&notes, Some(&[0, 2]), false), vec![2]);
    }

    #[test]
    fn undouble_action_removes_them() {
        let mut p = Project::default();
        let lead = p.add_channel("Lead", "lyra.synth", lyra_catalog::default_params("lyra.synth"));
        let n = |key| Note { start: 0, len: 96, key, velocity: 0.8, bend: None };
        p.patterns[0].notes_mut(lead).extend([n(48), n(60), n(72), n(64)]);
        let mut h = History::default();
        let mut roll = PianoRoll { editing: Some((0, lead)), ..Default::default() };
        let items = roll.context(&p, 0, 0);
        let (a, label) = items.iter().find(|(a, _)| matches!(a, Action::Undouble { .. })).unwrap();
        assert_eq!(label, "Remove 2 doubles, keep lowest");
        assert!(roll.action(*a, &mut p, &mut h, 0, 0));
        let keys: Vec<u8> = p.patterns[0].notes(lead).iter().map(|n| n.key).collect();
        assert_eq!(keys, vec![48, 64]);
    }

    #[test]
    fn exports_take_the_selection_its_bars_or_the_pattern() {
        let mut p = Project::default();
        let lead = p.add_channel("Lead", "lyra.synth", lyra_catalog::default_params("lyra.synth"));
        let bass = p.add_channel("Bass", "lyra.synth", lyra_catalog::default_params("lyra.synth"));
        let bar = TICKS_PER_BAR;
        let n = |start, key| Note { start, len: 96, key, velocity: 0.8, bend: None };
        p.patterns[0].notes_mut(lead).extend([n(0, 60), n(bar + 96, 64), n(2 * bar, 67)]);
        p.patterns[0].notes_mut(bass).extend([n(bar, 36), n(2 * bar, 38)]);
        let mut roll = PianoRoll { editing: Some((0, lead)), selection: vec![1], ..Default::default() };

        // The selected note, from the start of its bar (so it keeps its beat).
        let notes = roll.midi_export(Action::ExportNotesMidi, &p, 0, 0).unwrap();
        assert_eq!(notes.tracks.len(), 1);
        assert_eq!(notes.tracks[0].notes[0].start, 96);
        // Its bar, every instrument.
        let bars = roll.midi_export(Action::ExportBarsMidi, &p, 0, 0).unwrap();
        assert_eq!(bars.name, "Pattern 1 bar 2");
        let keys: Vec<Vec<u8>> = bars.tracks.iter().map(|t| t.notes.iter().map(|n| n.key).collect()).collect();
        assert_eq!(keys, vec![vec![64], vec![36]], "only bar 2, lead and bass");
        assert_eq!(bars.tracks[1].notes[0].start, 0, "moved to the start");
        // A loop region wins over the selection.
        roll.looped = Some((2 * bar, 3 * bar));
        let looped = roll.midi_export(Action::ExportBarsMidi, &p, 0, 0).unwrap();
        assert_eq!(looped.tracks.iter().map(|t| t.notes[0].key).collect::<Vec<_>>(), vec![67, 38]);
        // The whole pattern.
        let all = roll.midi_export(Action::ExportPatternMidi, &p, 0, 0).unwrap();
        assert_eq!(all.tracks.iter().map(|t| t.notes.len()).sum::<usize>(), 5);
    }
}
