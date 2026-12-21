//! Signed meridional probes from the same trace as the area spot.
use super::{
    SCOPE, Symbol, field_angle, legend, limit, pair_names, scale_label, short_name, spectrum_name,
};
use crate::study_job::Study;
use eframe::egui::{self, Align2, Color32 as Color, FontId, Pos2, Rect, RichText, Sense, Ui, vec2};
use meridian_project::{
    Design,
    comparison::{FieldReport, LineReport, Sample},
};
use std::ops::Range;

fn departure(line: &LineReport, probe: &Sample) -> Option<f64> {
    // A surviving marginal ray has no departure without this line's chief.
    line.chief.sensor_m?;
    probe.sensor_m?;
    probe.fan_y_m.filter(|v| v.is_finite())
}

// Never tighten the range when a color is hidden. None means that there
// are no valid probes, whereas Some(0.) is a measured zero departure.
fn extent(field: &FieldReport) -> Option<f64> {
    field
        .lines
        .iter()
        .flat_map(|line| line.fan.iter().filter_map(|p| departure(line, p)))
        .map(f64::abs)
        .reduce(f64::max)
}

fn stop_mm(m: f64) -> String {
    let mm = 1000. * m;
    if mm == 0. || (0.001..10000.).contains(&mm.abs()) {
        format!("{mm:.6}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .into()
    } else {
        format!("{mm:.3e}")
    }
}

// Signed values are in µm. Preserve small nonzero measurements and
// keep the table bounded for large prescription units.
fn signed_um(m: f64) -> String {
    let value = m * 1e6;
    if value == 0. {
        "0".into()
    } else if (1e-5..10000.).contains(&value.abs()) {
        format!("{value:+.6}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .into()
    } else {
        format!("{value:+.4e}")
    }
}

// A unique chief belongs to a wavelength. Never average ray
// directions when the view overlays different wavelengths.
fn chief_reading(lines: &[LineReport]) -> Option<String> {
    let [line] = lines else { return None };
    let Some(angle) = line.chief_image_angle_rad() else {
        return Some("unavailable".into());
    };
    let deg = angle.to_degrees();
    Some(if deg == 0. {
        "0°".into()
    } else if deg.abs() < 1e-6 {
        format!("{deg:+.4e}°")
    } else {
        format!("{deg:+.6}°")
    })
}

struct View<'a> {
    key: &'a Design,
    field: usize,
    selected: Range<usize>,
    isolated: bool,
    stop_m: f64,
    limit_m: Option<f64>,
}

impl View<'_> {
    fn range(&self) -> String {
        self.limit_m.map_or_else(
            || "Δy unavailable".into(),
            |v| format!("Δy ±{}", scale_label(v)),
        )
    }

    fn point(&self, grid: Rect, line: &LineReport, probe: &Sample) -> Option<Pos2> {
        let x = (probe.target_m[1] / self.stop_m) as f32;
        let y = (departure(line, probe)? / self.limit_m?) as f32;
        Some(grid.center() + vec2(x * grid.width(), -y * grid.height()) * 0.5)
    }

    fn panel(
        &self,
        ui: &mut Ui,
        study: &Study,
        role: &str,
        name: &str,
        height: f32,
        accent: Option<Color>,
    ) {
        let design = study.design();
        let report = &study.spots.report.fields[self.field];
        let selected = &report.lines[self.selected.clone()];
        let title = if let Some(color) = accent {
            super::detector_header(ui, role, design, color);
            name.to_owned()
        } else {
            format!("{role}   {name}")
        };
        ui.add(egui::Label::new(RichText::new(title).strong()).truncate())
            .on_hover_text(name);
        let (rect, info) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 6., SCOPE);

        let mut measured = 0;
        let mut blocked = 0;
        let mut unresolved = 0;
        let mut missing_chiefs = 0;
        let mut unresolved_chiefs = 0;
        for line in selected {
            if line.chief.sensor_m.is_none() {
                missing_chiefs += 1;
                unresolved_chiefs += usize::from(line.chief.unresolved());
                continue;
            }
            for probe in &line.fan {
                if departure(line, probe).is_some() {
                    measured += 1;
                } else if probe.unresolved() {
                    unresolved += 1;
                } else {
                    blocked += 1;
                }
            }
        }
        let mut status = if measured == 1 {
            "1 departure".to_string()
        } else {
            format!("{measured} departures")
        };
        if missing_chiefs > 0 {
            status.push_str(&format!(
                ". Chiefs blocked {}, unresolved {unresolved_chiefs}",
                missing_chiefs - unresolved_chiefs
            ));
        }
        if blocked + unresolved > 0 {
            status.push_str(&format!(
                ". Probes blocked {blocked}, unresolved {unresolved}"
            ));
        }
        let stop = stop_mm(self.stop_m);
        let chief = chief_reading(selected);
        info.widget_info(|| {
            let angle = field_angle(design.imaging().unwrap().fields[self.field].angle_deg);
            let spectrum = spectrum_name(design, self.key, self.selected.clone(), self.isolated);
            let direction = chief.as_deref().map_or_else(String::new,
                |value| format!(" Image-space chief angle {value}."));
            egui::WidgetInfo::labeled(egui::WidgetType::Image, ui.is_enabled(), format!(
                "{role} ray fan. {name}. Field {}, {angle}°. {spectrum}. Stop y ±{stop} mm. {}. {status}.{direction}",
                self.field + 1, self.range()))
        });
        let ink = Color::from_rgb(205, 224, 239);
        let text = |at, anchor, label: &str| {
            painter.text(at, anchor, label, FontId::monospace(12.), ink);
        };
        // Keep the graph and its scale fixed when isolating a color.
        // Reserve the left end of the top margin for the y-axis unit.
        if let Some(value) = chief {
            let at = rect.right_top() + vec2(-10., 13.);
            let label = format!("Chief angle  {value}");
            let label = painter.layout_no_wrap(label, FontId::proportional(12.), ink);
            painter.galley(at - vec2(label.size().x, label.size().y / 2.), label, ink);
            info.on_hover_text("Chief ray in image space, measured from +z toward +y. Moving only the detector leaves this angle unchanged.");
        }
        if let Some(half) = self.limit_m.filter(|_| measured > 0) {
            let ticks = [1., 0.5, 0., -0.5, -1.].map(|v| signed_um(v * half));
            let widest = ticks.iter().map(String::len).max().unwrap();
            let mut grid = rect.shrink2(vec2(14., 26.));
            grid.min.x += 7.5 * widest as f32;
            text(
                rect.left_top() + vec2(10., 13.),
                Align2::LEFT_CENTER,
                "Δy (µm)",
            );
            for (j, tick) in ticks.iter().enumerate() {
                let at = grid.left_top() + vec2(-8., j as f32 * 0.25 * grid.height());
                text(at, Align2::RIGHT_CENTER, tick);
            }
            for k in 0..=8 {
                let t = k as f32 / 8.;
                let x = grid.left() + grid.width() * t;
                let y = grid.top() + grid.height() * t;
                let color = if k == 4 {
                    Color::from_rgb(117, 151, 174)
                } else {
                    Color::from_rgb(34, 65, 84)
                };
                painter.hline(grid.x_range(), y, (1., color));
                painter.vline(x, grid.y_range(), (1., color));
            }
            for i in self.selected.clone() {
                let line = &report.lines[i];
                let symbol = Symbol::for_line(self.key, i);
                let mut previous = None;
                for sample in &line.fan {
                    let point = self.point(grid, line, sample);
                    if let Some(to) = point {
                        if let Some(from) = previous {
                            painter.line_segment([from, to], (1.6, symbol.ink()));
                        }
                        symbol.draw(&painter, to, 3.1, false);
                    }
                    // Reset on a missing probe. Never bridge a blocked interval.
                    previous = point;
                }
            }
            let bottom = grid.bottom() + 13.;
            if grid.width() > 16. * (stop.len() + 1) as f32 {
                text(
                    egui::pos2(grid.left(), bottom),
                    Align2::LEFT_CENTER,
                    &format!("−{stop}"),
                );
                text(
                    egui::pos2(grid.right(), bottom),
                    Align2::RIGHT_CENTER,
                    &format!("+{stop}"),
                );
            } else {
                text(
                    egui::pos2(grid.center().x, bottom),
                    Align2::CENTER_CENTER,
                    "stop y (mm)",
                );
            }
            if grid.width() > 110. + 15. * stop.len() as f32 {
                text(
                    egui::pos2(grid.center().x, bottom),
                    Align2::CENTER_CENTER,
                    "stop y (mm)",
                );
            }
        } else {
            let reason = if missing_chiefs == selected.len() {
                "No chief reference"
            } else if measured == 0 {
                "No valid probes"
            } else {
                "Scale unavailable"
            };
            text(rect.center(), Align2::CENTER_CENTER, reason);
        }
        ui.label(RichText::new(status).size(13.));
        if let [line] = selected {
            egui::CollapsingHeader::new("Inspect samples")
                .id_salt(role)
                .show(ui, |ui| {
                    egui::Grid::new(("fan-samples", role))
                        .striped(true)
                        .show(ui, |ui| {
                            ui.strong("Stop y (mm)");
                            ui.strong("Δy (µm)");
                            ui.end_row();
                            for probe in &line.fan {
                                ui.monospace(stop_mm(probe.target_m[1]))
                                    .on_hover_text(format!("{:?} m", probe.target_m[1]));
                                if let Some(value) = departure(line, probe) {
                                    ui.monospace(signed_um(value))
                                        .on_hover_text(format!("{value:?} m"));
                                } else if line.chief.sensor_m.is_none() {
                                    ui.label("No chief").on_hover_text(line.chief.status());
                                } else {
                                    ui.label(if probe.unresolved() {
                                        "Unresolved"
                                    } else {
                                        "Blocked"
                                    })
                                    .on_hover_text(probe.status());
                                }
                                ui.end_row();
                            }
                        });
                });
        }
    }
}

