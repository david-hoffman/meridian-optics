//! Display an immutable field result only while its full request is current.
use eframe::egui::{self, Align2, Color32, Context, FontId, Sense, TextureHandle, Ui, pos2, vec2};
use meridian_project::studio::{
    Lens,
    field_quality::{Report, calculate},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

#[derive(Clone, PartialEq)]
struct Request {
    lens: Lens,
    field: usize,
    line: usize,
    weighted: bool,
    resolution: usize,
}

struct Job {
    stop: Arc<AtomicBool>,
    rx: mpsc::Receiver<Result<Report, String>>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub(super) struct State {
    resolution: usize,
    weighted: bool,
    offset_um: f64,
    zoom: usize,
    requested: Option<Request>,
    job: Option<Job>,
    result: Option<Result<Maps, String>>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            resolution: 128,
            weighted: false,
            offset_um: 0.,
            zoom: 4,
            requested: None,
            job: None,
            result: None,
        }
    }
}

impl State {
    fn update(&mut self, ctx: &Context, request: Request) {
        if self.requested.as_ref() != Some(&request) {
            if let Some(job) = &self.job {
                job.stop.store(true, Ordering::Relaxed);
            }
            self.result = None;
            self.requested = Some(request);
        }
        if let Some(job) = &self.job {
            let done = match job.rx.try_recv() {
                Ok(value) => value,
                Err(mpsc::TryRecvError::Disconnected) => Err("Diffraction worker stopped".into()),
                Err(mpsc::TryRecvError::Empty) => return,
            };
            if !job.stop.load(Ordering::Relaxed) {
                self.result = Some(done.map(|r| Maps::new(ctx, r)));
            }
            self.job = None;
        }
        if self.result.is_some() {
            return;
        }
        let (tx, rx) = mpsc::sync_channel(1);
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = stop.clone();
        let repaint = ctx.clone();
        let Request {
            lens,
            field,
            line,
            weighted,
            resolution,
        } = self.requested.clone().unwrap();
        match std::thread::Builder::new()
            .name("studio-diffraction".into())
            .spawn(move || {
                let _ = tx.send(calculate(&lens, field, line, weighted, resolution, &cancel));
                repaint.request_repaint();
            }) {
            Ok(_) => self.job = Some(Job { stop, rx }),
            Err(e) => self.result = Some(Err(e.to_string())),
        }
    }
    fn cancel(&mut self) {
        if let Some(job) = &self.job {
            job.stop.store(true, Ordering::Relaxed);
        }
        self.result = Some(Err("Diffraction cancelled".into()));
    }
}

