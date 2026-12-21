//! The top bar, built from captioned *modules* so everything lines up:
//!
//! `[File] [deck] [tempo] [typing keys] [panels] ……… [master]`
//!
//! Each module is a flat panel mounted in the dark chassis, uncaptioned:
//! the controls say what they are, and every one has a hover hint.

use crate::app::UiState;
use crate::keys::Action;
use crate::rack::tracked;
use crate::theme;
use crate::widgets::Hint;
use crate::widgets::{self, module, Icon, Legend};
use egui::{vec2, Align, Layout, Sense, Ui};
use lyra_model::{History, Project, STEPS_PER_BAR, TICKS_PER_STEP};
use lyra_plugin::{Curve, ParamInfo};

static SWING: ParamInfo = ParamInfo::new(0, "Swing", 0.0, 1.0, 0.0, "%", Curve::Linear);
pub static MASTER: ParamInfo = ParamInfo::new(0, "Master", 0.0, 2.0, 0.8, "gain", Curve::Fader);

#[allow(clippy::too_many_arguments)] // it's a view: it touches many things by design
pub fn show(
    ui: &mut Ui,
    p: &mut Project,
    h: &mut History,
    st: &mut UiState,
    playing: bool,
    playhead: f64,
    octave: i32,
    actions: &mut Vec<Action>,
) {
    // The toolbar is a rack: modules mounted flush, a hairline seam between
    // them, and a blank plate filling whatever is left.
    ui.spacing_mut().item_spacing.x = theme::SEAM;
    ui.horizontal_centered(|ui| {
        let big = widgets::toolbar_key();
        let tk = theme::m().tool_key;
        let small = theme::m().control_h;
        // Small keys still react across the toolbar's whole height.
        let reach = theme::m().toolbar_h;
        let gap = 4.0;

        // The File menu: everything about the song as a file.
        module(ui, |ui| {
            // A bare button: no plate, the legend in caps (catalog-next, settled).
            // As tall as the toolbar's keys: a big target.
            let resp = widgets::bare_button_tall(ui, "FILE", big, false, "New, open, save, import, export");
            file_menu(ui, &resp, actions);
        });

        // The deck: what plays, play / stop, where we are, the beat.
        module(ui, |ui| {
            ui.spacing_mut().item_spacing.x = gap;
            // SONG / PAT: shows which mode is on (SONG mint, PAT Lyra's gold).
            // Clicking either face toggles: a click here means "switch", and
            // having to aim for the right face only gets in the way. L too.
            let options = [(Legend::Text("SONG"), theme::L_MINT), (Legend::Text("PAT"), theme::L_AMBER)];
            let hint = "Click to switch: SONG plays the playlist, PAT the current pattern  ( L )";
            let chosen = if st.song_mode { 0 } else { 1 };
            if widgets::choice(ui, vec2(tk * 1.4, tk), &options, chosen, hint).is_some() {
                actions.push(Action::SongMode(!st.song_mode));
            }
            ui.add_space(gap);
            let lit = playing.then_some(theme::L_MINT);
            if widgets::button_sized(ui, vec2(tk, tk), Legend::Icon(Icon::Play), lit, "Play / stop  (Space)").clicked()
            {
                actions.push(Action::TogglePlay);
            }
            let hint = "Stop: back to the start marker";
            if widgets::button_sized(ui, vec2(tk, tk), Legend::Icon(Icon::Stop), None, hint).clicked() {
                actions.push(Action::Stop);
            }
            ui.add_space(gap);
            let step = (playhead / TICKS_PER_STEP as f64) as u32;
            let pos = format!("{}.{}.{}", step / STEPS_PER_BAR + 1, (step % STEPS_PER_BAR) / 4 + 1, step % 4 + 1);
            widgets::lcd_text(ui, &pos, "BAR . BEAT . STEP", vec2(big * 2.6, big))
                .hint("Song position: bar . beat . step");
            // One beat light: it flashes on every beat, gold on the downbeat (Lyra's eyes).
            let d = (big * 0.36).round();
            let (r, _) = ui.allocate_exact_size(vec2(d + 4.0, big), Sense::hover());
            let beat = (step % STEPS_PER_BAR) / 4;
            let flash = playing && step.is_multiple_of(4);
            let light = if beat == 0 { theme::L_AMBER } else { theme::L_MINT };
            theme::led(ui.painter(), r.center(), d, flash.then_some(light), false);
        });

        // Tempo and swing.
        module(ui, |ui| {
            ui.spacing_mut().item_spacing.x = gap + 2.0;
            let mut bpm = p.bpm;
            let r = widgets::lcd_number(
                ui,
                &mut bpm,
                40.0..=300.0,
                1,
                "BPM",
                vec2(big * 2.3, big),
                "Tempo: hover a digit, then drag or scroll · double-click to type",
            );
            if tracked(&r, h, p) {
                p.bpm = bpm;
            }
            tap_key(ui, vec2(tk * 1.3, tk), p, h);
            let mut swing = p.swing;
            if tracked(&widgets::knob(ui, &mut swing, &SWING, big, theme::LAVENDER), h, p) {
                p.swing = swing;
            }
        });

        // Where the typing keyboard plays.
        module(ui, |ui| {
            ui.spacing_mut().item_spacing.x = gap;
            if widgets::button_reach(
                ui,
                vec2(small, small),
                reach,
                Legend::Icon(Icon::Minus),
                None,
                "Octave down  ( - )",
            )
            .clicked()
            {
                actions.push(Action::Octave(-1));
            }
            let first = (48 + 12 * octave).clamp(0, 127) as u8;
            let last = first.saturating_add(28).min(127); // Z … P spans C to E, 2⅓ octaves
            if let Some(d) = widgets::keyboard_map(ui, first, last) {
                actions.push(Action::Octave(d));
            }
            if widgets::button_reach(ui, vec2(small, small), reach, Legend::Icon(Icon::Plus), None, "Octave up  ( = )")
                .clicked()
            {
                actions.push(Action::Octave(1));
            }
        });

        // The layout: a key per panel, lit while it's open (the bottom area
        // keeps whichever editor it shows; F7 / F9 open it on the piano roll / mixer).
        module(ui, |ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (icon, open, hint, action) in [
                (Icon::PanelLeft, st.show_browser, "Left panel: the browser  (F4)", Action::ToggleBrowser),
                (Icon::PanelBottom, st.bottom_open, "Bottom area  (F5)", Action::ToggleBottom),
                (Icon::PanelRight, st.show_plugins, "Right panel: racks  (F6)", Action::ToggleRack),
            ] {
                if widgets::button_sized(ui, vec2(tk, tk), Legend::Icon(icon), open.then_some(theme::L_MINT), hint)
                    .clicked()
                {
                    actions.push(action);
                }
            }
        });

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            module(ui, |ui| {
                // right_to_left: the meter is added first so it lands on the right.
                let (r, _) = ui.allocate_exact_size(vec2(big * 3.6, big * 0.42), Sense::hover());
                widgets::meter(ui, ui.id().with("master-meter"), r, &st.master_meter, false);
                let mut master = p.master_volume;
                if tracked(&widgets::knob(ui, &mut master, &MASTER, big, theme::MINT), h, p) {
                    p.master_volume = master;
                }
            });
            // A blank plate over the empty bays.
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::m().toolbar_h), Sense::hover());
            ui.painter().rect_filled(r, theme::cr(0), theme::PANEL);
        });
    });
}

