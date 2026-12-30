use super::*;
use egui::{Event, PointerButton, RawInput, Shape};
use std::time::{Duration, Instant};

struct App {
    studio: Studio,
    ctx: Context,
    width: f32,
}

impl App {
    fn frame(&mut self, events: Vec<Event>) -> egui::FullOutput {
        let input = RawInput {
            events,
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(self.width, 820.),
            )),
            ..Default::default()
        };
        self.ctx.run(input, |ctx| {
            self.studio.show(ctx, false);
        })
    }
    fn click(&mut self, label: &str) {
        self.frame(vec![]);
        let pos = self
            .frame(vec![])
            .shapes
            .into_iter()
            .find_map(|shape| match shape.shape {
                Shape::Text(t) if t.galley.text() == label => Some(t.pos + t.galley.size() / 2.),
                _ => None,
            })
            .unwrap_or_else(|| panic!("Missing {label}"));
        for pressed in [true, false] {
            self.frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ]);
        }
    }
    fn wait_for_rms(&mut self) -> f64 {
        let limit = Instant::now() + Duration::from_secs(15);
        loop {
            self.frame(vec![]);
            if let Some(s) = &self.studio.snapshot {
                return s.rms_um;
            }
            assert!(
                Instant::now() < limit,
                "No current result: {:?}",
                self.studio.problem
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[test]
fn linked_views_apply_and_reverse_focus_and_guard_edits() {
    let mut app = App {
        studio: Studio::new(Document::new(Lens::default())),
        ctx: Context::default(),
        width: 1280.,
    };
    app.click("Cooke triplet");
    let initial = app.wait_for_rms();
    assert!((initial - 20.051039).abs() < 1e-6);
    app.click("Spots");
    app.click("8°");
    app.click("486.1327 nm");
    assert_eq!((app.studio.doc.field, app.studio.doc.line), (2, 0));
    app.click("Apply focus");
    assert!((app.wait_for_rms() - 2.615073).abs() < 1e-6);
    app.click("Undo");
    assert_eq!(app.wait_for_rms(), initial);
    app.click("Redo");
    assert!((app.wait_for_rms() - 2.615073).abs() < 1e-6);
    let saved = app.studio.doc.clone();
    app.width = 510.;
    app.frame(vec![]);
    for label in [
        "3D layout",
        "Side",
        "Top",
        "Fields & lines",
        "Prescription",
        "Films & polarization",
        "Exchange",
    ] {
        app.click(label);
    }
    app.click("New");
    app.click("Keep editing");
    assert_eq!(app.studio.doc, saved);
    app.click("New");
    app.click("Discard");
    assert_eq!(app.studio.doc.lens, Lens::default());
    assert!(app.studio.undo.is_empty());
}

#[test]
fn late_results_cannot_replace_a_newer_error_or_resurrect_a_cancel() {
    let ctx = Context::default();
    let mut app = Studio::new(Document::new(Lens::default()));
    let old = app.doc.lens.spots(&AtomicBool::new(false)).unwrap();
    let (tx, output) = mpsc::sync_channel(1);
    let stop = Arc::new(AtomicBool::new(false));
    app.running = Some(Work {
        stop: stop.clone(),
        output,
        revision: app.revision,
    });
    app.doc.lens.rows[0].material = "bad glass".into();
    app.invalidate();
    assert!(stop.load(Ordering::Relaxed));
    assert!(tx.send(Ok(old)).is_ok());
    let limit = Instant::now() + Duration::from_secs(5);
    loop {
        app.pump(&ctx);
        assert!(app.snapshot.is_none());
        if app.problem.is_some() {
            break;
        }
        assert!(Instant::now() < limit);
        std::thread::yield_now();
    }
    assert!(app.problem.as_ref().unwrap().contains("bad glass"));
    app.reset(Document::new(Lens::default()));
    app.pump(&ctx);
    app.running
        .as_ref()
        .unwrap()
        .stop
        .store(true, Ordering::Relaxed);
    while app.running.is_some() {
        app.pump(&ctx);
        assert!(Instant::now() < limit);
        std::thread::yield_now();
    }
    assert!(app.snapshot.is_none() && app.problem.is_none());
}

#[test]
fn tab_preserves_the_solved_detector_and_does_not_add_history() {
    let mut lens = Lens::triplet();
    let gap = 78.43589253829396;
    lens.rows.last_mut().unwrap().gap = gap;
    let mut app = App {
        studio: Studio::new(Document::new(lens)),
        ctx: Context::default(),
        width: 1280.,
    };
    app.wait_for_rms();
    app.click(&gap.to_string());
    app.frame(vec![]);
    app.frame(vec![]);
    assert!(app.ctx.wants_keyboard_input());
    app.frame(vec![Event::Key {
        key: egui::Key::Tab,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    }]);
    app.frame(vec![]);
    assert!(!app.studio.dirty());
    assert!(app.studio.undo.is_empty());
}
