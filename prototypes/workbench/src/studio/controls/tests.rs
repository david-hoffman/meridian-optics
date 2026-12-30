use super::*;
use egui::{Event, PointerButton, RawInput, Shape};
use std::time::{Duration, Instant};

struct Harness {
    ctx: egui::Context,
    state: State,
    lens: Lens,
}

impl Harness {
    fn new() -> Self {
        Self {
            ctx: egui::Context::default(),
            state: State::default(),
            lens: Lens::triplet(),
        }
    }

    fn frame(&mut self, events: Vec<Event>) -> egui::FullOutput {
        let input = RawInput {
            events,
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(960., 960.),
            )),
            ..Default::default()
        };
        self.ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                show(ui, &mut self.lens, 2, 1, &mut self.state);
            });
        })
    }

    fn click(&mut self, label: &str) {
        self.frame(vec![]);
        let pos = self
            .frame(vec![])
            .shapes
            .into_iter()
            .find_map(|s| match s.shape {
                Shape::Text(t) if t.galley.text() == label => Some(t.pos + t.galley.size() / 2.),
                _ => None,
            })
            .unwrap_or_else(|| panic!("Missing {label}"));
        let mouse = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(pos), mouse(true), mouse(false)]);
    }

    fn wait(&mut self) -> &Output {
        let session = self.state.0.as_mut().unwrap();
        let deadline = Instant::now() + Duration::from_secs(90);
        while session.job.is_some() {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
            session.poll();
        }
        session.result.as_ref().unwrap().as_ref().unwrap()
    }
}

#[test]
fn triplet_improves_on_a_copy_then_applies_and_replays() {
    let mut app = Harness::new();
    let source = app.lens.clone();
    app.click("Run optimization");
    let Output::Optimization(r, candidate) = app.wait() else {
        panic!()
    };
    assert!(r.best.merit < r.original.merit);
    let improved = candidate.clone();
    let rms = r.best.rms_um;
    eprintln!(
        "Triplet RMS {:.9} -> {:.9} µm, detector {:.9} mm, s2 radius {:.9} mm",
        r.original.rms_um, rms, r.best.gap_mm, candidate.rows[1].radius
    );
    assert_eq!(source, app.lens);
    app.click("Apply candidate");
    assert_eq!(app.lens, improved);
    assert_eq!(app.lens.fields, source.fields);
    assert_eq!(app.lens.lines, source.lines);
    let d = Document::new(improved);
    let restored = Document::parse(&d.json().unwrap()).unwrap();
    let result = restored
        .design()
        .unwrap()
        .compare(&AtomicBool::new(false))
        .unwrap();
    assert!((rms - result.rms_radius_m.unwrap() * 1e6).abs() < 1e-9);
    let spot = restored.lens.spots(&AtomicBool::new(false)).unwrap();
    assert!((rms - spot.rms_um).abs() < 1e-8);
    app.click("Tolerance");
    app.click("Run trials");
    let Output::Tolerance(t) = app.wait() else {
        panic!()
    };
    assert_eq!(t.trials.len(), 32);
    assert!(t.compensated.passed >= t.fixed.passed);
    eprintln!(
        "Triplet after optimization, fixed {}/32 vs refocused {}/32, {} invalid",
        t.fixed.passed, t.compensated.passed, t.compensated.failed
    );
}

#[test]
fn trials_repeat_exactly_and_discard_never_edits_source() {
    let mut app = Harness::new();
    let source = app.lens.clone();
    app.click("Tolerance");
    let s = &mut app.state.0.as_mut().unwrap().settings;
    s.trials = 3;
    for p in &mut s.parameters {
        p.perturb = p.kind == tol::Kind::RadiusMm && p.surface == "s2";
    }
    app.click("Run trials");
    let Output::Tolerance(r) = app.wait() else {
        panic!()
    };
    let first = r.clone();
    assert_eq!(first.trials.len(), 3);
    assert_ne!(first.trials[0].offsets, first.trials[1].offsets);
    assert!(first.sensitivities[0].fixed.fine.is_some());
    assert!(first.sensitivities[0].compensated.fine.is_some());
    app.click("Run trials");
    let Output::Tolerance(second) = app.wait() else {
        panic!()
    };
    assert_eq!(first, *second);
    app.click("Discard");
    assert!(app.state.0.unwrap().result.is_none());
    assert_eq!(source, app.lens);
}

#[test]
fn cancel_selection_or_geometry_change_prevents_stale_application() {
    let mut app = Harness::new();
    app.click("Tolerance");
    app.state.0.as_mut().unwrap().settings.trials = 10_000;
    app.click("Run trials");
    let flag = app
        .state
        .0
        .as_ref()
        .unwrap()
        .job
        .as_ref()
        .unwrap()
        .cancel
        .clone();
    app.click("Cancel");
    assert!(flag.load(Ordering::Relaxed));
    assert!(app.state.0.as_ref().unwrap().job.is_none());
    app.click("Run trials");
    let flag = app
        .state
        .0
        .as_ref()
        .unwrap()
        .job
        .as_ref()
        .unwrap()
        .cancel
        .clone();
    assert!(app.state.session(&app.lens, 1, 1).unwrap().result.is_none());
    assert!(flag.load(Ordering::Relaxed));
    app.lens.rows[2].tilt[0] = 3.;
    assert!(app.state.session(&app.lens, 1, 1).is_err());
    assert!(app.state.0.is_none());
}

#[test]
fn constraints_and_detector_solve_are_mutually_exclusive_writers() {
    let d = Document::new(Lens::triplet());
    let mut s = Settings::new(&d);
    s.parameters.iter_mut().find(|p| p.detector).unwrap().vary = true;
    s.goals[1].enabled = true;
    s.goals[1].target = 13.;
    s.goals[1].weight = 0.25;
    let plan = s.optimization(2);
    assert_eq!(plan.variables.len(), 1);
    assert_eq!(plan.operands[1].field, Some(2));
    assert_eq!(plan.operands[1].weight, 0.25);
    assert_eq!(plan.operands[1].target, 13.);
    s.detector = Detector::Manual;
    let manual = s.optimization(2);
    assert_eq!(manual.variables.len(), 2);
    assert!(manual.solve.is_none());
    s.parameters.iter_mut().find(|p| p.vary).unwrap().bounds = [-1., 1.];
    assert!(s.run(&d, &AtomicBool::new(false)).is_err());
}

#[test]
fn keyboard_trial_count_reaches_the_actual_plan() {
    let mut app = Harness::new();
    app.click("Tolerance");
    app.click("32");
    app.frame(vec![]);
    app.frame(vec![
        Event::Text("75".into()),
        Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        },
    ]);
    app.frame(vec![]);
    assert_eq!(app.state.0.unwrap().settings.tolerance().trials, 75);
}
