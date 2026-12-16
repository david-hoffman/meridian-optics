//! Geometric detector spots at one field. Use the same origin and scale
//! through wavelength changes. Only the marks may be subsampled.
use eframe::egui::{
    self, Align, Align2, Color32 as Color, FontId, Layout, Painter, Pos2, Rect, RichText, Sense,
    Shape, Ui, vec2,
};
use meridian_core::{glass, imaging::Analysis, spot::Spot};
use meridian_project::{
    Design,
    comparison::{Comparison, MAX_COMBINATIONS},
    job::JobError,
};
use std::sync::Arc;

const MARKS: usize = 4096;
const _: () = assert!(MARKS >= MAX_COMBINATIONS);
const SCOPE: Color = Color::from_rgb(13, 34, 52);

pub(crate) struct Spots {
    pub(crate) report: Arc<Comparison>,
    fields: Vec<Field>,
}

struct Field {
    lines: Vec<Layer>,
    hits: usize,
    extent_m: f64,
}

struct Layer {
    hits: usize,
    extent_m: f64,
    // Indices into the immutable area samples. None reuses the single-line set.
    single: Vec<u32>,
    overlay: Option<Vec<u32>>,
}

// One hit per equal-population stratum in launch order. Vary position
// deterministically within each stratum to avoid sampling a fixed azimuth.
fn stratified(hits: &[u32], n: usize) -> Vec<u32> {
    let mut state = 0x6756_596d_u64;
    let mut from = 0;
    (1..=n)
        .map(|i| {
            let to = (i as u64 * hits.len() as u64 / n as u64) as usize;
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let pick = from + ((state >> 32) as usize % (to - from));
            from = to;
            hits[pick]
        })
        .collect()
}

fn offset([x, y]: [f64; 2], [cx, cy]: [f64; 2]) -> [f64; 2] {
    [x - cx, y - cy]
}

fn extent(p: [f64; 2], origin: [f64; 2]) -> f64 {
    let [x, y] = offset(p, origin);
    x.abs().max(y.abs())
}

/// Compute extents from *all* transmitted area samples and all RMS rings
/// on the analysis worker. A registered ray with zero detector offset is
/// still a hit. Chief and fan probes never contribute.
pub(crate) fn prepare(
    report: Arc<Comparison>,
    check: &dyn Fn() -> Result<(), JobError>,
) -> Result<Spots, JobError> {
    let mut fields = Vec::with_capacity(report.fields.len());
    for field in &report.fields {
        let combined = field.combined.and_then(|a| a.spot.current);
        let mut view = Field {
            lines: Vec::with_capacity(field.lines.len()),
            hits: 0,
            extent_m: combined.map_or(0., |s| s.rms_radius_m),
        };
        let mut active = 0;
        for line in &field.lines {
            check()?;
            let spot = line.metrics.and_then(|a| a.spot.current);
            let origin = combined.or(spot).map(|s| s.centroid_m);
            let mut layer = Layer {
                hits: 0,
                extent_m: 0.,
                single: Vec::new(),
                overlay: None,
            };
            if let (Some(s), Some(o)) = (spot, origin) {
                layer.extent_m = extent(s.centroid_m, o) + s.rms_radius_m;
            }
            for (i, sample) in line.samples.iter().enumerate() {
                if i % MARKS == 0 {
                    check()?;
                }
                if let Some(p) = sample.sensor_m {
                    layer.hits += 1;
                    if let Some(o) = origin {
                        layer.extent_m = layer.extent_m.max(extent(p, o));
                        layer.single.push(i as u32);
                    }
                }
            }
            active += usize::from(layer.hits > 0);
            view.hits += layer.hits;
            view.extent_m = view.extent_m.max(layer.extent_m);
            view.lines.push(layer);
        }
        // Reserve one mark per nonempty line. Apportion the rest by
        // transmitted sample count. Weights affect metrics, not symbol area.
        for layer in &mut view.lines {
            check()?;
            let n = layer.single.len();
            if combined.is_some() && view.hits > MARKS && n > 0 {
                let share = 1 + ((MARKS - active) as u64 * n as u64 / view.hits as u64) as usize;
                if share < n.min(MARKS) {
                    layer.overlay = Some(stratified(&layer.single, share));
                }
            }
            if n > MARKS {
                layer.single = stratified(&layer.single, MARKS);
            }
        }
        fields.push(view);
    }
    check()?;
    Ok(Spots { report, fields })
}

