//! Through-focus RMS in the homogeneous image space. See docs/focus-curve.md.
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Shape, pos2, vec2};
use meridian_core::Outcome;
use meridian_project::{
    Design,
    job::JobError,
    worker::{Exits, Frame},
};
use std::sync::{Arc, Weak};

mod sweep;
pub(super) use sweep::Sweep;

#[derive(Clone, Default)]
pub struct Curve {
    exits: Weak<Exits>,
    fit: Option<Fit>,
}

// Use the CPU's admissible best focus as origin when available. This
// avoids subtracting nearly equal second moments at a sharp minimum.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fit {
    origin: f64,
    clearance: f64,
    pp: f64,
    pq: f64,
    qq: f64,
}

struct Sum(f64, f64);
impl Sum {
    fn add(&mut self, value: f64) {
        let y = value - self.1;
        let next = self.0 + y;
        self.1 = (next - self.0) - y;
        self.0 = next;
    }
}

impl Fit {
    fn measure(
        design: &Design,
        frame: &Frame,
        check: &dyn Fn() -> Result<(), JobError>,
    ) -> Result<Option<Self>, JobError> {
        let rear = design.rear_z_m();
        let mut clearance = design
            .system()
            .surfaces()
            .iter()
            .map(|s| s.z_at(s.semi_diameter) - rear)
            .fold(0.0, f64::max);
        let analysis = frame.report.spot;
        let origin = analysis.best.map_or(clearance, |s| s.gap_m);
        let mut p = [0.; 2];
        let mut q = [0.; 2];
        let [mut flux, mut pp, mut pq, mut qq] = [const { Sum(0., 0.) }; 4];
        let exits = &frame.exits;
        for (slot, (ray, &weight)) in exits.results.iter().zip(&exits.pupil.weights).enumerate() {
            if slot % 4096 == 0 {
                check()?;
            }
            let Outcome::Transmitted {
                position,
                direction,
            } = ray.outcome
            else {
                continue;
            };
            let dz = position[2] - rear;
            clearance = clearance.max(dz);
            if weight == 0. {
                continue;
            }
            let w = weight / analysis.valid_flux;
            let old = flux.0;
            flux.add(w);
            let a = w / flux.0;
            // Weighted online update of the three centered products.
            let b = old * a;
            for k in 0..2 {
                let slope = direction[k] / direction[2];
                let dp = slope.mul_add(origin - dz, position[k]) - p[k];
                let dq = slope - q[k];
                pp.add(b * dp * dp);
                pq.add(b * dp * dq);
                qq.add(b * dq * dq);
                p[k] = a.mul_add(dp, p[k]);
                q[k] = a.mul_add(dq, q[k]);
            }
        }
        let fit = Fit {
            origin,
            clearance,
            pp: pp.0 / flux.0,
            pq: pq.0 / flux.0,
            qq: qq.0 / flux.0,
        };
        Ok([fit.pp, fit.pq, fit.qq]
            .into_iter()
            .all(f64::is_finite)
            .then_some(fit))
    }

    fn um(self, gap_m: f64) -> Option<f64> {
        let delta = gap_m - self.origin;
        let radius = delta
            .mul_add(delta.mul_add(self.qq, 2. * self.pq), self.pp)
            .sqrt()
            * 1e6;
        radius.is_finite().then_some(radius)
    }
}

struct Chart {
    fit: Fit,
    lo: f64,
    hi: f64,
    limited: bool,
    top: f64,
}

