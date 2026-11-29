//! The instrument editor ("plugin window") for the selected channel.
//!
//! It is built entirely from the plugin's own description — `params()` and
//! `groups()` — so any future instrument (or hosted CLAP plugin) gets an
//! editor for free. Hand-made editors can replace it per instrument later.

use crate::rack::tracked;
use crate::theme::{self, cr, stroke};
use crate::widgets;
use egui::{pos2, vec2, Color32, Rect, RichText, Sense, Ui};
use lyra_model::{History, Project};
use lyra_plugin::ParamInfo;

/// `live`: what the plugin is doing right now, if it shares that (see `Bridge::live`).
/// `drop_hint`: what dropping a dragged sound here would do (the drag ghost says it).
pub fn show(
    ui: &mut Ui,
    p: &mut Project,
    h: &mut History,
    samples: &mut crate::samples::Samples,
    drop_hint: &mut Option<String>,
    ch: usize,
    live: Option<crate::bridge::Live>,
) {
    let instrument = p.channels[ch].instrument.clone();
    let params = lyra_catalog::params(&instrument);
    let groups = lyra_catalog::groups(&instrument);
    let color = theme::channel_color(p.channels[ch].color);
    // Older projects may lack newer parameters: fill them with defaults.
    if p.channels[ch].params.len() < params.len() {
        let defaults = lyra_catalog::default_params(&instrument);
        let have = p.channels[ch].params.len();
        p.channels[ch].params.extend_from_slice(&defaults[have..]);
    }

    // ── Header: name, instrument, preset, choke ──
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 4.0, color);
        if let Some(r) = widgets::name_field(ui, &p.channels[ch].name, 120.0) {
            if r.first {
                h.checkpoint(p);
            }
            p.channels[ch].name = r.text;
        }
        let label = lyra_catalog::info(&instrument).map_or(instrument.as_str(), |i| i.name);
        ui.label(RichText::new(label).small().color(theme::TEXT_DIM));

        // Which mixer insert this channel plays into.
        ui.add_space(8.0);
        ui.label(RichText::new("mixer").small().color(theme::TEXT_DIM));
        let mut route = p.channels[ch].mixer;
        let name = |t: usize| p.mixer.get(t).map_or("?".to_string(), |m| m.name.clone());
        let rows: Vec<_> = (0..p.mixer.len()).map(|t| widgets::DropRow::text(name(t))).collect();
        if let Some(i) =
            widgets::dropdown(ui, ("route", ch), 120.0, &rows, route, true, "The mixer insert this channel plays into")
        {
            route = i;
        }
        if route != p.channels[ch].mixer {
            h.checkpoint(p);
            p.channels[ch].mixer = route;
        }
        // Factory presets and yours, and "Save as" (hand-made editors have their own pickers).
        let melodic_or_drum = lyra_catalog::info(&instrument).is_some();
        if melodic_or_drum && crate::plugin_host::editor_for(&instrument).is_none() {
            ui.add_space(8.0);
            ui.label(RichText::new("preset").small().color(theme::TEXT_DIM));
            let params = p.channels[ch].params.clone();
            if let Some(crate::user_presets::Picked::Load(e)) =
                crate::user_presets::picker(ui, &instrument, &params, 160.0)
            {
                h.checkpoint(p);
                p.channels[ch].params = e.params;
            }
        }
        if !lyra_catalog::info(&instrument).is_some_and(|i| i.melodic) {
            ui.add_space(8.0);
            ui.label(RichText::new("choke").small().color(theme::TEXT_DIM));
            let mut choke = p.channels[ch].choke;
            let text = if choke == 0 { "off".to_string() } else { format!("group {choke}") };
            let _ = text;
            let rows: Vec<_> = (0..=4)
                .map(|g| widgets::DropRow::text(if g == 0 { "off".to_string() } else { format!("group {g}") }))
                .collect();
            let hint = "Channels in the same group cut each other off (closed hat stops open hat).";
            if let Some(i) = widgets::dropdown(ui, ("choke", ch), 100.0, &rows, choke as usize, false, hint) {
                choke = i as _;
            }
            if choke != p.channels[ch].choke {
                h.checkpoint(p);
                p.channels[ch].choke = choke;
            }
        }
    });
    ui.add_space(6.0);
    if instrument == "lyra.sampler" {
        sound_panel(ui, p, h, samples, drop_hint, ch, color);
        ui.add_space(6.0);
    }

    // Hand-made editors, each in its plugin's crate (they have their own preset browser).
    if let Some(e) = crate::plugin_host::editor_for(&instrument) {
        (e.show)(ui, &mut crate::plugin_host::ChannelHost { project: p, history: h, channel: ch, live });
        return;
    }

    // ── Parameters, group by group ──
    let all = [lyra_plugin::ParamGroup { name: "", ids: 0..params.len() as u32 }];
    let groups = if groups.is_empty() { &all[..] } else { groups };
    if groups.len() > 4 {
        // Big instruments (Fluttersine: 6 operators + matrix + filter…) get one tab
        // per group instead of a wall of knobs.
        let tab_id = egui::Id::new(("editor-tab", instrument.as_str()));
        let mut tab = ui.ctx().data(|d| d.get_temp::<usize>(tab_id)).unwrap_or(0).min(groups.len() - 1);
        // Folder tabs over the group's panel (the tab row belongs to it).
        let w = (groups.len() as f32 * 96.0).min(ui.available_width());
        let (r, _) = ui.allocate_exact_size(vec2(w, theme::m().control_h + lyra_kit::gap::GAP), Sense::hover());
        let names: Vec<&str> = groups.iter().map(|g| g.name).collect();
        if let Some(i) = widgets::tab_row_into(ui, r, &names, tab, tab_id.with("tabs"), theme::INSET) {
            tab = i;
        }
        ui.ctx().data_mut(|d| d.insert_temp(tab_id, tab));
        ui.add_space(-ui.spacing().item_spacing.y); // the tabs touch their panel
        let group = &groups[tab];
        egui::Frame::default().fill(theme::INSET).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
            if group.name == "Matrix" && group.ids.len() == 36 {
                matrix_grid(ui, p, h, ch, params, group.ids.start as usize, color);
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.set_max_width(9.0 * (theme::m().knob_large + 22.0));
                    for id in group.ids.clone() {
                        if let Some(info) = params.get(id as usize) {
                            param_cell(ui, p, h, ch, info, color);
                        }
                    }
                });
            }
        });
    } else {
        for row in groups.chunks(2) {
            ui.horizontal_top(|ui| {
                for group in row {
                    ui.vertical(|ui| {
                        if !group.name.is_empty() {
                            ui.label(RichText::new(group.name.to_uppercase()).small().color(theme::TEXT_DIM));
                        }
                        egui::Frame::default()
                            .fill(theme::INSET)
                            .corner_radius(cr(4))
                            .inner_margin(egui::Margin::same(6))
                            .show(ui, |ui| {
                                ui.horizontal_top(|ui| {
                                    for id in group.ids.clone() {
                                        if let Some(info) = params.get(id as usize) {
                                            param_cell(ui, p, h, ch, info, color);
                                        }
                                    }
                                });
                            });
                    });
                    ui.add_space(4.0);
                }
            });
            ui.add_space(2.0);
        }
    }

    if instrument == "lyra.synth" {
        ui.add_space(6.0);
        envelope(ui, &p.channels[ch].params, color);
    }
}

