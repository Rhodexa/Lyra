//! The waveform view, one for every tab of the audio-clip editor (Clip,
//! Recorder, and later the destructive Editor), so none of them builds its
//! own canvas.
//!
//! It owns what any sound on screen needs: the ruler in seconds above the
//! waveform, its own scroll and zoom (the shared wheel scheme: Shift+wheel or
//! the wheel over the ruler zooms at the mouse, Ctrl+wheel scrolls, Alt+wheel
//! sets the waveform's height), middle-drag panning, fitting the view when
//! the sound changes, following a sound that grows (a tape being recorded),
//! the background and its middle line, drawing a waveform, and the
//! playhead. A tab draws its own things on top (the clip's window, fades and
//! trims) and handles its own clicks, placing them with [`View`].
//!
//! Each tab keeps its own `WaveView`, so each remembers its own zoom.

use crate::theme::{self, cr, stroke};
use crate::timeline::{self, Input, Wheel};
use crate::waveform::{self, Levels};
use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Ui};

/// Seconds ↔ screen x, in the waveform's rect.
#[derive(Clone, Copy)]
pub struct View {
    pub wave: Rect,
    /// Seconds at the left edge, and points per second.
    pub scroll: f64,
    pub pps: f64,
}

impl View {
    pub fn x(&self, secs: f64) -> f32 {
        self.wave.left() + ((secs - self.scroll) * self.pps) as f32
    }
    pub fn secs(&self, x: f32) -> f64 {
        self.scroll + (x - self.wave.left()) as f64 / self.pps
    }
}

/// The sound a view shows, as far as the view cares.
pub struct Sound {
    /// Changes when it's another sound: the view fits itself to it again.
    pub key: u64,
    pub seconds: f64,
    pub sample_rate: f32,
    /// The view spans at least this many seconds (a short or empty tape).
    pub min_span: f64,
    /// Keep the end in view while it grows past the right edge.
    pub follow: bool,
}

/// This frame's layout and mouse, from [`WaveView::begin`].
pub struct Shown {
    pub view: View,
    pub ruler: Rect,
    pub wave: Rect,
    pub input: Input,
    /// Middle-drag is panning the view (for the cursor).
    pub panning: bool,
}

pub struct WaveView {
    scroll: f64,
    pps: f64,
    /// The waveform's height (Alt+wheel).
    vzoom: f32,
    /// The sound the view was last fitted to.
    fitted: Option<u64>,
    /// Middle-drag: where the mouse was last frame.
    hand: Option<Pos2>,
}

impl Default for WaveView {
    fn default() -> Self {
        Self { scroll: 0.0, pps: 100.0, vzoom: 1.0, fitted: None, hand: None }
    }
}

impl WaveView {
    /// Lay the view out in `canvas` (ruler on top), take the wheel and the
    /// middle button, and paint the background. Paint the tab's things next,
    /// then call [`WaveView::finish`].
    pub fn begin(&mut self, ui: &Ui, canvas: Rect, sound: &Sound) -> Shown {
        let m = theme::m();
        let ruler = Rect::from_min_max(canvas.min, pos2(canvas.right(), canvas.top() + m.ruler_h));
        let wave = Rect::from_min_max(pos2(canvas.left(), ruler.bottom()), canvas.max);
        let span = sound.seconds.max(sound.min_span).max(0.01);
        if self.fitted != Some(sound.key) {
            // A new sound: all of it, with a little room after it.
            self.pps = wave.width() as f64 / (span * 1.04);
            self.scroll = 0.0;
            self.fitted = Some(sound.key);
        }
        let min_pps = wave.width() as f64 / (span * 4.0);
        let max_pps = sound.sample_rate.max(1.0) as f64 * 4.0; // four points per sample

        let input = Input::read(ui, canvas);
        if input.hovering {
            match timeline::wheel(&input, ruler) {
                Wheel::ZoomTime { factor, at } => {
                    let anchor = self.scroll + (at - wave.left()) as f64 / self.pps;
                    self.pps = (self.pps * factor as f64).clamp(min_pps, max_pps);
                    self.scroll = anchor - (at - wave.left()) as f64 / self.pps;
                }
                Wheel::ZoomRows { factor, .. } => self.vzoom = (self.vzoom * factor).clamp(0.25, 16.0),
                Wheel::Scroll { x, .. } => self.scroll += x as f64 / self.pps,
                Wheel::None => {}
            }
        }
        // Middle-drag pans.
        let middle = ui.input(|i| i.pointer.middle_down());
        match (self.hand, input.pos) {
            (None, Some(pos)) if input.hovering && input.pressed_middle => self.hand = Some(pos),
            (Some(last), Some(pos)) if middle => {
                self.scroll -= (pos.x - last.x) as f64 / self.pps;
                self.hand = Some(pos);
            }
            _ if !middle => self.hand = None,
            _ => {}
        }
        let visible = wave.width() as f64 / self.pps;
        if sound.follow && sound.seconds > self.scroll + visible {
            self.scroll = sound.seconds - visible * 0.9; // growing past the edge: keep up
        }
        self.scroll = self.scroll.clamp(-visible * 0.5, (sound.seconds - visible * 0.5).max(0.0));
        if self.hand.is_some() || input.hovering {
            ui.ctx().request_repaint();
        }

        let painter = ui.painter_at(canvas);
        painter.rect_filled(wave, cr(0), theme::ROLL_BLACK_ROW);
        painter.hline(wave.x_range(), wave.center().y, stroke(1.0, Color32::from_black_alpha(80)));
        let view = View { wave, scroll: self.scroll, pps: self.pps };
        Shown { view, ruler, wave, input, panning: self.hand.is_some() }
    }

