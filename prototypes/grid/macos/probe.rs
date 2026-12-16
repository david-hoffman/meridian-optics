// Compiled only in the temporary CI application assembled by smoke.py.
use super::{Grid, egui};
use egui::{Context, Event, Key, OutputCommand, ViewportCommand};
use std::{fs, sync::Arc};

#[derive(Clone, Copy)]
enum Step {
    Capture(&'static str),
    Press(Key),
    Copy(&'static str),
    Paste(&'static str),
    Resize,
}

use Step::*;

const STEPS: &[Step] = &[
    Capture("initial"),
    Copy("50"),
    Press(Key::End),
    Press(Key::ArrowRight),
    Copy("12.5"),
    Paste("4.125"),
    Press(Key::Enter),
    Copy("4.125"),
    Capture("last-row"),
    Press(Key::Home),
    Press(Key::ArrowLeft),
    Paste("8"),
    Press(Key::Enter),
    Capture("invalid"),
    Press(Key::Escape),
    Copy("50"),
    Resize,
    Press(Key::Tab),
    Copy("5"),
    Capture("narrow"),
];

#[derive(Default)]
struct Probe {
    grid: Grid,
    step: usize,
    handled: bool,
    pending: bool,
    image: Option<Arc<egui::ColorImage>>,
}

impl eframe::App for Probe {
    fn raw_input_hook(&mut self, _: &Context, raw: &mut egui::RawInput) {
        // One scripted operation per native frame. Ignore external input.
        self.handled = false;
        for event in raw.events.drain(..) {
            if let Event::Screenshot { image, .. } = event {
                self.image = Some(image);
            }
        }
        match STEPS.get(self.step) {
            Some(Press(key)) => {
                for pressed in [true, false] {
                    raw.events.push(Event::Key {
                        key: *key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    });
                }
            }
            Some(Copy(_)) => raw.events.push(Event::Copy),
            Some(Paste(text)) => raw.events.push(Event::Paste((*text).to_owned())),
            _ => {}
        }
    }

    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        self.grid.update(ctx, frame);
        // Inspect the copy command before eframe can access the general clipboard.
        let commands = ctx.output_mut(|o| std::mem::take(&mut o.commands));
        if std::mem::replace(&mut self.handled, true) {
            return; // egui may perform another layout pass in this same frame
        }
        ctx.request_repaint();
        let Some(&step) = STEPS.get(self.step) else {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        };
        match step {
            Copy(text) => {
                assert_eq!(commands, [OutputCommand::CopyText(text.into())]);
                println!("Verified copy from row {}: {text}", self.grid.row + 1);
            }
            Capture(name) => {
                if let Some(image) = self.image.take() {
                    self.pending = false;
                    if name == "last-row" {
                        assert_eq!((self.grid.row, self.grid.col), (199, 1));
                        assert!(self.grid.offset.y > 0.);
                    } else if name == "invalid" {
                        assert_eq!(self.grid.draft.as_deref(), Some("8"));
                        assert!(self.grid.validate("8").is_err());
                        assert_eq!(self.grid.value(), "50");
                    }
                    capture(ctx, name, &image);
                } else {
                    if !self.pending {
                        ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
                        self.pending = true;
                    }
                    return;
                }
            }
            Resize => {
                let target = egui::vec2(640., 480.);
                if (ctx.content_rect().size() - target).length() > 2. {
                    ctx.send_viewport_cmd(ViewportCommand::InnerSize(target));
                    return;
                }
            }
            Press(_) | Paste(_) => {}
        }
        self.step += 1;
        if self.step == STEPS.len() {
            println!("Grid probe complete");
        }
    }
}

// Only eframe's own rendered color buffer is captured, never the desktop.
fn capture(ctx: &Context, name: &str, image: &egui::ColorImage) {
    let bounds = ctx.content_rect();
    let scale = ctx.pixels_per_point();
    let [w, h] = image.size;
    ctx.input(|input| {
        let v = input.viewport();
        println!(
            "{name} window inner {:?}, outer {:?}, native px/point {:?}",
            v.inner_rect, v.outer_rect, v.native_pixels_per_point
        );
    });
    println!("{name} content bounds {bounds:?}, {scale} px/point, framebuffer {w} × {h}");
    assert!((bounds.width() * scale - w as f32).abs() < 2.);
    assert!((bounds.height() * scale - h as f32).abs() < 2.);
    assert_eq!(bounds.width() < 750., name == "narrow");
    // Sample solid fills in the header and table. Allow for GPU rounding.
    let matches = |p: &egui::Color32, [r, g, b]: [u8; 3]| {
        p.r().abs_diff(r) <= 3 && p.g().abs_diff(g) <= 3 && p.b().abs_diff(b) <= 3
    };
    let ink = image
        .pixels
        .iter()
        .take(w * h / 16)
        .filter(|p| matches(p, [20, 41, 63]))
        .count();
    assert!(ink > w * h / 100, "Missing grid masthead in {name}");
    let red = image
        .pixels
        .iter()
        .take(w * h / 2)
        .filter(|p| matches(p, [177, 40, 25]))
        .count();
    assert_eq!(
        red > 50,
        name == "invalid",
        "Unexpected error highlight in {name}"
    );
    let mut rgb = Vec::with_capacity(w * h * 3);
    for color in &image.pixels {
        rgb.extend_from_slice(&[color.r(), color.g(), color.b()]);
    }
    fs::write(format!("{name}-{w}-{h}.rgb"), rgb).unwrap();
}

pub(crate) fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1000., 680.])
            .with_min_inner_size([520., 360.]),
        ..Default::default()
    };
    eframe::run_native(
        "Meridian Optics · Grid smoke",
        options,
        Box::new(|cc| {
            super::system_fonts::install(&cc.egui_ctx);
            cc.egui_ctx.set_visuals(egui::Visuals::light());
            Ok(Box::new(Probe::default()))
        }),
    )
}