impl Chart {
    fn bounded(fit: Fit, lo: f64, hi: f64, limited: bool) -> Result<Self, &'static str> {
        // Norms of affine functions are convex. Only the endpoints
        // are needed to set an upper bound on the vertical scale.
        let bound = fit.um(lo).ok_or(LIMIT)?.max(fit.um(hi).ok_or(LIMIT)?);
        let top = if bound == 0. { 1. } else { bound * 1.10 };
        if !top.is_finite() {
            return Err(LIMIT);
        }
        Ok(Self {
            fit,
            lo,
            hi,
            limited,
            top,
        })
    }

    fn contains(&self, gap_m: f64) -> bool {
        (self.lo..=self.hi).contains(&gap_m)
    }

    fn interval(&self, design: &Design, near_mm: f64, far_mm: f64) -> Result<Self, &'static str> {
        if !near_mm.is_finite() || !far_mm.is_finite() || near_mm <= 0. {
            return Err("Enter two positive, finite gaps in mm.");
        }
        if far_mm <= near_mm {
            return Err("The far gap must exceed the near gap.");
        }
        let (lo, hi) = (near_mm * 1e-3, far_mm * 1e-3);
        let clear = |g| g > self.fit.clearance && design.clears_optics(g);
        if !clear(lo) || !clear(hi) {
            return Err("Both planes must clear the lens and transmitted exits.");
        }
        // The plot uses a 128-step mesh. Reject indistinguishable axis
        // labels and endpoints that collapse at the last vertex.
        if design.rear_z_m() + lo >= design.rear_z_m() + hi
            || lo + (hi - lo) / 128. == lo
            || hi - (hi - lo) / 128. == hi
            || Self::precision(lo, hi) > 9
        {
            return Err("Widen the range to distinguish the two gaps.");
        }
        Self::bounded(self.fit, lo, hi, false)
    }

    // Keep rounding below one mesh interval. Comparing only the two
    // rounded endpoints fails for a short sweep across a rounding boundary.
    fn precision(lo: f64, hi: f64) -> usize {
        let step = (hi - lo) / 128.;
        (hi.log10().floor() - step.log10().floor()).max(3.) as usize
    }

    fn gap_text(&self, gap_m: f64) -> String {
        let mm = gap_m * 1e3;
        let digits = Self::precision(self.lo, self.hi).min(9);
        if (0.001..10000.).contains(&mm) {
            let places = (digits as i32 - mm.log10().floor() as i32).max(0) as usize;
            format!("{mm:.places$}")
        } else {
            format!("{mm:.digits$e}")
        }
    }

    fn gap(&self, fraction: f64) -> f64 {
        (self.hi - self.lo)
            .mul_add(fraction, self.lo)
            .clamp(self.lo, self.hi)
    }

    fn at(&self, r: Rect, g: f64, y: f64) -> Pos2 {
        pos2(
            r.left() + r.width() * ((g - self.lo) / (self.hi - self.lo)) as f32,
            r.bottom() - r.height() * (y / self.top) as f32,
        )
    }
}

const LIMIT: &str = "Detector range exceeds plotting precision";

impl Curve {
    // Keep the small fit for refocus jobs, never the exit bundle itself.
    // Publish its identity only after the entire fit has completed.
    pub fn prepare(
        &mut self,
        design: &Design,
        frame: &Frame,
        check: &dyn Fn() -> Result<(), JobError>,
    ) -> Result<(), JobError> {
        let key = Arc::downgrade(&frame.exits);
        if !self.exits.ptr_eq(&key) {
            self.fit = Fit::measure(design, frame, check)?;
            self.exits = key;
        }
        Ok(())
    }

