//! P06. Selected-ray dielectric stack, polarimetry and a Gaussian propagation check.
use eframe::egui::{self, Align2, Color32, FontId, Sense, Ui, pos2, vec2};
use meridian_project::studio::{
    Lens, Row,
    film::{self, Analysis, Beam, Layer, Source},
};

#[derive(PartialEq, Clone, Copy)]
struct Selection {
    row: usize,
    field: f64,
    nm: f64,
    source: Source,
    pupil: [f64; 2],
}

struct Readout {
    ray: Analysis,
    reflectance: Vec<[f64; 2]>,
}

impl Selection {
    fn evaluate(self, lens: &Lens) -> Result<Readout, String> {
        let ray = film::analyze(lens, self.field, self.nm, self.pupil, self.source)?;
        let hit = &ray.surfaces[self.row];
        let row = &lens.rows[self.row];
        let mut reflectance = Vec::new();
        if !row.mirror {
            for i in 0..=170 {
                let incidence = (i as f64 * 0.5).to_radians();
                let q =
                    film::response(hit.before, hit.after, incidence.cos(), self.nm, &row.layers)?;
                reflectance.push([q.s.reflection.power(), q.p.reflection.power()]);
            }
        }
        Ok(Readout { ray, reflectance })
    }
}

struct Cache<K, T> {
    key: K,
    output: Result<T, String>,
}

pub(super) struct State {
    source: Source,
    pupil: [f64; 2],
    analyzer: f64,
    waist_um: f64,
    rayleigh_units: f64,
    ray: Option<Cache<(Lens, Selection), Readout>>,
    beam: Option<Cache<[f64; 4], Beam>>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            source: Source::default(),
            pupil: [0., 0.],
            analyzer: 0.,
            waist_um: 50.,
            rayleigh_units: 1.,
            ray: None,
            beam: None,
        }
    }
}

pub(super) fn show(
    ui: &mut Ui,
    lens: &mut Lens,
    row: usize,
    field: usize,
    line: usize,
    state: &mut State,
) {
    let (Some(&[field, _]), Some(&[nm, _]), Some(surface)) = (
        lens.fields.get(field),
        lens.lines.get(line),
        lens.rows.get_mut(row),
    ) else {
        ui.label("Choose a surface, field and wavelength.");
        return;
    };
    ui.push_id(("film layers", row), |ui| layers(ui, surface, row, nm));
    ui.separator();
    illumination(ui, state);
    let request = Selection {
        row,
        field,
        nm,
        source: state.source,
        pupil: state.pupil,
    };
    if state
        .ray
        .as_ref()
        .is_none_or(|c| &c.key.0 != lens || c.key.1 != request)
    {
        state.ray = Some(Cache {
            key: (lens.clone(), request),
            output: request.evaluate(lens),
        });
    }
    let report = match &state.ray.as_ref().unwrap().output {
        Ok(report) => report,
        Err(e) => {
            ui.colored_label(ui.visuals().error_fg_color, e);
            return;
        }
    };
    ui.separator();
    ui.strong(format!("One ray  ·  {field:+.3}°  ·  {nm:.4} nm"));
    if ui.available_width() >= 715. {
        ui.columns(2, |col| {
            interface(&mut col[0], report, row);
            detector(&mut col[1], &report.ray, &mut state.analyzer);
        });
    } else {
        interface(ui, report, row);
        detector(ui, &report.ray, &mut state.analyzer);
    }
    ui.small(
        "Forward path only. Geometric spots and imaging metrics retain their original weights.",
    );
    ui.separator();
    let exit_index = report.ray.surfaces.last().unwrap().after;
    ui.collapsing("Gaussian propagation in the exit medium", |ui| {
        propagation(ui, state, nm, exit_index);
    });
}

