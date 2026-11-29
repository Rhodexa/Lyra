//! Bends in the piano roll: a note that glides to another pitch by its end.
//! An articulation of the note itself ("be there by the end"); it knows
//! nothing of other notes.
//!
//! * hover a note: a **dot** past each end. **Drag the right one up or
//!   down**: where the note arrives; **the left one**: where it starts (a
//!   scoop into the note from below or above). Let go on the note's own
//!   row: no bend. The note's own key stays the pitch it *means* (MIDI
//!   export writes it); the bend is offsets from it, like CLAP's tuning.
//! * the bend is drawn as the pitch's way: from where it starts, a curve up
//!   or down, then the pitch it arrives at held to the note's end (pitches
//!   off the note's row are written beside their dots).
//! * the **dot where it arrives** — up/down: which pitch; sideways: when it
//!   gets there (at first, the note's end, and it stays at the end when the
//!   note is resized; arrive earlier and the note holds the new pitch)
//! * the **dot where the curve begins** — up/down: which pitch the note
//!   starts at; sideways: when the glide starts (at first, with the note).
//!   **Alt**: off the grid.
//! * the **ring** on the curve — drag up/down: bend it (starts slow and
//!   arrives fast, or the other way). **Double-click**: straight again.
//!   New bends get the last shape you made (or of the last bent note you
//!   clicked), as new notes get the last length.
//! * **right-click** the curve or a dot — no bend.
//!
//! Plugins hear it CLAP-style, as the note's *tuning* expression (semitones,
//! sent every block while it moves). Chrysalis follows it so far; plugins
//! that don't know note expressions play the note flat.

use super::{PianoRoll, View};
use crate::theme::stroke;
use crate::timeline;
use crate::waveform;
use egui::{pos2, Align2, Color32, FontId, Painter, Pos2, Rect};
use lyra_model::{theory, Note, NoteBend};

/// Grab distance for the dots, the ring and the curve.
const GRAB: f32 = 7.0;
/// How far past a note's right end its "pull me" dot sits (a bent note's end
/// dot sits there too, so the dot you pulled stays under the mouse).
const GRIP_OUT: f32 = 7.0;

/// Where a bend is on screen.
pub(super) struct Shape {
    /// The pitch's way: along the note's row, the glide, the new pitch held.
    pub way: Vec<Pos2>,
    /// The dot where the glide starts, the dot where it arrives, and the ring
    /// halfway along (none when the glide is too short or flat to bend).
    pub start: Pos2,
    pub end: Pos2,
    pub ring: Option<Pos2>,
    /// The glide's box (start pitch to end pitch), for bending.
    pub span: Rect,
    pub rising: bool,
    /// Where it starts and arrives (keys).
    pub begin: u8,
    pub key: u8,
}

/// Note `i`'s bend, as drawn (None: no bend).
pub(super) fn shape(v: &View, notes: &[Note], i: usize) -> Option<Shape> {
    let n = notes.get(i)?;
    let (from, len, begin, key) = n.glide()?;
    let tension = n.bend.map_or(0.0, |b| b.tension);
    let row = |key: u8| v.y(key) + v.row_h * 0.5;
    let (ya, yb) = (row(begin), row(key));
    let (x0, x1) = (v.x(from as f32), v.x((from + len) as f32));
    let note_end = v.x((n.start + n.len) as f32);
    // Starting with the note, the start dot sits just before it (where it
    // was pulled from, clear of the note's body); later, where the glide starts.
    let start = if from == n.start { pos2(x0 - GRIP_OUT, ya) } else { pos2(x0, ya) };
    let mut way = vec![pos2(start.x.min(v.x(n.start as f32)), ya)];
    for k in 0..=24 {
        let t = k as f32 / 24.0;
        way.push(pos2(x0 + (x1 - x0) * t, ya + (yb - ya) * lyra_engine::fade_curve(t, tension)));
    }
    // Arriving at the very end, the dot sits just past it (where it was
    // pulled from, clear of the resize edge); earlier, right where it arrives.
    let at_end = from + len >= n.start + n.len;
    let end = if at_end { pos2(x1 + GRIP_OUT, yb) } else { pos2(x1, yb) };
    way.push(pos2(note_end.max(end.x), yb));
    let mid = lyra_engine::fade_curve(0.5, tension);
    let ring = (x1 - x0 >= 18.0 && (yb - ya).abs() >= v.row_h).then(|| pos2((x0 + x1) * 0.5, ya + (yb - ya) * mid));
    let span = Rect::from_two_pos(pos2(x0, ya), pos2(x1, yb));
    Some(Shape { way, start, end, ring, span, rising: yb < ya, begin, key })
}