/// The sampler's sound: its waveform, or "Drop a sound here". A sound
/// dragged from the browser and dropped on it becomes the channel's sound.
/// The gold handle is where playing starts (the Start knob): drag it to trim
/// a slow attack or silence off the front, so a hit lands on the beat.
fn sound_panel(
    ui: &mut Ui,
    p: &mut Project,
    h: &mut History,
    samples: &mut crate::samples::Samples,
    drop_hint: &mut Option<String>,
    ch: usize,
    color: Color32,
) {
    use lyra_sampler::p::START;
    let m = theme::m();
    let w = ui.available_width().max(9.0 * (m.knob_large + 22.0) * 0.6);
    let (r, resp) = ui.allocate_exact_size(vec2(w, 120.0), Sense::click_and_drag());
    let painter = ui.painter_at(r);
    painter.rect_filled(r, cr(4), theme::SUNKEN);
    let wave = r.shrink2(vec2(10.0, 22.0)).translate(vec2(0.0, 6.0));

    // A sound dragged over it: light up and say what a drop does; take it on release.
    let dragging = egui::DragAndDrop::has_payload_of_type::<crate::browser::SampleDrag>(ui.ctx());
    let over = dragging && ui.rect_contains_pointer(r);
    if over {
        let has = p.channels[ch].sample.is_some();
        *drop_hint = Some(if has { "Play this instead".into() } else { "Play this sound".into() });
        painter.rect_filled(r, cr(4), color.gamma_multiply(0.10));
        if ui.input(|i| i.pointer.any_released()) {
            if let Some(drag) = egui::DragAndDrop::take_payload::<crate::browser::SampleDrag>(ui.ctx()) {
                crate::browser::give_sample(p, h, ch, &drag.0);
            }
        }
    }

    let Some(name) = p.channels[ch].sample.clone() else {
        painter.text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            "Drop a sound here",
            theme::read(14.0),
            if over { theme::INK } else { theme::INK_DIM },
        );
        painter.text(
            r.center() + vec2(0.0, 20.0),
            egui::Align2::CENTER_CENTER,
            "drag one from the browser on the left",
            theme::read(12.0),
            theme::INK_FAINT,
        );
        return;
    };
    // Its file's name (unless the channel is already called that), and how long it is.
    let file = crate::samples::display_name(&name);
    if file != p.channels[ch].name {
        painter.text(r.left_top() + vec2(10.0, 8.0), egui::Align2::LEFT_TOP, file, theme::read(13.0), theme::INK_DIM);
    }
    let Some(peaks) = samples.peaks(&name) else {
        painter.text(r.center(), egui::Align2::CENTER_CENTER, "Can't read this sound", theme::read(13.0), theme::ROSE);
        return;
    };
    let frames = peaks.frames() as f64;
    let secs = frames / peaks.sample_rate() as f64;
    painter.text(
        r.right_top() + vec2(-10.0, 8.0),
        egui::Align2::RIGHT_TOP,
        format!("{secs:.2} s"),
        egui::FontId::monospace(12.0),
        theme::INK_DIM,
    );

    // Trimming the start: drag anywhere on it (the click sets it too).
    let info = &lyra_catalog::params("lyra.sampler")[START];
    let frac_of = |x: f32| ((x - wave.left()) / wave.width()).clamp(info.min, info.max);
    if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
        if resp.drag_started() || resp.clicked() {
            h.checkpoint(p);
        }
        p.channels[ch].params[START] = frac_of(pos.x);
    }
    let start = crate::automation::shown_param(ch, START).unwrap_or(p.channels[ch].params[START]);
    let x_start = wave.left() + start * wave.width();

    // The whole sound dim, what plays bright.
    let column = |x: f32| {
        let f = ((x - wave.left()) / wave.width()) as f64 * frames;
        let f1 = ((x + 1.0 - wave.left()) / wave.width()) as f64 * frames;
        Some((f, f1, 1.0))
    };
    painter.hline(wave.x_range(), wave.center().y, stroke(1.0, Color32::from_black_alpha(80)));
    crate::waveform::paint(&painter, wave, &peaks, theme::TEXT_DIM.gamma_multiply(0.35), 1.0, column);
    let plays = Rect::from_min_max(pos2(x_start, wave.top()), wave.right_bottom());
    crate::waveform::paint(&painter.with_clip_rect(plays.intersect(r)), wave, &peaks, color, 1.0, column);
    // The start handle: a gold line with a grip at the top.
    let hot = resp.hovered() || resp.dragged();
    painter.vline(x_start, wave.y_range(), stroke(2.0, theme::GOLD));
    crate::waveform::paint_handle(&painter, pos2(x_start, wave.top()), theme::GOLD, hot, 1.0);
    if start > 0.0 {
        painter.text(
            pos2(x_start + 6.0, wave.bottom()),
            egui::Align2::LEFT_BOTTOM,
            format!("starts {:.0} ms in", start as f64 * secs * 1000.0),
            theme::read(11.0),
            theme::GOLD,
        );
    }
    use crate::widgets::Hint;
    let _ = resp.hint("Drag or click: where the sound starts playing (trim a slow front off a drum) · drop a sound here to replace it");
}