fn layers(ui: &mut Ui, row: &mut Row, number: usize, nm: f64) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!(
            "Surface {}  ·  {}",
            number + 1,
            if row.mirror {
                "Ideal mirror"
            } else {
                &row.material
            }
        ));
        if !row.mirror
            && ui
                .add_enabled(
                    row.layers.len() < film::MAX_LAYERS,
                    egui::Button::new("+ Layer"),
                )
                .clicked()
        {
            let mut layer = Layer::default();
            layer.thickness_nm = nm / (4. * layer.index);
            row.layers.push(layer);
        }
        if !row.layers.is_empty() && ui.button("Clear stack").clicked() {
            row.layers.clear();
        }
    });
    if row.mirror {
        ui.label("Ideal conductor with unit reflectance. Remove any dielectric layers.");
        return;
    }
    if row.layers.is_empty() {
        ui.small(
            "Bare interface. Add a dielectric layer at quarter-wave thickness for this wavelength.",
        );
        return;
    }
    ui.small(
        "Incident side first. Constant real indices. λ/4 sets each layer for normal incidence.",
    );
    let mut action = None;
    let count = row.layers.len();
    egui::ScrollArea::vertical()
        .max_height(138.)
        .id_salt("layer list")
        .show(ui, |ui| {
            for (i, layer) in row.layers.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{}.", i + 1));
                        ui.add(
                            super::exact(&mut layer.index)
                                .prefix("n ")
                                .range(1.0..=10.)
                                .speed(0.002)
                                .max_decimals(6),
                        );
                        ui.add(
                            super::exact(&mut layer.thickness_nm)
                                .suffix(" nm")
                                .range(0.01..=100_000.)
                                .speed(0.2)
                                .max_decimals(5),
                        );
                        if ui.button("λ/4").clicked() {
                            layer.thickness_nm = nm / (4. * layer.index);
                        }
                        if ui
                            .add_enabled(i > 0, egui::Button::new("↑"))
                            .on_hover_text("Move toward incident side")
                            .clicked()
                        {
                            action = Some((i, Some(i - 1)));
                        }
                        if ui
                            .add_enabled(i + 1 < count, egui::Button::new("↓"))
                            .on_hover_text("Move toward substrate")
                            .clicked()
                        {
                            action = Some((i, Some(i + 1)));
                        }
                        if ui.button("Remove").clicked() {
                            action = Some((i, None));
                        }
                    })
                });
            }
        });
    match action {
        Some((i, Some(k))) => row.layers.swap(i, k),
        Some((i, None)) => {
            row.layers.remove(i);
        }
        None => (),
    }
}

fn degrees(ui: &mut Ui, name: &str, value: &mut f64, range: f64) {
    ui.label(name);
    ui.add(
        super::exact(value)
            .range(-range..=range)
            .speed(0.5)
            .suffix("°"),
    );
}