/// Where the "pull me" dots of a note without a bend sit: before it (where
/// it starts) and after it (where it arrives).
fn grips(v: &View, n: &Note) -> [Pos2; 2] {
    let r = v.note_rect(n);
    [pos2(r.left() - GRIP_OUT, r.center().y), pos2(r.right() + GRIP_OUT, r.center().y)]
}

/// What part of a bend is under the mouse.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Part {
    Start(usize),
    End(usize),
    Ring(usize),
    Curve(usize),
}

/// The bend part under `pos`, if any (dots and rings before curves).
pub(super) fn hit(v: &View, notes: &[Note], pos: Pos2) -> Option<Part> {
    let shapes: Vec<(usize, Shape)> = (0..notes.len()).filter_map(|i| shape(v, notes, i).map(|s| (i, s))).collect();
    for (i, s) in shapes.iter().rev() {
        if s.end.distance(pos) <= GRAB {
            return Some(Part::End(*i));
        }
        if s.ring.is_some_and(|r| r.distance(pos) <= GRAB) {
            return Some(Part::Ring(*i));
        }
        if s.start.distance(pos) <= GRAB {
            return Some(Part::Start(*i));
        }
    }
    shapes.iter().rev().find(|(_, s)| near_line(&s.way, pos, GRAB * 0.6)).map(|(i, _)| Part::Curve(*i))
}