    fn chart(&self, d: &Design, frame: &Arc<Frame>) -> Result<Chart, &'static str> {
        let a = frame.report.spot;
        if d.imaging().is_some()
            || !self.exits.ptr_eq(&Arc::downgrade(&frame.exits))
            || d.revision() != frame.report.revision
            || a.current.is_some_and(|s| s.gap_m != d.gap_m())
        {
            return Err("Waiting for a matching on-axis result");
        }
        if a.current.is_none() {
            return Err("No rays reached the detector");
        }
        let fit = self.fit.ok_or(LIMIT)?;
        let now = d.gap_m();
        let (center, span) = a.best.map_or((now, 0.10), |b| (b.gap_m, 0.03));
        let mut lo = (center * (1. - span)).min(now * 0.995);
        let hi = (center * (1. + span)).max(now * 1.005);
        let valid = |gap| gap > fit.clearance && d.clears_optics(gap);
        let limited = !valid(lo);
        if limited {
            lo = fit.clearance + (now.min(center) - fit.clearance) * 0.5;
            if !valid(lo) {
                lo = now.min(center);
            }
        }
        if !valid(lo) || !valid(hi) || lo >= hi || !(hi * 1e3).is_finite() {
            return Err(LIMIT);
        }
        Chart::bounded(fit, lo, hi, limited)
    }

    /// One click returns a proposed gap in mm, never a model mutation.
    pub fn show(&self, ui: &mut egui::Ui, design: &Design, frame: &Arc<Frame>) -> Option<f64> {
        let chart = match self.chart(design, frame) {
            Ok(chart) => chart,
            Err(msg) => {
                ui.strong("Through focus");
                ui.label(msg);
                return None;
            }
        };
        chart.draw(ui, design, frame, true)
    }
}

