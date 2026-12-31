use super::{Color32, INK, Studio, Ui, egui, geometry::Train};
use eframe::egui::{Align2, FontId, Sense, Stroke, pos2, vec2};
use std::f64::consts::TAU;

const MINT: Color32 = Color32::from_rgb(110, 237, 197);
const GOLD: Color32 = Color32::from_rgb(255, 193, 91);
const ICE: Color32 = Color32::from_rgb(114, 198, 250);

pub(super) struct View {
    yaw: f32,
    pitch: f32,
    zoom: f32,
    all: bool,
    grid: bool,
}
impl Default for View {
    fn default() -> Self {
        Self {
            yaw: 24.,
            pitch: 14.,
            zoom: 1.,
            all: true,
            grid: true,
        }
    }
}

impl Studio {
    pub(super) fn spots(&mut self, ui: &mut Ui) {
        let Some(data) = &self.snapshot else {
            ui.label("No current spot result.");
            return;
        };
        let doc = &self.doc;
        let f = &data.fields[doc.field];
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.view.all, "All wavelengths");
            ui.label(format!(
                "All lines RMS {:.3} µm · {:.3}% through",
                f.rms_um,
                100. * f.transmission
            ));
            ui.separator();
            let nm = doc.lens.lines[doc.line][0];
            if let Some((n, rms)) = f.monochromatic(doc.line) {
                ui.label(format!(
                    "{nm} nm · RMS {rms:.3} µm about its own center · {n} / {} rays",
                    f.points[doc.line].len()
                ));
            } else {
                ui.label(format!("{nm} nm · no detector hits"));
            }
        });
        let center = f.center;
        let mut span = 1e-6_f64;
        for (idx, band) in f.points.iter().enumerate() {
            if self.view.all || idx == doc.line {
                for xy in band.iter().flatten() {
                    span = span.max((xy[0] - center[0]).hypot(xy[1] - center[1]));
                }
            }
        }
        let h = ui.available_width().clamp(232., 385.);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 8., INK);
        let c = rect.center();
        for v in [vec2(0., h * 0.43), vec2(h * 0.43, 0.)] {
            painter.line_segment([c - v, c + v], Stroke::new(1., Color32::from_gray(99)));
        }
        let scale = h * 0.404 / span as f32;
        for (idx, band) in f.points.iter().enumerate() {
            if !self.view.all && idx != doc.line {
                continue;
            }
            let color = match doc.lens.lines[idx][0] {
                nm if nm < 520. => ICE,
                nm if nm < 620. => MINT,
                _ => GOLD,
            };
            for xy in band.iter().flatten() {
                painter.circle_filled(
                    c + vec2((xy[0] - center[0]) as f32, (center[1] - xy[1]) as f32) * scale,
                    1.55,
                    color,
                );
            }
        }
        if self.view.all {
            painter.circle_stroke(
                c,
                f.rms_um as f32 * 1e-3 * scale,
                Stroke::new(1.3, Color32::WHITE),
            );
        }
        painter.text(
            rect.left_top() + vec2(12., 10.),
            Align2::LEFT_TOP,
            format!("+Y ↑   ±{:.3} µm", 0.43 * h / scale * 1e3),
            FontId::proportional(14.),
            Color32::WHITE,
        );
        ui.label(format!("Center of all lines   X {:+.5}   Y {:+.5} mm · blue <520 nm, green <620 nm, amber ≥620 nm",center[0],center[1]));
        for (reason, count) in &f.losses {
            ui.label(format!("{reason} · {count} rays"));
        }
        ui.separator();
        egui::Grid::new("field-result")
            .striped(true)
            .show(ui, |ui| {
                for s in ["All lines", "RMS (µm)", "Through", "X (mm)", "Y (mm)"] {
                    ui.strong(s);
                }
                ui.end_row();
                for (i, r) in data.fields.iter().enumerate() {
                    ui.label(format!("{:+}°", doc.lens.fields[i][0]));
                    ui.label(format!("{:.4}", r.rms_um));
                    ui.label(format!("{:.3}%", r.transmission * 100.));
                    for v in r.center {
                        ui.label(format!("{v:+.5}"));
                    }
                    ui.end_row();
                }
            });
    }

    pub(super) fn layout(&mut self, ui: &mut Ui) {
        let v = &mut self.view;
        ui.horizontal_wrapped(|ui| {
            if ui.button("Isometric").clicked() {
                *v = View::default();
            }
            if ui.button("Side").clicked() {
                v.yaw = 0.;
                v.pitch = 0.;
            }
            if ui.button("Top").clicked() {
                v.yaw = 0.;
                v.pitch = 90.;
            }
            ui.checkbox(&mut v.grid, "Mesh");
            ui.add(egui::Slider::new(&mut v.zoom, 0.5..=4.).text("Zoom"));
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::Slider::new(&mut v.yaw, -180.0..=180.).text("Orbit"));
            ui.add(egui::Slider::new(&mut v.pitch, -90.0..=90.).text("Elevation"));
        });
        let (r, interaction) = ui.allocate_exact_size(
            vec2(
                ui.available_width(),
                ui.ctx().content_rect().height().clamp(450., 900.) * 0.52,
            ),
            Sense::drag(),
        );
        if interaction.dragged() {
            let delta = interaction.drag_delta();
            v.yaw = (v.yaw + delta.x * 0.6 + 180.).rem_euclid(360.) - 180.;
            v.pitch = (v.pitch + delta.y * 0.6).clamp(-90., 90.);
        }
        let p = ui.painter_at(r);
        p.rect_filled(r, 8., INK);
        let (sy, cy) = f64::from(v.yaw).to_radians().sin_cos();
        let (sp, cp) = f64::from(v.pitch).to_radians().sin_cos();
        let project = |[x, y, z]: [f64; 3]| {
            pos2(
                (cy * z + sy * x) as f32,
                (sp * (cy * x - sy * z) - cp * y) as f32,
            )
        };
        let l = &self.doc.lens;
        let Ok(train) = Train::new(l, l.lines[self.doc.line][0]) else {
            ui.label("Correct the prescription to render the layout.");
            return;
        };
        let mut lines = Vec::new();
        for (i, row) in l.rows.iter().enumerate() {
            let color = if row.mirror {
                GOLD
            } else if self.row == i {
                MINT
            } else {
                ICE
            };
            let curve = |angle: f64, rho: f64| {
                train
                    .point(
                        i,
                        rho * angle.cos() * row.semi,
                        rho * angle.sin() * row.semi,
                    )
                    .ok()
                    .map(project)
            };
            let ring = (0..=48)
                .filter_map(|k| curve(TAU * k as f64 / 48., 1.))
                .collect::<Vec<_>>();
            lines.push((ring, Stroke::new(1.6, color)));
            if v.grid {
                for k in 0..8 {
                    let section = (0..=16)
                        .filter_map(|m| curve(k as f64 * TAU / 16., (m as f64 - 8.) / 8.))
                        .collect();
                    lines.push((section, Stroke::new(0.7, color.gamma_multiply(0.58))));
                }
            }
        }
        let mut detector = l.diameter / 2.;
        let mut hits = 0;
        for k in -4..=4 {
            for i in 0..2 {
                if i == 1 && k == 0 {
                    continue;
                }
                let mut xy = [0.; 2];
                xy[i] = f64::from(k) * 0.2475;
                if let Ok(t) = train.trace(l.fields[self.doc.field][0], xy) {
                    detector = detector.max(t.xy[0].hypot(t.xy[1]) * 1.1);
                    lines.push((
                        t.path().into_iter().map(project).collect(),
                        Stroke::new(if k == 0 { 2. } else { 0.85 }, GOLD),
                    ));
                    hits += 1;
                }
            }
        }
        lines.push((
            [[1., 1.], [1., -1.], [-1., -1.], [-1., 1.], [1., 1.]]
                .map(|[x, y]| project(train.sensor(x * detector, y * detector)))
                .to_vec(),
            Stroke::new(1.6, MINT),
        ));
        let mut bounds = egui::Rect::NOTHING;
        for (points, _) in &lines {
            for &pt in points {
                bounds.extend_with(pt);
            }
        }
        let scale = ((r.width() - 44.) / bounds.width().max(1e-5))
            .min((r.height() - 44.) / bounds.height().max(1e-5))
            * v.zoom;
        for (path, stroke) in lines {
            if path.len() >= 2 {
                p.add(egui::Shape::line(
                    path.into_iter()
                        .map(|pt| r.center() + (pt - bounds.center()) * scale)
                        .collect(),
                    stroke,
                ));
            }
        }
        ui.label(format!("Drag to rotate · {hits} / 17 transmitted probes · detector outline auto-sized · surfaces in mm"));
        ui.label("Orthographic wireframe. Hidden edges stay visible. The mesh shows optical clear apertures, not mechanical mounts.");
    }
}