pub(crate) fn show(
    ui: &mut Ui,
    study: &Study,
    reference: Option<&Study>,
    field: usize,
    line: Option<usize>,
    materials: &str,
) {
    let key = study.design();
    let selected = line.map_or(0..key.wavelengths().len(), |i| i..i + 1);
    let studies = std::iter::once(study).chain(reference);
    let view = View {
        key,
        field,
        selected,
        isolated: line.is_some(),
        stop_m: studies
            .clone()
            .map(|s| s.design().beam_diameter_m() * 0.5)
            .fold(0., f64::max),
        limit_m: studies
            .filter_map(|s| extent(&s.spots.report.fields[field]))
            .reduce(f64::max)
            .and_then(limit),
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Ray fan").size(18.).strong());
        if reference.is_some() {
            ui.label("Shared scale");
        }
        ui.separator();
        ui.label(format!("Stop y ±{} mm", stop_mm(view.stop_m)));
        ui.separator();
        ui.label(view.range());
    });
    legend(ui, key, view.selected.clone(), None);
    // In the smallest window leave room for the paired detector labels
    // and the stop coordinates at the bottom of both diagrams.
    let height = if reference.is_some() && ui.available_width() < 620. {
        196.
    } else {
        (ui.available_height() - 128.).clamp(210., 440.)
    };
    if let Some(other) = reference {
        let [a, b] = pair_names(other.design(), key);
        let [blue, teal] = super::pair_colors(ui);
        ui.columns(2, |cols| {
            view.panel(&mut cols[0], other, "Reference", &a, height, Some(blue));
            view.panel(&mut cols[1], study, "Current", &b, height, Some(teal));
        });
    } else {
        let mut name = short_name(&key.prescription().name);
        if !materials.is_empty() {
            name = format!("{materials} · {name}");
        }
        view.panel(ui, study, "Current", &name, height, None);
    }
    let hint = if view.selected.len() > 1 {
        "Select one wavelength for chief angle and samples."
    } else {
        "Chief angle runs from +z toward +y in image space."
    };
    ui.label(format!(
        "Δy = detector y − chief y per line. Positive up. Stop x = 0. {hint}"
    ));
}

#[cfg(test)]
mod tests;