pub(super) fn show(ui: &mut Ui, lens: &Lens, field: usize, line: usize, state: &mut State) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Pupil grid");
        for n in [32, 64, 128, 256] {
            ui.selectable_value(&mut state.resolution, n, format!("{n}²"));
        }
        ui.separator();
        ui.checkbox(&mut state.weighted, "Weighted spectrum");
        ui.separator();
        ui.label("Detector trial");
        ui.add(super::exact(&mut state.offset_um).speed(1.).suffix(" µm"));
        if ui.button("Reset offset").clicked() {
            state.offset_um = 0.;
        }
    });
    let mut trial = lens.clone();
    let Some(last) = trial.rows.last_mut() else {
        ui.label("Add a surface first.");
        return;
    };
    last.gap += state.offset_um * 1e-3;
    ui.small(format!("Gap {:.6} mm  ·  Preview only  ·  Scalar diffraction near focus  ·  Geometric transmission, without films",last.gap));
    state.update(
        ui.ctx(),
        Request {
            lens: trial,
            field,
            line,
            weighted: state.weighted,
            resolution: state.resolution,
        },
    );
    match &state.result {
        None => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Sampling pupil…");
                if ui.button("Cancel diffraction").clicked() {
                    state.cancel();
                }
            });
        }
        Some(Err(e)) => {
            ui.colored_label(ui.visuals().error_fg_color, e);
            if ui.button("Retry diffraction").clicked() {
                state.result = None;
                ui.ctx().request_repaint();
            }
        }
        Some(Ok(maps)) => {
            let r = &maps.report;
            if r.outside_near_focus {
                ui.colored_label(ui.visuals().error_fg_color,
                    "Outside the near-focus approximation. Contrast and spot intensity are unreliable.");
            }
            if r.image.phase_alias_risk {
                ui.colored_label(ui.visuals().error_fg_color,
                    "Undersampled phase. Values are unreliable. Refine the grid or move closer to focus.");
            }
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!(
                    "RMS {:.4} waves  ·  PV {:.4} waves",
                    r.rms_waves, r.pv_waves
                ));
                ui.label(format!("at {} nm", lens.lines[line][0]));
                ui.separator();
                ui.strong(format!("Strehl {:.5}", r.strehl));
                ui.label(format!("Passed {:.2}%", 100. * r.transmission));
                ui.label(if state.weighted {
                    "weighted"
                } else {
                    "selected line"
                });
            });
            let [x, y] = r.reference_mm;
            ui.horizontal_wrapped(|ui| {
                ui.label(format!(
                    "Chief ({x:.5}, {y:.5}) mm  ·  +x right, +y up  ·  PSF zoom"
                ));
                for z in [1, 2, 4, 8] {
                    ui.selectable_value(&mut state.zoom, z, format!("{z}×"));
                }
            });
            let width = ui.available_width();
            let side = if width >= 490. {
                ((width - 18.) * 0.5).min(286.)
            } else {
                width.min(275.)
            };
            if width >= 490. {
                ui.horizontal_top(|ui| {
                    for wave in [true, false] {
                        ui.vertical(|ui| {
                            ui.set_width(side);
                            maps.map(ui, side, wave, state.zoom);
                        });
                    }
                });
            } else {
                maps.map(ui, side, true, state.zoom);
                maps.map(ui, side, false, state.zoom);
            }
            let meridional = lens
                .rows
                .iter()
                .all(|r| r.tilt == [0.; 2] && r.shift == [0.; 2]);
            mtf(ui, r, meridional);
        }
    }
}

struct Maps {
    report: Report,
    wave: TextureHandle,
    psf: TextureHandle,
    limit: f64,
    peak: f64,
}