// Choose an outward-rounded axis including space for the outermost mark.
// A point image gets a finite window, without changing its true RMS.
fn limit(extent_m: f64) -> Option<f64> {
    if extent_m == 0. {
        return Some(1e-6);
    }
    let needed = extent_m * 1.05;
    let decade = 10_f64.powf(needed.log10().floor());
    [1., 1.25, 1.5, 2., 2.5, 3., 4., 5., 6., 8., 10., 12.5]
        .into_iter()
        .map(|m| m * decade)
        .find(|v| *v >= needed && v.is_finite())
}

struct Axes {
    square: Rect,
    origin_m: [f64; 2],
    limit_m: f64,
}
impl Axes {
    fn point(&self, p: [f64; 2]) -> Pos2 {
        let [x, y] = offset(p, self.origin_m);
        let half = self.square.width() * 0.5;
        self.square.center() + vec2((x / self.limit_m) as f32, -(y / self.limit_m) as f32) * half
    }
    fn radius(&self, r_m: f64) -> f32 {
        (r_m / self.limit_m) as f32 * (self.square.width() * 0.5)
    }
}

fn distance(m: f64) -> String {
    let um = m * 1e6;
    if !um.is_finite() {
        format!("{m:.3e} m")
    } else if um == 0. {
        "0 µm".into()
    } else if (0.1..10000.).contains(&um) {
        format!(
            "{} µm",
            format!("{um:.3}")
                .trim_end_matches('0')
                .trim_end_matches('.')
        )
    } else {
        format!("{um:.3e} µm")
    }
}

// The calibrated endpoints and quarter steps may have more decimals
// than a rounded metric (for example a 1.25 µm window has 0.3125 µm steps).
fn scale_label(m: f64) -> String {
    let um = m * 1e6;
    if (0.1..10000.).contains(&um) {
        format!(
            "{} µm",
            format!("{um:.5}")
                .trim_end_matches('0')
                .trim_end_matches('.')
        )
    } else {
        distance(m)
    }
}

fn percent(f: f64) -> String {
    // Preserve the distinction between almost all/none and exactly all/none.
    let reading = format!("{:.2}%", 100. * f);
    match reading.as_str() {
        "0.00%" if f > 0. => "<0.01%".into(),
        "100.00%" if f < 1. => ">99.99%".into(),
        _ => reading,
    }
}

pub(super) fn wavelength(design: &Design, i: usize) -> String {
    let metres = design.wavelengths()[i].value;
    let nm = metres * 1e9;
    if !nm.is_finite() {
        format!("{metres:.2e} m")
    } else if (1e-3..1e4).contains(&nm) {
        format!("{nm:.4} nm")
    } else {
        format!("{nm:.2e} nm")
    }
}

// Only a unique standard line may claim its letter and marker. Allow for
// conversion to SI, but disambiguate every line sharing its displayed value.
fn standard(design: &Design, i: usize) -> Option<usize> {
    let lines = design.wavelengths();
    let value = lines[i].value;
    let id = [glass::F_M, glass::D_M, glass::C_M]
        .iter()
        .position(|v| (v - value).abs() <= 4. * f64::EPSILON * value)?;
    // Search backwards first. For repeated candidates the previous match
    // stops each scan, keeping a pass over the full spectrum linear.
    let ambiguous = (0..i).rev().chain(i + 1..lines.len()).any(|j| {
        (value - lines[j].value).abs() < 1e-13 && wavelength(design, j) == wavelength(design, i)
    });
    (!ambiguous).then_some(id)
}

pub(super) fn line_label(design: &Design, i: usize) -> String {
    match standard(design, i) {
        Some(0) => "F".into(),
        Some(1) => "d".into(),
        Some(2) => "C".into(),
        _ => format!("#{}", i + 1),
    }
}

