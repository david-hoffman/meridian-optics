//! Drive Bench on its real window thread with app-local events only.
use super::{
    Bench,
    dialogs::{DialogResult, Dialogs},
    egui,
};
use egui::{Context, Event, Key, Modifiers, ViewportCommand};
use meridian_project::job::JobError;
use std::{
    fs,
    path::Path,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU64, Ordering::SeqCst},
    },
    time::{Duration, Instant},
};

const COPY: &str = "Bench 01.json";
const LONG: &str = "Long singlet.json";
const RECOVERED: &str = "Recovered copy.json";
const CLIPPED: &str = "Front clip.json";
const EDITED: &str = "Long copy.json";
const COMPOSED: &str = "Lens光学.json";
const SECOND: &str = "Set 2/Lens光学.json";
const BUILT: &str = "Constructed singlet.json";
const LENS: &str = "Lens study";
const GLASS: &str = "Glass pair";
const PAIR: &str = "Pinned pair";
const RECORD: &str = "Pinned pair/study.json";
const TSV: &str = "50\t5\t1.5\t10\n-50\t49.152542372881356\tAir\t10";

#[derive(Clone, Copy, Debug)]
#[repr(i32)]
pub enum GapCheck {
    Request = 0,
    Focus = 1,
    Editor = 2,
    Restored = 3,
}

#[derive(Clone, Copy, Debug)]
#[repr(i32)]
pub enum Composition {
    First = 0,
    Cancel = 1,
    Second = 2,
    Commit = 3,
}

impl Composition {
    fn label(self) -> &'static str {
        match self {
            Self::First => "ni hao",
            Self::Cancel => "cancel",
            Self::Second => "guang xue",
            Self::Commit => "commit",
        }
    }

    fn events(self) -> Vec<egui::ImeEvent> {
        use egui::ImeEvent::*;
        match self {
            Self::First | Self::Second => vec![Enabled, Preedit(self.label().into())],
            Self::Cancel => vec![Disabled],
            // winit clears preedit before commit. egui-winit emits Disabled
            // both for the empty preedit and immediately after the commit.
            Self::Commit => vec![Disabled, Commit("光学".into()), Disabled],
        }
    }
}

