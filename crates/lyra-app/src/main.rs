//! Lyra — a pattern-based DAW that makes you want to play.

mod app;
mod areas;
mod audio;
mod audio_editor;
mod automation;
mod automation_editor;
mod bridge;
mod browser;
mod demo;
mod design;
mod desktop;
mod devtools;
mod editor;
mod files;
/// Layout by arithmetic, shared with plugin editors (it lives in the kit).
use lyra_kit::flex;
mod keys;
mod midi;
mod mixer;
mod piano_roll;
mod playlist;
mod plugin_host;
mod pool;
mod rack;
mod recorder;
mod render;
mod report;
mod samples;
mod spectrogram;
mod theme;
mod timeline;
mod transport;
mod user_presets;
mod wave_view;
mod waveform;
mod widgets;

// The model and engine must agree on what a "step" is.
const _: () = assert!(lyra_model::TICKS_PER_STEP == lyra_engine::TICKS_PER_STEP);

/// Counts memory allocations while `lyra --profile` runs (see
/// `lyra_engine::ALLOCATIONS`); otherwise one relaxed load per allocation.
struct Counting;

static COUNTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// `--trace-allocs`: also say where each counted allocation came from.
static TRACING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

thread_local! {
    /// Set while a trace is being printed (printing allocates too).
    static IN_TRACE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Counts one allocation and, when tracing, prints where it came from.
fn counted() {
    lyra_engine::ALLOCATIONS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if TRACING.load(std::sync::atomic::Ordering::Relaxed) && !IN_TRACE.with(|t| t.replace(true)) {
        let trace = std::backtrace::Backtrace::force_capture().to_string();
        // Only our frames, from the allocation up: enough to see who asked.
        let ours: Vec<&str> = trace
            .lines()
            .filter(|l| {
                l.contains("octavia") || l.contains("lyra") || l.contains("chrysalis") || l.contains("fluttersine")
            })
            .filter(|l| !l.contains("main.rs") && !l.contains("Counting"))
            .take(8)
            .collect();
        eprintln!("allocation on the audio thread:\n{}\n", ours.join("\n"));
        IN_TRACE.with(|t| t.set(false));
    }
}

// SAFETY: every call goes straight to the system allocator; we only count.
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        if COUNTING.load(std::sync::atomic::Ordering::Relaxed) {
            counted();
        }
        unsafe { std::alloc::System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: std::alloc::Layout) {
        unsafe { std::alloc::System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: std::alloc::Layout, new_size: usize) -> *mut u8 {
        if COUNTING.load(std::sync::atomic::Ordering::Relaxed) {
            counted();
        }
        unsafe { std::alloc::System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Start counting allocations (the profile only); `trace`: and print where each came from.
pub fn count_allocations(trace: bool) {
    TRACING.store(trace, std::sync::atomic::Ordering::Relaxed);
    COUNTING.store(true, std::sync::atomic::Ordering::Relaxed);
}

fn main() -> eframe::Result {
    // `lyra --render song.lyra [out.wav] [--stems dir]`: no window, no sound card.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--render") {
        std::process::exit(render::cli(&args[1..]));
    }
    // `lyra --export-data song.lyra [folder]`: MIDI, notes, chords and mix measurements.
    if args.first().is_some_and(|a| a == "--export-data") {
        std::process::exit(report::cli(&args[1..]));
    }
    // `lyra --profile song.lyra [--block N]`: where the audio thread's time goes.
    if args.first().is_some_and(|a| a == "--profile") {
        std::process::exit(render::profile_cli(&args[1..]));
    }
    // `lyra --install-desktop`: the desktop entry and icon (so Wayland shows Lyra's logo).
    if args.first().is_some_and(|a| a == "--install-desktop") {
        std::process::exit(desktop::cli());
    }
    // Chrysalis's built-in wavetables take a moment to build: start now, off the UI thread.
    lyra_chrysalis::warm_up();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Lyra")
            .with_app_id("lyra")
            .with_inner_size([1280.0, 800.0])
            .with_maximized(true)
            .with_min_inner_size([760.0, 440.0])
            .with_icon(egui::IconData { rgba: theme::ICON_128.to_vec(), width: 128, height: 128 }),
        ..Default::default()
    };
    eframe::run_native("Lyra", options, Box::new(|cc| Ok(Box::new(app::LyraApp::new(cc)))))
}