fn param_cell(ui: &mut Ui, p: &mut Project, h: &mut History, ch: usize, info: &ParamInfo, color: Color32) {
    let id = info.id as usize;
    let mut v = crate::automation::shown_param(ch, id).unwrap_or(p.channels[ch].params[id]);
    let m = theme::m();
    let cell_w = m.knob_large + 22.0;
    ui.allocate_ui(vec2(cell_w, m.knob_large + 2.0 * m.text_small + 14.0), |ui| {
        ui.vertical_centered(|ui| {
            if info.is_choice() {
                ui.add_space(4.0);
                let mut idx = v.round() as usize;
                let rows: Vec<_> = info.labels.iter().map(|l| widgets::DropRow::text(*l)).collect();
                if let Some(i) = widgets::dropdown(
                    ui,
                    ("param", ch, id),
                    cell_w - 4.0,
                    &rows,
                    idx.min(rows.len().saturating_sub(1)),
                    false,
                    "",
                ) {
                    idx = i;
                }
                if idx as f32 != v.round() {
                    h.checkpoint(p);
                    p.channels[ch].params[id] = idx as f32;
                }
                ui.add_space(6.0);
            } else {
                let r = widgets::knob(ui, &mut v, info, m.knob_large, color);
                if tracked(&r, h, p) {
                    p.channels[ch].params[id] = v;
                }
            }
            ui.label(RichText::new(info.name).small());
            ui.label(RichText::new(info.format(v)).small().color(theme::TEXT_DIM));
        });
    });
}

