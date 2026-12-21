//! Geometric detector spots at one field. Use the same origin and scale
//! through wavelength changes. Only the marks may be subsampled.
use crate::study_job::Study;
use eframe::egui::{
    self, Align, Align2, Color32 as Color, FontId, Layout, Painter, Pos2, Rect, RichText, Sense,
    Shape, Ui, vec2,
};
use meridian_core::{glass, imaging::Analysis, spot::Spot};
use meridian_project::{
    Design,
    comparison::{Comparison, FieldReport, MAX_COMBINATIONS, ProbeWarning, probe_warning},
    job::JobError,
};
use std::sync::Arc;

pub(crate) mod fan;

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

pub(super) fn field_angle(angle: f64) -> String {
    let degrees = angle.to_string();
    if degrees.len() > 7 {
        format!("{angle:.3e}")
    } else {
        degrees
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

    fn ink(self) -> Color {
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
        COLORS[(self.0 % 7 + self.0 / 7) % 7]
    }

    fn draw(self, p: &Painter, c: Pos2, r: f32, legend: bool) {
        let shape = self.0 % 7;
        let ink = self.ink();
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
    warning: Option<ProbeWarning>,
    unresolved: f64,
    unresolved_label: String,
    hits: usize,
    drawn: usize,
}

impl Readings {
    fn warn(&self, ui: &mut Ui, prefix: &str) {
        if let Some(warning) = self.warning {
            let color = if ui.visuals().dark_mode {
                Color::from_rgb(255, 182, 137)
            } else {
                Color::from_rgb(165, 61, 25)
            };
            let message = format!("{prefix}{warning} · refine pupil sampling");
            ui.label(RichText::new(message).strong().size(14.).color(color))
                .on_hover_text("Every area sample reached the detector. Fan probes carry zero flux. Inspect their outcomes in the ray fan or rays.csv.");
        }
    }

    fn rows(&self, data: &mut Ui, split: bool) {
        let Self {
            metrics,
            transmission,
            unresolved_label,
            ..
        } = self;
        let radius = |r: Option<f64>| r.map_or_else(|| "—".into(), distance);
        metric(data, "EE50 radius", radius(metrics.and_then(|a| a.ee50_m)));
        metric(data, "EE80 radius", radius(metrics.and_then(|a| a.ee80_m)));
        if split {
            data.separator();
        }
        metric(data, "Sampled flux", transmission.as_str());
        metric(data, "Unresolved", unresolved_label.as_str());
    }

    fn show(self, data: &mut Ui, secondary: Color, grid: Option<f64>) {
        let Self {
            metrics,
            hits,
            drawn,
            ..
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
        self.rows(data, true);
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

impl Layer {
    fn marks(&self, isolated: bool) -> &[u32] {
        if isolated {
            &self.single
        } else {
            self.overlay.as_ref().unwrap_or(&self.single)
        }
    }
}

fn spectrum_name(
    design: &Design,
    key: &Design,
    selected: std::ops::Range<usize>,
    isolated: bool,
) -> String {
    if selected.len() > 1 {
        // Keep full-spectrum descriptions short for long line lists.
        let count = selected.len();
        if count <= 3 {
            let tags = selected
                .clone()
                .map(|i| line_label(key, i))
                .collect::<Vec<_>>()
                .join(", ");
            format!("All {count} wavelengths ({tags})")
        } else {
            format!("All {count} wavelengths")
        }
    } else {
        let i = selected.start;
        // Match the shared legend's marker and report this panel's wavelength.
        let line = format!("{} {}", line_label(key, i), wavelength(design, i));
        if isolated {
            line
        } else {
            format!("All ({line})")
        }
    }
}

// The geometry and statistics refer to the same immutable worker result.
// An isolated line keeps the combined origin whenever one exists.
struct Plot<'a> {
    key: &'a Design,
    design: &'a Design,
    view: &'a Field,
    report: &'a FieldReport,
    field: usize,
    selected: std::ops::Range<usize>,
    isolated: bool,
    origin: Option<[f64; 2]>,
    limit_m: Option<f64>,
    message: Option<&'static str>,
    readings: Readings,
}

impl<'a> Plot<'a> {
    fn new(
        design: &'a Design,
        spots: &'a Spots,
        field: usize,
        line: Option<usize>,
        shared: Option<f64>,
    ) -> Option<Self> {
        let report = spots.report.fields.get(field)?;
        let view = &spots.fields[field];
        if report.lines.is_empty()
            || report.lines.len() != design.wavelengths().len()
            || line.is_some_and(|i| i >= report.lines.len())
        {
            return None;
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
        let limit_m = limit(shared.unwrap_or_else(|| {
            if combined.is_none()
                && let Some(i) = line
            {
                view.lines[i].extent_m
            } else {
                view.extent_m
            }
        }));
        let message = if unresolved > 0. || metrics.is_none() {
            Some("Unresolved samples")
        } else if spot.is_none() {
            Some("No area rays transmitted")
        } else if limit_m.is_none() {
            Some("Outside plotting range")
        } else {
            None
        };
        let drawn: usize = if message.is_none() {
            selected
                .clone()
                .map(|i| view.lines[i].marks(line.is_some()).len())
                .sum()
        } else {
            0
        };
        // Each line counts area samples. Normalized weights can sum to
        // just less than one, or a faint exception can round away entirely.
        let lines = &report.lines[selected.clone()];
        let fraction = |f: f64, all: bool| {
            if all {
                percent(1.)
            } else if f >= 1. {
                ">99.99%".to_owned()
            } else {
                percent(f)
            }
        };
        let readings = Readings {
            metrics,
            warning: probe_warning(lines),
            transmission: fraction(flux, lines.iter().all(|l| l.valid_flux == 1.)),
            unresolved,
            unresolved_label: fraction(unresolved, lines.iter().all(|l| l.unresolved_flux == 1.)),
            hits,
            drawn,
        };

        Some(Self {
            key: design,
            design,
            view,
            report,
            field,
            selected,
            isolated: line.is_some(),
            origin,
            limit_m,
            message,
            readings,
        })
    }

    fn spot(&self) -> Option<Spot> {
        self.readings.metrics.and_then(|m| m.spot.current)
    }

    fn combined(&self) -> Option<Spot> {
        self.report.combined.and_then(|m| m.spot.current)
    }

    fn chart_name(&self, role: &str, name: &str, status: &str) -> String {
        let angle = field_angle(self.design.imaging().unwrap().fields[self.field].angle_deg);
        let spectrum = spectrum_name(self.design, self.key, self.selected.clone(), self.isolated);
        let rms = self
            .spot()
            .map_or_else(|| "unavailable".into(), |s| distance(s.rms_radius_m));
        let Readings {
            drawn,
            hits,
            warning,
            ..
        } = self.readings;
        let alert = warning.map_or_else(String::new, |w| format!(" {w}. Refine pupil sampling."));
        format!(
            "{role}. {name}. Field {}, {angle}°. {spectrum}. RMS radius {rms}. {}. {drawn} marks from {hits} detector hits.{alert}",
            self.field + 1,
            self.message.unwrap_or(status)
        )
    }

    fn paint(&self, ui: &mut Ui, chart: Rect, label: &str, name: &str, status: &str) {
        let Self {
            origin,
            limit_m,
            message,
            ..
        } = *self;
        let spot = self.spot();
        let p = ui.painter().with_clip_rect(chart.intersect(ui.clip_rect()));
        p.rect_filled(chart, 6., SCOPE);
        let info = ui.interact(
            chart,
            ui.id().with(("spectral-spot", label)),
            Sense::hover(),
        );
        info.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Image,
                true,
                self.chart_name(label, name, status),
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
            let r = if self.readings.drawn < 150 {
                3.3
            } else if self.readings.drawn < 1000 {
                2.15
            } else {
                1.65
            };
            for i in self.selected.clone() {
                let symbol = Symbol::for_line(self.key, i);
                for &j in self.view.lines[i].marks(self.isolated) {
                    if let Some(xy) = self.report.lines[i].samples[j as usize].sensor_m {
                        symbol.draw(&p, axes.point(xy), r, false);
                    }
                }
            }
            circle(&p, &axes, current);
        }
    }
}
pub(crate) fn show(
    ui: &mut Ui,
    design: &Design,
    spots: &Spots,
    field: usize,
    line: Option<usize>,
    materials: &str,
) {
    let Some(plot) = Plot::new(design, spots, field, line, None) else {
        return;
    };
    let Plot {
        view,
        report,
        limit_m,
        message,
        ..
    } = plot;
    let selected = plot.selected.clone();
    let spot = plot.spot();
    let unresolved = plot.readings.unresolved;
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
        plot.readings.warn(ui, "");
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

        // An unpinned glass trial keeps the original project title. Carry the
        // same material identity as the header into the standalone chart.
        let title = short_name(&design.prescription().name);
        let name = if materials.is_empty() {
            title
        } else {
            format!("{materials} · {title}")
        };
        plot.paint(ui, chart, "Geometric spot", &name, &status);
        let origin_label = if plot.combined().is_some() {
            "the combined centroid"
        } else {
            "this line’s centroid"
        };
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
        plot.readings
            .show(&mut data, secondary, limit_m.filter(|_| message.is_none()));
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

// Keep role labels independent of externally supplied names. Truncation in
// egui limits visible width, but the text shaper also needs bounded input.
fn short_name(name: &str) -> String {
    crate::study::display_text(name, 120)
}

// A trial deliberately retains the name and source of the original. After
// reopening a pair, the embedded media remain authoritative for both roles.
pub(super) fn pair_names(a: &Design, b: &Design) -> [String; 2] {
    use meridian_project::schema::Medium;

    let [a, b] = [a, b].map(Design::prescription);
    let names = [a, b].map(|p| short_name(&p.name));
    if a.surfaces.len() != b.surfaces.len() {
        return names;
    }
    let mut change = None;
    for (index, (left, right)) in a.surfaces.iter().zip(&b.surfaces).enumerate() {
        if left.id != right.id {
            return names;
        }
        if left.medium == right.medium {
            continue;
        }
        let (Medium::Glass { name: l, .. }, Medium::Glass { name: r, .. }) =
            (&left.medium, &right.medium)
        else {
            return names;
        };
        if change.is_some() {
            return names;
        }
        change = Some((index + 1, l, r));
    }
    if let Some((row, l, r)) = change {
        return [
            format!("S{row} {l} · {}", names[0]),
            format!("S{row} {r} · {}", names[1]),
        ];
    }
    names
}

fn displacement(delta_m: f64) -> String {
    if delta_m == 0. {
        distance(0.)
    } else if delta_m.abs() < 1e-9 {
        "|Δ|<0.001 µm".into()
    } else {
        format!(
            "{}{}",
            if delta_m > 0. { "+" } else { "−" },
            distance(delta_m.abs())
        )
    }
}

fn pair_colors(ui: &Ui) -> [Color; 2] {
    let dark = ui.visuals().dark_mode;
    let blue = if dark {
        Color::from_rgb(124, 191, 255)
    } else {
        Color::from_rgb(21, 101, 183)
    };
    let teal = if dark {
        Color::from_rgb(105, 242, 209)
    } else {
        Color::from_rgb(8, 119, 109)
    };
    [blue, teal]
}

fn detector_header(ui: &mut Ui, role: &str, design: &Design, accent: Color) -> Color {
    let secondary = if ui.visuals().dark_mode {
        Color::from_rgb(178, 199, 216)
    } else {
        Color::from_rgb(75, 100, 120)
    };
    let z = design.rear_z_m() + design.gap_m();
    ui.horizontal(|ui| {
        ui.label(RichText::new(role).size(13.).strong().color(accent));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let value = detector_z(z);
            let font = FontId::proportional(12.);
            let full = ui.painter().layout_no_wrap(
                format!("Detector z  {value}"),
                font.clone(),
                secondary,
            );
            let title = if full.size().x > ui.available_width() {
                ui.painter()
                    .layout_no_wrap(format!("Det. z  {value}"), font, secondary)
            } else {
                full
            };
            ui.label(title)
                .on_hover_text(format!("Detector z from the first vertex   {z:?} m"));
        });
    });
    secondary
}

fn detector_z(m: f64) -> String {
    let mm = m * 1e3;
    if !mm.is_finite() {
        format!("{m:.4e} m")
    } else if (0.001..10000.).contains(&mm) {
        format!(
            "{} mm",
            format!("{mm:.6}")
                .trim_end_matches('0')
                .trim_end_matches('.')
        )
    } else {
        format!("{mm:.4e} mm")
    }
}

impl Plot<'_> {
    fn summary(&self, ui: &mut Ui, accent: Color, secondary: Color) {
        let r = &self.readings;
        ui.spacing_mut().item_spacing.y = 3.;
        let rms = self
            .spot()
            .map_or_else(|| "Unavailable".into(), |s| distance(s.rms_radius_m));
        ui.horizontal(|ui| {
            ui.label(RichText::new("RMS radius").size(13.).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(&rms)
                        .size(if rms.len() > 13 { 15. } else { 19. })
                        .strong()
                        .color(accent),
                );
            });
        });
        r.rows(ui, false);
        if self.isolated {
            if self.spot().is_some() && self.combined().is_none() {
                metric(ui, "Origin", "Line centroid");
            } else {
                let shift = self
                    .spot()
                    .zip(self.combined())
                    .map(|(s, c)| displacement(s.centroid_m[1] - c.centroid_m[1]));
                metric(
                    ui,
                    "Δy vs all lines",
                    shift.unwrap_or_else(|| "—".to_owned()),
                );
            }
        }
        ui.label(
            RichText::new(format!("{} of {} hits shown", r.drawn, r.hits))
                .size(13.)
                .color(secondary),
        );
    }

    fn panel(
        &self,
        ui: &mut Ui,
        (role, name): (&str, &str),
        side: f32,
        beside: bool,
        status: &str,
        accent: Color,
    ) {
        let secondary = detector_header(ui, role, self.design, accent);
        ui.add(egui::Label::new(RichText::new(name).size(17.).strong()).truncate())
            .on_hover_text(name);
        let (chart, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
        self.paint(ui, chart, role, name, status);
        if beside {
            let rect = Rect::from_min_max(
                chart.right_top() + vec2(14., 0.),
                egui::pos2(ui.max_rect().right(), chart.bottom()),
            );
            let mut data = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(rect)
                    .layout(Layout::top_down(Align::Min)),
            );
            self.summary(&mut data, accent, secondary);
        } else {
            self.summary(ui, accent, secondary);
        }
    }
}