/// The File menu's items.
fn file_menu(ui: &mut Ui, resp: &egui::Response, actions: &mut Vec<Action>) {
    let items = [
        ("New", "", Action::NewProject),
        ("Open…", "Ctrl+O", Action::OpenProject),
        ("Save", "Ctrl+S", Action::Save),
        ("Save as…", "Ctrl+Shift+S", Action::SaveAs),
        ("Collect audio into the song's folder", "", Action::Collect),
        ("Import MIDI…", "", Action::ImportMidi),
        ("Export WAV…", "Ctrl+E", Action::ExportWav),
        ("Export stems…", "Ctrl+Shift+E", Action::ExportStems),
        ("Export data…", "", Action::ExportData),
        ("Open backup", "", Action::OpenBackup),
    ];
    let rows: Vec<_> = items.iter().map(|(l, k, _)| widgets::DropRow::action(*l, *k)).collect();
    if let Some(i) = widgets::menu_drawer(ui, resp, "file", 330.0, &rows) {
        actions.push(items[i].2);
    }
}

/// Tap tempo: a key you tap on the beat. From the second tap on it sets the
/// tempo from the last few taps; a pause of `TAP_RESET` seconds starts over.
/// A run of taps is one undo step.
fn tap_key(ui: &mut Ui, size: egui::Vec2, p: &mut Project, h: &mut History) {
    let id = ui.id().with("tap-tempo");
    let resp = widgets::button_sized(ui, size, Legend::Text("TAP"), None, "Tap tempo: tap on the beat");
    if !resp.clicked() {
        return;
    }
    let now = ui.input(|i| i.time);
    let mut taps: Vec<f64> = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
    if taps.last().is_none_or(|&t| now - t > TAP_RESET) {
        taps.clear();
        h.checkpoint(p); // before the run's first change
    }
    taps.push(now);
    if taps.len() > TAP_KEEP {
        taps.remove(0);
    }
    if let Some(bpm) = tap_tempo(&taps) {
        p.bpm = bpm;
    }
    ui.data_mut(|d| d.insert_temp(id, taps));
}

const TAP_RESET: f64 = 2.0;
/// Taps averaged: enough to steady a shaky hand, few enough to follow a change.
const TAP_KEEP: usize = 8;

/// The tempo of taps at these times (seconds, oldest first): whole BPM, in the BPM display's range.
fn tap_tempo(taps: &[f64]) -> Option<f64> {
    let (first, last) = (taps.first()?, taps.last()?);
    let beats = (taps.len() - 1) as f64;
    (beats > 0.0 && last > first).then(|| (60.0 * beats / (last - first)).round().clamp(40.0, 300.0))
}

#[cfg(test)]
mod tests {
    use super::tap_tempo;

    #[test]
    fn taps_average_into_a_whole_tempo() {
        assert_eq!(tap_tempo(&[]), None);
        assert_eq!(tap_tempo(&[3.0]), None, "one tap is no tempo yet");
        assert_eq!(tap_tempo(&[0.0, 0.5]), Some(120.0));
        // A shaky hand around 0.458 s (131 BPM) averages out.
        assert_eq!(tap_tempo(&[0.0, 0.47, 0.91, 1.38, 1.832]), Some(131.0));
        assert_eq!(tap_tempo(&[0.0, 0.1]), Some(300.0), "kept in the display's range");
    }
}