impl Maps {
    fn new(ctx: &Context, report: Report) -> Self {
        let m = report.image.side;
        let limit = report
            .wavefront
            .iter()
            .flatten()
            .fold(1e-8_f64, |a, w| a.max(w.abs()));
        let peak = report
            .image
            .psf_per_m2
            .iter()
            .copied()
            .fold(0_f64, f64::max);
        let texture = |name, n, pixels| {
            ctx.load_texture(
                name,
                egui::ColorImage::new([n, n], pixels),
                egui::TextureOptions::NEAREST,
            )
        };
        let wave = texture(
            "OPD",
            m / 4,
            report
                .wavefront
                .chunks_exact(m / 4)
                .rev()
                .flatten()
                .map(|w| match w {
                    None => Color32::from_rgb(10, 25, 43),
                    Some(v) => {
                        let t = (v / limit).abs() as f32;
                        let end = if *v > 0. {
                            Color32::from_rgb(202, 61, 21)
                        } else {
                            Color32::from_rgb(9, 92, 173)
                        };
                        Color32::WHITE.lerp_to_gamma(end, t)
                    }
                })
                .collect(),
        );
        let psf = texture(
            "PSF",
            m,
            report
                .image
                .psf_per_m2
                .chunks_exact(m)
                .rev()
                .flatten()
                .map(|v| {
                    let t = 1. + 0.25 * (v / peak).log10().clamp(-4., 0.) as f32;
                    let ramp = [
                        Color32::from_rgb(10, 20, 39),
                        Color32::from_rgb(25, 87, 132),
                        Color32::from_rgb(36, 176, 162),
                        Color32::from_rgb(255, 207, 100),
                        Color32::WHITE,
                    ];
                    let i = ((t * 4.) as usize).min(3);
                    ramp[i].lerp_to_gamma(ramp[i + 1], t * 4. - i as f32)
                })
                .collect(),
        );
        Self {
            report,
            wave,
            psf,
            limit,
            peak,
        }
    }
    fn map(&self, ui: &mut Ui, side: f32, wave: bool, zoom: usize) {
        let texture = if wave { &self.wave } else { &self.psf };
        let n = texture.size()[0];
        let shown = if wave { n } else { n / zoom };
        let lo = (n - shown) / 2;
        let pitch = self.report.image.pitch_m * 1e6;
        if wave {
            ui.strong("Wavefront · selected line");
        } else {
            ui.strong(format!("PSF · {:.1} µm wide", pitch * shown as f64));
        }
        let start = lo as f32 / n as f32;
        let uv = egui::Rect::from_min_max(pos2(start, start), pos2(1. - start, 1. - start));
        let response = ui.add(
            egui::Image::new((texture.id(), vec2(side, side)))
                .uv(uv)
                .alt_text(if wave {
                    "Piston-removed wavefront"
                } else {
                    "Point spread function"
                }),
        );
        let label = if let Some(cursor) = response.hover_pos() {
            let index = |x: f32| lo + ((x * shown as f32) as usize).min(shown - 1);
            let local = (cursor - response.rect.min) / response.rect.size();
            let i = index(local.x);
            let j = n - 1 - index(local.y);
            let k = j * n + i;
            if wave {
                self.report.wavefront[k]
                    .map_or_else(|| "Outside pupil".into(), |w| format!("{w:+.5} waves"))
            } else {
                let shift = |i: usize| (i as f64 - (n / 2) as f64) * pitch;
                let v = self.report.image.psf_per_m2[k] / self.peak;
                format!(
                    "({:.1}, {:.1}) µm · {:.1} dB",
                    shift(i),
                    shift(j),
                    10. * v.log10()
                )
            }
        } else if wave {
            format!("Blue − / red +  ·  ±{:.4} waves", self.limit)
        } else {
            format!("−40 to 0 dB  ·  {pitch:.3} µm/px")
        };
        ui.small(label);
    }
}