// Categorical colors, not an RGB simulation. Keep the F, d and C symbols
// consistent with Comparison.html even if the design changes line order.
#[derive(Clone, Copy)]
struct Symbol(usize);

impl Symbol {
    fn for_line(design: &Design, i: usize) -> Self {
        Self(standard(design, i).unwrap_or(3 + i % 46))
    }

    fn draw(self, p: &Painter, c: Pos2, r: f32, legend: bool) {
        const COLORS: [Color; 7] = [
            Color::from_rgb(85, 193, 255),
            Color::from_rgb(112, 239, 185),
            Color::from_rgb(255, 140, 117),
            Color::from_rgb(255, 210, 99),
            Color::from_rgb(218, 164, 255),
            Color::from_rgb(250, 151, 211),
            Color::from_rgb(145, 232, 237),
        ];
        // Cycle through the other 46 symbol/color pairs for nonstandard lines.
        let shape = self.0 % 7;
        let ink = COLORS[(shape + self.0 / 7) % 7];
        if legend {
            p.rect_filled(Rect::from_center_size(c, vec2(20., 20.)), 5., SCOPE);
        }
        match shape {
            0 => {
                p.circle_filled(c, r, ink);
            }
            1 => {
                p.add(Shape::convex_polygon(
                    vec![
                        c - vec2(0., r),
                        c + vec2(r, 0.),
                        c + vec2(0., r),
                        c - vec2(r, 0.),
                    ],
                    ink,
                    egui::Stroke::NONE,
                ));
            }
            2 | 4 => {
                let h = if shape == 2 { r } else { -r };
                p.add(Shape::convex_polygon(
                    vec![
                        c - vec2(0., h),
                        c + vec2(r, h * 0.75),
                        c + vec2(-r, h * 0.75),
                    ],
                    ink,
                    egui::Stroke::NONE,
                ));
            }
            3 => {
                p.rect_filled(Rect::from_center_size(c, vec2(1.7 * r, 1.7 * r)), 0., ink);
            }
            _ => {
                let v = if shape == 5 {
                    vec2(r, 0.)
                } else {
                    vec2(r, r) * 0.8
                };
                for d in [v, v.rot90()] {
                    p.line_segment([c - d, c + d], (1.3, ink));
                }
            }
        }
    }
}

fn grid(p: &Painter, square: Rect) {
    let a = square.left_top();
    for i in 0..=8 {
        let stroke = if i == 4 {
            (1., Color::from_rgb(95, 139, 162))
        } else {
            (0.8, Color::from_rgb(38, 68, 90))
        };
        let dx = square.width() * i as f32 / 8.;
        p.vline(a.x + dx, square.y_range(), stroke);
        p.hline(square.x_range(), a.y + dx, stroke);
    }
    let ink = Color::from_rgb(195, 218, 235);
    p.text(
        square.center_top() - vec2(0., 1.),
        Align2::CENTER_BOTTOM,
        "+y",
        FontId::proportional(12.),
        ink,
    );
    p.text(
        square.right_center() + vec2(1., 0.),
        Align2::LEFT_CENTER,
        "+x",
        FontId::proportional(12.),
        ink,
    );
}

fn circle(p: &Painter, axes: &Axes, spot: Spot) {
    let center = axes.point(spot.centroid_m);
    let radius = axes.radius(spot.rms_radius_m);
    if radius > 0. {
        let points: Vec<_> = (0..=128)
            .map(|i| center + egui::Vec2::angled(i as f32 * std::f32::consts::TAU / 128.) * radius)
            .collect();
        p.extend(Shape::dashed_line(&points, (1.2, Color::WHITE), 4., 3.));
    }
}

fn metric(ui: &mut Ui, name: &str, reading: impl Into<String>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(name).size(13.));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(reading.into()).monospace().size(13.));
        });
    });
}