const INPUT: &str = if cfg!(target_os = "macos") {
    "AppKit"
} else {
    "Linux control"
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Shortcut {
    Undo = 0,
    Redo = 1,
    Location = 2,
}

#[derive(Clone, Copy)]
enum Step {
    Accessibility(GapCheck),
    Compose(Composition),
    Capture(&'static str),
    Command(Key, Modifiers),
    Resize,
    RestoreSize,
    Dismiss(Key),
    Cancelled(&'static str),
    Paste(&'static str),
    Submit(&'static str),
    Press(Key),
    Saved(&'static str),
    Reopened(&'static str),
    Starter,
    Find(&'static str),
    Study(&'static [&'static str]),
    BackAtLens,
    FocusGap,
    Pointer(bool),
    PasteLens,
    PasteExport(&'static str),
    PasteGap(&'static str),
    PasteLimit(&'static str),
    SweepClosed,
    SelectedRow(usize),
    RearGap(u64),
    Send(Shortcut),
    LocationShown(&'static str),
    LocationClosed(&'static str),
    Collision,
    HistoryStart,
    Pending(u64),
    HistoryEnd,
    InvalidGap,
    AwaitInterruption,
    OpenCopy,
    CopyPointer(bool),
    RecoveredDraft,
    Detail(&'static str),
    BrowsingLast,
    DetectorHandle,
    MoveDetector(f32),
    PreviewGap,
    CommittedGap,
    OriginalGap { after_undo: bool },
    Choose(Key),
    Verified(Key),
}
use Step::*;

// One dedicated probe process owns this latch. Zero disables it. The UI
// arms it at 1 and releases it at 6. For revisions 2–4 the real worker's
// cancellation check is the only way it can prepare the next result.
static HISTORY: AtomicU64 = AtomicU64::new(0);

pub(super) fn hold_history(
    revision: u64,
    check: &dyn Fn() -> Result<(), JobError>,
) -> Result<(), JobError> {
    if revision == 1 || HISTORY.load(SeqCst) == 0 {
        return Ok(());
    }
    assert_eq!(HISTORY.swap(revision, SeqCst), revision - 1);
    let started = Instant::now();
    while HISTORY.load(SeqCst) == revision {
        check()?;
        if started.elapsed() >= Duration::from_secs(8) {
            return Err("Timed out holding a history result".into());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    Ok(())
}

const RAPID_HISTORY: &[Step] = &[
    HistoryStart,
    Find("+ Insert"),
    Pointer(true),
    Pointer(false),
    Pending(2),
    Send(Shortcut::Undo),
    Pending(3),
    Send(Shortcut::Redo),
    Pending(4),
    Send(Shortcut::Undo),
    Pending(5),
    HistoryEnd,
];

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
    Paste(COPY),
    Submit(COPY),
    Saved(COPY),
    Command(Key::O, Modifiers::ALT),
    Paste(COPY),
    Submit(COPY),
    Reopened(COPY),
];

// Only smoke.py requests this extension. The packaged and interactive
// probes retain their original five frames and private fixture paths.
const CONSTRUCT: &[Step] = &[
    RestoreSize,
    Command(Key::N, Modifiers::NONE),
    Starter,
    Find("+ Insert"),
    Pointer(true),
    Pointer(false),
    FocusGap,
    Press(Key::Home),
    Press(Key::ArrowLeft),
    PasteLens,
    Press(Key::Enter),
    Capture("constructed"),
    // The new project still has the starter's title and no file binding.
    Command(Key::I, Modifiers::ALT),
    Study(&[
        "Checked copy of the edited lens",
        "Untitled",
        "39.263 µm",
        "2048 of 2048 hits shown",
    ]),
    Capture("lens-study"),
    Command(Key::E, Modifiers::SHIFT),
    Study(&[
        "Export imaging study",
        "Current   ·   Untitled",
        "New output folder",
    ]),
    PasteExport(LENS),
    Study(&[LENS]),
    Press(Key::Enter),
    Study(&["Study exported", LENS, "Done"]),
    Press(Key::Escape),
    Study(&["Checked copy of the edited lens"]),
    Press(Key::Escape),
    BackAtLens,
    // Exercise the read-only workspace with a real unsaved document.
    // RMS readouts come from tools/achromat_reference.py at 32 × 16.
    Command(Key::I, Modifiers::SHIFT),
    Study(&[
        "Crown singlet · 100 mm",
        "20.856 µm",
        "1536 of 1536 hits shown",
    ]),
    Command(Key::P, Modifiers::SHIFT),
    Study(&["Focus a study copy", "Pin & compare", "Paraxial"]),
    Press(Key::Escape),
    Study(&["Pin reference", "20.856 µm"]),
    Find("Achromat"),
    Pointer(true),
    Pointer(false),
    Study(&["Cemented achromat · 100 mm", "1.026 µm"]),
    // I36. Compare the common RMS gap, then reload the saved example.
    Command(Key::P, Modifiers::SHIFT),
    Study(&[
        "Focus a study copy",
        "94.938860 mm",
        "95.368450 mm",
        "Pin & compare",
    ]),
    Press(Key::Enter),
    Study(&[
        "Minimum RMS copy · All fields RMS   27.6723 → 22.5446 µm",
        "Unpin",
        "1.026 µm",
        "16.172 µm",
    ]),
    // With the original still pinned, only the paraxial choice moves the copy.
    Command(Key::P, Modifiers::SHIFT),
    Study(&["Already at 94.938860 mm", "95.368450 mm", "Compare"]),
    Press(Key::Enter),
    Study(&[
        "Paraxial copy · All fields RMS   27.6723 → 27.2350 µm",
        "Unpin",
        "1.026 µm",
        "1.375 µm",
    ]),
    Command(Key::R, Modifiers::SHIFT),
    Study(&["Pin reference", "1.375 µm"]),
    Find("Achromat"),
    Pointer(true),
    Pointer(false),
    Study(&["Cemented achromat · 100 mm", "1.026 µm"]),
    Command(Key::ArrowRight, Modifiers::NONE),
    Command(Key::ArrowRight, Modifiers::NONE),
    Study(&["58.092 µm", "1536 of 1536 hits shown"]),
    Command(Key::ArrowDown, Modifiers::NONE),
    Study(&["56.981 µm", "F  486.1327 nm", "512 of 512 hits shown"]),
    Capture("study"),
    // Keep the +6° field and pin the crown with all three lines visible.
    Command(Key::ArrowUp, Modifiers::NONE),
    Find("Crown"),
    Pointer(true),
    Pointer(false),
    Study(&["Crown singlet · 100 mm", "61.419 µm"]),
    Command(Key::R, Modifiers::SHIFT),
    Study(&["Unpin"]),
    Find("Achromat"),
    Pointer(true),
    Pointer(false),
    Study(&[
        "Shared scale",
        "±200 µm on both axes",
        "RMS radius",
        "Reference",
        "Crown singlet · 100 mm",
        "61.419 µm",
        "Current",
        "Cemented achromat · 100 mm",
        "58.092 µm",
    ]),
    // Switching both panels to F must preserve the all-lines calibration.
    Command(Key::ArrowDown, Modifiers::NONE),
    Study(&[
        "±200 µm on both axes",
        "Field 4   6°   ·   F",
        "F  486.1327 nm",
        "89.363 µm",
        "56.981 µm",
    ]),
    // Exercise the real modal, keyboard submission and asynchronous writer
    // in the probe's private working directory. Never open a native picker.
    Command(Key::E, Modifiers::SHIFT),
    Study(&[
        "Export imaging study",
        "All fields and wavelengths",
        "Reference   ·   Crown singlet · 100 mm",
        "Current   ·   Cemented achromat · 100 mm",
        "New output folder",
    ]),
    PasteExport(PAIR),
    Study(&[PAIR]),
    Press(Key::Enter),
    Study(&["Study exported", PAIR, "Done"]),
    Press(Key::Escape),
    Study(&["Unpin", "Field 4   6°   ·   F", "89.363 µm", "56.981 µm"]),
    Command(Key::R, Modifiers::SHIFT),
    Study(&[
        "Pin reference",
        "Cemented achromat · 100 mm",
        "Geometric spot",
        "±150 µm on both axes",
        "Field 4   6°   ·   F",
        "F  486.1327 nm",
        "56.981 µm",
    ]),
    // Change both selectors after unpinning. A successful open must
    // restore the saved pair and its selection, not reuse these controls.
    Command(Key::ArrowLeft, Modifiers::NONE),
    Command(Key::ArrowUp, Modifiers::NONE),
    Study(&["Pin reference", "Field 3   3°   ·   All"]),
    Command(Key::O, Modifiers::ALT),
    Paste(RECORD),
    Study(&[RECORD]),
    Submit(RECORD),
    Study(&[
        "Recomputed from embedded prescriptions",
        "Unpin",
        "Reference",
        "Crown singlet · 100 mm",
        "Current",
        "Cemented achromat · 100 mm",
        "±200 µm on both axes",
        "Field 4   6°   ·   F",
        "F  486.1327 nm",
        "89.363 µm",
        "56.981 µm",
    ]),
    Capture("paired-study"),
    Find("Back to editor"),
    Pointer(true),
    Pointer(false),
    BackAtLens,
    // The two glass roles have identical project names. Check the actual
    // glasses, the marked F samples and the exported prescriptions.
    Command(Key::I, Modifiers::SHIFT),
    Study(&["Crown singlet · 100 mm", "20.856 µm", "Pin reference"]),
    Command(Key::G, Modifiers::SHIFT),
    Study(&[
        "Try another glass",
        "S2   N-BK7 → N-F2   ·   front",
        "Pin & compare",
    ]),
    Press(Key::Enter),
    Study(&[
        "Unpin",
        "S2 N-BK7 · Crown singlet · 100 mm",
        "S2 N-F2 · Crown singlet · 100 mm",
        "20.856 µm",
        "714.137 µm",
    ]),
    Command(Key::ArrowDown, Modifiers::NONE),
    Study(&[
        "Field 2   0°   ·   F",
        "F  486.1327 nm",
        "37.431 µm",
        "782.604 µm",
    ]),
    Capture("glass-trial"),
    Command(Key::E, Modifiers::SHIFT),
    Study(&[
        "Export imaging study",
        "Reference   ·   S2 N-BK7 · Crown singlet · 100 mm",
        "Current   ·   S2 N-F2 · Crown singlet · 100 mm",
        "New output folder",
    ]),
    PasteExport(GLASS),
    Study(&[GLASS]),
    Press(Key::Enter),
    Study(&["Study exported", GLASS, "Done"]),
    Press(Key::Escape),
    Study(&["Unpin", "37.431 µm", "782.604 µm"]),
    Press(Key::Escape),
    BackAtLens,
    Command(Key::S, Modifiers::ALT),
    Paste(BUILT),
    Submit(BUILT),
    Saved(BUILT),
    Command(Key::N, Modifiers::NONE),
    Starter,
    Command(Key::O, Modifiers::ALT),
    Paste(BUILT),
    Submit(BUILT),
    Reopened(BUILT),
    DetectorHandle,
    Pointer(true),
    MoveDetector(-2.),
    MoveDetector(-3.),
    PreviewGap,
    Press(Key::Escape),
    Pointer(false),
    OriginalGap { after_undo: false },
    DetectorHandle,
    Pointer(true),
    MoveDetector(-1.),
    MoveDetector(-2.),
    PreviewGap,
    Pointer(false),
    CommittedGap,
    Command(Key::Z, Modifiers::NONE),
    OriginalGap { after_undo: true },
];

const OPEN_LONG: &[Step] = &[
    // Open the 200-surface fixture in the actual workbench. Navigate while
    // wide, then exercise the last row across a switch to compact mode.
    Command(Key::O, Modifiers::ALT),
    Paste(LONG),
    Submit(LONG),
    Reopened(LONG),
    Find("air002"),
    Pointer(true),
    Pointer(false),
    SelectedRow(1),
    Press(Key::End),
    Press(Key::ArrowRight),
    Resize,
    RearGap(1),
];

const EDIT_LONG: &[Step] = &[
    Press(Key::Enter),
    PasteGap("0"),
    Press(Key::Enter),
    InvalidGap,
    Press(Key::Escape),
    RearGap(1),
    PasteGap("48.93712567890123 mm"),
    Press(Key::Enter),
    RearGap(2),
    Send(Shortcut::Undo),
    RearGap(3),
    Send(Shortcut::Redo),
    Capture("row-200"),
    Command(Key::S, Modifiers::ALT),
    Paste(EDITED),
    Submit(EDITED),
    Saved(EDITED),
    Command(Key::S, Modifiers::ALT),
    Paste("Lens"),
    Compose(Composition::First),
    Compose(Composition::Cancel),
    Compose(Composition::Second),
    Compose(Composition::Commit),
    Paste(".json"),
    Submit(COMPOSED),
    Saved(COMPOSED),
    Command(Key::O, Modifiers::ALT),
    Paste(COMPOSED),
    Submit(COMPOSED),
    Reopened(COMPOSED),
    RestoreSize,
    // Start from the same detector cell used for the full-precision edit.
    Find("air002"),
    Pointer(true),
    Pointer(false),
    SelectedRow(1),
    Press(Key::End),
    Press(Key::ArrowRight),
    Send(Shortcut::Location),
    LocationShown(COMPOSED),
    Press(Key::Escape),
    LocationClosed(COMPOSED),
    Command(Key::S, Modifiers::ALT),
    Paste(SECOND),
    Submit(SECOND),
    Saved(SECOND),
    Command(Key::S, Modifiers::ALT),
    Paste(COMPOSED),
    Submit(COMPOSED),
    Collision,
    Send(Shortcut::Location),
    LocationShown(SECOND),
    Press(Key::Escape),
    LocationClosed(SECOND),
    Command(Key::O, Modifiers::ALT),
    Paste(CLIPPED),
    Submit(CLIPPED),
    Reopened(CLIPPED),
    // Inspect the aperture-limited footprint without moving the detector.
    // Keep all twelve readbacks in their original order for U109.
    Command(Key::T, Modifiers::SHIFT),
    Command(Key::A, Modifiers::NONE),
    PasteLimit("48.5"),
    Press(Key::Tab),
    Command(Key::A, Modifiers::NONE),
    PasteLimit("48.8"),
    Find("RMS radius  18.929 µm"),
    Find("RMS radius  6.726 µm"),
    Find("Current   49.152542 mm   ·   19.968 µm   ·   above range"),
    Press(Key::Escape),
    SweepClosed,
    Find("rear"),
    Pointer(true),
    Pointer(false),
    SelectedRow(1),
    Find("736 rejected"),
    Pointer(true),
    Pointer(false),
    Detail("Ray ID    Surface    Status"),
    Press(Key::End),
    BrowsingLast,
    Press(Key::Enter),
    Detail("Ray path"),
    Pointer(true),
    Pointer(false),
    Detail(REJECTED_TITLE),
    Capture("rejected-path"),
];

const CHECKPOINT: &[Step] = &[
    PasteGap("48.93712567890123 mm"),
    Press(Key::Enter),
    RearGap(2),
    PasteGap("0 mm"),
    Press(Key::Enter),
    AwaitInterruption,
];

const RESTORE: &[Step] = &[
    Resize,
    OpenCopy,
    CopyPointer(true),
    CopyPointer(false),
    RecoveredDraft,
    Press(Key::Escape),
    RearGap(1),
    Command(Key::S, Modifiers::ALT),
    Paste(RECOVERED),
    Submit(RECOVERED),
    Saved(RECOVERED),
    Command(Key::O, Modifiers::ALT),
    Paste(RECOVERED),
    Submit(RECOVERED),
    Reopened(RECOVERED),
];

// The temporary library calls this before the application dispatches any
// dialog choice. Only typed Enter may submit the exact relative fixture.
// A native selection can arrive in the very frame that opens the sheet.
thread_local! {
    static TYPED_SUBMIT: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
    static COPY_ACTION: std::cell::Cell<&'static str> = const { std::cell::Cell::new("absent") };
}

// The synthetic reader has a single journal. Observe its button response
// without changing which clicks the picker accepts.
pub(super) fn observe_copy(button: egui::Response) -> bool {
    let clicked = button.clicked();
    COPY_ACTION.set(if clicked {
        "clicked"
    } else if button.enabled() {
        "enabled"
    } else {
        "disabled"
    });
    clicked
}

pub(super) fn guard_shell_choice(choice: &DialogResult) {
    if let DialogResult::Open(path) | DialogResult::SaveAs(path) = choice {
        assert!(
            TYPED_SUBMIT
                .get()
                .is_some_and(|name| path.as_os_str() == name),
            "Unexpected file selection in automatic probe"
        );
    }
}

// egui echoes the same UserData allocation with the asynchronous image.
struct ImageRequest {
    token: egui::UserData,
    frame: u64,
    pass: u64,
    sent: Instant,
    readback: Option<Paint>,
}

// Record the frame that reached Glow, independently of logical layout.
// This callback draws and reads no pixels.
struct Paint {
    frame: u64,
    pass: u64,
    size: Arc<OnceLock<[u32; 2]>>,
}

impl Paint {
    fn observe(ctx: &Context) -> Self {
        let size = Arc::new(OnceLock::new());
        let painted = size.clone();
        let callback = eframe::egui_glow::CallbackFn::new(move |info, _| {
            painted
                .set(info.screen_size_px)
                .expect("duplicate paint callback");
        });
        ctx.debug_painter().add(egui::PaintCallback {
            rect: ctx.content_rect(),
            callback: Arc::new(callback),
        });
        Self {
            frame: ctx.cumulative_frame_nr(),
            pass: ctx.cumulative_pass_nr(),
            size,
        }
    }

    fn verify(&self, ctx: &Context, label: &str) -> [u32; 2] {
        let [w, h] = *self
            .size
            .get()
            .unwrap_or_else(|| panic!("renderer missed {label}"));
        let size = ctx.content_rect().size() * ctx.pixels_per_point();
        println!(
            "U109 {label} frame={} size={w} × {h} pass={}",
            self.frame, self.pass
        );
        assert!(ctx.cumulative_frame_nr() > self.frame);
        assert!((size.x - w as f32).abs() < 2. && (size.y - h as f32).abs() < 2.);
        [w, h]
    }
}

struct Probe {
    bench: Bench,
    steps: Vec<Step>,
    // Intercept manual panel choices before the file worker sees a path.
    picker: Dialogs,
    cancel_sheet: fn(bool, bool) -> bool,
    check_gap: fn(GapCheck, bool) -> i32,
    shortcut: fn(Shortcut),
    shortcut_events: usize,
    compose: fn(Composition),
    check_location: fn(&Path, bool, bool) -> i32,
    ime_events: usize,
    pointer: Option<egui::Pos2>,
    lens: Option<Arc<super::Design>>,
    preview: Option<Arc<super::Design>>,
    wide_size: Option<egui::Vec2>,
    received_focus: bool,
    wait_since: Option<Instant>,
    step: usize,
    handled: bool,
    close_logged: bool,
    constructed_paint: Option<Paint>,
    requested_image: Option<ImageRequest>,
    image: Option<Arc<egui::ColorImage>>,
}

impl eframe::App for Probe {
    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.bench.on_exit(gl);
        println!("U109 shutdown=on-exit");
    }

    fn raw_input_hook(&mut self, _: &Context, raw: &mut egui::RawInput) {
        self.handled = false;
        raw.events.retain(|event| {
            let Event::Screenshot {
                viewport_id,
                user_data,
                image,
            } = event
            else {
                return true;
            };
            let request = self
                .requested_image
                .as_ref()
                .expect("unsolicited screenshot");
            assert_eq!(
                *viewport_id,
                egui::ViewportId::ROOT,
                "wrong screenshot viewport"
            );
            assert_eq!(
                user_data, &request.token,
                "mismatched screenshot at step {}",
                self.step
            );
            assert!(
                self.image.is_none(),
                "duplicate screenshot at step {}",
                self.step
            );
            self.image = Some(image.clone());
            false
        });
        // Model an active editor without asking the OS to focus this window.
        raw.focused = true;
        raw.modifiers = Modifiers::NONE;
        if let Some(Compose(phase)) = self.steps.get(self.step) {
            assert!(self.bench.dialogs.pending());
            let expected = phase.events();
            if self.wait_since.is_none() {
                raw.events.clear();
                self.wait_since = Some(Instant::now());
                if cfg!(target_os = "macos") {
                    (self.compose)(*phase);
                    return;
                }
                // The Linux control starts at the egui boundary.
                raw.events.extend(expected.iter().cloned().map(Event::Ime));
            }
            raw.events.retain(|event| {
                let Event::Ime(ime) = event else {
                    return false;
                };
                assert_eq!(expected.get(self.ime_events), Some(ime), "{phase:?}");
                self.ime_events += 1;
                true
            });
            return;
        }
        if let Some(Send(shortcut)) = self.steps.get(self.step) {
            let location = *shortcut == Shortcut::Location;
            let expected = if location { Key::P } else { Key::Z };
            let shift = *shortcut == Shortcut::Redo;
            if self.wait_since.is_none() {
                raw.events.clear();
                self.wait_since = Some(Instant::now());
                if cfg!(target_os = "macos") {
                    (self.shortcut)(*shortcut);
                    return;
                }
                // Linux supplies events at the egui boundary. Only the
                // AppKit control exercises winit's translation.
                for pressed in [true, false] {
                    raw.events.push(Event::Key {
                        key: expected,
                        physical_key: Some(expected),
                        pressed,
                        repeat: false,
                        modifiers: Modifiers {
                            mac_cmd: true,
                            command: true,
                            shift,
                            alt: location,
                            ..Modifiers::NONE
                        },
                    });
                }
            }
            raw.events.retain(|event| {
                let Event::Key {
                    key,
                    physical_key,
                    pressed,
                    repeat,
                    modifiers,
                } = event
                else {
                    return false;
                };
                assert_eq!((*key, *physical_key), (expected, Some(expected)));
                assert!(modifiers.command && modifiers.mac_cmd && !modifiers.ctrl);
                assert_eq!((modifiers.shift, modifiers.alt), (shift, location));
                assert!(!repeat && self.shortcut_events < 2);
                assert_eq!(*pressed, self.shortcut_events == 0);
                self.shortcut_events += 1;
                true
            });
            return;
        }
        // Accept only the app-local focus response requested in the previous step.
        let gap = super::prescription::detector_gap_id(&self.bench.editor);
        raw.events.retain(|event| match event {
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
            Some(Submit(_)) => {
                assert!(self.bench.dialogs.pending());
                (Key::Enter, Modifiers::NONE)
            }
            Some(Paste(name)) => {
                assert!(self.bench.dialogs.pending());
                raw.events.push(Event::Paste((*name).into()));
                return;
            }
            Some(MoveDetector(dx)) => {
                let pos = self.pointer.as_mut().unwrap();
                pos.x += dx;
                raw.events.push(Event::PointerMoved(*pos));
                return;
            }
            Some(Pointer(pressed) | CopyPointer(pressed)) => {
                let pos = self.pointer.expect("Missing pointer target");
                raw.events.push(Event::PointerMoved(pos));
                raw.events.push(Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: *pressed,
                    modifiers: Modifiers::NONE,
                });
                return;
            }
            Some(FocusGap) => {
                // Begin keyboard navigation from the inserted row, even when
                // only that row is visible. This is an app-local focus event.
                raw.events.push(Event::AccessKitActionRequest(
                    egui::accesskit::ActionRequest {
                        target: egui::accesskit::NodeId(gap.value()),
                        action: egui::accesskit::Action::Focus,
                        data: None,
                    },
                ));
                return;
            }
            Some(PasteExport(folder)) => {
                assert!(
                    self.bench
                        .study
                        .as_ref()
                        .is_some_and(|s| s.open && s.export.is_some())
                );
                assert!(!Path::new(folder).try_exists().unwrap());
                raw.events.push(Event::Paste((*folder).into()));
                return;
            }
            Some(PasteLimit(value)) => {
                assert!(self.bench.sweep.is_some());
                raw.events.push(Event::Paste((*value).into()));
                return;
            }
            Some(PasteGap(value)) => {
                assert_eq!(self.bench.table.selected_surface, Some(199));
                raw.events.push(Event::Paste((*value).into()));
                return;
            }
            Some(PasteLens) => {
                assert_eq!(self.bench.table.selected_surface, Some(0));
                assert_eq!(self.bench.editor.design().prescription().surfaces.len(), 2);
                raw.events.push(Event::Paste(TSV.into()));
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
        TYPED_SUBMIT.set(match self.steps.get(self.step) {
            Some(Submit(name)) => Some(*name),
            _ => None,
        });
        COPY_ACTION.set("absent");
        self.bench.update(ctx, frame);
        TYPED_SUBMIT.set(None);
        // Keep clipboard and external commands local even on unexpected input.
        ctx.output_mut(|out| {
            if matches!(
                self.steps.get(self.step),
                Some(Send(Shortcut::Location) | LocationShown(_) | LocationClosed(_))
            ) {
                assert!(
                    !out.commands
                        .iter()
                        .any(|c| matches!(c, egui::OutputCommand::CopyText(_)))
                );
            }
            out.commands.clear();
        });
        // eframe 0.33.3 processes viewport commands after swap. The next
        // paint precedes the pending GL read, and the image arrives as
        // input on a later frame. Install a callback in each layout pass
        // of that next frame. Only the final pass reaches the renderer.
        if self.image.is_none()
            && let Some(request) = &mut self.requested_image
            && ctx.cumulative_frame_nr() > request.frame
            && request
                .readback
                .as_ref()
                .is_none_or(|paint| paint.size.get().is_none())
        {
            request.readback = Some(Paint::observe(ctx));
        }
        if std::mem::replace(&mut self.handled, true) {
            return; // another layout pass in this native frame
        }
        assert!(self.bench.failed.is_none(), "{:?}", self.bench.failed);
        let Some(step) = self.steps.get(self.step) else {
            if self.bench.recovery.is_some() {
                assert!(!self.bench.dirty() && !self.bench.blocked());
                self.bench.execute(ctx, super::Action::Quit);
            } else {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            if !std::mem::replace(&mut self.close_logged, true) {
                println!("U109 shutdown=close-requested");
            }
            return;
        };
        match step {
            Capture(name) => {
                if !self.bench.current() {
                    return; // rely on SpotWorker's repaint when its result is ready
                }
                if self.requested_image.is_none() {
                    // A discarded layout has no final paint. Request the next
                    // complete one before sending a screenshot command.
                    if ctx.will_discard() {
                        println!(
                            "U109 defer {name} discarded pass {}",
                            ctx.cumulative_pass_nr()
                        );
                        ctx.request_repaint();
                        return;
                    }
                    if matches!(
                        *name,
                        "study" | "paired-study" | "lens-study" | "glass-trial"
                    ) {
                        assert!(self.bench.study.as_ref().is_some_and(|s| s.open));
                    } else if *name == "row-200" {
                        check_rear_gap(ctx, &self.bench, 4, false);
                    } else if *name == "rejected-path" {
                        check_rejected(&self.bench);
                    } else {
                        check_result(&self.bench, name);
                        if *name == "constructed" {
                            let design = &self.bench.display.as_ref().unwrap().design;
                            let Some(paint) = &self.constructed_paint else {
                                self.lens = Some(design.clone());
                                self.constructed_paint = Some(Paint::observe(ctx));
                                ctx.request_repaint();
                                return;
                            };
                            paint.verify(ctx, "painted constructed");
                            assert!(Arc::ptr_eq(design, self.lens.as_ref().unwrap()));
                        }
                    }
                    println!("U109 requesting {name} at step {}", self.step);
                    let token = egui::UserData::new(self.step);
                    ctx.send_viewport_cmd(ViewportCommand::Screenshot(token.clone()));
                    self.requested_image = Some(ImageRequest {
                        token,
                        frame: ctx.cumulative_frame_nr(),
                        pass: ctx.cumulative_pass_nr(),
                        sent: Instant::now(),
                        readback: None,
                    });
                    ctx.request_repaint();
                    return;
                }
                let Some(image) = self.image.take() else {
                    let elapsed = self.requested_image.as_ref().unwrap().sent.elapsed();
                    assert!(
                        elapsed < Duration::from_secs(5),
                        "missing image for {name} after {elapsed:?}"
                    );
                    ctx.request_repaint();
                    return;
                };
                let request = self.requested_image.take().unwrap();
                println!(
                    "U109 {name} step={} frame={}->{} pass={}->{} elapsed={:?}",
                    self.step,
                    request.frame,
                    ctx.cumulative_frame_nr(),
                    request.pass,
                    ctx.cumulative_pass_nr(),
                    request.sent.elapsed()
                );
                assert!(
                    ctx.cumulative_frame_nr() > request.frame,
                    "early image for {name}"
                );
                let paint = request.readback.expect("no layout before image readback");
                let [w, h] = paint.verify(ctx, &format!("readback {name}"));
                assert!(paint.frame > request.frame && paint.pass > request.pass);
                assert_eq!(image.size, [w as usize, h as usize]);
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
            Starter => {
                if !self.bench.current() {
                    return;
                }
                let bench = &self.bench;
                assert!(!bench.dirty() && bench.files.path().is_none());
                assert!(!bench.editor.can_undo() && !bench.editor.can_redo());
                assert_eq!(bench.table.selected_surface, Some(0));
                let design = bench.editor.design();
                let blank = super::Design::load(super::STARTER, 1).unwrap();
                assert_eq!(design.to_json(), blank.to_json());
                let display = bench.display.as_ref().unwrap();
                assert_eq!(display.design.to_json(), blank.to_json());
                let spot = &display.frame.report.spot;
                assert_eq!(spot.transmitted, 2048);
                assert!(spot.best.is_none());
                let rms_um = spot.current.unwrap().rms_radius_m * 1e6;
                assert!((rms_um - 5000. / 2_f64.sqrt()).abs() < 1e-6);
                println!("New project · afocal · 2048 rays · rms_um={rms_um:.9}");
            }
            FocusGap => {
                let gap = super::prescription::detector_gap_id(&self.bench.editor);
                assert!(ctx.memory(|m| m.has_focus(gap)));
            }
            Find(label) => {
                self.pointer =
                    Some(visible_text(ctx, label).unwrap_or_else(|| panic!("Missing {label}")));
            }
            Study(labels) => {
                assert!(self.bench.study.as_ref().is_some_and(|s| s.open));
                // Wait for worker results and the modal's first visible frame.
                if let Some(label) = labels.iter().find(|s| visible_text(ctx, s).is_none()) {
                    let elapsed = self.wait_since.get_or_insert_with(Instant::now).elapsed();
                    assert!(
                        elapsed < Duration::from_secs(5),
                        "Missing study text {label}"
                    );
                    ctx.request_repaint_after(Duration::from_millis(40));
                    return;
                }
                self.wait_since = None;
                println!("Imaging study · {}", labels.join(" · "));
            }
            BackAtLens => {
                let before = self.lens.as_ref().unwrap();
                let bench = &self.bench;
                assert!(!bench.blocked() && bench.current() && bench.files.path().is_none());
                assert!(!bench.editor.has_draft() && !bench.table.editing());
                assert!(visible_text(ctx, "+ Insert").is_some());
                let cell = bench.table.selected_cell_id().expect("No selected cell");
                assert!(ctx.memory(|m| m.has_focus(cell)));
                assert_eq!(bench.editor.design().revision(), before.revision());
                assert_eq!(bench.editor.design().to_json(), before.to_json());
                check_result(bench, "constructed");
                println!("Imaging study returned to unsaved lens");
            }
            SelectedRow(index) => {
                assert_eq!(self.bench.table.selected_surface, Some(*index));
                assert!(!self.bench.table.editing() && !self.bench.dirty());
            }
            DetectorHandle => {
                assert!(self.bench.current() && !self.bench.dirty());
                // Find the painted grip, including a grip still hovered
                // after Escape. Do not assume a fixed viewport height.
                self.pointer = Some(ctx.graphics(|g| {
                    let layer = g.get(egui::LayerId::background()).unwrap();
                    let mut grips = layer.all_entries().filter_map(|item| match &item.shape {
                        egui::Shape::Circle(c)
                            if matches!(c.radius, 5. | 7.) && item.clip_rect.contains(c.center) =>
                        {
                            Some(c.center)
                        }
                        _ => None,
                    });
                    let grip = grips.next().expect("Missing detector handle");
                    assert!(grips.next().is_none(), "Ambiguous detector handle");
                    grip
                }));
            }
            MoveDetector(_) => {
                let b = &self.bench;
                assert!(b.plots.dragging_detector());
                let gap = b.preview.unwrap();
                assert!(gap < b.editor.design().gap_m() * 1e3);
                assert!(visible_text(ctx, &format!("{gap:.6} mm")).is_some());
            }
            PreviewGap | CommittedGap | OriginalGap { .. } => {
                let b = &self.bench;
                let pending = matches!(step, PreviewGap);
                let status = if pending { "Preview" } else { "CPU  ·  f64" };
                if !b.current() || visible_text(ctx, status).is_none() {
                    let elapsed = self.wait_since.get_or_insert_with(Instant::now).elapsed();
                    assert!(
                        elapsed < Duration::from_secs(5),
                        "Step {} timed out waiting for {status} revision {}",
                        self.step,
                        b.requested
                    );
                    ctx.request_repaint_after(Duration::from_millis(40));
                    return;
                }
                self.wait_since = None;
                let rms = check_detector_frame(ctx, b, pending);
                let shown = b.display.as_ref().unwrap();
                let editor = &b.editor;
                let design = editor.design();
                let phase = if pending {
                    assert_eq!(design.to_json(), &b.saved);
                    assert_ne!(shown.design.to_json(), &b.saved);
                    assert!(shown.frame.reprojected);
                    assert!((b.preview.unwrap() - shown.design.gap_m() * 1e3).abs() < 1e-12);
                    self.preview = Some(shown.design.clone());
                    "preview"
                } else {
                    assert_eq!(design.to_json(), shown.design.to_json());
                    if let OriginalGap { after_undo } = step {
                        self.preview = None;
                        assert_eq!(design.to_json(), &b.saved);
                        assert!(!b.dirty() && !editor.can_undo());
                        assert_eq!(editor.can_redo(), *after_undo);
                        if *after_undo { "undo" } else { "escape" }
                    } else {
                        let prior = self.preview.take().expect("No preview to commit");
                        assert_eq!(design.to_json(), prior.to_json());
                        assert!(b.dirty() && editor.can_undo() && !editor.can_redo());
                        "commit"
                    }
                };
                println!("U106 {phase} {:.15} {rms:.12}", shown.design.gap_m() * 1e3);
            }
            Detail(label) => {
                let button = detail_text(ctx, label);
                if button.is_none() || self.pointer != button {
                    let elapsed = self.wait_since.get_or_insert_with(Instant::now).elapsed();
                    assert!(elapsed < Duration::from_secs(5), "Missing detail {label}");
                    self.pointer = button;
                    ctx.request_repaint_after(Duration::from_millis(40));
                    return;
                }
                self.wait_since = None;
            }
            BrowsingLast => {
                let label = format!("{:<8} S{:<8} clipped", 2047, 1);
                if detail_text(ctx, &label).is_none() {
                    let elapsed = self.wait_since.get_or_insert_with(Instant::now).elapsed();
                    assert!(elapsed < Duration::from_secs(5), "Missing last failure");
                    ctx.request_repaint_after(Duration::from_millis(40));
                    return;
                }
                self.wait_since = None;
                assert!(self.bench.plots.selected_ray.is_none());
                assert_eq!(self.bench.table.selected_surface, Some(1));
            }
            RearGap(revision) => {
                if !self.bench.current() {
                    return;
                }
                check_rear_gap(ctx, &self.bench, *revision, false);
            }
            Compose(phase) => {
                assert!(self.bench.dialogs.pending() && !self.bench.files.busy());
                if self.ime_events != phase.events().len() {
                    assert!(
                        self.wait_since.unwrap().elapsed() < Duration::from_secs(5),
                        "Timed out waiting for {phase:?} after {} events",
                        self.ime_events
                    );
                    ctx.request_repaint_after(Duration::from_millis(40));
                    return;
                }
                let path = if matches!(phase, Composition::Commit) {
                    "Lens光学"
                } else {
                    "Lens"
                };
                assert!(visible_text(ctx, path).is_some(), "Expected path {path}");
                for label in ["ni hao", "guang xue"] {
                    assert_eq!(
                        visible_text(ctx, &format!("Composing  {label}")).is_some(),
                        phase.label() == label,
                        "{phase:?}: unexpected composition display for {label}"
                    );
                }
                println!("Path {INPUT} {} verified", phase.label());
                self.ime_events = 0;
                self.wait_since = None;
            }
            Send(shortcut) => {
                if self.shortcut_events != 2 {
                    assert!(
                        self.wait_since.unwrap().elapsed() < Duration::from_secs(5),
                        "Timed out waiting for {shortcut:?} after {} events",
                        self.shortcut_events
                    );
                    ctx.request_repaint_after(Duration::from_millis(40));
                    return;
                }
                let redo = *shortcut == Shortcut::Redo;
                let command = if redo { "Shift-Command-Z" } else { "Command-Z" };
                if *shortcut == Shortcut::Location {
                    assert!(
                        self.bench.dialogs.pending(),
                        "Location shortcut did not open the dialog"
                    );
                } else if let Some(Pending(revision)) = self.steps.get(self.step + 1) {
                    assert_eq!(self.bench.editor.design().revision(), *revision);
                    println!("U112 {INPUT} {command} down and up");
                } else {
                    assert_eq!(
                        self.bench.editor.design().revision(),
                        if redo { 4 } else { 3 }
                    );
                    println!("Row 200 {INPUT} {command} down and up verified");
                }
                self.shortcut_events = 0;
                self.wait_since = None;
            }
            Collision => {
                if self.bench.files.busy() {
                    return;
                }
                assert!(self.bench.error && !self.bench.dialogs.pending());
                assert_eq!(self.bench.file_announcement, Some("Save As failed"));
                assert!(
                    self.bench
                        .files
                        .report()
                        .unwrap()
                        .ends_with("Save As · exists")
                );
                println!("U122 {INPUT} collision rejected");
            }
            LocationShown(name) | LocationClosed(name) => {
                let shown = matches!(step, LocationShown(_));
                let b = &self.bench;
                let path = fs::canonicalize(name).unwrap();
                let copy = *name == SECOND;
                assert!(b.files.path() == Some(path.as_path()));
                assert!(b.current() && !b.dirty() && !b.files.busy());
                assert_eq!(b.dialogs.pending(), shown);
                assert_eq!(b.error, copy);
                assert_eq!(b.files.report().is_some(), copy);
                assert_eq!(b.table.selected_surface, Some(199));
                assert!(!b.editor.can_undo() && !b.editor.can_redo());
                let frame = &b.display.as_ref().unwrap().frame;
                assert_eq!(frame.report.spot.transmitted, 128);
                assert!(
                    (frame.report.spot.current.unwrap().rms_radius_m * 1e6 - 3.768847229154).abs()
                        < 1e-11
                );

                // The native tree follows the most recently published pass.
                // Allow it to catch up on both opening and dismissal.
                let expired = self.wait_since.get_or_insert_with(Instant::now).elapsed()
                    > Duration::from_secs(5);
                let gap = super::prescription::detector_gap_id(&b.editor);
                let ready = if shown {
                    visible_text(ctx, "Current project path").is_some()
                        && visible_text(ctx, path.to_str().unwrap()).is_some()
                        && visible_text(ctx, "Close").is_some()
                } else {
                    ctx.memory(|m| m.has_focus(gap))
                        && visible_text(ctx, "200").is_some()
                        && visible_text(ctx, "Current project path").is_none()
                };
                let status = if !ready {
                    0
                } else if cfg!(target_os = "macos") {
                    (self.check_location)(&path, shown, expired)
                } else {
                    3
                };
                if status == 0 {
                    assert!(
                        !expired,
                        "Timed out verifying project path, shown={shown}, local={ready}"
                    );
                    ctx.request_repaint_after(Duration::from_millis(40));
                    return;
                }
                let focus = match status {
                    1 => "focused",
                    2 => "not-key",
                    3 if !cfg!(target_os = "macos") => "local",
                    _ => panic!("AppKit project path check failed ({status})"),
                };
                let file = if copy { "copy" } else { "source" };
                let state = if shown { "shown" } else { "resumed" };
                println!("U122 {INPUT} {file} {state} {focus}");
                self.wait_since = None;
            }
            HistoryStart => {
                let b = &mut self.bench;
                if !b.current() {
                    return;
                }
                check_result(b, "initial");
                assert_eq!(b.table.selected_surface, Some(0));
                let shown = b.display.as_ref().unwrap();
                self.lens = Some(shown.design.clone());
                // Seed a known path before the edit. Verify its actual label
                // while the grid and plot refer to different prescriptions.
                b.plots.selected_ray = Some(shown.views.rays[0].id);
                assert_eq!(HISTORY.swap(1, SeqCst), 0);
            }
            Pending(rev) => {
                let b = &self.bench;
                assert!(b.worker.is_busy() && !b.current());
                assert_eq!(b.requested, *rev);
                if HISTORY.load(SeqCst) != *rev || ctx.will_discard() {
                    ctx.request_repaint_after(Duration::from_millis(10));
                    return;
                }
                check_pending(ctx, b, *rev, self.lens.as_ref().unwrap());
                if *rev == 5 {
                    HISTORY.store(6, SeqCst);
                }
            }
            HistoryEnd => {
                let b = &self.bench;
                if !b.current() || ctx.will_discard() {
                    ctx.request_repaint_after(Duration::from_millis(10));
                    return;
                }
                assert_eq!(b.requested, 5);
                assert_eq!(b.table.selected_surface, Some(1));
                let shown = b.display.as_ref().unwrap();
                assert_eq!(shown.design.to_json(), b.editor.design().to_json());
                assert_eq!(
                    b.editor.design().to_json(),
                    self.lens.as_ref().unwrap().to_json()
                );
                assert!(!b.dirty() && !b.editor.can_undo() && b.editor.can_redo());
                assert!(b.plots.selected_ray.is_none());
                assert!(visible_text(ctx, "Revision 5").is_some());
                assert!(visible_text(ctx, "Tracing  ·  previous plots").is_none());
                let rms = check_detector_frame(ctx, b, false);
                assert!((rms - 39.262813488).abs() < 1e-6);
                println!("U112 settled lens=5 plot=5 rays=2048 rms_um={rms:.3}");
            }
            InvalidGap => check_rear_gap(ctx, &self.bench, 1, true),
            OpenCopy => {
                // Wait for the asynchronous scan and a stable painted modal.
                let button = visible_text(ctx, "Open a copy");
                if button.is_none() || self.pointer != button {
                    self.pointer = button;
                    ctx.request_repaint_after(Duration::from_millis(40));
                    return;
                }
                assert!(visible_text(ctx, "Recover a session").is_some());
                RestoreCheck::read(ctx, &self.bench).report(ctx, self, "target");
            }
            CopyPointer(pressed) => {
                let phase = if *pressed { "press" } else { "release" };
                RestoreCheck::read(ctx, &self.bench).report(ctx, self, phase);
            }
            AwaitInterruption | RecoveredDraft => {
                let bench = &self.bench;
                let restoring = matches!(step, RecoveredDraft);
                if !restoring && self.wait_since.is_some() {
                    return;
                }
                if restoring {
                    // The restoration reply can arrive after the disabled
                    // document was painted. Wait for the restored grid and
                    // its matching metrics to reach the same visible frame.
                    let check = RestoreCheck::read(ctx, bench);
                    if !(check.recovered && check.current && check.rms && check.rear) {
                        let first = self.wait_since.is_none();
                        let elapsed = self.wait_since.get_or_insert_with(Instant::now).elapsed();
                        let in_time = elapsed < Duration::from_secs(5);
                        if !in_time {
                            check.report(ctx, self, "timeout");
                        } else if first {
                            check.report(ctx, self, "waiting");
                        }
                        assert!(in_time, "Missing recovered lens");
                        ctx.request_repaint_after(Duration::from_millis(40));
                        return;
                    }
                    check.report(ctx, self, "ready");
                    self.wait_since = None;
                }
                assert_eq!(bench.files.path().is_none(), restoring);
                check_rear_gap(ctx, bench, if restoring { 1 } else { 2 }, true);
                let draft = bench.editor.draft().unwrap();
                assert_eq!((draft.row, draft.column), (199, super::Column::Gap));
                assert_eq!(draft.text, "0 mm");
                if !restoring {
                    // Stay in the event loop until Python sees the published record.
                    println!("U103 draft rejected");
                    self.wait_since = Some(Instant::now());
                    return;
                }
                println!("U103 draft recovered");
            }
            PasteLimit(_) => assert!(self.bench.sweep.is_some()),
            SweepClosed => {
                let b = &self.bench;
                assert!(!b.blocked() && !b.dirty() && b.current());
                assert!(!b.editor.can_undo() && !b.editor.can_redo());
                assert_eq!(b.editor.design().revision(), 1);
                assert_eq!(b.files.path().unwrap(), fs::canonicalize(CLIPPED).unwrap());
                assert_eq!(
                    b.display.as_ref().unwrap().frame.report.spot.transmitted,
                    1312
                );
                println!("U144 verified 48.5 and 48.8 mm on the unchanged clipped lens");
            }
            PasteGap(value) => {
                let draft = self.bench.editor.draft().expect("Missing detector draft");
                assert_eq!((draft.row, draft.column), (199, super::Column::Gap));
                assert_eq!(draft.text, *value);
            }
            PasteLens => {
                let draft = self.bench.editor.draft().expect("No paste preview");
                assert_eq!(draft.row, 0);
                assert_eq!(draft.column, super::Column::Radius);
                assert_eq!(draft.text, TSV);
            }
            Resize | RestoreSize => {
                // The hosted Mac provides 642 points below its menu and title bars.
                // Restore the original available size, which can be smaller than requested.
                let size = if matches!(step, Resize) {
                    self.wide_size.get_or_insert(ctx.content_rect().size());
                    egui::vec2(770., 600.)
                } else {
                    self.wide_size.unwrap()
                };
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
            Saved(name) | Reopened(name) => {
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
                assert_eq!(path, fs::canonicalize(name).unwrap());
                let text = fs::read_to_string(path).unwrap();
                let expected = self.bench.editor.design().to_json();
                if matches!(*name, LONG | CLIPPED) {
                    // The generator uses its own whitespace and number formatting.
                    assert_eq!(super::Design::load(&text, 1).unwrap().to_json(), expected);
                } else {
                    assert_eq!(text, expected);
                }
                // Save preserves history. Opening the same saved project clears it.
                let saved = matches!(step, Saved(_));
                assert_eq!(self.bench.editor.can_redo(), saved && *name == COPY);
                if *name == EDITED {
                    assert!(saved && self.bench.editor.can_undo());
                    assert_eq!(self.bench.editor.design().revision(), 4);
                }
                if *name == COMPOSED {
                    assert_eq!(self.bench.editor.can_undo(), saved);
                    assert_eq!(
                        self.bench.editor.design().revision(),
                        if saved { 4 } else { 1 }
                    );
                    assert_eq!(text, fs::read_to_string(EDITED).unwrap());
                    if !saved {
                        println!("Path {INPUT} reopen verified");
                    }
                }
                if *name == BUILT {
                    assert_eq!(self.bench.editor.can_undo(), saved);
                    if !saved {
                        assert_eq!(self.bench.editor.design().revision(), 1);
                        check_result(&self.bench, "restored");
                    }
                }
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
            Command(..) | Press(..) | Paste(_) | PasteExport(_) | Submit(_) | Pointer(_) => {}
        }
        self.step += 1;
        if self.step == self.steps.len() {
            println!("Workbench probe complete");
        }
        ctx.request_repaint();
    }
}

// U103. Sample the same pass we test. A painted label can outlive the
// picker's state change, so report the current button and click separately.
struct RestoreCheck {
    recovered: bool,
    current: bool,
    rms: bool,
    rear: bool,
}

impl RestoreCheck {
    fn read(ctx: &Context, bench: &Bench) -> Self {
        Self {
            recovered: bench.untitled == super::Untitled::Recovered,
            current: bench.current(),
            rms: visible_text(ctx, "RMS 3.769 µm").is_some(),
            rear: visible_text(ctx, "rear").is_some(),
        }
    }

    fn report(&self, ctx: &Context, probe: &Probe, phase: &str) {
        fn point(pos: Option<egui::Pos2>) -> String {
            pos.map_or_else(|| "none".into(), |p| format!("{:.2},{:.2}", p.x, p.y))
        }
        let picker = probe.bench.recovery.as_ref().unwrap();
        println!(
            "U103 restore phase={phase} frame={} pass={} target={} button={} action={} \
             modal={} visible={} loading={} error={} discard={} \
             recovered={} current={} rms={} rear={}",
            ctx.cumulative_frame_nr(),
            ctx.cumulative_pass_nr(),
            point(probe.pointer),
            point(visible_text(ctx, "Open a copy")),
            COPY_ACTION.get(),
            ctx.memory(|m| m.top_modal_layer().is_some()),
            picker.visible,
            picker.loading,
            picker.error.is_some(),
            ctx.will_discard(),
            self.recovered,
            self.current,
            self.rms,
            self.rear,
        );
    }
}

fn check_pending(ctx: &Context, b: &Bench, revision: u64, initial: &Arc<super::Design>) {
    let lens = b.editor.design();
    let shown = b.display.as_ref().unwrap();
    assert_eq!(lens.revision(), revision);
    assert!(Arc::ptr_eq(&shown.design, initial));
    assert_eq!(shown.frame.report.revision, 1);
    assert_eq!(shown.views.revision, 1);
    let (row, id, count) = match revision {
        2 => (2, "s3", 3),
        3 | 5 => (2, "rear", 2),
        4 => (3, "rear", 3),
        _ => unreachable!(),
    };
    assert_eq!(lens.prescription().surfaces.len(), count);
    assert_eq!(lens.prescription().surfaces[row - 1].id, id);
    assert_eq!(b.table.selected_surface, Some(row - 1));
    let ray = shown.views.rays[0].id;
    assert_eq!(b.plots.selected_ray, Some(ray));
    for label in [
        id,
        "Tracing  ·  previous plots",
        &format!("Lens revision {revision}  ·  Plot revision 1"),
        "2048 / 2048 rays",
        "RMS 39.263 µm",
        &format!("Ray {ray}"),
    ] {
        assert!(
            visible_text(ctx, label).is_some(),
            "missing {label} at revision {revision}"
        );
    }
    println!("U112 lens={revision} row={row} id={id} plot=1");
}

// Find the painted label without assuming a font, scale or screen origin.
fn visible_text(ctx: &Context, label: &str) -> Option<egui::Pos2> {
    let layer = ctx
        .memory(|m| m.top_modal_layer())
        .unwrap_or_else(egui::LayerId::background);
    painted_rect(ctx, layer, label).map(|rect| rect.center())
}

fn detail_text(ctx: &Context, label: &str) -> Option<egui::Pos2> {
    detail_rect(ctx, label).map(|rect| rect.center())
}

fn detail_rect(ctx: &Context, label: &str) -> Option<egui::Rect> {
    let layer = egui::LayerId::new(egui::Order::Middle, egui::Id::new("Trace details"));
    painted_rect(ctx, layer, label)
}

fn painted_rect(ctx: &Context, layer: egui::LayerId, label: &str) -> Option<egui::Rect> {
    ctx.graphics(|g| {
        g.get(layer)?
            .all_entries()
            .find_map(|item| match &item.shape {
                egui::Shape::Text(t) if t.galley.text() == label => {
                    // Right-aligned readouts anchor t.pos at the right edge.
                    let rect = t.visual_bounding_rect();
                    item.clip_rect.contains(rect.center()).then_some(rect)
                }
                _ => None,
            })
    })
}

// All 2,048 detector samples in this fixture have equal area and weight.
fn check_detector_frame(ctx: &Context, b: &Bench, pending: bool) -> f64 {
    let shown = b.display.as_ref().unwrap();
    assert_eq!(b.plots.dragging_detector(), pending);
    assert_eq!(b.preview.is_some(), pending);
    assert_eq!(b.editor.has_draft(), pending);
    assert_eq!(shown.views.revision, b.requested);
    assert_eq!(shown.frame.report.revision, b.requested);
    assert_eq!(shown.frame.report.spot.transmitted, 2048);
    let spots = &shown.views.spots;
    assert_eq!(spots.len(), 2048);
    let mean =
        |f: fn(&super::optics::Spot) -> f64| spots.iter().map(f).sum::<f64>() / spots.len() as f64;
    let x = mean(|s| s.xy_um[0]);
    let y = mean(|s| s.xy_um[1]);
    let sum = spots
        .iter()
        .map(|s| (s.xy_um[0] - x).powi(2) + (s.xy_um[1] - y).powi(2))
        .sum::<f64>();
    let rms = (sum / spots.len() as f64).sqrt();
    let spot = shown.frame.report.spot.current.unwrap();
    assert!((rms - spot.rms_radius_m * 1e6).abs() < 1e-9);
    assert!(visible_text(ctx, &format!("RMS {rms:.3} µm")).is_some());
    assert_eq!(spot.gap_m, shown.design.gap_m());
    rms
}

const REJECTED_TITLE: &str = "Ray 2047   ·   failed at S1   ·   Projected layout coordinates";

fn check_rejected(bench: &Bench) {
    let display = bench.display.as_ref().unwrap();
    assert!(bench.current() && !bench.dirty() && bench.editor.design().revision() == 1);
    assert_eq!(display.views.spots.len(), 1312);
    assert_eq!(display.views.failed.len(), 736);
    assert_eq!(display.views.failed[0].id, 1312);
    assert_eq!(bench.plots.selected_ray, Some(2047));
    assert_eq!(bench.plots.selected_surface, Some(0));
    assert_eq!(bench.table.selected_surface, Some(0));
}

// The details window can hide the entire spot at 1024 × 642. Look for
// light glyphs in each half of each expected dark-theme text row.
fn check_path_image(ctx: &Context, image: &egui::ColorImage) {
    let scale = ctx.pixels_per_point();
    // Ring 127 and azimuth 15, independently of the tracer (millimetres).
    let r = 5. * (127.5_f64 / 128.).sqrt();
    let y = r * (std::f64::consts::TAU * 15. / 16.).sin();
    let z = 50. - (50. * 50. - r * r).sqrt();
    let rows = [("Launch", -1.), ("S1", z)]
        .map(|(name, axial)| format!("{name:<10} {axial:>13.6}  {y:>13.6}"));
    for label in [REJECTED_TITLE, &rows[0], &rows[1]] {
        let rect = detail_rect(ctx, label).expect("missing path text");
        assert!(ctx.content_rect().contains_rect(rect), "clipped {label}");
        let mut ink = [0; 2];
        for y in (rect.top() * scale).ceil() as usize..(rect.bottom() * scale) as usize {
            for x in (rect.left() * scale).ceil() as usize..(rect.right() * scale) as usize {
                let pixel = image[(x, y)];
                if pixel.r() > 140 && pixel.g() > 140 && pixel.b() > 140 {
                    ink[usize::from(x as f32 >= rect.center().x * scale)] += 1;
                }
            }
        }
        assert!(
            ink.iter().all(|&n| n > 10),
            "missing glyphs {ink:?} for {label}"
        );
        println!("U105 path pixels {ink:?} {label}");
    }
    println!("U105 ray 2047 selected S1 at z={z:.6} mm y={y:.6} mm");
}

// docs/long-prescription.md derives both radii independently of this worker.
fn check_rear_gap(ctx: &Context, bench: &Bench, revision: u64, invalid: bool) {
    let recovered = bench.untitled == super::Untitled::Recovered;
    let edited = recovered || matches!(revision, 2 | 4);
    let (gap, rms) = if edited {
        ("48.93712567890123", 3.768847229154)
    } else {
        ("49.152542372881356", 2.463196593809)
    };
    let design = bench.editor.design();
    let display = bench.display.as_ref().unwrap();
    let report = &display.frame.report;
    assert!(bench.current() && !bench.show_plots);
    assert_eq!(bench.dark, !recovered);
    assert_eq!(design.prescription().surfaces.len(), 200);
    assert_eq!(design.stop(), 198);
    assert_eq!(design.revision(), revision);
    assert_eq!(report.revision, revision);
    assert_eq!(display.design.to_json(), design.to_json());
    assert_eq!(bench.editor.text(199, super::Column::Gap).unwrap(), gap);
    assert_eq!(display.frame.exits.results.len(), 128);
    assert_eq!(report.spot.transmitted, 128);
    let spot = report.spot.current.unwrap();
    assert_eq!(spot.gap_m, design.gap_m());
    let actual = spot.rms_radius_m * 1e6;
    assert!((actual - rms).abs() < 1e-11);
    assert!(visible_text(ctx, &format!("RMS {rms:.3} µm")).is_some());
    assert_eq!(bench.dirty(), edited || invalid);
    assert_eq!(bench.editor.can_undo(), edited && !recovered && !invalid);
    assert_eq!(bench.editor.can_redo(), revision == 3);
    assert_eq!(bench.table.editing(), invalid);
    assert_eq!(bench.table.selected_surface, Some(199));
    assert!(visible_text(ctx, "200").is_some() && visible_text(ctx, "rear").is_some());
    let id = super::prescription::detector_gap_id(&bench.editor);
    let cell = ctx.read_response(id).unwrap();
    assert!(cell.interact_rect.contains_rect(cell.rect.shrink(1.)));
    if invalid {
        let draft = bench.editor.draft().unwrap();
        let message = "row 200, Gap — expected a positive length";
        assert_eq!(draft.diagnostics[0].to_string(), message);
        assert!(visible_text(ctx, message).is_some());
    } else {
        assert!(ctx.memory(|m| m.has_focus(id)));
        assert!(visible_text(ctx, "128 / 128 rays").is_some());
        assert!(visible_text(ctx, &format!("{gap} mm")).is_some());
    }
    println!("Row 200 revision={revision} invalid={invalid} gap_mm={gap} rms_um={actual:.12}");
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
    assert_eq!(display.design.to_json(), design.to_json());
    let constructed = matches!(name, "constructed" | "restored");
    assert_eq!(frame.reprojected, !constructed && name != "initial");
    assert_eq!(bench.dark, constructed || matches!(name, "dark" | "narrow"));

    // Independent discrete singlet reference in docs/validation.md.
    let focused = name == "best-rms";
    let gap_mm = if focused { 48.625407767 } else { 2_900. / 59. };
    let radius_um = if focused { 13.108175889 } else { 39.262813488 };
    let changed = focused || name == "constructed";
    assert_eq!(bench.dirty(), changed);
    assert_eq!(bench.editor.can_undo(), changed);
    assert_eq!(
        bench.editor.can_redo(),
        matches!(name, "undo" | "dark" | "narrow")
    );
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
    let compact = matches!(name, "narrow" | "row-200");
    assert_eq!(size.x < 955., compact);
    let count = |pixels: &[egui::Color32], [r, g, b]: [u8; 3]| {
        pixels
            .iter()
            .filter(|p| p.r().abs_diff(r) <= 3 && p.g().abs_diff(g) <= 3 && p.b().abs_diff(b) <= 3)
            .count()
    };
    let header = &image.pixels[..w * h / 16];
    let lower = &image.pixels[w * h / 2..];
    let navy = count(header, [20, 41, 63]);
    let threshold = w * 5;
    println!(
        "U109 {name} masthead={navy}/{} required>{threshold}",
        header.len()
    );
    assert!(
        navy > threshold,
        "missing masthead in {name} {w} × {h}: found {navy}, required >{threshold}, uniform buffer={}, first RGBA={:?}",
        image.pixels.iter().all(|p| *p == image.pixels[0]),
        image.pixels[0].to_array()
    );
    assert_eq!(
        count(lower, [23, 41, 58]) > w * 5,
        matches!(
            name,
            "dark"
                | "narrow"
                | "row-200"
                | "constructed"
                | "study"
                | "paired-study"
                | "lens-study"
                | "glass-trial"
                | "rejected-path"
        ),
        "incorrect panel theme in {name}"
    );
    if name == "rejected-path" {
        check_path_image(ctx, image);
    } else if !compact {
        assert!(count(lower, [13, 34, 52]) > 1000, "missing spot plot");
        if name == "lens-study" {
            assert!(
                count(lower, [112, 239, 185]) > (250. * scale * scale) as usize,
                "missing d samples"
            );
        } else if matches!(name, "glass-trial" | "paired-study") {
            // Count blue samples below the RMS readouts, excluding the F
            // legend. The crown fills only a small disk at ±1250 µm.
            let (left, right, minimum) = if name == "glass-trial" {
                ("37.431 µm", "782.604 µm", 20.)
            } else {
                ("89.363 µm", "56.981 µm", 250.)
            };
            let mid = ctx.content_rect().center().x;
            let reference = visible_text(ctx, left).unwrap();
            let current = visible_text(ctx, right).unwrap();
            assert!(reference.x < mid && current.x > mid);
            for (columns, pos, min) in [(0..w / 2, reference, minimum), (w / 2..w, current, 250.)] {
                let blue: usize = image
                    .pixels
                    .chunks_exact(w)
                    .skip((pos.y * scale) as usize)
                    .map(|row| count(&row[columns.clone()], [85, 193, 255]))
                    .sum();
                assert!(
                    blue > (min * scale * scale) as usize,
                    "missing paired F samples in {name}"
                );
            }
        } else if name == "study" {
            // The F legend alone covers less than 100 square points.
            assert!(
                count(lower, [85, 193, 255]) > (250. * scale * scale) as usize,
                "missing F samples"
            );
        } else {
            assert!(count(lower, [105, 242, 209]) > 10, "missing spot samples");
        }
    }
    let mut rgb = Vec::with_capacity(w * h * 3);
    for p in &image.pixels {
        rgb.extend_from_slice(&[p.r(), p.g(), p.b()]);
    }
    fs::write(format!("{name}-{w}-{h}.rgb"), rgb).unwrap();
}

fn walkthrough(manual: bool, construct: bool) -> Vec<Step> {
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
    if construct {
        steps.extend_from_slice(CONSTRUCT);
        steps.extend_from_slice(OPEN_LONG);
        steps.extend_from_slice(EDIT_LONG);
    }
    steps
}

pub fn run(
    cancel_sheet: fn(bool, bool) -> bool,
    check_gap: fn(GapCheck, bool) -> i32,
    shortcut: fn(Shortcut),
    compose: fn(Composition),
    check_location: fn(&Path, bool, bool) -> i32,
) -> eframe::Result {
    let option = std::env::args_os().nth(1);
    let (steps, recovery) = match option.as_ref().and_then(|arg| arg.to_str()) {
        Some("--rapid-history") => (RAPID_HISTORY.to_vec(), false),
        Some("--checkpoint") => {
            let mut steps = vec![Command(Key::D, Modifiers::ALT)];
            steps.extend_from_slice(OPEN_LONG);
            steps.extend_from_slice(CHECKPOINT);
            (steps, true)
        }
        Some("--restore-checkpoint") => (RESTORE.to_vec(), true),
        other => (
            walkthrough(
                cfg!(target_os = "macos") && other == Some("--manual-native"),
                other == Some("--construct"),
            ),
            false,
        ),
    };
    if recovery {
        // Never scan a user's recovery directory, even if launched by hand.
        let home = std::env::current_dir().unwrap().join("Home");
        assert_eq!(std::env::home_dir().as_ref(), Some(&home));
        assert_eq!(home.canonicalize().unwrap(), home);
        let data = home.join("Data");
        assert_eq!(std::env::var_os("XDG_DATA_HOME").unwrap(), data.as_os_str());
        assert_eq!(data.canonicalize().unwrap(), data);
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
            let mut bench = Bench::new(&cc.egui_ctx)?;
            if recovery {
                bench.recovery = Some(super::restore::Recovery::start(&cc.egui_ctx)?);
            }
            Ok(Box::new(Probe {
                bench,
                steps,
                picker: Dialogs::default(),
                cancel_sheet,
                check_gap,
                shortcut,
                check_location,
                shortcut_events: 0,
                compose,
                ime_events: 0,
                pointer: None,
                lens: None,
                preview: None,
                wide_size: None,
                received_focus: false,
                wait_since: None,
                step: 0,
                handled: false,
                close_logged: false,
                constructed_paint: None,
                requested_image: None,
                image: None,
            }))
        }),
    )?;
    println!("U109 shutdown=returned");
    Ok(())
}