fn mtf(ui: &mut Ui, r: &Report, meridional: bool) {
    let image = &r.image;
    let m = image.side;
    let n = m / 4;
    let df = image.frequency_step_per_m * 0.001;
    let value = |i: usize, stride: usize| {
        let [x, y] = image.otf[(m / 2) * (m + 1) + i * stride];
        x.hypot(y)
    };
    ui.horizontal_wrapped(|ui| {
        ui.strong("MTF");
        ui.label(if meridional {
            "Sagittal x (solid)  ·  Tangential y (dashed)"
        } else {
            "Detector x (solid)  ·  Detector y (dashed)"
        });
    });
    let (response, p) =
        ui.allocate_painter(vec2(ui.available_width().max(160.), 144.), Sense::hover());
    p.rect_filled(response.rect, 6., Color32::from_rgb(13, 34, 52));
    let area = egui::Rect::from_min_max(
        response.rect.min + vec2(34., 13.),
        response.rect.max - vec2(30., 24.),
    );
    let axis = |x, y, align, s: String| {
        p.text(
            pos2(x, y),
            align,
            s,
            FontId::proportional(12.),
            Color32::from_gray(222),
        )
    };
    let point = |i: usize, y: f64| {
        pos2(
            area.left() + i as f32 / n as f32 * area.width(),
            area.bottom() - y as f32 * area.height(),
        )
    };
    for i in 0..=4 {
        let level = i as f64 / 4.;
        let a = point(0, level);
        let x = point(n * i / 4, 0.).x;
        let stroke = (1., Color32::from_rgb(47, 74, 92));
        p.line_segment([a, point(n, level)], stroke);
        p.line_segment([pos2(x, area.top()), pos2(x, area.bottom())], stroke);
        if i % 2 == 0 || area.width() > 275. {
            axis(
                x,
                area.bottom() + 3.,
                Align2::CENTER_TOP,
                format!("{:.1}", df * (n * i / 4) as f64),
            );
        }
        if i % 2 == 0 {
            axis(a.x - 4., a.y, Align2::RIGHT_CENTER, format!("{level:.1}"));
        }
    }
    let curve = |s| (0..=n).map(|i| point(i, value(i, s))).collect::<Vec<_>>();
    p.add(egui::Shape::line(
        curve(1),
        (2., Color32::from_rgb(91, 230, 201)),
    ));
    p.extend(egui::Shape::dashed_line(
        &curve(m),
        (2., Color32::from_rgb(255, 192, 97)),
        5.,
        4.,
    ));
    let i = response.hover_pos().map_or(n / 4, |v| {
        ((v.x - area.left()) / area.width() * n as f32)
            .round()
            .clamp(0., n as f32) as usize
    });
    p.line_segment([point(i, 0.), point(i, 1.)], (1., Color32::WHITE));
    ui.small(format!(
        "{:.2} cycles/mm  ·  x {:.4}  ·  y {:.4}  ·  Move over either map or the MTF for values.",
        df * i as f64,
        value(i, 1),
        value(i, m)
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, RawInput, accesskit::TreeUpdate};
    use std::time::{Duration, Instant};

    #[test]
    fn changing_field_and_spectrum_replaces_pending_and_displayed_results() {
        let ctx = Context::default();
        ctx.enable_accesskit();
        let mut state = State {
            resolution: 32,
            ..Default::default()
        };
        let lens = Lens::triplet();
        let frame = |state: &mut State, field, width, events| -> TreeUpdate {
            let raw = RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    vec2(width, 740.),
                )),
                focused: true,
                events,
                ..Default::default()
            };
            ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        show(ui, &lens, field, 1, state);
                        assert!(ui.min_rect().width() <= width);
                    });
                });
            })
            .platform_output
            .accesskit_update
            .unwrap()
        };
        let wait = |state: &mut State, field| {
            let started = Instant::now();
            while state.result.is_none() {
                assert!(started.elapsed() < Duration::from_secs(30));
                std::thread::sleep(Duration::from_millis(5));
                frame(state, field, 770., vec![]);
            }
            assert!(matches!(&state.result, Some(Ok(_))));
        };
        frame(&mut state, 0, 770., vec![]);
        let old = state.job.as_ref().unwrap().stop.clone();
        frame(&mut state, 2, 770., vec![]);
        assert!(old.load(Ordering::Relaxed));
        wait(&mut state, 2);
        let report = &state.result.as_ref().unwrap().as_ref().unwrap().report;
        assert!((report.reference_mm[1] - 14.10812478).abs() < 1e-7);
        frame(&mut state, 2, 420., vec![]);
        let tree = frame(&mut state, 2, 770., vec![]);
        let zoom = tree
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some("2×"))
            .unwrap()
            .0;
        let focus = Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Focus,
            target: zoom,
            data: None,
        });
        frame(&mut state, 2, 770., vec![focus]);
        let space = Event::Key {
            key: egui::Key::Space,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        };
        frame(&mut state, 2, 770., vec![space]);
        assert_eq!(state.zoom, 2);
        let bounds = tree
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some("Weighted spectrum"))
            .unwrap()
            .1
            .bounds()
            .unwrap();
        let pos = pos2(
            (bounds.x0 + bounds.x1) as f32 / 2.,
            (bounds.y0 + bounds.y1) as f32 / 2.,
        );
        for pressed in [true, false] {
            frame(
                &mut state,
                2,
                770.,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
        assert!(state.weighted);
        assert!(state.result.is_none());
        state.cancel();
        assert!(state.job.as_ref().unwrap().stop.load(Ordering::Relaxed));
        frame(&mut state, 2, 770., vec![]);
        assert!(matches!(state.result, Some(Err(_))));
        state.offset_um = 50.;
        frame(&mut state, 2, 770., vec![]);
        wait(&mut state, 2);
        assert_eq!(lens.rows.last().unwrap().gap, 79.);
        assert_eq!(
            state.requested.unwrap().lens.rows.last().unwrap().gap,
            79.05
        );
    }
}