/// Draw the amp envelope (attack, decay to sustain, hold, release).
fn envelope(ui: &mut Ui, params: &[f32], color: Color32) {
    use lyra_synth::p;
    let (a, d, s, r) = (params[p::ATTACK], params[p::DECAY], params[p::SUSTAIN], params[p::RELEASE]);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().min(420.0), 64.0), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, cr(4), theme::INSET);
    let inner = rect.shrink(6.0);
    // Square-root time axis: short attacks stay visible next to long releases.
    let (ta, td, th, tr) = (a.sqrt(), d.sqrt(), 0.5, r.sqrt());
    let total = ta + td + th + tr;
    let x = |t: f32| inner.left() + t / total * inner.width();
    let y = |level: f32| inner.bottom() - level * inner.height();
    let mut pts = vec![pos2(x(0.0), y(0.0)), pos2(x(ta), y(1.0))];
    for i in 1..=16 {
        let f = i as f32 / 16.0;
        let level = s + (1.0 - s) * (-6.9 * f).exp();
        pts.push(pos2(x(ta + td * f), y(level)));
    }
    pts.push(pos2(x(ta + td + th), y(s)));
    for i in 1..=16 {
        let f = i as f32 / 16.0;
        pts.push(pos2(x(ta + td + th + tr * f), y(s * (-6.9 * f).exp())));
    }
    let mut fill = pts.clone();
    fill.push(pos2(x(total), y(0.0)));
    for w in fill.windows(2) {
        // Thin vertical slivers: a cheap filled area under the curve.
        let r = Rect::from_min_max(pos2(w[0].x, w[0].y.min(w[1].y)), pos2(w[1].x.max(w[0].x + 0.5), inner.bottom()));
        painter.rect_filled(r, cr(0), color.gamma_multiply(0.12));
    }
    painter.add(egui::Shape::line(pts, stroke(1.5, color)));
    for (t, label) in [(ta * 0.5, "A"), (ta + td * 0.5, "D"), (ta + td + th * 0.5, "S"), (ta + td + th + tr * 0.5, "R")]
    {
        painter.text(
            pos2(x(t), inner.top() + 2.0),
            egui::Align2::CENTER_TOP,
            label,
            egui::FontId::proportional(9.0),
            theme::TEXT_DIM,
        );
    }
}

/// The FM matrix as a 6×6 grid: row = modulator, column = carrier, the
/// diagonal (gold) = an operator's feedback on itself.
fn matrix_grid(
    ui: &mut Ui,
    p: &mut Project,
    h: &mut History,
    ch: usize,
    params: &[ParamInfo],
    first: usize,
    color: Color32,
) {
    let size = theme::m().knob_small + 4.0;
    egui::Grid::new(("fm-matrix", ch)).spacing(vec2(6.0, 4.0)).show(ui, |ui| {
        ui.label(RichText::new("from \\ to").small().color(theme::TEXT_DIM));
        for col in 1..=6 {
            ui.label(RichText::new(format!("Op {col}")).small().color(theme::TEXT_DIM));
        }
        ui.end_row();
        for row in 0..6 {
            ui.label(RichText::new(format!("Op {}", row + 1)).small().color(theme::TEXT_DIM));
            for col in 0..6 {
                let id = first + row * 6 + col;
                let Some(info) = params.get(id) else { continue };
                let mut v = crate::automation::shown_param(ch, id).unwrap_or(p.channels[ch].params[id]);
                let c = if row == col { theme::GOLD } else { color };
                if tracked(&widgets::knob(ui, &mut v, info, size, c), h, p) {
                    p.channels[ch].params[id] = v;
                }
            }
            ui.end_row();
        }
    });
}
