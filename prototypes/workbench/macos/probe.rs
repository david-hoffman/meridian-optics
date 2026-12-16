//! Drive Bench on its real window thread with app-local events only.
use super::{
    Bench,
    dialogs::{DialogResult, Dialogs},
    egui,
};
use egui::{Context, Event, Key, Modifiers, ViewportCommand};
use std::{
    fs,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

const COPY: &str = "Bench 01.json";

#[derive(Clone, Copy, Debug)]
#[repr(i32)]
pub enum GapCheck {
    Request = 0,
    Focus = 1,
    Editor = 2,
    Restored = 3,
}

#[derive(Clone, Copy)]
enum Step {
    Accessibility(GapCheck),
    Capture(&'static str),
    Command(Key, Modifiers),
    Resize,
    Dismiss(Key),
    Cancelled(&'static str),
    Paste,
    Press(Key),
    Saved,
    Reopened,
    Choose(Key),
    Verified(Key),
}
use Step::*;

const FRAMES: &[Step] = &[
    Capture("initial"),
    Command(Key::F, Modifiers::SHIFT),
    Capture("best-rms"),
    Command(Key::Z, Modifiers::NONE),
    Capture("undo"),
    Command(Key::D, Modifiers::ALT),
    Capture("dark"),
    Resize,
    Capture("narrow"),
];

const CANCEL_NATIVE: &[Step] = &[
    Command(Key::O, Modifiers::NONE),
    Dismiss(Key::O),
    Cancelled("native Open"),
    Command(Key::S, Modifiers::SHIFT),
    Dismiss(Key::S),
    Cancelled("native Save As"),
];

const TYPED: &[Step] = &[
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

// The temporary library calls this before the application dispatches any
// dialog choice. Only typed Enter may submit the exact relative fixture.
// A native selection can arrive in the very frame that opens the sheet.
thread_local! {
    static TYPED_SUBMIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(super) fn guard_shell_choice(choice: &DialogResult) {
    if let DialogResult::Open(path) | DialogResult::SaveAs(path) = choice {
        assert!(
            TYPED_SUBMIT.get() && path.as_os_str() == COPY,
            "Unexpected file selection in automatic probe"
        );
    }
}

struct Probe {
    bench: Bench,
    steps: Vec<Step>,
    // Intercept manual panel choices before the file worker sees a path.
    picker: Dialogs,
    cancel_sheet: fn(bool, bool) -> bool,
    check_gap: fn(GapCheck, bool) -> i32,
    received_focus: bool,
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
        // Accept only the app-local focus response requested in the previous step.
        let gap = super::prescription::detector_gap_id(&self.bench.editor);
        raw.events.retain(|event| match event {
            Event::Screenshot { image, .. } => {
                self.image = Some(image.clone());
                false
            }
            Event::AccessKitActionRequest(r)
                if matches!(
                    self.steps.get(self.step),
                    Some(Accessibility(GapCheck::Focus))
                ) && r.target == egui::accesskit::NodeId(gap.value())
                    && r.action == egui::accesskit::Action::Focus
                    && r.data.is_none() =>
            {
                self.received_focus = true;
                true
            }
            _ => false,
        });
        let (key, modifiers) = match self.steps.get(self.step) {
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
        TYPED_SUBMIT.set(matches!(self.steps.get(self.step), Some(Press(Key::Enter))));
        self.bench.update(ctx, frame);
        TYPED_SUBMIT.set(false);
        // Keep clipboard and external commands local even on unexpected input.
        ctx.output_mut(|out| out.commands.clear());
        if std::mem::replace(&mut self.handled, true) {
            return; // another layout pass in this native frame
        }
        assert!(self.bench.failed.is_none(), "{:?}", self.bench.failed);
        let Some(step) = self.steps.get(self.step) else {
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
            Accessibility(phase) => {
                let elapsed = self.wait_since.get_or_insert_with(Instant::now).elapsed();
                let expired = elapsed > Duration::from_secs(5);
                let result = (self.check_gap)(*phase, expired);
                assert!(
                    (0..=2).contains(&result),
                    "AppKit gap {phase:?} check {result}"
                );
                if result == 0 || (!self.received_focus && !matches!(phase, GapCheck::Request)) {
                    assert!(
                        !expired,
                        "Timed out in gap {phase:?}, focus action received={}",
                        self.received_focus
                    );
                    ctx.request_repaint_after(Duration::from_millis(40));
                    return;
                }
                self.wait_since = None;
                if !matches!(phase, GapCheck::Request) {
                    assert_eq!(self.bench.table.selected_surface, Some(1));
                    let editing = matches!(phase, GapCheck::Editor);
                    assert_eq!(self.bench.table.editing(), editing);
                    if !editing {
                        let gap = super::prescription::detector_gap_id(&self.bench.editor);
                        assert!(ctx.memory(|m| m.has_focus(gap)));
                        assert!(!self.bench.dirty() && self.bench.editor.can_redo());
                    }
                }
                let status = match (phase, result) {
                    (GapCheck::Request, _) => "eight cells, requested rear gap focus",
                    (_, 2) => "window not key, native focus unverified",
                    _ => "native focus verified",
                };
                println!("AppKit gap {phase:?} · {status}");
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
            Choose(key) => {
                if !self.bench.current() {
                    return;
                }
                let saving = *key == Key::S;
                let name = if saving { "Meridian.json" } else { COPY };
                let dir = std::env::current_dir().unwrap();
                if !self.picker.pending() {
                    assert_eq!(self.bench.dirty(), saving);
                    let action = if saving { "Save As" } else { "Open" };
                    eprintln!("Manual {action} · choose {name} in {}", dir.display());
                    if saving {
                        self.picker.save_as(ctx);
                    } else {
                        self.picker.open(ctx);
                    }
                    return;
                }
                let Some(choice) = self.picker.poll() else {
                    return; // use the same asynchronous wake as the application
                };
                let selected = match (saving, choice) {
                    (true, DialogResult::SaveAs(p)) | (false, DialogResult::Open(p)) => p,
                    _ => panic!("Native selection cancelled or unexpected"),
                };
                // Never inspect, canonicalize or pass on an unexpected path.
                let expected = dir.join(name);
                assert!(
                    selected.as_os_str() == expected.as_os_str(),
                    "Choose the exact private fixture"
                );
                if saving {
                    self.bench
                        .files
                        .save_as(ctx, expected, self.bench.editor.design());
                } else {
                    self.bench.files.open(ctx, expected);
                }
            }
            Verified(key) => {
                if self.bench.files.busy() || !self.bench.current() {
                    return;
                }
                let saved = *key == Key::S;
                let path = std::env::current_dir().unwrap().join(if saved {
                    "Meridian.json"
                } else {
                    COPY
                });
                assert!(!self.bench.error && !self.bench.dirty());
                assert_eq!(self.bench.files.path(), Some(path.as_path()));
                let design = self.bench.editor.design();
                assert_eq!(fs::read_to_string(path).unwrap(), design.to_json());
                assert_eq!(self.bench.editor.can_undo(), saved);
                let gap = if saved { 48.625407767 } else { 2_900. / 59. };
                assert!((design.gap_m() * 1e3 - gap).abs() < 1e-8);
                println!("Native {} verified", if saved { "Save As" } else { "Open" });
            }
            Command(..) | Press(..) | Paste => {}
        }
        self.step += 1;
        if self.step == self.steps.len() {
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

pub fn run(
    cancel_sheet: fn(bool, bool) -> bool,
    check_gap: fn(GapCheck, bool) -> i32,
) -> eframe::Result {
    let manual = cfg!(target_os = "macos")
        && std::env::args_os()
            .nth(1)
            .is_some_and(|arg| arg == "--manual-native");
    let mut steps = FRAMES.to_vec();
    if cfg!(target_os = "macos") {
        steps.extend([
            Accessibility(GapCheck::Request),
            Accessibility(GapCheck::Focus),
            Press(Key::F2),
            Accessibility(GapCheck::Editor),
            Press(Key::Escape),
            Accessibility(GapCheck::Restored),
        ]);
    }
    if cfg!(target_os = "macos") && !manual {
        steps.extend_from_slice(CANCEL_NATIVE);
    }
    steps.extend_from_slice(TYPED);
    if manual {
        steps.extend([
            Command(Key::F, Modifiers::SHIFT),
            Choose(Key::S),
            Verified(Key::S),
            Choose(Key::O),
            Verified(Key::O),
        ]);
    }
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
                steps,
                picker: Dialogs::default(),
                cancel_sheet,
                check_gap,
                received_focus: false,
                wait_since: None,
                step: 0,
                handled: false,
                requested_image: false,
                image: None,
            }))
        }),
    )
}