    /// Draw `levels` (a sound at `sample_rate`) in the waveform, in `color`;
    /// `gain(x)` scales each column (None: nothing there). Draws through
    /// `painter`, so a tab can clip it (the trimmed part, a window).
    pub fn paint_wave(
        &self,
        painter: &Painter,
        shown: &Shown,
        levels: &(impl Levels + ?Sized),
        sample_rate: f32,
        color: Color32,
        mut gain: impl FnMut(f32) -> Option<f32>,
    ) {
        let (v, sr) = (shown.view, sample_rate as f64);
        waveform::paint(painter, shown.wave.shrink2(vec2(0.0, 4.0)), levels, color, self.vzoom, |x| {
            gain(x).map(|g| (v.secs(x) * sr, v.secs(x + 1.0) * sr, g))
        });
    }

    /// The ruler (up to `seconds`, the sound's end in gold) and the playhead
    /// at `playhead` seconds, if there is one.
    pub fn finish(&self, ui: &Ui, shown: &Shown, seconds: f64, playhead: Option<f64>) {
        let painter = ui.painter_at(shown.ruler.union(shown.wave));
        paint_seconds(&painter, &shown.view, shown.ruler, seconds);
        if let Some(t) = playhead {
            let x = shown.view.x(t);
            if shown.wave.x_range().contains(x) {
                timeline::paint_playhead(&painter, x, shown.ruler, shown.wave.y_range(), true);
            }
        }
    }
}

/// A ruler in seconds (minutes past a minute), the sound's end in gold.
fn paint_seconds(painter: &Painter, v: &View, ruler: Rect, file_secs: f64) {
    let m = theme::m();
    painter.rect_filled(ruler, cr(0), theme::TOOLBAR);
    painter.hline(ruler.x_range(), ruler.bottom() - 0.5, stroke(1.0, theme::LINE));
    let steps = [0.001, 0.005, 0.01, 0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0, 300.0];
    let step = steps.into_iter().find(|s| s * v.pps >= 64.0).unwrap_or(600.0);
    let first = (v.secs(ruler.left()) / step).floor().max(0.0) as i64;
    let last = (v.secs(ruler.right()) / step).ceil() as i64;
    for k in first..=last {
        let t = k as f64 * step;
        let x = v.x(t);
        painter.vline(x, ruler.y_range(), stroke(1.0, theme::LINE));
        let decimals = if step >= 1.0 {
            0
        } else if step >= 0.1 {
            1
        } else if step >= 0.01 {
            2
        } else {
            3
        };
        let label = if t >= 60.0 {
            format!(
                "{}:{:0w$.d$}",
                (t / 60.0).floor(),
                t % 60.0,
                w = if decimals > 0 { decimals + 3 } else { 2 },
                d = decimals
            )
        } else {
            format!("{t:.decimals$} s")
        };
        painter.text(
            pos2(x + 3.0, ruler.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(m.text_small),
            theme::TEXT_DIM,
        );
    }
    let end = v.x(file_secs);
    if end < ruler.right() {
        painter.vline(end, ruler.y_range(), stroke(2.0, theme::GOLD.gamma_multiply(0.8)));
    }
}
