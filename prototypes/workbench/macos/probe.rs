//! Drive Bench on its real window thread with app-local events only.
use super::{Bench, egui};
use egui::{Context, Event, Key, Modifiers, ViewportCommand};
use std::{
    fs,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

const COPY: &str = "Bench 01.json";

enum Step {
    Capture(&'static str),
    Command(Key, Modifiers),
    Resize,
    Dismiss(Key),
    Cancelled(&'static str),
    Paste,
    Press(Key),
    Saved,
    Reopened,
}
use Step::*;

const STEPS: &[Step] = &[
    Capture("initial"),
    Command(Key::F, Modifiers::SHIFT),
    Capture("best-rms"),
    Command(Key::Z, Modifiers::NONE),
    Capture("undo"),
    Command(Key::D, Modifiers::ALT),
    Capture("dark"),
    Resize,
    Capture("narrow"),
    #[cfg(target_os = "macos")]
    Command(Key::O, Modifiers::NONE),
    #[cfg(target_os = "macos")]
    Dismiss(Key::O),
    #[cfg(target_os = "macos")]
    Cancelled("native Open"),
    #[cfg(target_os = "macos")]
    Command(Key::S, Modifiers::SHIFT),
    #[cfg(target_os = "macos")]
    Dismiss(Key::S),
    #[cfg(target_os = "macos")]
    Cancelled("native Save As"),
    Command(Key::O, Modifiers::ALT),
    Press(Key::Escape),
    Cancelled("typed Open"),
    Command(Key::S, Modifiers::ALT),
    Paste,
    Press(Key::Enter),
    Saved,
    Command(Key::O, Modifiers::ALT),
    Paste,
    Press(Key::Enter),
    Reopened,
];

struct Probe {
    bench: Bench,
    cancel_sheet: fn(bool, bool) -> bool,
    wait_since: Option<Instant>,
    step: usize,
    handled: bool,
    requested_image: bool,
    image: Option<Arc<egui::ColorImage>>,
}

impl eframe::App for Probe {
    fn raw_input_hook(&mut self, _: &Context, raw: &mut egui::RawInput) {
        self.handled = false;
        // Model an active editor without asking the OS to focus this window.
        raw.focused = true;
        raw.modifiers = Modifiers::NONE;
        for event in raw.events.drain(..) {
            if let Event::Screenshot { image, .. } = event {
                self.image = Some(image);
            }
        }
        let (key, modifiers) = match STEPS.get(self.step) {
            Some(Command(key, extra)) => (*key, Modifiers::COMMAND | *extra),
            Some(Press(key)) => (*key, Modifiers::NONE),
            Some(Paste) => {
                assert!(self.bench.dialogs.pending());
                raw.events.push(Event::Paste(COPY.into()));
                return;
            }
            _ => return,
        };
        for pressed in [true, false] {
            raw.events.push(Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            });
        }
    }

    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        self.bench.update(ctx, frame);
        // Keep clipboard and external commands local even on unexpected input.
        ctx.output_mut(|out| out.commands.clear());
        if std::mem::replace(&mut self.handled, true) {
            return; // another layout pass in this native frame
        }
        assert!(self.bench.failed.is_none(), "{:?}", self.bench.failed);
        let Some(step) = STEPS.get(self.step) else {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        };
        match step {
            Capture(name) => {
                if !self.bench.current() {
                    return; // rely on SpotWorker's repaint when its result is ready
                }
                if !self.requested_image {
                    check_result(&self.bench, name);
                    ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
                    self.requested_image = true;
                    ctx.request_repaint();
                    return;
                }
                let Some(image) = self.image.take() else {
                    ctx.request_repaint();
                    return;
                };
                self.requested_image = false;
                capture(ctx, name, &image);
            }
            Resize => {
                // The hosted Mac provides 642 points below its menu and title bars.
                let size = egui::vec2(770., 600.);
                if (ctx.content_rect().size() - size).length() > 2. {
                    ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
                    ctx.request_repaint();
                    return;
                }
            }
            Command(Key::O | Key::S, _) => {
                assert!(
                    self.bench.dialogs.pending() && self.bench.blocked(),
                    "File dialog did not remain asynchronous"
                );
            }
            Dismiss(key) => {
                assert!(
                    self.bench.dialogs.pending(),
                    "Panel closed before inspection"
                );
                let elapsed = self.wait_since.get_or_insert_with(Instant::now).elapsed();
                let expired = elapsed > Duration::from_secs(8);
                if !(self.cancel_sheet)(*key == Key::O, expired) {
                    assert!(!expired, "No visible AppKit file sheet for {key:?}");
                    ctx.request_repaint_after(Duration::from_millis(50));
                    return;
                }
                self.wait_since = None;
            }
            Cancelled(kind) => {
                if self.bench.dialogs.pending() {
                    return; // rfd must wake egui through the production waker
                }
                assert!(self.bench.notice.starts_with("No file selected"));
                self.bench.notice.clear();
                assert!(!self.bench.blocked() && !self.bench.dirty());
                assert!(self.bench.editor.can_redo() && self.bench.files.path().is_none());
                assert!(!Path::new(COPY).exists() && !Path::new("Meridian.json").exists());
                println!("Cancelled {kind} with document unchanged");
            }
            Saved | Reopened => {
                assert!(
                    !self.bench.dialogs.pending(),
                    "Enter did not submit typed path"
                );
                if self.bench.files.busy() || !self.bench.current() {
                    return;
                }
                assert!(
                    !self.bench.error && !self.bench.dirty(),
                    "{}",
                    self.bench.notice
                );
                let path = self.bench.files.path().expect("missing project path");
                assert_eq!(path, fs::canonicalize(COPY).unwrap());
                assert_eq!(
                    fs::read_to_string(path).unwrap(),
                    self.bench.editor.design().to_json()
                );
                // Save preserves history. Opening the same saved project clears it.
                let saved = matches!(step, Saved);
                assert_eq!(self.bench.editor.can_redo(), saved);
                println!("Typed {} verified", if saved { "Save As" } else { "Open" });
            }
            Command(..) | Press(..) | Paste => {}
        }
        self.step += 1;
        if self.step == STEPS.len() {
            println!("Workbench probe complete");
        }
        ctx.request_repaint();
    }
}

fn check_result(bench: &Bench, name: &str) {
    let display = bench.display.as_ref().unwrap();
    let frame = &display.frame;
    let spot = &frame.report.spot;
    let current = spot.current.unwrap();
    let design = bench.editor.design();
    assert_eq!(design.revision(), bench.requested);
    assert_eq!(display.views.revision, bench.requested);
    assert_eq!(frame.report.revision, bench.requested);
    assert_eq!(current.gap_m, design.gap_m());
    assert_eq!(spot.transmitted, 128 * 16);
    assert_eq!(display.views.spots.len(), spot.transmitted);
    assert!(!display.views.rays.is_empty());
    assert_eq!(frame.reprojected, name != "initial");
    assert_eq!(bench.dark, matches!(name, "dark" | "narrow"));

    // Independent discrete singlet reference in docs/validation.md.
    let focused = name == "best-rms";
    let gap_mm = if focused { 48.625407767 } else { 2_900. / 59. };
    let radius_um = if focused { 13.108175889 } else { 39.262813488 };
    assert_eq!(bench.dirty(), focused);
    assert_eq!(bench.editor.can_undo(), focused);
    assert_eq!(bench.editor.can_redo(), !focused && name != "initial");
    assert!((current.gap_m * 1e3 - gap_mm).abs() < 1e-8);
    assert!((current.rms_radius_m * 1e6 - radius_um).abs() < 1e-6);
    println!(
        "{name} revision={} rays={} reprojected={} gap_mm={:.9} rms_um={:.9}",
        bench.requested,
        spot.transmitted,
        frame.reprojected,
        current.gap_m * 1e3,
        current.rms_radius_m * 1e6
    );
}

fn capture(ctx: &Context, name: &str, image: &egui::ColorImage) {
    let [w, h] = image.size;
    let size = ctx.content_rect().size();
    let scale = ctx.pixels_per_point();
    let inner = ctx.input(|i| i.viewport().inner_rect);
    println!("{name} window={inner:?} content={size:?} px/point={scale} buffer={w} × {h}");
    assert!((size.x * scale - w as f32).abs() < 2.);
    assert!((size.y * scale - h as f32).abs() < 2.);
    assert_eq!(size.x < 955., name == "narrow");
    let count = |pixels: &[egui::Color32], [r, g, b]: [u8; 3]| {
        pixels
            .iter()
            .filter(|p| p.r().abs_diff(r) <= 3 && p.g().abs_diff(g) <= 3 && p.b().abs_diff(b) <= 3)
            .count()
    };
    let header = &image.pixels[..w * h / 16];
    let lower = &image.pixels[w * h / 2..];
    assert!(count(header, [20, 41, 63]) > w * 5, "missing masthead");
    assert_eq!(
        count(lower, [23, 41, 58]) > w * 5,
        matches!(name, "dark" | "narrow"),
        "incorrect panel theme in {name}"
    );
    if name != "narrow" {
        assert!(count(lower, [13, 34, 52]) > 1000, "missing spot plot");
        assert!(count(lower, [105, 242, 209]) > 10, "missing spot samples");
    }
    let mut rgb = Vec::with_capacity(w * h * 3);
    for p in &image.pixels {
        rgb.extend_from_slice(&[p.r(), p.g(), p.b()]);
    }
    fs::write(format!("{name}-{w}-{h}.rgb"), rgb).unwrap();
}

pub fn run(cancel_sheet: fn(bool, bool) -> bool) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280., 820.])
            .with_min_inner_size([510., 570.]),
        ..Default::default()
    };
    eframe::run_native(
        "Meridian Optics · Workbench smoke",
        options,
        Box::new(move |cc| {
            Ok(Box::new(Probe {
                bench: Bench::new(&cc.egui_ctx)?,
                cancel_sheet,
                wait_since: None,
                step: 0,
                handled: false,
                requested_image: false,
                image: None,
            }))
        }),
    )
}