impl Chart {
    fn draw(
        &self,
        ui: &mut egui::Ui,
        design: &Design,
        frame: &Frame,
        editable: bool,
    ) -> Option<f64> {
        let chart = self;
        let sense = if editable {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (area, response) = ui.allocate_exact_size(vec2(ui.available_width(), 152.), sense);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Image, ui.is_enabled(), "Through focus")
        });
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_description(format!(
                "RMS radius in micrometres over detector gaps from {} to {} mm. {}",
                number(chart.lo * 1e3),
                number(chart.hi * 1e3),
                if editable {
                    "Open Sweep to inspect values with the detector fixed."
                } else {
                    "Read only."
                }
            ));
        });
        let plot = Rect::from_min_max(area.min + vec2(65., 48.), area.max - vec2(16., 25.));
        let p = ui.painter_at(area);
        let ink = ui.visuals().text_color();
        let rule = ui.visuals().widgets.noninteractive.bg_stroke.color;
        let (teal, blue) = if ui.visuals().dark_mode {
            (
                Color32::from_rgb(105, 242, 209),
                Color32::from_rgb(124, 191, 255),
            )
        } else {
            (
                Color32::from_rgb(8, 119, 109),
                Color32::from_rgb(21, 101, 183),
            )
        };
        let label = |at, align, s: &str, color| {
            p.text(at, align, s, FontId::proportional(12.), color);
        };
        p.text(
            area.min,
            Align2::LEFT_TOP,
            "Through focus",
            FontId::proportional(17.),
            ink,
        );
        if plot.width() < 190. {
            return None;
        }
        let best = frame.report.spot.best.filter(|b| self.contains(b.gap_m));
        let current = frame.report.spot.current.filter(|c| self.contains(c.gap_m));
        let top = area.top() + 10.;
        let end = area.right() - 4.;
        let current_x = end - if best.is_some() { 124. } else { 58. };
        if current.is_some() {
            p.circle_filled(pos2(current_x, top), 3.8, blue);
            label(
                pos2(current_x + 9., top),
                Align2::LEFT_CENTER,
                if ui.is_enabled() { "Current" } else { "Shown" },
                blue,
            );
        }
        if best.is_some() {
            p.circle_stroke(pos2(end - 47., top), 4., (1.7, teal));
            label(pos2(end, top), Align2::RIGHT_CENTER, "Best", teal);
        }
        let sub = area.top() + 32.;
        label(
            pos2(area.left(), sub),
            Align2::LEFT_CENTER,
            "RMS radius (µm)",
            ink,
        );
        let hover = response
            .interact_pointer_pos()
            .or_else(|| response.hover_pos())
            .filter(|&v| plot.contains(v))
            .and_then(|pos| {
                let g = chart.gap(f64::from((pos.x - plot.left()) / plot.width()));
                chart.fit.um(g).map(|y| (g, y))
            });
        let hint = match best {
            _ if !editable => "Read only",
            None if chart.fit.qq == 0. => "Flat curve · no unique focus",
            None if chart.limited => "Optics limit · no valid minimum",
            None => "No reachable minimum",
            Some(_) if chart.limited => "Range limited by optics",
            Some(_) if !ui.is_enabled() => "Read only",
            Some(_) => "Click to set gap",
        };
        let readout =
            hover.map(|(g, y)| format!("{} mm   ·   {} µm", chart.gap_text(g), number(y)));
        label(
            pos2(end, sub),
            Align2::RIGHT_CENTER,
            readout.as_deref().unwrap_or(hint),
            teal,
        );
        for y in [0., chart.top / 2., chart.top] {
            let l = chart.at(plot, chart.lo, y);
            p.line_segment([l, pos2(plot.right(), l.y)], (1., rule));
            label(l - vec2(7., 0.), Align2::RIGHT_CENTER, &number(y), ink);
        }
        let baseline = plot.bottom() + 15.;
        let [near, far] = [chart.lo, chart.hi].map(|gap| chart.gap_text(gap));
        label(pos2(plot.left(), baseline), Align2::LEFT_CENTER, &near, ink);
        label(
            pos2(plot.center().x, baseline),
            Align2::CENTER_CENTER,
            "Gap (mm)",
            ink,
        );
        label(
            pos2(plot.right(), baseline),
            Align2::RIGHT_CENTER,
            &far,
            ink,
        );
        let mut gaps: Vec<_> = (0..=128).map(|i| chart.gap(i as f64 / 128.)).collect();
        if let Some(c) = current {
            gaps.push(c.gap_m);
        }
        if let Some(b) = best {
            gaps.push(b.gap_m);
        }
        gaps.sort_unstable_by(f64::total_cmp);
        let mut points = Vec::with_capacity(gaps.len());
        for g in gaps {
            let Some(y) = chart.fit.um(g) else {
                label(plot.center(), Align2::CENTER_CENTER, LIMIT, ink);
                return None;
            };
            points.push(chart.at(plot, g, y));
        }
        // A translucent fill to the zero baseline preserves the axis scale.
        let mut fill = egui::Mesh::default();
        for (i, &pos) in points.iter().enumerate() {
            fill.colored_vertex(pos, teal.gamma_multiply(0.16));
            fill.colored_vertex(pos2(pos.x, plot.bottom()), teal.gamma_multiply(0.025));
            let n = (2 * i) as u32;
            if n != 0 {
                fill.add_triangle(n - 2, n - 1, n);
                fill.add_triangle(n, n - 1, n + 1);
            }
        }
        p.add(fill);
        p.add(Shape::line(points, (2., teal)));
        if let Some(b) = best {
            let at = chart.at(plot, b.gap_m, b.rms_radius_m * 1e6);
            p.circle_stroke(at, 6., (2., teal));
        }
        if let Some(now) = current {
            let at = chart.at(plot, now.gap_m, now.rms_radius_m * 1e6);
            p.line_segment([at, pos2(at.x, plot.bottom())], (1.3, blue));
            p.circle_filled(at, 4., blue);
        }
        let (g, value) = hover?;
        let selected = chart.at(plot, g, value);
        p.line_segment(
            [
                pos2(selected.x, plot.top()),
                pos2(selected.x, plot.bottom()),
            ],
            (1., ink),
        );
        p.circle_filled(selected, 3., ink);
        if !editable {
            return None;
        }
        let mm = g * 1e3;
        let clicked = response.clicked();
        response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Click to set this detector gap");
        (clicked && design.clears_optics(mm * 1e-3) && mm * 1e-3 > chart.fit.clearance)
            .then_some(mm)
    }
}