/// The caller verifies matching fields, spectra and sampling. Fit the two
/// full fields together, never refitting when a wavelength is isolated.
pub(super) fn pair(
    ui: &mut Ui,
    reference: &Study,
    current: &Study,
    field: usize,
    line: Option<usize>,
) {
    let (Some(a), Some(b)) = (
        reference.spots.fields.get(field),
        current.spots.fields.get(field),
    ) else {
        return;
    };
    let shared = Some(a.extent_m.max(b.extent_m));
    let (Some(mut left), Some(right)) = (
        Plot::new(reference.design(), &reference.spots, field, line, shared),
        Plot::new(current.design(), &current.spots, field, line, shared),
    ) else {
        return;
    };
    // Use the selector's line identity for both panels. Nominally equal
    // units can round on opposite sides of the F/d/C labeling threshold.
    left.key = current.design();
    let width = ui.available_width();
    let height = ui.available_height().clamp(485., 760.);
    let gap = 16.;
    let col = (width - gap) * 0.5;
    let [blue, teal] = pair_colors(ui);
    // Reserve the same room for every spectrum, including a second
    // legend row and a signed centroid offset where applicable.
    let extra = if a.lines.len() > (width / 143.).floor() as usize {
        28.
    } else {
        0.
    };
    let available = height - 130. - extra;
    let stacked = col.min((available - 155.).max(210.));
    let horizontal = (col - 220.).min(available);
    let beside = horizontal > stacked + 24.;
    let side = if beside { horizontal } else { stacked };
    let span = if beside { col.min(side + 320.) } else { side };
    let margin = (width - span * 2. - gap).max(0.) * 0.5;
    let rect = ui.available_rect_before_wrap().shrink2(vec2(margin, 0.));
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            ui.spacing_mut().interact_size.y = 18.;
            ui.spacing_mut().item_spacing.y = 4.;
            left.readings.warn(ui, "Reference · ");
            right.readings.warn(ui, "Current · ");
            let status = left
                .limit_m
                .filter(|_| left.message.is_none() || right.message.is_none());
            let range = status.map_or_else(
                || "Unavailable".into(),
                |r| format!("±{} on both axes", scale_label(r)),
            );
            ui.horizontal(|ui| {
                ui.label(RichText::new("Shared scale").size(17.).strong());
                ui.label(RichText::new(&range).size(14.));
                if let Some(r) = status {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("Grid step  {}", scale_label(r / 4.))).size(13.),
                        );
                    });
                }
            });
            legend(ui, current.design(), left.selected.clone(), None);

            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;

                let [a, b] = pair_names(reference.design(), current.design());
                for (label, plot, accent) in [
                    (("Reference", a.as_str()), &left, blue),
                    (("Current", b.as_str()), &right, teal),
                ] {
                    ui.allocate_ui_with_layout(
                        vec2(span, side),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 6.;
                            ui.set_width(span);
                            plot.panel(ui, label, side, beside, &range, accent);
                        },
                    );
                }
            });
            if status.is_some() {
                let origin = if [&left, &right]
                    .iter()
                    .any(|p| p.message.is_none() && p.combined().is_none())
                {
                    "Line centroid where noted"
                } else {
                    "Origin at each combined centroid"
                };
                ui.label(
                    RichText::new(format!("{origin}   ·   Dashed rings show RMS radii")).size(13.),
                );
            }
            if left.selected.len() > 46 {
                ui.small("Symbols repeat. Select one line for identification.");
            }
            if [left, right]
                .iter()
                .any(|p| p.readings.drawn > 0 && p.readings.drawn < p.readings.hits)
            {
                ui.small("Only the marks are sampled. Metrics use all area samples.");
            }
        },
    );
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
        let plot = Plot::new(&d, &spots, 0, None, None).unwrap();
        assert!(
            plot.chart_name("Geometric spot", "Dense study", "scale")
                .ends_with(&format!("{count} marks from 24576 detector hits."))
        );
    }

    pub(super) fn draw_frame(
        size: egui::Vec2,
        zoom: f32,
        draw: impl Fn(&mut Ui),
    ) -> (egui::FullOutput, Vec<String>) {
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
                        draw(ui);
                    });
            })
        };
        frame();
        let out = frame();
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
        (out, texts)
    }

    fn render(
        d: &Design,
        s: &Spots,
        line: Option<usize>,
        size: egui::Vec2,
        zoom: f32,
    ) -> Vec<String> {
        let (out, texts) = draw_frame(size, zoom, |ui| {
            if zoom > 1. {
                ui.horizontal_top(|ui| show(ui, d, s, 3, line, &crate::study::glass_summary(d)));
            } else {
                show(ui, d, s, 3, line, &crate::study::glass_summary(d));
            }
        });
        let ax = out.platform_output.accesskit_update.unwrap();
        assert!(
            ax.nodes
                .iter()
                .any(|(_, n)| n.label().is_some_and(|s| s.starts_with("Geometric spot.")))
        );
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
                "Sampled flux",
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
    fn all_area_hits_override_roundoff_in_the_weighted_fraction() {
        let mut p = Design::load(include_str!("../../../examples/crown.json"), 1)
            .unwrap()
            .prescription()
            .clone();
        for (line, weight) in p.wavelengths.iter_mut().zip([1., 3., 6.]) {
            line.weight = weight;
        }
        let d = Design::compile(p, 2).unwrap();
        let spots = scene(&d);
        let plot = Plot::new(&d, &spots, 1, None, None).unwrap();
        assert_eq!(plot.readings.hits, 1536);
        assert_eq!(plot.readings.transmission, "100.00%");
    }

    #[test]
    fn unresolved_main_line_does_not_hide_faint_transmission() {
        use meridian_project::schema::Shape;
        let crown = Design::load(include_str!("../../../examples/crown.json"), 1).unwrap();
        let n = crown.system_at(0).surfaces()[1].n_after;
        let mut p = crown.prescription().clone();
        p.surfaces.remove(0);
        // The rear stop is at the F-line focus of the front surface.
        // Only the other wavelengths have a nonsingular pupil map.
        p.surfaces[0].shape = Shape::Sphere { radius: 50. };
        p.surfaces[0].gap = 50. * n / (n - 1.);
        p.surfaces[1].shape = Shape::Plane {};
        p.stop = "rear".into();
        p.object.beam_diameter = 0.001;
        p.wavelengths[1].weight = 2f64.powi(-60);
        p.wavelengths[2].weight = 2f64.powi(-60);
        p.imaging
            .as_mut()
            .unwrap()
            .fields
            .retain(|f| f.angle_deg == 0.);
        let d = Design::compile(p, 2).unwrap();
        let spots = scene(&d);
        let plot = Plot::new(&d, &spots, 0, None, None).unwrap();
        assert_eq!(plot.readings.hits, 1024);
        assert_eq!(plot.readings.unresolved_label, ">99.99%");
        assert_eq!(plot.readings.transmission, "<0.01%");
        assert_eq!(plot.message, Some("Unresolved samples"));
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

    fn chart_names(out: egui::FullOutput) -> Vec<String> {
        out.platform_output
            .accesskit_update
            .unwrap()
            .nodes
            .iter()
            .filter_map(|(_, node)| node.label())
            .filter(|s| s.ends_with(" detector hits."))
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn single_chart_bounds_untrusted_titles_before_the_measurement() {
        let mut p = achromat().prescription().clone();
        p.name = format!("A\n\u{202e}{}tail", "λ".repeat(150));
        let d = Design::compile(p, 1).unwrap();
        let spots = scene(&d);
        let (out, _) = draw_frame(vec2(470., 420.), 1., |ui| {
            show(ui, &d, &spots, 3, None, &crate::study::glass_summary(&d))
        });
        let names = chart_names(out);
        assert_eq!(names.len(), 1);
        assert!(
            names[0].starts_with(&format!(
                "Geometric spot. S2 N-BK7 · S3 N-F2 · A  {}…. Field 4, 6°. All 3 wavelengths (F, d, C). RMS radius 58.092 µm.",
                "λ".repeat(117)
            )),
            "{names:?}"
        );
    }

    #[test]
    fn single_chart_identifies_trial_and_reloaded_glass_before_the_shared_title() {
        let base = Design::load(include_str!("../../../examples/crown.json"), 1).unwrap();
        let g = &glass::N_F2;
        let trial = base
            .trial_glass("front", g.name, g.source_sha256, 2)
            .unwrap();
        let reopened = Design::load(trial.to_json(), 1).unwrap();
        let saved_glass = crate::study::glass_summary(&reopened);
        for (design, materials, prefix) in [
            (&trial, "Trial · S2 N-F2", "Trial · S2 N-F2"),
            (&reopened, saved_glass.as_str(), "S2 N-F2"),
        ] {
            let spots = scene(design);
            for size in [vec2(470., 420.), vec2(800., 600.)] {
                let (out, _) = draw_frame(size, 1., |ui| {
                    show(ui, design, &spots, 1, Some(0), materials)
                });
                assert_eq!(
                    chart_names(out),
                    [format!(
                        "Geometric spot. {prefix} · Crown singlet · 100 mm. Field 2, 0°. F 486.1327 nm. RMS radius 782.604 µm. ±1250 µm on both axes. 512 marks from 512 detector hits."
                    )]
                );
            }
        }
    }

    #[test]
    fn chart_names_follow_field_spectrum_and_glass() {
        let a = Design::load(include_str!("../../../examples/crown.json"), 1).unwrap();
        let g = &glass::N_F2;
        let b = a
            .trial_glass(&a.prescription().surfaces[1].id, g.name, g.source_sha256, 2)
            .unwrap();
        let a = study(a);
        let b = study(Design::load(b.to_json(), 1).unwrap());
        let names = |field, line| {
            let (out, _) = draw_frame(vec2(800., 600.), 1., |ui| pair(ui, &a, &b, field, line));
            chart_names(out)
        };
        let f = names(1, Some(0));
        assert_eq!(f.len(), 2);
        for (role, medium, rms) in [
            ("Reference", "N-BK7", "37.431"),
            ("Current", "N-F2", "782.604"),
        ] {
            assert!(f.contains(&format!(
                "{role}. S2 {medium} · Crown singlet · 100 mm. Field 2, 0°. F 486.1327 nm. RMS radius {rms} µm. ±1250 µm on both axes. 512 marks from 512 detector hits."
            )), "{f:?}");
        }
        let all = names(0, None);
        assert_eq!(all.len(), 2);
        assert!(
            all.iter()
                .all(|s| s.contains("Field 1, -3°. All 3 wavelengths (F, d, C).")),
            "{all:?}"
        );
    }

    #[test]
    fn missing_combined_image_is_distinct_from_a_blocked_field() {
        let mut p = achromat().prescription().clone();
        p.imaging.as_mut().unwrap().fields[3].angle_deg = 80.;
        p.surfaces[1].semi_diameter = 0.001;
        let dark = Design::compile(p, 1).unwrap();
        let blocked = scene(&dark);
        let size = vec2(470., 420.);
        let check_missing = |design, spots, expected: &str| {
            let (out, _) = draw_frame(size, 1., |ui| {
                show(
                    ui,
                    design,
                    spots,
                    3,
                    None,
                    &crate::study::glass_summary(design),
                )
            });
            let names = chart_names(out);
            assert_eq!(names.len(), 1);
            assert!(
                names[0].contains(&format!("RMS radius unavailable. {expected}. 0 marks")),
                "{names:?}"
            );
        };
        check_missing(&dark, &blocked, "No area rays transmitted");
        let labels = render(&dark, &blocked, None, size, 1.);
        assert!(
            labels.iter().any(|s| s == "No area rays transmitted"),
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
        check_missing(&d, &spots, "Unresolved samples");
        let labels = render(&d, &spots, None, size, 1.);
        assert!(labels.iter().any(|s| s == "Unresolved samples"));
        assert!(!labels.iter().any(|s| s == "0 µm"));
        let single = render(&d, &spots, Some(0), size, 1.);
        assert!(single.iter().any(|s| s.contains("this line’s centroid")));
    }

    pub(super) fn study(d: Design) -> Study {
        let snapshot = meridian_project::worker::ImagingSnapshot::compute(
            Arc::new(d),
            &AtomicBool::new(false),
        )
        .unwrap();
        Study::prepare(snapshot, &|| Ok(())).unwrap()
    }

    fn paired_frame(
        a: &Study,
        b: &Study,
        field: usize,
        line: Option<usize>,
        size: egui::Vec2,
        zoom: f32,
    ) -> (Vec<Rect>, Vec<String>) {
        let (out, texts) = draw_frame(size, zoom, |ui| pair(ui, a, b, field, line));
        let ax = out.platform_output.accesskit_update.unwrap();
        for role in ["Reference.", "Current."] {
            assert!(
                ax.nodes
                    .iter()
                    .any(|(_, n)| n.label().is_some_and(|l| l.starts_with(role))),
                "{role} {:?}",
                ax.nodes
                    .iter()
                    .filter_map(|(_, n)| n.label())
                    .collect::<Vec<_>>()
            );
        }
        let titles: Vec<_> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t)
                    if matches!(t.galley.text(), "Reference" | "Current")
                        || t.galley.text().starts_with("Det") =>
                {
                    Some(t.galley.rect.translate(t.pos.to_vec2()))
                }
                _ => None,
            })
            .collect();
        assert_eq!(titles.len(), 4);
        for pair in titles.chunks_exact(2) {
            assert!(pair[1].left() > pair[0].right() + 2., "{titles:?}");
        }
        let charts: Vec<_> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Rect(r) if r.fill == SCOPE && r.rect.width() > 100. => Some(r.rect),
                _ => None,
            })
            .collect();
        assert_eq!(charts.len(), 2);
        assert_eq!(charts[0].size(), charts[1].size());
        assert_eq!(charts[0].width(), charts[0].height());
        assert_eq!(charts[0].top(), charts[1].top());
        assert!(charts[0].right() < charts[1].left());
        // Compare a real marker in each rendered chart against the shared
        // calibration and each design's own polychromatic centroid.
        if line == Some(0) {
            let max = a.spots.fields[field]
                .extent_m
                .max(b.spots.fields[field].extent_m);
            for (s, chart) in [a, b].into_iter().zip(&charts) {
                let f = &s.spots.report.fields[field];
                if let Some(origin) = f.combined.and_then(|m| m.spot.current) {
                    let xy = f.lines[0].samples[0].sensor_m.unwrap();
                    let axes = Axes {
                        square: chart.shrink(19.),
                        limit_m: limit(max).unwrap(),
                        origin_m: origin.centroid_m,
                    };
                    let expected = axes.point(xy);
                    assert!(out.shapes.iter().any(
                        |s| matches!(&s.shape,Shape::Circle(c) if c.center.distance(expected)<0.01)
                    ));
                }
            }
        }
        (charts, texts)
    }

    #[test]
    fn nominally_identical_lines_use_one_key_for_both_marker_sets() {
        use meridian_project::{comparison::check_sampling, schema::WavelengthUnit};
        let mut p = achromat().prescription().clone();
        p.wavelengths[0].value = 486.1327000000005;
        let a = study(Design::compile(p.clone(), 1).unwrap());
        p.units.wavelength = WavelengthUnit::Um;
        for (line, value) in
            p.wavelengths
                .iter_mut()
                .zip([0.4861327000000005, 0.5875618, 0.6562725])
        {
            line.value = value;
        }
        let b = study(Design::compile(p, 2).unwrap());
        check_sampling(a.design(), b.design()).unwrap();
        // Converting this borderline wavelength to SI straddles the
        // standard-line display threshold by one binary64 step.
        assert_eq!(line_label(a.design(), 0), "#1");
        assert_eq!(line_label(b.design(), 0), "F");
        // paired_frame checks for an actual circle at each first hit.
        let (_, text) = paired_frame(&a, &b, 3, Some(0), vec2(800., 600.), 1.);
        assert!(text.iter().any(|label| label.starts_with("F  ")));
    }

    #[test]
    fn same_title_surfaces_identify_the_glass_after_reopen() {
        let a = achromat();
        let g = &glass::N_BK7;
        let b = a.trial_glass("cement", g.name, g.source_sha256, 2).unwrap();
        let a = study(a);
        let b = study(Design::load(b.to_json(), 1).unwrap());
        for (width, zoom) in [(450., 1.), (795., 1.25), (1460., 2.)] {
            let (_, headings) = paired_frame(&a, &b, 3, Some(0), vec2(width, 510.), zoom);
            for material in ["N-F2", "N-BK7"] {
                let expected = format!("S3 {material} · Cemented achromat · 100 mm");
                assert!(headings.contains(&expected), "{expected:?} in {headings:?}");
            }
        }
    }

    #[test]
    fn warn_only_for_the_selected_line_field_and_role() {
        let crown = Design::load(include_str!("../../../examples/crown.json"), 1).unwrap();
        let mut p = crown.prescription().clone();
        p.surfaces[2].semi_diameter = 4.9374;
        let selected = study(Design::compile(p, 2).unwrap());
        let clear = study(crown);
        let view = |field, line| {
            draw_frame(vec2(450., 510.), 1., |ui| {
                show(ui, selected.design(), &selected.spots, field, line, "");
            })
        };
        let (frame, all) = view(1, None);
        let warning = "4 blocked fan probes · refine pupil sampling";
        assert!(all.iter().any(|label| label == warning));
        assert!(all.iter().any(|label| label == "100.00%"));
        let tree = frame.platform_output.accesskit_update.unwrap();
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.value() == Some(warning) || node.label() == Some(warning))
        );
        for (field, line) in [(1, Some(0)), (0, None)] {
            assert!(!view(field, line).1.iter().any(|s| s.contains("fan probe")));
        }
        let red = view(1, Some(2)).1;
        assert!(red.iter().any(|s| s.starts_with("2 blocked fan probes")));
        for (a, b, role) in [
            (&selected, &clear, "Reference"),
            (&clear, &selected, "Current"),
        ] {
            for (size, zoom) in [(vec2(450., 560.), 1.), (vec2(1260., 625.), 1.5)] {
                let (_, labels) = paired_frame(a, b, 1, None, size, zoom);
                let messages: Vec<_> = labels.iter().filter(|s| s.contains("fan probe")).collect();
                assert_eq!(messages, [&format!("{role} · {warning}")]);
                let (_, isolated) = paired_frame(a, b, 1, Some(0), size, zoom);
                assert!(!isolated.iter().any(|s| s.contains("fan probe")));
            }
        }
    }

    #[test]
    fn paired_axes_and_origins_survive_field_and_line_switches() {
        let a = study(Design::load(include_str!("../../../examples/crown.json"), 1).unwrap());
        let b = study(achromat());
        for (w, h, zoom) in [
            (450., 485., 1.),
            (796., 566., 1.25),
            (1260., 520., 1.5),
            (1800., 760., 2.),
        ] {
            for f in 0..4 {
                let size = vec2(w, h);
                let (charts, all) = paired_frame(&a, &b, f, None, size, zoom);
                let range = all.iter().find(|s| s.starts_with('±')).unwrap();
                for label in [
                    "EE50 radius",
                    "EE80 radius",
                    "Sampled flux",
                    "Unresolved",
                    "1536 of 1536 hits shown",
                    "Detector z  103.39 mm",
                ] {
                    assert_eq!(all.iter().filter(|s| *s == label).count(), 2, "{all:?}");
                }
                for i in 0..3 {
                    let (isolated, one) = paired_frame(&a, &b, f, Some(i), size, zoom);
                    assert_eq!(isolated, charts);
                    assert!(one.contains(range));
                    assert!(one.iter().any(|s| s == "512 of 512 hits shown"));
                    if f == 3 && i == 0 {
                        for label in [
                            "F  486.1327 nm",
                            "89.363 µm",
                            "56.981 µm",
                            "−2.453 µm",
                            "+0.273 µm",
                        ] {
                            assert!(one.iter().any(|s| s == label), "{one:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn paired_missing_origins_and_dark_fields_show_no_spurious_zero() {
        let size = vec2(450., 485.);
        let a = study(achromat());
        let mut p = a.design().prescription().clone();
        p.surfaces.last_mut().unwrap().gap = 9989.135791;
        paired_frame(
            &study(Design::compile(p.clone(), 1).unwrap()),
            &a,
            3,
            None,
            size,
            1.,
        );
        p.surfaces.last_mut().unwrap().gap = 96.39;
        p.name = "長\u{202e}\n".repeat(600);
        let mut b = study(Design::compile(p, 2).unwrap());
        let mut report = b.design().compare(&AtomicBool::new(false)).unwrap();
        let f = &mut report.fields[3];
        f.unresolved_flux = 0.25;
        f.valid_flux = 0.75;
        f.combined = None;
        f.lines[2].metrics = None;
        f.lines[2].unresolved_flux = 1.;
        b.spots = prepare(Arc::new(report), &|| Ok(())).unwrap();
        let (_, all) = paired_frame(&a, &b, 3, None, size, 1.);
        for label in [
            "Unresolved samples",
            "25.00%",
            "Unavailable",
            "Detector z  104.39 mm",
        ] {
            assert!(all.iter().any(|s| s == label), "{all:?}");
        }
        let (_, line) = paired_frame(&a, &b, 3, Some(0), size, 1.);
        assert!(line.iter().any(|s| s == "Line centroid"));
        let mut p = a.design().prescription().clone();
        p.imaging.as_mut().unwrap().fields[3].angle_deg = 80.;
        p.surfaces[1].semi_diameter = 0.001;
        let dark = study(Design::compile(p, 1).unwrap());
        let (_, blocked) = paired_frame(&dark, &dark, 3, None, size, 1.);
        assert_eq!(
            blocked
                .iter()
                .filter(|s| *s == "No area rays transmitted")
                .count(),
            2
        );
        assert!(!blocked.iter().any(|s| s.starts_with('±')));
        for labels in [all, blocked] {
            assert!(!labels.iter().any(|s| s == "0 µm"));
        }
    }
}
