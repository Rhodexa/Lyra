//! Developer switches, driven by environment variables. They let tests and
//! screenshots run without anyone touching the mouse — or the speakers.
//!
//! | variable | effect |
//! |---|---|
//! | `LYRA_SCREENSHOT=out.png` | after warm-up, save a screenshot of the window and quit |
//! | `LYRA_SCREENSHOT_FRAMES=n` | warm-up frames before the shot (default 45) |
//! | `LYRA_PLAY=1` | start playing on launch |
//! | `LYRA_SILENT=1` | engine runs normally, but the sound card gets zeros (see `audio.rs`) |
//! | `LYRA_OPEN=piano,mixer,steps,audio,editor,design` | open these on launch (the first four: in the bottom area) |
//! | `LYRA_ZOOM=1.3` | starting UI zoom (read in `app.rs`) |
//! | `LYRA_SELECT=n` | select channel n on launch (what `editor` and `piano` show; read in `app.rs`) |
//! | `LYRA_BUFFER=n` | audio ring size in frames (see `audio.rs`) |
//! | `LYRA_AUDIO_LOG=1` | once a second on stderr: callback size, underruns, worst load |
//! | `LYRA_AUDIO_PANIC_AFTER=n` | panic inside the audio callback after n callbacks, once (tests crash recovery; add `LYRA_AUDIO_PANIC_ALWAYS=1` to test the crash-loop guard) |
//! | `LYRA_CRAMPED=1` | log each button whose legend has less room than it needs (once per legend) and outline it in red |
//! | `LYRA_SCRIPT="…"` | synthetic input, one step per frame (see below) |
//! | `LYRA_DIALOG_ANSWER=path` | file dialogs don't open: after 1.5 s they answer `path` (empty: cancel); see `files::in_background` |
//!
//! Script steps, separated by `;`: `wait N` (frames), `move X Y` (points),
//! `down` / `up` (left button), `rdown` / `rup` (right button), `mdown` / `mup` (middle), `click`,
//! `wheel DY`, `type TEXT` (typed text, for text fields), `key NAME` (an egui key name, e.g. `Space`, `ArrowUp`;
//! `keydown NAME` / `keyup NAME` hold it),
//! `mods alt|shift|ctrl|none` (held modifiers, e.g. `mods alt+shift`),
//! `log` (print the step counter). Example — drag the first volume knob up:
//! `LYRA_SCRIPT="wait 30; move 71 134; down; move 71 120; move 71 100; up"`

use egui::{Context, ViewportCommand};
use std::path::PathBuf;

pub struct DevTools {
    script: Vec<String>,
    script_wait: u32,
    pointer: egui::Pos2,
    mods: egui::Modifiers,
    screenshot: Option<PathBuf>,
    frames_left: u32,
    requested: bool,
    pub autoplay: bool,
    pub open: Vec<String>,
    /// The screenshot is taken and the window asked to close: the app lets
    /// it, without asking about unsaved changes.
    pub closing: bool,
}

fn flag(name: &str) -> bool {
    std::env::var(name).is_ok_and(|v| !v.is_empty() && v != "0")
}

impl DevTools {
    pub fn from_env() -> Self {
        let script = std::env::var("LYRA_SCRIPT")
            .map(|s| s.split(';').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).rev().collect())
            .unwrap_or_default();
        Self {
            script,
            script_wait: 0,
            pointer: egui::Pos2::ZERO,
            mods: egui::Modifiers::NONE,
            screenshot: std::env::var_os("LYRA_SCREENSHOT").map(PathBuf::from),
            frames_left: std::env::var("LYRA_SCREENSHOT_FRAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(45),
            requested: false,
            autoplay: flag("LYRA_PLAY"),
            open: std::env::var("LYRA_OPEN")
                .map(|v| v.split(',').map(|s| s.trim().to_lowercase()).collect())
                .unwrap_or_default(),
            closing: false,
        }
    }