fn illumination(ui: &mut Ui, state: &mut State) {
    ui.horizontal_wrapped(|ui| {
        ui.strong("Launch");
        for (label, p) in ["Pupil x", "y"].into_iter().zip(&mut state.pupil) {
            ui.label(label);
            ui.add(super::exact(p).range(-1.0..=1.).speed(0.01).max_decimals(4));
        }
        if ui.button("Center").clicked() {
            state.pupil = [0., 0.]
        }
        for (title, fraction, azimuth, ellipse) in [
            ("Unpolarized", 0., 0., 0.),
            ("Linear X", 1., 0., 0.),
            ("Linear Y", 1., 90., 0.),
            ("Circular +", 1., 0., 45.),
        ] {
            if ui.button(title).clicked() {
                state.source = Source {
                    polarized: fraction,
                    azimuth_deg: azimuth,
                    ellipticity_deg: ellipse,
                };
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Polarized fraction");
        ui.add(
            super::exact(&mut state.source.polarized)
                .range(0.0..=1.)
                .speed(0.01),
        );
        ui.add_enabled_ui(state.source.polarized > 0., |ui| {
            ui.horizontal_wrapped(|ui| {
                degrees(ui, "Azimuth", &mut state.source.azimuth_deg, 180.);
                degrees(ui, "Ellipticity", &mut state.source.ellipticity_deg, 45.);
            })
        });
    });
}

fn interface(ui: &mut Ui, report: &Readout, row: usize) {
    let step = &report.ray.surfaces[row];
    ui.label(format!(
        "Incidence {:.3}°  ·  n {:.5} → {:.5}",
        step.incidence_deg, step.before, step.after
    ));
    egui::Grid::new("sp").show(ui, |ui| {
        for name in ["Field", "R (%)", "T (%)", "Phase T"] {
            ui.strong(name);
        }
        ui.end_row();
        for (label, c) in [("s", step.response.s), ("p", step.response.p)] {
            ui.label(label);
            ui.monospace(format!("{:.5}", 100. * c.reflection.power()));
            ui.monospace(format!("{:.5}", 100. * c.transmission.power()));
            if c.transmission.power() > 0. {
                ui.monospace(format!("{:.2}°", c.transmission.phase_deg()));
            } else {
                ui.label("—");
            }
            ui.end_row();
        }
    });
    ui.label(format!(
        "After surface {}  ·  {:.5}% of input",
        row + 1,
        100. * step.stokes[0]
    ));
    if !report.reflectance.is_empty() {
        ui.small("Reflectance vs incidence  ·  s solid  ·  p dashed");
        curves(ui, &report.reflectance, [0., 1.], "0°", "85°", "1");
    }
}

fn detector(ui: &mut Ui, report: &Analysis, angle: &mut f64) {
    let [i, q, u, v] = report.stokes;
    ui.strong(format!("Detector  ·  {:.5}% of input", 100. * i));
    ui.monospace(format!("I {i:.6}   Q {q:+.6}"));
    ui.monospace(format!("U {u:+.6}  V {v:+.6}"));
    if i > 0. {
        ui.label(format!(
            "Degree of polarization  {:.4}%",
            100. * q.hypot(u).hypot(v) / i
        ));
    }
    ui.horizontal_wrapped(|ui| {
        degrees(ui, "Linear analyzer", angle, 180.);
        ui.strong(format!("{:.5}% of input", 100. * report.analyzer(*angle)));
    });
    ui.collapsing("Jones matrix in detector basis", |ui| {
        for pair in report.jones {
            for x in pair {
                ui.monospace(format!("{:+.6} {:+.6} i", x.0, x.1));
            }
        }
        ui.small("Row order xx, xy, yx, yy. Power amplitudes omit common path phase.");
    });
}

fn propagation(ui: &mut Ui, state: &mut State, nm: f64, index: f64) {
    ui.small("Independent scalar beam from a flat waist, using the selected wavelength and exit index. The lens pupil is excluded.");
    ui.horizontal_wrapped(|ui| {
        ui.label("Waist radius");
        ui.add(
            super::exact(&mut state.waist_um)
                .range(0.5..=500.)
                .speed(0.2)
                .suffix(" µm"),
        );
        ui.label("Distance");
        ui.add(
            super::exact(&mut state.rayleigh_units)
                .range(0.0..=4.)
                .speed(0.02)
                .suffix(" × zR"),
        );
    });
    let key = [nm, index, state.waist_um, state.rayleigh_units];
    if state.beam.as_ref().is_none_or(|c| c.key != key) {
        state.beam = Some(Cache {
            key,
            output: film::gaussian(state.waist_um * 1e-3, nm, index, state.rayleigh_units),
        });
    }
    let beam = match &state.beam.as_ref().unwrap().output {
        Ok(beam) => beam,
        Err(e) => {
            ui.colored_label(ui.visuals().error_fg_color, e);
            return;
        }
    };
    let width = beam.measured_mm * 1000.;
    let predicted = beam.predicted_mm * 1000.;
    ui.label(format!(
        "n {index:.5}  ·  zR {:.5} mm  ·  distance {:.5} mm  ·  squared norm {:.6}%",
        beam.rayleigh_mm,
        beam.plane.distance_mm,
        100. * beam.norm_ratio
    ));
    ui.strong(format!(
        "Second-moment radius {width:.4} µm  ·  paraxial {predicted:.4} µm"
    ));
    if state.waist_um < 5. * nm * 0.001 / index {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            "Tight waist. Periodic wrap, vector effects and evanescent decay may be important.",
        );
    }
    let profile: Vec<_> = beam
        .radial_intensity
        .iter()
        .enumerate()
        .map(|(j, output)| {
            let rho = j as f64 * beam.plane.pitch_mm * 1000. / state.waist_um;
            [*output, (-2. * rho * rho).exp()]
        })
        .collect();
    let peak = beam.radial_intensity.iter().copied().fold(1., f64::max);
    ui.small("Intensity relative to waist peak vs radius  ·  propagated solid  ·  input dashed");
    let end = (profile.len() - 1) as f64 * beam.plane.pitch_mm * 1000.;
    curves(
        ui,
        &profile,
        [0., peak],
        "0",
        &format!("{end:.2} µm"),
        &format!("{peak:.2}"),
    );
}

fn curves(ui: &mut Ui, values: &[[f64; 2]], range: [f64; 2], left: &str, right: &str, top: &str) {
    let (response, painter) =
        ui.allocate_painter(vec2(ui.available_width().max(120.), 125.), Sense::hover());
    let area = response.rect;
    let plot = egui::Rect::from_min_max(area.min + vec2(42., 12.), area.max - vec2(15., 25.));
    painter.rect_filled(area, 6., Color32::from_rgb(13, 34, 52));
    let gray = Color32::from_rgb(188, 209, 225);
    let axis = |p, a, s: &str| painter.text(p, a, s, FontId::proportional(12.), gray);
    for i in 0..=4 {
        let y = plot.bottom() - i as f32 / 4. * plot.height();
        painter.line_segment(
            [pos2(plot.left(), y), pos2(plot.right(), y)],
            (1., Color32::from_rgb(50, 78, 98)),
        );
    }
    axis(
        pos2(plot.left() - 5., plot.top()),
        Align2::RIGHT_CENTER,
        top,
    );
    axis(
        pos2(plot.left() - 5., plot.bottom()),
        Align2::RIGHT_CENTER,
        "0",
    );
    axis(plot.left_bottom() + vec2(0., 4.), Align2::LEFT_TOP, left);
    axis(plot.right_bottom() + vec2(0., 4.), Align2::RIGHT_TOP, right);
    for (j, color) in [
        Color32::from_rgb(91, 230, 201),
        Color32::from_rgb(255, 192, 97),
    ]
    .into_iter()
    .enumerate()
    {
        let points: Vec<_> = values
            .iter()
            .enumerate()
            .map(|(i, v)| {
                pos2(
                    plot.left() + i as f32 / (values.len() - 1) as f32 * plot.width(),
                    plot.bottom()
                        - ((v[j] - range[0]) / (range[1] - range[0])) as f32 * plot.height(),
                )
            })
            .collect();
        if j == 0 {
            painter.add(egui::Shape::line(points, (2., color)));
        } else {
            painter.extend(egui::Shape::dashed_line(&points, (1.8, color), 5., 4.));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{
        Context, Event,
        accesskit::{Action, ActionRequest, TreeUpdate},
    };
    use meridian_project::studio::Document;

    #[test]
    fn add_layer_reopen_and_reject_stale_detector_power() {
        let ctx = Context::default();
        ctx.enable_accesskit();
        let mut state = State::default();
        let mut lens = Lens {
            lines: vec![[550., 1.]],
            ..Lens::default()
        };
        lens.rows[0].material = "1.5".into();
        let frame = |state: &mut State, lens: &mut Lens, events| -> TreeUpdate {
            let raw = egui::RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    vec2(770., 600.),
                )),
                focused: true,
                ..Default::default()
            };
            ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| show(ui, lens, 0, 0, 0, state));
            })
            .platform_output
            .accesskit_update
            .unwrap()
        };
        let power = |state: &State| {
            state
                .ray
                .as_ref()
                .unwrap()
                .output
                .as_ref()
                .unwrap()
                .ray
                .stokes[0]
        };
        let tree = frame(&mut state, &mut lens, vec![]);
        assert!((power(&state) - 0.96).abs() < 1e-12);
        let target = tree
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some("+ Layer"))
            .unwrap()
            .0;
        let add = Event::AccessKitActionRequest(ActionRequest {
            action: Action::Click,
            target,
            data: None,
        });
        frame(&mut state, &mut lens, vec![add]);
        assert_eq!(lens.rows[0].layers, [Layer::default()]);
        let expected = 1. - ((1.5 - 1.38_f64.powi(2)) / (1.5 + 1.38_f64.powi(2))).powi(2);
        assert!((power(&state) - expected).abs() < 1e-12);
        let saved = Document::new(lens).json().unwrap();
        let mut reopened = Document::parse(&saved).unwrap().lens;
        let mut next = State::default();
        frame(&mut next, &mut reopened, vec![]);
        assert_eq!(power(&state), power(&next));
        next.pupil = [1., 1.];
        frame(&mut next, &mut reopened, vec![]);
        assert!(next.ray.unwrap().output.is_err());
    }
}