fn near_line(pts: &[Pos2], pos: Pos2, d: f32) -> bool {
    pts.windows(2).any(|w| {
        let (a, b) = (w[0], w[1]);
        let ab = b - a;
        let t = if ab.length_sq() < 1e-6 { 0.0 } else { ((pos - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) };
        (a + ab * t).distance(pos) <= d
    })
}

/// The note (without a bend) whose "pull me" dot is under `pos`, and
/// which: true = the one after it (where it arrives).
pub(super) fn grip_hit(v: &View, notes: &[Note], pos: Pos2) -> Option<(usize, bool)> {
    (0..notes.len()).rev().filter(|&i| notes[i].bend.is_none()).find_map(|i| {
        let [before, after] = grips(v, &notes[i]);
        if after.distance(pos) <= GRAB {
            Some((i, true))
        } else {
            (before.distance(pos) <= GRAB).then_some((i, false))
        }
    })
}

impl PianoRoll {
    /// The bends of the channel being edited, over its notes; and the dot of
    /// the note under the mouse.
    pub(super) fn paint_bends(&self, painter: &Painter, v: &View, notes: &[Note], color: Color32, hover: Option<Pos2>) {
        let hot = hover.and_then(|p| hit(v, notes, p));
        // Quiet at rest (they're notes' details, not notes); full under the mouse.
        let rest = color.gamma_multiply(0.45);
        for i in 0..notes.len() {
            let Some(s) = shape(v, notes, i) else { continue };
            let lit = matches!(hot, Some(Part::Curve(j) | Part::Start(j) | Part::End(j) | Part::Ring(j)) if j == i);
            let c = if lit { color } else { rest };
            painter.add(egui::Shape::line(s.way.clone(), stroke(if lit { 2.5 } else { 1.5 }, c)));
            waveform::paint_handle(painter, s.start, c, hot == Some(Part::Start(i)), waveform::SMALL);
            waveform::paint_handle(painter, s.end, c, hot == Some(Part::End(i)), waveform::SMALL);
            if let Some(r) = s.ring {
                waveform::paint_tension(painter, r, c, hot == Some(Part::Ring(i)), waveform::SMALL);
            }
            // Pitches off the note's row, beside their dots, like notes' names.
            if v.row_h >= 10.0 {
                let font = FontId::proportional(9.0);
                let n = &notes[i];
                if s.key != n.key {
                    let at = pos2(s.way.last().map_or(s.end.x, |p| p.x) + 7.0, s.end.y);
                    painter.text(at, Align2::LEFT_CENTER, theory::note_name(s.key), font.clone(), c);
                }
                if s.begin != n.key {
                    let at = pos2(s.start.x - 7.0, s.start.y);
                    painter.text(at, Align2::RIGHT_CENTER, theory::note_name(s.begin), font, c);
                }
            }
        }
        // The dot to pull a bend from, on the note under the mouse.
        if let (Some(p), None, super::Drag::None) = (hover, hot, &self.drag) {
            let over = (0..notes.len()).rev().find(|&i| {
                notes[i].bend.is_none() && v.note_rect(&notes[i]).expand2(egui::vec2(GRIP_OUT + GRAB, 0.0)).contains(p)
            });
            if let Some(i) = over {
                for g in grips(v, &notes[i]) {
                    waveform::paint_handle(painter, g, color, g.distance(p) <= GRAB, waveform::SMALL);
                }
            }
        }
    }

    /// Dragging the arrival dot: which pitch (the row under the mouse), and
    /// when (snapped unless `free`; at or past the note's end: at its end).
    pub(super) fn drag_bend_to(&self, v: &View, notes: &mut [Note], i: usize, pos: Pos2, free: bool) {
        let snap = if free { 1 } else { self.snap };
        let Some(n) = notes.get_mut(i) else { return };
        let semitones = (v.key(pos.y) - n.key as i32).clamp(-127, 127) as i8;
        let tension = self.last_tension;
        let b = n.bend.get_or_insert(NoteBend { begin: 0, semitones: 0, start: 0, arrive: None, tension });
        b.semitones = semitones;
        let at = timeline::snap(v.tick(pos.x), snap).max(n.start as f32) as u32 - n.start;
        b.arrive = (at < n.len).then_some(at.max(b.start.min(n.len)));
    }

    /// Dragging the start dot (or a note's left "pull me" dot): which pitch
    /// the note starts at (the row under the mouse), and when the glide
    /// starts (snapped unless `free`; at or before the note's start: with it).
    pub(super) fn drag_bend_start(&self, v: &View, notes: &mut [Note], i: usize, pos: Pos2, free: bool) {
        let snap = if free { 1 } else { self.snap };
        let Some(n) = notes.get_mut(i) else { return };
        let begin = (v.key(pos.y) - n.key as i32).clamp(-127, 127) as i8;
        let tension = self.last_tension;
        let b = n.bend.get_or_insert(NoteBend { begin: 0, semitones: 0, start: 0, arrive: None, tension });
        b.begin = begin;
        let at = timeline::snap(v.tick(pos.x), snap).clamp(n.start as f32, (n.start + n.len) as f32) as u32;
        b.start = (at - n.start).min(b.arrive.unwrap_or(n.len));
    }

    /// Dragging the ring (grabbed at `anchor_y` with tension `orig`).
    pub(super) fn drag_bend_shape(v: &View, notes: &mut [Note], i: usize, orig: f32, anchor_y: f32, y: f32) {
        let Some(s) = shape(v, notes, i) else { return };
        // `drag_tension` thinks of a curve rising from the box's bottom to its
        // top; a falling glide is the same curve upside down.
        let flip = |y: f32| s.span.top() + s.span.bottom() - y;
        let (anchor_y, y) = if s.rising { (anchor_y, y) } else { (flip(anchor_y), flip(y)) };
        let tension = waveform::drag_tension(orig, anchor_y, y, s.span);
        if let Some(b) = &mut notes[i].bend {
            b.tension = tension;
        }
    }
}
