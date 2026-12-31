use super::*;
use egui::Grid;

fn number(value: Option<f64>) -> String {
    value.map_or_else(|| "—".into(), |v| format!("{v:.6}"))
}

pub(super) fn optimization(ui: &mut Ui, r: &opt::Report, s: &Settings, lens: &Lens) {
    ui.strong(format!(
        "{}   ·   {} evaluations   ·   {} rays per design",
        r.status, r.evaluations, r.best.rays
    ));
    let states = [&r.original, &r.initial, &r.best];
    Grid::new("merit-results").striped(true).show(ui, |ui| {
        for heading in ["Metric", "Original", "After focus", "Candidate"] {
            ui.strong(heading);
        }
        ui.end_row();
        let mut row = |label: &str, get: &dyn Fn(&opt::State) -> Option<f64>| {
            ui.label(label);
            for state in states {
                ui.monospace(number(get(state)));
            }
            ui.end_row();
        };
        row("Merit", &|v| Some(v.merit));
        row("All-field RMS (µm)", &|v| Some(v.rms_um));
        for (i, [angle, _]) in lens.fields.iter().enumerate() {
            row(&format!("RMS at {angle}° (µm)"), &|v| {
                Some(v.fields_um[i])
            });
        }
        row("EFL (mm)", &|v| v.efl_mm);
        row("Axial color (µm)", &|v| v.axial_color_um);
        row("Detector gap (mm)", &|v| Some(v.gap_mm));
        for (i, p) in s
            .parameters
            .iter()
            .filter(|p| p.variable(s.detector).is_some())
            .enumerate()
        {
            if !p.detector {
                row(&format!("{} (mm)", p.label()), &|v| Some(v.values_mm[i]));
            }
        }
    });
    ui.collapsing("Search history", |ui| {
        for step in &r.history {
            ui.monospace(format!(
                "{}    merit {:.7}    damping {:.2e}    {}",
                step.iteration,
                step.merit,
                step.damping,
                step.reason.as_deref().unwrap_or(if step.accepted {
                    "accepted"
                } else {
                    "rejected"
                })
            ));
        }
    });
}

pub(super) fn tolerance(ui: &mut Ui, r: &tol::Report, s: &Settings) {
    ui.strong(format!(
        "{} trials   ·   seed {}   ·   failed evaluations count against yield",
        r.trials.len(),
        s.seed
    ));
    Grid::new("tolerance-results").striped(true).show(ui, |ui| {
        for h in [
            "Detector",
            "Nominal (µm)",
            "Passed",
            "Invalid",
            "Yield",
            "Wilson 95%",
        ] {
            ui.strong(h);
        }
        ui.end_row();
        for (label, v, nominal) in [
            ("Fixed", &r.fixed, &r.nominal.fixed),
            ("Refocused", &r.compensated, &r.nominal.compensated),
        ] {
            ui.label(label);
            ui.monospace(number(nominal.rms_um));
            ui.monospace(v.passed.to_string());
            ui.monospace(v.failed.to_string());
            ui.monospace(format!("{:.1}%", v.yield_fraction * 100.));
            ui.monospace(format!(
                "{:.1}–{:.1}%",
                v.wilson95[0] * 100.,
                v.wilson95[1] * 100.
            ));
            ui.end_row();
        }
    });
    ui.strong("Local sensitivities");
    ui.small("RMS change (µm) per mm or index unit. Central differences at step h and h/2.");
    Grid::new("sensitivity-results")
        .striped(true)
        .show(ui, |ui| {
            for h in [
                "Parameter",
                "h",
                "Fixed h",
                "Fixed h/2",
                "Refocus h",
                "Refocus h/2",
            ] {
                ui.strong(h);
            }
            ui.end_row();
            for (p, v) in s
                .parameters
                .iter()
                .filter(|p| p.perturb && !p.detector)
                .zip(&r.sensitivities)
            {
                ui.label(p.label());
                ui.monospace(format!("{:.3e}", v.step));
                for x in [&v.fixed, &v.compensated] {
                    ui.monospace(number(x.coarse));
                    ui.monospace(number(x.fine));
                }
                ui.end_row();
                for error in [&v.fixed.failure, &v.compensated.failure]
                    .into_iter()
                    .flatten()
                {
                    ui.colored_label(ui.visuals().error_fg_color, error);
                    ui.end_row();
                }
            }
        });
    ui.collapsing("Trial details",|ui|{
        ui.small("Fixed RMS, refocused RMS (µm) and refocused gap (mm). Offsets follow the sensitivity table.");
        egui::ScrollArea::vertical().max_height(160.).show_rows(ui,ui.text_style_height(&egui::TextStyle::Monospace),r.trials.len(),|ui,range|{
            for i in range{
                let t=&r.trials[i];
                let failure=t.fixed.failure.as_ref().or(t.compensated.failure.as_ref());
                let offsets=t.offsets.iter().map(|x|format!("{x:+.4e}")).collect::<Vec<_>>().join("  ");
                let row=format!("#{}  {}   {}   {}   {}",i+1,number(t.fixed.rms_um),number(t.compensated.rms_um),
                    number(t.compensated.gap_mm),failure.map_or(offsets.as_str(),String::as_str));
                ui.add(egui::Label::new(egui::RichText::new(&row).monospace()).truncate()).on_hover_text(row);
            }
        });
    });
}