fn legend_item(ui: &mut Ui, design: &Design, i: usize, side: Option<&Field>) {
    let (r, _) = ui.allocate_exact_size(vec2(20., 20.), Sense::hover());
    let symbol = Symbol::for_line(design, i);
    symbol.draw(ui.painter(), r.center(), 5., true);
    let label = line_label(design, i);
    let value = wavelength(design, i);
    ui.add(egui::Label::new(RichText::new(format!("{label}  {value}")).size(13.)).truncate())
        .on_hover_text(format!(
            "Line {} · {:?} m · Weight {:?}",
            i + 1,
            design.wavelengths()[i].value,
            design.wavelengths()[i].weight
        ));
    if let Some(field) = side
        && ui.available_width() > 87.
    {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(format!("{} hits", field.lines[i].hits)).size(12.));
        });
    }
}

fn legend(ui: &mut Ui, design: &Design, indices: std::ops::Range<usize>, side: Option<&Field>) {
    let columns = if side.is_some() {
        1
    } else {
        ((ui.available_width() / 143.).floor() as usize).clamp(1, indices.len())
    };
    let n = indices.len().div_ceil(columns);
    let start = indices.start;
    let stop = indices.end;
    let height = if side.is_some() {
        ui.available_height().max(25.)
    } else {
        50.
    };
    let mut scroll = egui::ScrollArea::vertical();
    if n as f32 * (22. + ui.spacing().item_spacing.y) - ui.spacing().item_spacing.y > height {
        ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        scroll =
            scroll.scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible);
    }
    scroll
        .id_salt(("spectral-legend", indices.start, indices.len()))
        .min_scrolled_height(22.)
        .max_height(height)
        .show_rows(ui, 22., n, |ui, rows| {
            for row in rows {
                ui.horizontal(|ui| {
                    let width = (ui.available_width()
                        - ui.spacing().item_spacing.x * (columns - 1) as f32)
                        / columns as f32;
                    for i in start + row * columns..stop.min(start + (row + 1) * columns) {
                        ui.allocate_ui_with_layout(
                            vec2(width, 22.),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                legend_item(ui, design, i, side);
                            },
                        );
                    }
                });
            }
        });
}

struct Readings {
    metrics: Option<Analysis>,
    transmission: String,
    unresolved: f64,
    hits: usize,
    drawn: usize,
}

impl Readings {
    fn show(self, data: &mut Ui, secondary: Color, grid: Option<f64>) {
        let Self {
            metrics,
            transmission,
            unresolved,
            hits,
            drawn,
        } = self;
        let spot = metrics.and_then(|m| m.spot.current);
        let side = data.available_height();
        let sidebar = data.available_width();
        let accent = if data.visuals().dark_mode {
            Color::from_rgb(105, 242, 209)
        } else {
            Color::from_rgb(8, 119, 109)
        };
        data.label(RichText::new("RMS radius").size(13.).color(secondary));
        let value = spot.map_or_else(|| "Unavailable".into(), |s| distance(s.rms_radius_m));
        let size = if value.len() > 13 {
            17.
        } else if sidebar < 200. {
            22.
        } else {
            28.
        };
        data.label(RichText::new(value).size(size).color(accent).strong());
        data.separator();
        let radius = |r: Option<f64>| r.map_or_else(|| "—".into(), distance);
        metric(data, "EE50 radius", radius(metrics.and_then(|a| a.ee50_m)));
        metric(data, "EE80 radius", radius(metrics.and_then(|a| a.ee80_m)));
        data.separator();
        metric(data, "Transmission", transmission);
        metric(data, "Unresolved", percent(unresolved));
        if side > 235. {
            data.separator();
        }
        if let Some(half) = grid
            && side >= 260.
        {
            metric(data, "Grid step", scale_label(half / 4.));
        }
        data.label(
            RichText::new(format!("{drawn} of {hits} hits shown"))
                .size(13.)
                .color(secondary),
        );
        if drawn < hits && drawn != 0 && side > 260. {
            data.label(
                RichText::new("Metrics use all samples")
                    .size(12.)
                    .color(secondary),
            );
        }
    }
}

