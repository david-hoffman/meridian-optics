use super::*;
use egui::{DragValue, Grid};

pub(super) fn show(ui: &mut Ui, s: &mut Session, lens: &mut Lens) {
    let before = s.settings.clone();
    let busy = s.job.is_some();
    let mut run = false;
    let mut apply = false;
    let mut clear = false;
    ui.horizontal_wrapped(|ui| {
        ui.add_enabled_ui(!busy, |ui| {
            ui.selectable_value(&mut s.settings.mode, Mode::Optimize, "Optimize");
            ui.selectable_value(&mut s.settings.mode, Mode::Tolerance, "Tolerance");
        });
        ui.separator();
        if busy {
            ui.spinner();
            clear = ui.button("Cancel").clicked();
        } else {
            let action = match s.settings.mode {
                Mode::Optimize => "Run optimization",
                Mode::Tolerance => "Run trials",
            };
            run = ui.button(action).clicked();
            if s.result.is_some() {
                clear = ui.button("Discard").clicked();
            }
        }
        ui.weak("Working copy   ·   32 × 16 rays per field and line");
    });
    if before.mode == s.settings.mode
        && let Some(result) = &s.result
    {
        ui.group(|ui| match result {
            Ok(Output::Optimization(r, _)) => {
                report::optimization(ui, r, &s.settings, lens);
                apply = ui
                    .add_enabled(
                        r.best.merit < r.original.merit,
                        egui::Button::new("Apply candidate"),
                    )
                    .clicked();
            }
            Ok(Output::Tolerance(r)) => report::tolerance(ui, r, &s.settings),
            Err(e) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
        });
    }
    ui.add_enabled_ui(!busy, |ui| {
        match s.settings.mode {
            Mode::Optimize => optimization(ui, &mut s.settings, &s.doc),
            Mode::Tolerance => tolerance(ui, &mut s.settings),
        }
        parameters(ui, &mut s.settings);
    });
    if clear || before != s.settings {
        s.clear();
        ui.ctx().request_repaint();
    } else if apply {
        s.apply(lens);
    }
    if run {
        s.start(ui.ctx().clone())
    }
}

fn value(ui: &mut Ui, v: &mut f64, speed: f64) {
    ui.add(super::super::exact(v).speed(speed).max_decimals(9));
}

fn optimization(ui: &mut Ui, s: &mut Settings, doc: &Document) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Detector");
        ui.selectable_value(&mut s.detector, Detector::Rms, "RMS focus");
        ui.selectable_value(&mut s.detector, Detector::Paraxial, "Paraxial");
        ui.selectable_value(&mut s.detector, Detector::Manual, "Manual");
        if s.detector != Detector::Manual {
            ui.label("Gap bounds (mm)");
            value(ui, &mut s.focus[0], 0.1);
            value(ui, &mut s.focus[1], 0.1);
        }
        ui.label("Attempts");
        ui.add(DragValue::new(&mut s.iterations).range(1..=100));
    });
    ui.strong("Merit function");
    ui.small(format!(
        "Sum of weight × ((value − target) / scale)². Reference {:.4} nm. Color is short minus long paraxial back focus.",
        doc.lens.lines[doc.line][0]
    ));
    Grid::new("goals").striped(true).show(ui, |ui| {
        for heading in ["Operand", "Target", "Scale", "Weight"] {
            ui.strong(heading);
        }
        ui.end_row();
        for goal in &mut s.goals {
            let label = match goal.metric {
                opt::Metric::RmsUm => "All-field RMS (µm)".into(),
                opt::Metric::FieldRmsUm => {
                    format!("RMS at {}° (µm)", doc.lens.fields[doc.field][0])
                }
                opt::Metric::EflMm => "Effective focal length (mm)".into(),
                opt::Metric::AxialColorUm => "Axial color (µm)".into(),
            };
            ui.checkbox(&mut goal.enabled, label);
            value(ui, &mut goal.target, 0.1);
            value(ui, &mut goal.scale, 0.05);
            value(ui, &mut goal.weight, 0.05);
            ui.end_row();
        }
    });
}

fn tolerance(ui: &mut Ui, s: &mut Settings) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Trials");
        ui.add(DragValue::new(&mut s.trials).range(1..=10_000));
        ui.label("Seed");
        ui.add(DragValue::new(&mut s.seed));
        ui.label("RMS limit (µm)");
        value(ui, &mut s.limit_um, 0.1);
        ui.label("Detector travel ± (mm)");
        value(ui, &mut s.travel_mm, 0.01);
    });
    ui.small("Compare the saved gap with bounded RMS refocus. Independent uniform errors. Index shifts apply to every wavelength.");
}

fn parameters(ui: &mut Ui, s: &mut Settings) {
    ui.separator();
    let optimize = s.mode == Mode::Optimize;
    if optimize {
        ui.strong("Variables");
        ui.small("Select 1–16. Include the current value, keep gaps positive and preserve radius signs. Manual allows a variable detector gap.");
    } else {
        ui.strong("Fabrication errors");
        ui.small("Select 1–64. Give half-widths in mm or refractive index units. Nominal indices use the selected line.");
    }
    Grid::new(("parameters", optimize))
        .striped(true)
        .show(ui, |ui| {
            ui.strong("Parameter");
            ui.strong("Nominal");
            if optimize {
                ui.strong("Lower (mm)");
                ui.strong("Upper (mm)");
            } else {
                ui.strong("Half-width (±)");
            }
            ui.end_row();
            for p in &mut s.parameters {
                if optimize
                    && (p.kind == tol::Kind::Index
                        || (p.detector && s.detector != Detector::Manual))
                    || !optimize && p.detector
                {
                    continue;
                }
                let label = p.label();
                ui.checkbox(
                    if optimize {
                        &mut p.vary
                    } else {
                        &mut p.perturb
                    },
                    label,
                );
                ui.monospace(format!("{:.6}", p.base));
                if optimize {
                    for v in &mut p.bounds {
                        value(ui, v, 0.01)
                    }
                } else {
                    let step = if p.kind == tol::Kind::Index {
                        0.00001
                    } else {
                        0.001
                    };
                    value(ui, &mut p.half_width, step);
                }
                ui.end_row();
            }
        });
}