    /// Feed one scripted step into this frame's raw input.
    pub fn inject(&mut self, ctx: &Context, raw: &mut egui::RawInput) {
        if self.script.is_empty() {
            return;
        }
        ctx.request_repaint();
        raw.modifiers = self.mods;
        if self.script_wait > 0 {
            self.script_wait -= 1;
            return;
        }
        let Some(step) = self.script.pop() else { return };
        let parts: Vec<&str> = step.split_whitespace().collect();
        let num = |i: usize| parts.get(i).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
        let mods = self.mods;
        let button = move |pressed: bool, button: egui::PointerButton, pos: egui::Pos2| egui::Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: mods,
        };
        let pos = self.pointer;
        match parts.first().copied().unwrap_or("") {
            "wait" => self.script_wait = num(1) as u32,
            "move" => {
                self.pointer = egui::pos2(num(1), num(2));
                raw.events.push(egui::Event::PointerMoved(self.pointer));
            }
            "down" => raw.events.push(button(true, egui::PointerButton::Primary, pos)),
            "up" => raw.events.push(button(false, egui::PointerButton::Primary, pos)),
            "rdown" => raw.events.push(button(true, egui::PointerButton::Secondary, pos)),
            "rup" => raw.events.push(button(false, egui::PointerButton::Secondary, pos)),
            "mdown" => raw.events.push(button(true, egui::PointerButton::Middle, pos)),
            "mup" => raw.events.push(button(false, egui::PointerButton::Middle, pos)),
            "click" => {
                raw.events.push(button(true, egui::PointerButton::Primary, pos));
                raw.events.push(button(false, egui::PointerButton::Primary, pos));
            }
            "type" => raw.events.push(egui::Event::Text(parts[1..].join(" "))),
            "wheel" => raw.events.push(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, num(1)),
                modifiers: egui::Modifiers::NONE,
            }),
            "key" | "keydown" | "keyup" => {
                let presses: &[bool] = match parts[0] {
                    "keydown" => &[true],
                    "keyup" => &[false],
                    _ => &[true, false],
                };
                if let Some(key) = parts.get(1).and_then(|n| egui::Key::from_name(n)) {
                    for &pressed in presses {
                        raw.events.push(egui::Event::Key {
                            key,
                            physical_key: Some(key),
                            pressed,
                            repeat: false,
                            modifiers: self.mods, // so `mods ctrl; key Z` is Ctrl+Z
                        });
                    }
                }
            }
            "mods" => {
                let spec = parts.get(1).copied().unwrap_or("none");
                self.mods = egui::Modifiers {
                    alt: spec.contains("alt"),
                    shift: spec.contains("shift"),
                    ctrl: spec.contains("ctrl"),
                    command: spec.contains("ctrl"),
                    mac_cmd: false,
                };
                raw.modifiers = self.mods;
            }
            // Clipboard shortcuts arrive from egui-winit as these events, not as keys.
            "copy" => raw.events.push(egui::Event::Copy),
            "cut" => raw.events.push(egui::Event::Cut),
            "paste" => raw.events.push(egui::Event::Paste("lyra: notes".into())),
            "log" => eprintln!("lyra-script: {} steps left", self.script.len()),
            other => eprintln!("lyra-script: unknown step {other:?}"),
        }
    }

    pub fn wants(&self, window: &str) -> bool {
        self.open.iter().any(|w| w == window)
    }

    /// Call once per frame.
    pub fn frame(&mut self, ctx: &Context) {
        let Some(path) = &self.screenshot else { return };
        ctx.request_repaint(); // keep frames coming so the countdown advances
        if !self.requested {
            self.frames_left = self.frames_left.saturating_sub(1);
            if self.frames_left == 0 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
                self.requested = true;
            }
            return;
        }
        let shot = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(image) = shot {
            match write_png(path, &image) {
                Ok(()) => eprintln!("lyra: screenshot saved to {}", path.display()),
                Err(e) => eprintln!("lyra: screenshot failed: {e}"),
            }
            self.closing = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }
}

/// The window as a compressed RGBA PNG (small enough to commit to docs).
fn write_png(path: &std::path::Path, img: &egui::ColorImage) -> std::io::Result<()> {
    let [w, h] = img.size;
    let rgba: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut enc = png::Encoder::new(file, w as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::High);
    let mut writer = enc.write_header().map_err(std::io::Error::other)?;
    writer.write_image_data(&rgba).map_err(std::io::Error::other)
}

/// `LYRA_CRAMPED=1`: a button legend `legend_w` wide in `r` without its side
/// room (a third of the height each side, the catalog's padding) gets logged
/// once and outlined in red, so cramped buttons show up in screenshots.
pub fn check_cramped(p: &egui::Painter, r: egui::Rect, text: &str, legend_w: f32) {
    use std::sync::{Mutex, OnceLock};
    static ON: OnceLock<bool> = OnceLock::new();
    static SEEN: Mutex<Vec<String>> = Mutex::new(Vec::new());
    if !*ON.get_or_init(|| std::env::var("LYRA_CRAMPED").is_ok_and(|v| !v.is_empty() && v != "0")) {
        return;
    }
    let need = legend_w + r.height() * 2.0 / 3.0;
    if need <= r.width() {
        return;
    }
    p.rect_stroke(r, 0.0, egui::Stroke::new(1.5_f32, egui::Color32::RED), egui::StrokeKind::Inside);
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if !seen.iter().any(|s| s == text) {
        seen.push(text.to_string());
        eprintln!("cramped button: {text:?} needs {need:.0} px, has {:.0} ({:.0} short)", r.width(), need - r.width());
    }
}