fn note(
    message: Option<&str>,
    unresolved: f64,
    origin_label: &str,
    spot: Option<Spot>,
    n: usize,
) -> String {
    let note = if let Some(problem) = message {
        if unresolved > 0. {
            "Some samples remain unresolved. Check each wavelength."
        } else if spot.is_none() {
            "No transmitted area samples at this setting."
        } else {
            problem
        }
    } else {
        origin_label
    };
    if message.is_some() {
        note.to_string()
    } else if spot.is_some_and(|s| s.rms_radius_m == 0.) {
        format!("Origin at {note}")
    } else if n > 46 {
        "Combined centroid   ·   Dashed RMS ring   ·   Symbols repeat".into()
    } else {
        format!("Origin at {note}   ·   Dashed circle shows RMS radius")
    }
}

pub(crate) fn show(ui: &mut Ui, design: &Design, spots: &Spots, field: usize, line: Option<usize>) {
    let Some(report) = spots.report.fields.get(field) else {
        return;
    };
    let view = &spots.fields[field];
    if report.lines.is_empty()
        || report.lines.len() != design.wavelengths().len()
        || line.is_some_and(|i| i >= report.lines.len())
    {
        return;
    }
    let selected = line.map_or(0..report.lines.len(), |i| i..i + 1);
    let combined = report.combined.and_then(|a| a.spot.current);
    let (metrics, flux, unresolved, hits) = if let Some(i) = line {
        let l = &report.lines[i];
        (
            l.metrics,
            l.valid_flux,
            l.unresolved_flux,
            view.lines[i].hits,
        )
    } else {
        (
            report.combined,
            report.valid_flux,
            report.unresolved_flux,
            view.hits,
        )
    };
    let spot = metrics.and_then(|m| m.spot.current);
    let origin = combined.or(spot).map(|s| s.centroid_m);
    let limit_m = limit(
        if combined.is_none()
            && let Some(i) = line
        {
            view.lines[i].extent_m
        } else {
            view.extent_m
        },
    );
    let message = if unresolved > 0. || metrics.is_none() {
        Some("Unresolved samples")
    } else if spot.is_none() {
        Some("No rays reached the detector")
    } else if limit_m.is_none() {
        Some("Outside plotting range")
    } else {
        None
    };
    let marks = |i: usize| {
        let layer = &view.lines[i];
        if line.is_none() {
            layer.overlay.as_ref().unwrap_or(&layer.single)
        } else {
            &layer.single
        }
    };
    let drawn: usize = if message.is_none() {
        selected.clone().map(|i| marks(i).len()).sum()
    } else {
        0
    };
    let width = ui.available_width();
    let height = ui.available_height();
    let dark = ui.visuals().dark_mode;
    let secondary = if dark {
        Color::from_rgb(178, 199, 216)
    } else {
        Color::from_rgb(75, 100, 120)
    };
    let status = message.map_or_else(
        || format!("±{} on both axes", scale_label(limit_m.unwrap())),
        |_| "Image unavailable".to_owned(),
    );
    let wide = width >= 620. && height >= 385.;
    let legend_h = if wide {
        0.
    } else if report.lines.len() > (width / 143.).floor() as usize {
        56.
    } else {
        28.
    };
    let side = (width - if wide { 243. } else { 182. })
        .min(height - legend_h - 61.)
        .max(190.);
    let sidebar = (width - side - 16.).min(340.);
    let indent = (width - side - sidebar - 16.).max(0.) * 0.5;
    ui.with_layout(Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().interact_size.y = 18.;
        ui.spacing_mut().item_spacing.y = 6.;
        ui.horizontal(|ui| {
            ui.add_space(indent);
            ui.label(RichText::new("Geometric spot").size(18.).strong());
            if selected.len() > 3 {
                ui.label(
                    RichText::new(format!("{} lines", selected.len()))
                        .size(13.)
                        .color(secondary),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(indent);
                ui.label(RichText::new(&status).size(13.).color(secondary));
            });
        });
        let (body, _) = ui.allocate_exact_size(vec2(width, side), Sense::hover());
        let chart = Rect::from_min_size(body.min + vec2(indent, 0.), vec2(side, side));
        let p = ui.painter().with_clip_rect(chart.intersect(ui.clip_rect()));
        p.rect_filled(chart, 6., SCOPE);
        let origin_label = if combined.is_some() {
            "the combined centroid"
        } else {
            "this line’s centroid"
        };
        let info = ui.interact(chart, ui.id().with("spectral-spot"), Sense::hover());
        info.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Image,
                true,
                format!(
                    "Geometric spot. {}. {drawn} marks from {hits} detector hits.",
                    message.unwrap_or(&status)
                ),
            )
        });
        if let Some(text) = message {
            p.text(
                chart.center(),
                Align2::CENTER_CENTER,
                text,
                FontId::proportional(13.),
                Color::WHITE,
            );
        } else if let (Some(origin_m), Some(limit_m), Some(current)) = (origin, limit_m, spot) {
            let axes = Axes {
                origin_m,
                limit_m,
                square: chart.shrink(19.),
            };
            grid(&p, axes.square);
            let r = if drawn < 150 {
                3.3
            } else if drawn < 1000 {
                2.15
            } else {
                1.65
            };
            for i in selected.clone() {
                let symbol = Symbol::for_line(design, i);
                for &j in marks(i) {
                    if let Some(xy) = report.lines[i].samples[j as usize].sensor_m {
                        symbol.draw(&p, axes.point(xy), r, false);
                    }
                }
            }
            circle(&p, &axes, current);
        }
        let rect = Rect::from_min_size(chart.right_top() + vec2(16., 0.), vec2(sidebar, side));
        let mut data = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::top_down(Align::Min)),
        );
        data.spacing_mut().item_spacing.y = if side < 250. || (wide && side < 375.) {
            3.
        } else {
            7.
        };
        // A line with very small weight can be lost even if the weighted
        // transmitted fraction rounds to exactly one.
        let lost = report.lines[selected.clone()]
            .iter()
            .any(|l| l.valid_flux < 1.);
        let transmission = if lost && flux >= 1. {
            ">99.99%".to_owned()
        } else {
            percent(flux)
        };
        let readings = Readings {
            metrics,
            transmission,
            unresolved,
            hits,
            drawn,
        };
        readings.show(&mut data, secondary, limit_m.filter(|_| message.is_none()));
        let selected_count = selected.len();
        if wide {
            data.separator();
            legend(&mut data, design, selected, Some(view));
        } else {
            legend(ui, design, selected, None);
        }
        let caption = note(message, unresolved, origin_label, spot, selected_count);
        ui.horizontal(|ui| {
            ui.add_space(indent);
            ui.label(RichText::new(caption).size(13.).color(secondary));
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, sync::atomic::AtomicBool};

    fn achromat() -> Design {
        Design::load(include_str!("../../../examples/achromat.json"), 1).unwrap()
    }

    fn scene(design: &Design) -> Spots {
        let report = design.compare(&AtomicBool::new(false)).unwrap();
        prepare(Arc::new(report), &|| Ok(())).unwrap()
    }

    #[test]
    fn close_and_repeated_standard_lines_get_individual_ids_and_marks() {
        let d = achromat();
        let mut p = d.prescription().clone();
        assert_eq!([0, 1, 2].map(|i| line_label(&d, i)), ["F", "d", "C"]);
        assert_eq!(wavelength(&d, 0), "486.1327 nm");
        let [f, d, c] = [0, 1, 2].map(|i| p.wavelengths[i]);
        let mut adjacent = d;
        adjacent.value = d.value.next_up();
        let mut close = f;
        close.value += 0.00001;
        p.wavelengths = vec![d, f, c, close, adjacent, f];
        let design = Design::compile(p, 1).unwrap();
        assert_eq!(
            [0, 1, 2, 3, 4, 5].map(|i| line_label(&design, i)),
            ["#1", "#2", "C", "#4", "#5", "#6"]
        );
        for (i, j) in [(0, 4), (1, 3), (1, 5)] {
            assert_eq!(wavelength(&design, i), wavelength(&design, j));
            assert_ne!(
                Symbol::for_line(&design, i).0,
                Symbol::for_line(&design, j).0
            );
        }
    }

    #[test]
    fn percentages_respect_small_losses_and_nonzero_transmission() {
        assert_eq!(percent(0.), "0.00%");
        assert_eq!(percent(0_f64.next_up()), "<0.01%");
        assert_eq!(percent(0.00006), "0.01%");
        assert_eq!(percent(0.99994), "99.99%");
        assert_eq!(percent(1_f64.next_down()), ">99.99%");
        assert_eq!(percent(1.), "100.00%");
    }

    #[test]
    fn full_field_fits_each_displaced_ring_and_preserves_signed_distances() {
        let d = achromat();
        let spots = scene(&d);
        let f = &spots.report.fields[3];
        let origin_m = f.combined.unwrap().spot.current.unwrap().centroid_m;
        let limit_m = limit(spots.fields[3].extent_m).unwrap();
        let square = Rect::from_center_size(egui::pos2(201., 201.), vec2(400., 400.));
        let axes = Axes {
            origin_m,
            limit_m,
            square,
        };
        assert_eq!(axes.point(origin_m), square.center());
        let [x, y] = origin_m;
        let dx = axes.point([x + limit_m, y]) - square.center();
        let dy = axes.point([x, y + limit_m]) - square.center();
        assert_eq!(dx, vec2(200., 0.));
        assert_eq!(dy, vec2(0., -200.));
        for line in &f.lines {
            let spot = line.metrics.unwrap().spot.current.unwrap();
            let center = axes.point(spot.centroid_m);
            assert_ne!(center, square.center());
            let radius = axes.radius(spot.rms_radius_m);
            assert!(square.contains_rect(Rect::from_center_size(
                center,
                vec2(2. * radius, 2. * radius)
            )));
            assert!(
                line.samples
                    .iter()
                    .all(|s| square.contains(axes.point(s.sensor_m.unwrap())))
            );
        }
        assert_eq!(scale_label(1.25e-6 / 4.), "0.3125 µm");
        assert_ne!(distance(1e-15), "0 µm");
        assert_ne!(percent(1e-12), "0.00%");
    }

    #[test]
    fn dense_views_have_deterministic_area_coverage_and_cooperative_cancellation() {
        let mut p = achromat().prescription().clone();
        p.imaging.as_mut().unwrap().fields.truncate(1);
        p.analysis.rings = 512;
        let d = Design::compile(p, 1).unwrap();
        let spots = scene(&d);
        let report = &spots.report;
        let polls = Cell::new(0);
        assert!(
            prepare(report.clone(), &|| {
                polls.set(polls.get() + 1);
                if polls.get() == 3 {
                    Err(meridian_core::Cancelled.into())
                } else {
                    Ok(())
                }
            })
            .is_err()
        );
        assert_eq!(polls.get(), 3);
        let again = prepare(report.clone(), &|| Ok(())).unwrap();
        let mut count = 0;
        for (i, l) in spots.fields[0].lines.iter().enumerate() {
            assert_eq!(l.hits, 8192);
            assert_eq!(l.single.len(), MARKS);
            assert_eq!(l.single, again.fields[0].lines[i].single);
            assert_eq!(l.overlay, again.fields[0].lines[i].overlay);
            let ids = l.overlay.as_ref().unwrap();
            assert!(ids.windows(2).all(|pair| pair[1] > pair[0]));
            assert!((0..16).all(|az| ids.iter().any(|id| id % 16 == az)));
            count += ids.len();
        }
        assert!(count <= MARKS);
        assert_eq!(spots.fields[0].hits, 3 * 8192);
    }

    fn render(
        d: &Design,
        s: &Spots,
        line: Option<usize>,
        size: egui::Vec2,
        zoom: f32,
    ) -> Vec<String> {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        ctx.set_visuals(if zoom > 1. {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        });
        ctx.style_mut(|style| {
            style.spacing.item_spacing = vec2(7., 7.);
            style.spacing.interact_size.y = 27.;
            style
                .text_styles
                .insert(egui::TextStyle::Body, FontId::proportional(14.));
        });
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        let frame = || {
            let mut input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(zoom);
            ctx.run(input, |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        if zoom > 1. {
                            ui.horizontal_top(|ui| show(ui, d, s, 3, line));
                        } else {
                            show(ui, d, s, 3, line);
                        }
                    });
            })
        };
        frame();
        let out = frame();
        let ax = out.platform_output.accesskit_update.unwrap();
        assert!(
            ax.nodes
                .iter()
                .any(|(_, n)| n.label().is_some_and(|s| s.starts_with("Geometric spot.")))
        );
        let mut texts = Vec::new();
        for item in &out.shapes {
            if let Shape::Text(t) = &item.shape {
                let r = t.galley.rect.translate(t.pos.to_vec2());
                assert!(
                    item.clip_rect.expand(0.5).contains_rect(r)
                        && screen.expand(0.5).contains_rect(r),
                    "{size:?} {:?} at {r:?}, clip {:?}",
                    t.galley.text(),
                    item.clip_rect
                );
                texts.push(t.galley.text().to_owned());
            }
        }
        texts
    }

    #[test]
    fn range_and_legend_survive_narrow_and_wide_layouts() {
        let d = achromat();
        let spots = scene(&d);
        for (w, h, z) in [
            (440., 360., 1.),
            (470., 420., 1.25),
            (620., 385., 1.5),
            (1020., 600., 2.),
        ] {
            let all = render(&d, &spots, None, vec2(w, h), z);
            let one = render(&d, &spots, Some(0), vec2(w, h), z);
            for label in [
                "EE50 radius",
                "EE80 radius",
                "F  486.1327 nm",
                "Transmission",
                "Unresolved",
            ] {
                assert!(
                    all.iter().any(|t| t == label) && one.iter().any(|t| t == label),
                    "{label} {all:?}"
                );
            }
            let range = all.iter().find(|s| s.starts_with('±')).unwrap();
            assert!(one.contains(range));
            assert!(all.iter().any(|t| t.contains("1536 of 1536")));
            assert!(one.iter().any(|t| t.contains("512 of 512")));
            assert!(all.iter().any(|t| t == "58.092 µm"));
            assert!(one.iter().any(|t| t.contains("combined centroid")));
        }
    }

    #[test]
    fn unresolved_faint_line_never_claims_perfect_transmission() {
        let d = achromat();
        let mut report = d.compare(&AtomicBool::new(false)).unwrap();
        let f = &mut report.fields[3];
        f.valid_flux = 1.;
        f.unresolved_flux = 2f64.powi(-60);
        f.combined = None;
        f.lines[2].valid_flux = 0.;
        f.lines[2].metrics = None;
        f.lines[2].unresolved_flux = 1.;
        let spots = prepare(Arc::new(report), &|| Ok(())).unwrap();
        let labels = render(&d, &spots, None, vec2(470., 420.), 1.);
        for value in ["Unresolved samples", ">99.99%", "<0.01%"] {
            assert!(labels.iter().any(|s| s == value), "{labels:?}");
        }
    }

    #[test]
    fn missing_combined_image_is_distinct_from_a_blocked_field() {
        let mut p = achromat().prescription().clone();
        p.imaging.as_mut().unwrap().fields[3].angle_deg = 80.;
        p.surfaces[1].semi_diameter = 0.001;
        let dark = Design::compile(p, 1).unwrap();
        let blocked = scene(&dark);
        let size = vec2(470., 420.);
        let labels = render(&dark, &blocked, None, size, 1.);
        assert!(
            labels.iter().any(|s| s == "No rays reached the detector"),
            "{labels:?}"
        );

        let d = achromat();
        let mut report = d.compare(&AtomicBool::new(false)).unwrap();
        // Simulate a failed third line without changing the resolved first line.
        let f = &mut report.fields[3];
        f.unresolved_flux = 0.25;
        f.valid_flux = 0.75;
        f.combined = None;
        f.lines[2].metrics = None;
        f.lines[2].unresolved_flux = 1.;
        let spots = prepare(Arc::new(report), &|| Ok(())).unwrap();
        let labels = render(&d, &spots, None, size, 1.);
        assert!(labels.iter().any(|s| s == "Unresolved samples"));
        assert!(!labels.iter().any(|s| s == "0 µm"));
        let single = render(&d, &spots, Some(0), size, 1.);
        assert!(single.iter().any(|s| s.contains("this line’s centroid")));
    }
}