fn number(x: f64) -> String {
    if x == 0. {
        "0".into()
    } else if (0.001..10000.).contains(&x.abs()) {
        let digits = (3. - x.abs().log10().floor()) as usize;
        format!("{x:.digits$}")
    } else {
        format!("{x:.3e}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use meridian_project::{
        schema::{Prescription, Shape},
        worker::SpotWorker,
    };
    use std::{sync::mpsc, time::Duration};

    fn input() -> Prescription {
        Design::load(include_str!("../../../examples/singlet.json"), 1)
            .unwrap()
            .prescription()
            .clone()
    }

    fn worker() -> (SpotWorker, mpsc::Receiver<()>) {
        let (tx, rx) = mpsc::channel();
        (SpotWorker::new(move || tx.send(()).unwrap()).unwrap(), rx)
    }

    fn run(w: &mut (SpotWorker, mpsc::Receiver<()>), p: Prescription) -> (Design, Arc<Frame>) {
        let d = Design::compile(p, 42).unwrap();
        w.0.submit(&d, &[]);
        w.1.recv_timeout(Duration::from_secs(5)).unwrap();
        (d, w.0.poll().unwrap().result.unwrap())
    }

    // Independent two-pass weighted sums on explicitly projected exits.
    fn direct(d: &Design, f: &Frame, g: f64) -> f64 {
        let z = d.rear_z_m() + g;
        let mut samples = Vec::new();
        for (r, &w) in f.exits.results.iter().zip(&f.exits.pupil.weights) {
            if let Outcome::Transmitted {
                position: [x, y, h],
                direction: [u, v, t],
            } = r.outcome
            {
                let distance = (z - h) / t;
                samples.push((x + distance * u, y + distance * v, w));
            }
        }
        let flux: f64 = samples.iter().map(|p| p.2).sum();
        let cx = samples.iter().map(|p| p.2 * p.0).sum::<f64>() / flux;
        let cy = samples.iter().map(|p| p.2 * p.1).sum::<f64>() / flux;
        let sum: f64 = samples
            .iter()
            .map(|&(x, y, w)| w * ((x - cx).powi(2) + (y - cy).powi(2)))
            .sum();
        (sum / flux).sqrt() * 1e6
    }

    fn cpu_radius(d: &Design, f: &Frame, g: f64) -> f64 {
        meridian_core::spot::analyze(&f.exits.results, &f.exits.pupil.weights, d.rear_z_m(), g)
            .unwrap()
            .current
            .unwrap()
            .rms_radius_m
            * 1e6
    }

    #[test]
    fn read_only_intervals_match_independent_signed_angle_traces() {
        let mut w = worker();
        for (clear, radii) in [
            (
                10.,
                [15.790817089, 17.946734319, 35.806668093, 42.418218856],
            ),
            (4., [18.928979259, 6.725528837, 17.221979253, 22.490332037]),
        ] {
            let mut p = input();
            p.surfaces[0].semi_diameter = clear;
            let (d, f) = run(&mut w, p);
            let mut curve = Curve::default();
            curve.prepare(&d, &f, &|| Ok(())).unwrap();
            let auto = curve.chart(&d, &f).unwrap();
            // Independent meridional Snell trace, projected at each gap.
            // Current is outside the first interval. Best is below the second.
            for (lo, hi, expected) in [(48.5, 48.8, &radii[..2]), (49.1, 49.2, &radii[2..])] {
                let chart = auto.interval(&d, lo, hi).unwrap();
                for (gap, y) in [(chart.lo, expected[0]), (chart.hi, expected[1])] {
                    let predicted = chart.fit.um(gap).unwrap();
                    assert!((predicted - direct(&d, &f, gap)).abs() < 1e-8);
                    assert!((predicted - y).abs() < 1e-8);
                    assert!((predicted - cpu_radius(&d, &f, gap)).abs() < 1e-8);
                    assert!(predicted <= chart.top);
                }
                assert_eq!(
                    chart.contains(f.report.spot.current.unwrap().gap_m),
                    lo > 49.
                );
            }
            for (a, b) in [
                (0., 1.),
                (f64::NAN, 1.),
                (48., f64::INFINITY),
                (49., 48.),
                (49., 49.),
                (49., 49_f64.next_up()),
                (1., 1e308),
            ] {
                assert!(auto.interval(&d, a, b).is_err(), "{a} .. {b}");
            }
        }
    }

    #[test]
    fn narrow_ranges_use_consistent_axis_and_hover_precision() {
        let (d, f) = run(&mut worker(), input());
        let mut curve = Curve::default();
        curve.prepare(&d, &f, &|| Ok(())).unwrap();
        let auto = curve.chart(&d, &f).unwrap();
        for (a, b) in [(48.60499, 48.60501), (48.6254, 48.6255), (49.1, 49.2)] {
            let chart = auto.interval(&d, a, b).unwrap();
            for i in 0..=128 {
                let g = chart.gap(i as f64 / 128.);
                let label: f64 = chart.gap_text(g).parse().unwrap();
                assert!((label - g * 1e3).abs() < (b - a) / 128.);
            }
        }
    }

    #[test]
    fn sampled_curve_matches_direct_projections_and_cpu() {
        let mut w = worker();
        let mut c = Curve::default();
        for clear in [10., 4.] {
            let mut p = input();
            p.surfaces[0].semi_diameter = clear;
            let (d, f) = run(&mut w, p);
            c.prepare(&d, &f, &|| Ok(())).unwrap();
            let chart = c.chart(&d, &f).unwrap();
            for i in 0..=32 {
                let g = chart.gap(i as f64 / 32.);
                assert!(d.clears_optics(g));
                let y = chart.fit.um(g).unwrap();
                let cpu = cpu_radius(&d, &f, g);
                assert!((y - direct(&d, &f, g)).abs() < 1e-8);
                assert!((y - cpu).abs() < 1e-8);
            }
            let b = f.report.spot.best.unwrap();
            assert!((chart.fit.um(b.gap_m).unwrap() - b.rms_radius_m * 1e6).abs() < 1e-8);
        }
    }

    #[test]
    fn same_revision_can_reuse_exits_or_change_models() {
        let mut w = worker();
        let mut c = Curve::default();
        let mut p = input();
        let (d, f) = run(&mut w, p.clone());
        c.prepare(&d, &f, &|| Ok(())).unwrap();
        let first = c.chart(&d, &f).unwrap();
        p.surfaces[1].gap = 49.8;
        let (d2, f2) = run(&mut w, p.clone());
        assert!(Arc::ptr_eq(&f.exits, &f2.exits));
        c.prepare(&d2, &f2, &|| panic!("refocus measured a second fit"))
            .unwrap();
        assert_eq!(c.chart(&d2, &f2).unwrap().fit, first.fit);
        assert!(c.chart(&d, &f2).is_err());
        for face in &mut p.surfaces {
            face.shape = Shape::Plane {};
        }
        let (d3, f3) = run(&mut w, p.clone());
        assert!(c.chart(&d3, &f3).is_err());
        assert!(
            c.prepare(&d3, &f3, &|| Err(meridian_core::Cancelled.into()))
                .is_err()
        );
        assert!(c.chart(&d3, &f3).is_err());
        assert_eq!(c.chart(&d2, &f2).unwrap().fit, first.fit);
        c.prepare(&d3, &f3, &|| Ok(())).unwrap();
        let flat = c.chart(&d3, &f3).unwrap();
        assert!(f3.report.spot.best.is_none());
        assert_eq!(flat.fit.qq, 0.);
        assert_eq!(flat.fit.um(flat.lo), flat.fit.um(flat.hi));
        p.surfaces[0].semi_diameter = 0.001;
        let (d4, f4) = run(&mut w, p);
        c.prepare(&d4, &f4, &|| Ok(())).unwrap();
        assert!(c.chart(&d4, &f4).is_err());
    }

    #[test]
    fn diverging_lens_restricts_the_gap_to_the_clear_side() {
        let mut p = input();
        p.surfaces[0].shape = Shape::Plane {};
        p.surfaces[1].shape = Shape::Sphere { radius: 10. };
        p.surfaces[1].gap = 10.01;
        let (d, f) = run(&mut worker(), p);
        let mut curve = Curve::default();
        curve.prepare(&d, &f, &|| Ok(())).unwrap();
        let chart = curve.chart(&d, &f).unwrap();
        assert!(f.report.spot.best.is_none());
        assert!(chart.limited && chart.lo > 0.01 && chart.lo <= d.gap_m());
        assert!(chart.interval(&d, 10., 11.).is_err());
        assert!(chart.interval(&d, 10.01, 11.).is_ok());
        assert!(chart.fit.um(chart.lo).unwrap() < chart.fit.um(chart.hi).unwrap());
        for g in [chart.lo, chart.hi] {
            assert!((chart.fit.um(g).unwrap() - direct(&d, &f, g)).abs() < 1e-8);
        }
    }

    #[test]
    fn moving_centroid_with_unequal_weights() {
        use meridian_core::{Failure, spot};
        use std::sync::atomic::AtomicBool;
        let mut p = input();
        p.analysis.rings = 1;
        p.analysis.azimuths = 3;
        let d = Design::compile(p, 1).unwrap();
        let mut run = d.analyze(&[], &AtomicBool::new(false)).unwrap();
        run.pupil.weights = vec![1., 3., 8.];
        let rear = d.rear_z_m();
        for (i, [x, y, dx, dy]) in [[2., 3., 1., 0.], [8., 1., -1., -1.]]
            .into_iter()
            .enumerate()
        {
            run.results[i].outcome = Outcome::Transmitted {
                position: [x, y, rear],
                direction: [dx, dy, 1.],
            };
        }
        run.results[2].outcome = Outcome::Failed {
            surface: 1,
            reason: Failure::Clipped,
        };
        run.report.spot = spot::analyze(&run.results, &run.pupil.weights, rear, d.gap_m()).unwrap();
        let frame = Frame {
            exits: Arc::new(Exits {
                pupil: run.pupil,
                results: run.results,
            }),
            report: run.report,
            intercepts_m: vec![],
            reprojected: false,
        };
        let fit = Fit::measure(&d, &frame, &|| Ok(())).unwrap().unwrap();
        for g in [0.05, 1., 2., 3.] {
            let want = (3. / 16. * (5. * (g - 2_f64).powi(2) + 20.)).sqrt();
            assert!((fit.um(g).unwrap() * 1e-6 - want).abs() < 1e-12);
        }
    }

    #[test]
    fn click_on_best_marker_returns_one_gap_in_millimetres() {
        use egui::{Event, Modifiers, PointerButton, RawInput};
        let (d, f) = run(&mut worker(), input());
        let ctx = egui::Context::default();
        let mut curve = Curve::default();
        curve.prepare(&d, &f, &|| Ok(())).unwrap();
        let step = |events| {
            let mut click = None;
            let out = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(445., 180.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            click = curve.show(ui, &d, &f).or(click);
                        });
                },
            );
            (click, out)
        };
        let (_, out) = step(vec![]);
        let at = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Circle(c) if c.radius == 6. => Some(c.center),
                _ => None,
            })
            .unwrap();
        let press = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        assert_eq!(step(vec![Event::PointerMoved(at), press(true)]).0, None);
        let g = step(vec![press(false)]).0.unwrap();
        assert!((g - f.report.spot.best.unwrap().gap_m * 1e3).abs() < 1e-5);
        assert_eq!(step(vec![]).0, None);
    }
}
