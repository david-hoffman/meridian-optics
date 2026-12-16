//! Linked, toolkit-independent views of one completed on-axis CPU run.
//! Layout points use [z, y] in mm. Detector points use absolute [x, y] in µm.
//! Keep geometry in f64 until the renderer converts local pixels.

use meridian_core::{Backend, Cpu, Outcome, Paths, RayResult, Surface, spot};
use meridian_project::{
    Design,
    job::{self, JobError, Report, Run},
    worker::Frame,
};
use std::sync::{Arc, atomic::AtomicBool};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: [f64; 2],
    pub max: [f64; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    center: [f64; 2],
    anchor_px: [f64; 2],
    pub px_per_unit: f64,
}

impl Bounds {
    /// Fit inside a screen rectangle with a single isotropic scale. Supply
    /// the inner plot area after reserving any margins for ticks and labels.
    pub fn fit(self, top_left_px: [f64; 2], size_px: [f64; 2]) -> Transform {
        let center = std::array::from_fn(|k| 0.5 * self.min[k] + 0.5 * self.max[k]);
        let anchor_px = std::array::from_fn(|k| top_left_px[k] + 0.5 * size_px[k]);
        let mut scale = f64::INFINITY;
        for (k, size) in size_px.into_iter().enumerate() {
            let span = self.max[k] - self.min[k];
            if span > 0.0 {
                scale = scale.min(size / span);
            }
        }
        Transform {
            center,
            anchor_px,
            px_per_unit: if scale.is_finite() && scale > 0.0 {
                scale
            } else {
                1.0
            },
        }
    }

    fn extend(&mut self, point: [f64; 2]) {
        for (k, v) in point.into_iter().enumerate() {
            self.min[k] = self.min[k].min(v);
            self.max[k] = self.max[k].max(v);
        }
    }
}

impl Transform {
    pub fn project(self, [x, y]: [f64; 2]) -> [f64; 2] {
        [
            self.anchor_px[0] + (x - self.center[0]) * self.px_per_unit,
            self.anchor_px[1] - (y - self.center[1]) * self.px_per_unit,
        ]
    }

    pub fn unproject(self, [x, y]: [f64; 2]) -> [f64; 2] {
        [
            self.center[0] + (x - self.anchor_px[0]) / self.px_per_unit,
            self.center[1] - (y - self.anchor_px[1]) / self.px_per_unit,
        ]
    }
}

#[derive(Clone, Debug)]
pub struct Face {
    pub id: String,
    /// Lower rim to upper rim. Includes the vertex.
    pub points_mm: Vec<[f64; 2]>,
    pub n_after: f64,
    pub stop: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RayPath {
    pub id: u64,
    pub points_mm: Vec<[f64; 2]>,
    pub failed_surface: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub id: u64,
    pub xy_um: [f64; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rejected {
    pub id: u64,
    /// Zero-based index in Views::surfaces.
    pub surface: usize,
    pub status: &'static str,
}

pub const GRID_SIDE: usize = 256;
// One short arc of a densely sampled pupil. Keep this a divisor of
// the 4096-hit cancellation interval.
const BLOCK_SIZE: usize = 16;

/// Full launch-ordered detector table with a scale-independent overview.
/// Store the first hit from each occupied cell contiguously so resizing a
/// fitted plot need not fetch scattered rows. Pinning shares both arrays.
#[derive(Debug, PartialEq)]
pub struct Spots {
    rows: Vec<Spot>,
    pub overview: Vec<Spot>,
    // Exact physical bounds for each consecutive block, including its
    // final partial block. Do not reorder or infer ID ranges from positions.
    blocks: Vec<Bounds>,
}

impl std::ops::Deref for Spots {
    type Target = [Spot];

    fn deref(&self) -> &Self::Target {
        &self.rows
    }
}

impl Spots {
    pub fn blocks(&self) -> impl Iterator<Item = (&[Spot], &Bounds)> {
        self.rows.chunks(BLOCK_SIZE).zip(&self.blocks)
    }

    pub fn new(
        rows: Vec<Spot>,
        extent: f64,
        check: &dyn Fn() -> Result<(), JobError>,
    ) -> Result<Self, JobError> {
        let mut overview = Vec::new();
        let mut blocks = Vec::new();
        if rows.len() > GRID_SIDE * GRID_SIDE {
            let mut seen = vec![false; GRID_SIDE * GRID_SIDE];
            let cell =
                |v: f64| (((v / extent + 1.) * (GRID_SIDE / 2) as f64) as usize).min(GRID_SIDE - 1);
            blocks.reserve_exact(rows.len().div_ceil(BLOCK_SIZE));
            for (i, chunk) in rows.chunks(BLOCK_SIZE).enumerate() {
                let first = i * BLOCK_SIZE;
                if first.is_multiple_of(4096) {
                    check()?;
                }
                let mut bounds = Bounds {
                    min: chunk[0].xy_um,
                    max: chunk[0].xy_um,
                };
                for spot in chunk {
                    bounds.extend(spot.xy_um);
                    let [x, y] = spot.xy_um.map(cell);
                    let key = y * GRID_SIDE + x;
                    if !seen[key] {
                        overview.push(*spot);
                        seen[key] = true;
                    }
                }
                blocks.push(bounds);
            }
        }
        Ok(Self {
            rows,
            overview,
            blocks,
        })
    }
}

#[derive(Clone, Debug)]
pub struct Views {
    pub revision: u64,
    pub surfaces: Vec<Face>,
    pub sensor_z_mm: f64,
    pub rays: Vec<RayPath>,
    /// Pinning shares this immutable table without retaining the worker or exits.
    pub spots: Arc<Spots>,
    ordinal_ids: bool,
    pub centroid_um: Option<[f64; 2]>,
    pub failed: Vec<Rejected>,
    pub layout: Bounds,
    pub spot: Bounds,
}

fn scaled(value: f64, units: f64) -> Result<f64, JobError> {
    let result = value * units;
    if result.is_finite() {
        Ok(result)
    } else {
        Err("plot coordinate out of range".into())
    }
}

fn section([_, y, z]: [f64; 3]) -> Result<[f64; 2], JobError> {
    Ok([scaled(z, 1e3)?, scaled(y, 1e3)?])
}

fn detector([x, y]: [f64; 2]) -> Result<[f64; 2], JobError> {
    Ok([scaled(x, 1e6)?, scaled(y, 1e6)?])
}

// Uniform polar angles bound the chord error near a hemispherical rim.
// Evaluate every sag with the same signed cap convention as the CPU kernel.
fn profile(s: Surface) -> Result<Vec<[f64; 2]>, JobError> {
    let h = s.semi_diameter;
    let angle = s.radius.map_or(0.0, |r| (h / r.abs()).asin());
    let half = if angle > 0.0 {
        (angle * 256.0 / std::f64::consts::PI).ceil().max(8.0) as usize
    } else {
        1
    };
    (0..=2 * half)
        .map(|i| {
            let fraction = (i as f64 - half as f64) / half as f64;
            let y = if i == 0 || i == 2 * half {
                h * fraction
            } else if let Some(r) = s.radius {
                (r.abs() * (angle * fraction).sin()).clamp(-h, h)
            } else {
                0.0
            };
            section([0.0, y, s.z_at(y)])
        })
        .collect()
}

// Use approximately equal steps in radius, sampling actual annulus midpoints.
// Azimuths closest to ±y are mirrors even when their count is odd.
fn layout_slots(design: &Design) -> Vec<usize> {
    let s = design.prescription().analysis;
    let az = (s.azimuths + 2) / 4;
    let mut slots = Vec::with_capacity(14);
    for step in 0..=6 {
        let ring = (step * step * s.rings / 36).min(s.rings - 1);
        slots.push(ring * s.azimuths + az);
        slots.push(ring * s.azimuths + s.azimuths - az);
    }
    slots.sort_unstable();
    slots.dedup();
    slots
}

/// Pass these sample IDs to Design::analyze to retain a sparse layout.
pub fn layout_ids(design: &Design) -> Vec<u64> {
    layout_slots(design).into_iter().map(|i| i as u64).collect()
}

/// Borrow one completed analysis without cloning a worker's exit bundle.
/// Frames already include projected detector coordinates. Synchronous runs
/// project those coordinates on demand through the same CPU routine.
pub struct Snapshot<'a> {
    report: &'a Report,
    pupil: &'a spot::Pupil,
    results: &'a [RayResult],
    intercepts: Option<&'a [Option<[f64; 2]>]>,
}

impl<'a> From<&'a Run> for Snapshot<'a> {
    fn from(run: &'a Run) -> Self {
        Self {
            report: &run.report,
            pupil: &run.pupil,
            results: &run.results,
            intercepts: None,
        }
    }
}

impl<'a> From<&'a Frame> for Snapshot<'a> {
    fn from(frame: &'a Frame) -> Self {
        Self {
            report: &frame.report,
            pupil: &frame.exits.pupil,
            results: &frame.exits.results,
            intercepts: Some(&frame.intercepts_m),
        }
    }
}

impl<'a> From<&'a Arc<Frame>> for Snapshot<'a> {
    fn from(frame: &'a Arc<Frame>) -> Self {
        frame.as_ref().into()
    }
}

impl Snapshot<'_> {
    fn intercept(&self, design: &Design, slot: usize) -> Result<[f64; 2], JobError> {
        let hit = match self.intercepts {
            Some(points) => points[slot],
            None => spot::intercept(
                self.results[slot].outcome,
                design.rear_z_m(),
                design.gap_m(),
            )?,
        };
        hit.ok_or_else(|| "missing detector hit".into())
    }
}

fn validate(design: &Design, run: &Snapshot<'_>) -> Result<(), JobError> {
    let a = design.prescription().analysis;
    let n = a.rings * a.azimuths;
    if design.imaging().is_some()
        || run.report.revision != design.revision()
        || run.results.len() != n
        || run.intercepts.is_some_and(|points| points.len() != n)
        || run.pupil.rays.len() != n
        || run.pupil.weights.len() != n
        || run
            .report
            .spot
            .current
            .is_some_and(|s| s.gap_m != design.gap_m())
    {
        return Err("layout needs a matching, completed on-axis run".into());
    }
    Ok(())
}

fn path_at(design: &Design, run: &Snapshot<'_>, slot: usize) -> Result<RayPath, JobError> {
    let launch = run.pupil.rays[slot];
    let result = &run.results[slot];
    if launch.id != result.id {
        return Err("mismatched launch ID".into());
    }
    // Selecting a non-displayed sample only needs one diagnostic retrace.
    let extra;
    let path = if result.path.is_empty() {
        extra = Cpu.trace_batch(
            design.system(),
            &[launch],
            Paths::All,
            &AtomicBool::new(false),
        )?;
        if extra[0].outcome != result.outcome {
            return Err("selected ray no longer matches run".into());
        }
        &extra[0].path
    } else {
        &result.path
    };
    let mut points_mm = Vec::with_capacity(path.len() + 2);
    points_mm.push(section(launch.position)?);
    for (i, hit) in path.iter().enumerate() {
        if hit.surface != i || i >= design.system().surfaces().len() {
            return Err("invalid ray interaction sequence".into());
        }
        points_mm.push(section(hit.position)?);
    }
    let failed_surface = match result.outcome {
        Outcome::Transmitted { .. } => {
            if path.len() != design.system().surfaces().len() {
                return Err("incomplete transmitted path".into());
            }
            let [x, y] = run.intercept(design, slot)?;
            points_mm.push(section([x, y, design.rear_z_m() + design.gap_m()])?);
            None
        }
        Outcome::Failed { surface, .. } => {
            if surface >= design.system().surfaces().len()
                || !(surface..=surface + 1).contains(&path.len())
            {
                return Err("invalid failed path".into());
            }
            Some(surface)
        }
    };
    Ok(RayPath {
        id: result.id,
        points_mm,
        failed_surface,
    })
}

/// Retrieve an arbitrary spot or failure by its original sample ID.
pub fn ray_path<'a>(
    design: &Design,
    run: impl Into<Snapshot<'a>>,
    id: u64,
) -> Result<RayPath, JobError> {
    let run = run.into();
    validate(design, &run)?;
    // Current pupil IDs are ordinal. Keep the ID check for arbitrary
    // caller-assigned samples and avoid a scan on each pointer move.
    let slot = usize::try_from(id)
        .ok()
        .filter(|&i| run.results.get(i).is_some_and(|r| r.id == id))
        .or_else(|| run.results.iter().position(|r| r.id == id))
        .ok_or("unknown ray ID")?;
    path_at(design, &run, slot)
}

impl Views {
    #[cfg(test)]
    pub fn new<'a>(design: &Design, run: impl Into<Snapshot<'a>>) -> Result<Self, JobError> {
        Self::prepare(design, run, &|| Ok(()))
    }

    pub fn prepare<'a>(
        design: &Design,
        run: impl Into<Snapshot<'a>>,
        check: &dyn Fn() -> Result<(), JobError>,
    ) -> Result<Self, JobError> {
        check()?;
        let run = run.into();
        validate(design, &run)?;
        let sensor_z_mm = scaled(design.rear_z_m() + design.gap_m(), 1e3)?;
        let height = scaled(design.beam_diameter_m() / 2.0, 1e3)?;
        let mut layout = Bounds {
            min: [scaled(design.launch_z_m(), 1e3)?, -height],
            max: [sensor_z_mm, height],
        };
        let mut surfaces = Vec::new();
        for (i, &s) in design.system().surfaces().iter().enumerate() {
            check()?;
            let points_mm = profile(s)?;
            for &point in &points_mm {
                layout.extend(point);
            }
            surfaces.push(Face {
                id: design.surface_id(i).to_owned(),
                points_mm,
                n_after: s.n_after,
                stop: i == design.stop(),
            });
        }
        let mut rays = Vec::new();
        for slot in layout_slots(design) {
            check()?;
            let path = path_at(design, &run, slot)?;
            for &point in &path.points_mm {
                layout.extend(point);
            }
            rays.push(path);
        }
        let survivors = run.report.spot.transmitted.min(run.results.len());
        let mut spots = Vec::with_capacity(survivors);
        let mut failed = Vec::with_capacity(run.results.len() - survivors);
        let mut extent = 0.0_f64;
        let mut ordinal_ids = true;
        for (slot, (launch, result)) in run.pupil.rays.iter().zip(run.results).enumerate() {
            if slot % 4096 == 0 {
                check()?;
            }
            if launch.id != result.id {
                return Err("mismatched launch ID".into());
            }
            let id = result.id;
            ordinal_ids &= id == slot as u64;
            match result.outcome {
                Outcome::Transmitted { .. } => {
                    let hit = run.intercept(design, slot)?;
                    let xy_um = detector(hit)?;
                    extent = extent.max(xy_um[0].abs()).max(xy_um[1].abs());
                    layout.extend([sensor_z_mm, hit[1] * 1e3]);
                    spots.push(Spot { id, xy_um });
                }
                Outcome::Failed { surface, .. } => {
                    if run.intercepts.is_some_and(|points| points[slot].is_some()) {
                        return Err("failed ray has detector position".into());
                    }
                    if surface >= surfaces.len() {
                        return Err("unknown failing surface".into());
                    }
                    failed.push(Rejected {
                        id,
                        surface,
                        status: job::status(result.outcome),
                    });
                }
            }
        }
        let centroid_um = run
            .report
            .spot
            .current
            .map(|s| detector(s.centroid_m))
            .transpose()?;
        if run.report.spot.transmitted != spots.len() || centroid_um.is_none() != spots.is_empty() {
            return Err("spot metrics do not match the ray table".into());
        }
        if extent == 0.0 {
            extent = 1.0;
        }
        let spot = Bounds {
            min: [-extent; 2],
            max: [extent; 2],
        };
        Ok(Self {
            revision: design.revision(),
            surfaces,
            sensor_z_mm,
            rays,
            spots: Arc::new(Spots::new(spots, extent, check)?),
            ordinal_ids,
            centroid_um,
            failed,
            layout,
            spot,
        })
    }

    // The worker assigns IDs in launch order. The synchronous adapter also
    // accepts caller-assigned IDs, which need not be monotone.
    pub fn spot_by_id(&self, id: u64) -> Option<&Spot> {
        if self.ordinal_ids {
            let slot = self.spots.binary_search_by_key(&id, |s| s.id).ok()?;
            self.spots.get(slot)
        } else {
            self.spots.iter().find(|s| s.id == id)
        }
    }

    pub fn failed_by_id(&self, id: u64) -> Option<&Rejected> {
        if self.ordinal_ids {
            let slot = self.failed.binary_search_by_key(&id, |s| s.id).ok()?;
            self.failed.get(slot)
        } else {
            self.failed.iter().find(|s| s.id == id)
        }
    }

    pub fn nearest_spot(&self, xy_um: [f64; 2], tolerance_um: f64) -> Option<u64> {
        closest(
            self.spots.iter().map(|p| (p.id, distance(xy_um, p.xy_um))),
            tolerance_um,
        )
    }

    pub fn nearest_ray(&self, zy_mm: [f64; 2], tolerance_mm: f64) -> Option<u64> {
        closest(
            self.rays
                .iter()
                .map(|r| (r.id, polyline(zy_mm, &r.points_mm))),
            tolerance_mm,
        )
    }

    pub fn nearest_surface(&self, zy_mm: [f64; 2], tolerance_mm: f64) -> Option<usize> {
        closest(
            self.surfaces
                .iter()
                .enumerate()
                .map(|(i, s)| (i, polyline(zy_mm, &s.points_mm))),
            tolerance_mm,
        )
    }
}

fn closest<T>(input: impl Iterator<Item = (T, f64)>, limit: f64) -> Option<T> {
    input
        .filter(|&(_, d)| d <= limit)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn polyline(p: [f64; 2], vertices: &[[f64; 2]]) -> f64 {
    let mut best = distance(p, vertices[0]);
    for pair in vertices.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        let length = distance(a, b);
        if length == 0.0 {
            continue;
        }
        let dx = (b[0] - a[0]) / length;
        let dy = (b[1] - a[1]) / length;
        let t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy).clamp(0.0, length);
        best = best.min(distance(p, [a[0] + dx * t, a[1] + dy * t]));
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    const INPUT: &str = include_str!("../../../examples/singlet.json");

    fn setup(clear_mm: f64) -> (Design, Run) {
        let mut p = Design::load(INPUT, 1).unwrap().prescription().clone();
        p.surfaces[0].semi_diameter = clear_mm;
        let design = Design::compile(p, 2).unwrap();
        let run = design
            .analyze(&layout_ids(&design), &AtomicBool::new(false))
            .unwrap();
        (design, run)
    }

    fn near(got: f64, want: f64) {
        assert!((got - want).abs() < 1.0e-10, "{got} != {want}");
    }

    #[test]
    fn preparation_can_stop_during_geometry_rows_and_overview() {
        let (d, _) = setup(10.);
        let mut source = d.prescription().clone();
        source.analysis.rings = 257;
        source.analysis.azimuths = 257;
        let d = Design::compile(source, 3).unwrap();
        let run = d.analyze(&layout_ids(&d), &AtomicBool::new(false)).unwrap();
        let blocks = run.results.len().div_ceil(4096);
        let geometry = 1 + d.system().surfaces().len() + layout_ids(&d).len();
        for limit in [1, 2, geometry, geometry + 2, geometry + blocks + 2] {
            let polls = std::cell::Cell::new(0);
            let interrupted = Views::prepare(&d, &run, &|| {
                polls.set(polls.get() + 1);
                if polls.get() == limit {
                    return Err(meridian_core::Cancelled.into());
                }
                Ok(())
            });
            assert!(interrupted.unwrap_err().is::<meridian_core::Cancelled>());
            assert_eq!(polls.get(), limit);
        }
        let full = Views::new(&d, &run).unwrap();
        assert_eq!(full.spots.len(), run.results.len());
        assert!(!full.spots.overview.is_empty());
        assert_eq!(
            full.spots.blocks().count(),
            full.spots.len().div_ceil(BLOCK_SIZE)
        );
        for (block, bounds) in full.spots.blocks() {
            for hit in block {
                for axis in 0..2 {
                    assert!((bounds.min[axis]..=bounds.max[axis]).contains(&hit.xy_um[axis]));
                }
            }
        }
    }

    #[test]
    fn overview_preserves_first_hits_and_launch_order() {
        let mut rows = vec![
            Spot {
                id: 0,
                xy_um: [0., 0.]
            };
            GRID_SIDE * GRID_SIDE + 1
        ];
        for (slot, spot) in rows.iter_mut().enumerate() {
            spot.id = 93 + slot as u64 * 11;
        }
        rows[1].xy_um = [1., 0.];
        rows[2].xy_um = [0.001, 0.001]; // same cell as the first launch
        rows[3].xy_um = [-1., 0.];
        let last = rows.len() - 1;
        rows[last].xy_um = [0., 1.];
        let expected = [rows[0], rows[1], rows[3], rows[last]];
        let hits = Spots::new(rows, 1., &|| Ok(())).unwrap();
        assert_eq!(hits.overview, expected);
        assert_eq!(hits[2].xy_um, [0.001, 0.001]);
    }

    #[test]
    fn signed_caps_sensor_and_ordered_scatter() {
        let (d, run) = setup(10.0);
        let v = Views::new(&d, &run).unwrap();
        assert_eq!(v.revision, 2);
        assert_eq!(v.surfaces[0].id, "front");
        assert!(v.surfaces[0].stop);
        assert_eq!(v.surfaces[0].n_after, 1.5);
        for (i, face) in v.surfaces.iter().enumerate() {
            let vertex = i as f64 * 5.0;
            assert_eq!(face.points_mm[face.points_mm.len() / 2], [vertex, 0.0]);
            for &[z, y] in &face.points_mm {
                let sign = if i == 0 { 1.0 } else { -1.0 };
                near(z, vertex + sign * (50.0 - (2500.0 - y * y).sqrt()));
            }
            near(face.points_mm[0][1], -10.0);
            near(face.points_mm.last().unwrap()[1], 10.0);
        }
        near(v.sensor_z_mm, 5.0 + 2900.0 / 59.0);
        assert_eq!(v.spots.len(), 2048);
        assert_eq!(v.rays.len(), 14);
        assert!(v.failed.is_empty());
        for (i, s) in v.spots.iter().enumerate() {
            assert_eq!(s.id, i as u64);
        }
        let centroid = v.centroid_um.unwrap();
        near(centroid[0], 0.0);
        near(centroid[1], 0.0);
        for ray in &v.rays {
            assert_eq!(ray.failed_surface, None);
            assert_eq!(ray.points_mm.len(), 4);
            let strike = ray.points_mm.last().unwrap();
            near(strike[0], v.sensor_z_mm);
            near(strike[1] * 1000.0, v.spots[ray.id as usize].xy_um[1]);
        }
    }

    #[test]
    fn physical_clip_endpoint_no_sensor_or_renumbering() {
        let (d, run) = setup(4.0);
        let v = Views::new(&d, &run).unwrap();
        assert_eq!(v.spots.len(), 82 * 16);
        assert_eq!(v.failed.len(), 46 * 16);
        let f = v.failed[0];
        assert_eq!(f.id, 82 * 16);
        assert_eq!(f.surface, 0);
        assert_eq!(f.status, "clipped");
        assert_eq!(v.failed_by_id(f.id), Some(&f));
        assert_eq!(v.spot_by_id(f.id), None);
        let path = ray_path(&d, &run, f.id).unwrap();
        assert_eq!(path.failed_surface, Some(0));
        assert_eq!(path.points_mm.len(), 2);
        let h = 5.0 * (82.5_f64 / 128.0).sqrt();
        near(path.points_mm[1][0], 50.0 - (2500.0 - h * h).sqrt());
        near(path.points_mm[1][1], 0.0);
        let (d, run) = setup(0.01);
        let v = Views::new(&d, &run).unwrap();
        assert!(v.spots.is_empty());
        assert_eq!(v.centroid_um, None);
        assert_eq!(v.failed.len(), 2048);
        assert!(v.spot.fit([1.0; 2], [300.0; 2]).px_per_unit.is_finite());
    }
    #[test]
    fn misses_stop_at_launch_or_last_hit_and_tir_keeps_the_surface_point() {
        use meridian_project::schema::Shape;
        let mut p = Design::load(INPUT, 1).unwrap().prescription().clone();
        p.surfaces[0].shape = Shape::Plane {};
        p.surfaces[0].gap = 10.0;
        let id = 127 * 16 + 5;
        for (front, rear, reason, surface, points) in [
            (true, 6.0, "miss", 0, 1),
            (false, 3.0, "miss", 1, 2),
            (false, 6.0, "total_internal_reflection", 1, 3),
        ] {
            p.surfaces[0].shape = if front {
                Shape::Sphere { radius: 3.0 }
            } else {
                Shape::Plane {}
            };
            p.surfaces[0].semi_diameter = if front { 3.0 } else { 10.0 };
            p.surfaces[1].shape = Shape::Sphere { radius: -rear };
            p.surfaces[1].semi_diameter = rear;
            let d = Design::compile(p.clone(), 3).unwrap();
            // No paths retained. Selecting a sample requests the missing details.
            let run = d.analyze(&[], &AtomicBool::new(false)).unwrap();
            let v = Views::new(&d, &run).unwrap();
            let failed = v.failed.iter().find(|f| f.id == id).unwrap();
            assert_eq!((failed.status, failed.surface), (reason, surface));
            let path = ray_path(&d, &run, id).unwrap();
            assert_eq!(path.failed_surface, Some(surface));
            assert_eq!(path.points_mm.len(), points);
            let h = 5.0 * (127.5_f64 / 128.0).sqrt();
            let z = match points {
                1 => -1.0,
                2 => 0.0,
                _ => 4.0 + (36.0 - h * h).sqrt(),
            };
            let hit = path.points_mm.last().unwrap();
            near(hit[0], z);
            near(hit[1], h * (5.0 * std::f64::consts::TAU / 16.0).sin());
            assert!(v.spots.iter().all(|p| p.id != id));
        }
    }

    #[test]
    fn absolute_intercepts_and_selection_use_launch_ids() {
        use meridian_project::schema::Shape;
        let mut p = Design::load(INPUT, 1).unwrap().prescription().clone();
        for face in &mut p.surfaces {
            face.shape = Shape::Plane {};
        }
        p.analysis.rings = 1;
        p.analysis.azimuths = 3;
        let d = Design::compile(p, 1).unwrap();
        assert_eq!(layout_ids(&d), [1, 2]);
        let mut run = d.analyze(&[], &AtomicBool::new(false)).unwrap();
        for (i, id) in [50, 100, 17].into_iter().enumerate() {
            run.results[i].id = id;
            run.pupil.rays[i].id = id;
        }
        let v = Views::new(&d, &run).unwrap();
        assert_eq!(
            v.spots.iter().map(|p| p.id).collect::<Vec<_>>(),
            [50, 100, 17]
        );
        let rho = 5.0 / 2.0_f64.sqrt();
        near(v.spots[0].xy_um[0], 1000.0 * rho);
        near(v.spots[0].xy_um[1], 0.0);
        let y = rho * 3.0_f64.sqrt() / 2.0;
        assert_eq!(v.nearest_spot([-500.0 * rho, 1000.0 * y], 1e-6), Some(100));
        assert_eq!(v.nearest_ray([2.5, y], 1e-9), Some(100));
        assert_eq!(v.nearest_ray([2.5, -y], 1e-9), Some(17));
        assert_eq!(v.nearest_surface([5.05, -8.0], 0.1), Some(1));
        assert_eq!(v.nearest_surface([5.05, -8.0], 0.01), None);
        assert_eq!(v.nearest_ray([2.5, 0.0], 0.05), None);
        assert_eq!(v.nearest_spot([0.0, 0.0], 10.0), None);
        assert_eq!(v.spot_by_id(17), Some(&v.spots[2]));
        assert_eq!(ray_path(&d, &run, 100).unwrap(), v.rays[0]);
        assert!(ray_path(&d, &run, 1).is_err());
    }

    #[test]
    fn calibration_is_isotropic_in_wide_and_tall_viewports() {
        let bounds = Bounds {
            min: [-1.0, -5.0],
            max: [59.0, 5.0],
        };
        for (w, h, scale) in [(960.0, 80.0, 8.0), (300.0, 800.0, 5.0)] {
            let t = bounds.fit([20.0, 30.0], [w, h]);
            near(t.px_per_unit, scale);
            assert_eq!(t.project([29.0, 0.0]), [20.0 + w / 2.0, 30.0 + h / 2.0]);
            let [x, y] = t.project([30.0, 1.0]);
            near(x, 20.0 + w / 2.0 + scale);
            near(y, 30.0 + h / 2.0 - scale);
            assert_eq!(t.unproject([x, y]), [30.0, 1.0]);
        }
    }

    #[test]
    fn a_stale_or_misaligned_result_cannot_supply_a_plot() {
        let (design, mut run) = setup(10.0);
        let changed = Design::load(INPUT, 3).unwrap();
        assert!(Views::new(&changed, &run).is_err());
        assert!(ray_path(&changed, &run, 0).is_err());
        run.results.swap(0, 1);
        assert!(Views::new(&design, &run).is_err());
        run.results.pop();
        assert!(ray_path(&design, &run, 9).is_err());
    }
    #[test]
    fn worker_and_synchronous_design_agree_across_a_focus_edit() {
        use meridian_project::worker::SpotWorker;
        use std::{sync::mpsc, time::Duration};
        let (send, ready) = mpsc::channel();
        let mut worker = SpotWorker::new(move || send.send(()).unwrap()).unwrap();
        let (design, _) = setup(4.0);
        let mut draft = design.prescription().clone();
        for (i, gap) in [49.1, 48.625].into_iter().enumerate() {
            draft.surfaces[1].gap = gap;
            let d = Design::compile(draft.clone(), i as u64).unwrap();
            let ids = layout_ids(&d);
            let ticket = worker.submit(&d, &ids);
            ready.recv_timeout(Duration::from_secs(5)).unwrap();
            let done = worker.poll().unwrap();
            assert_eq!(done.ticket, ticket);
            let frame = done.result.unwrap();
            assert_eq!(frame.reprojected, i == 1);
            let v = Views::new(&done.design, &frame).unwrap();
            let run = d.analyze(&ids, &AtomicBool::new(false)).unwrap();
            let sync = Views::new(&d, &run).unwrap();
            assert_eq!(v.spots, sync.spots);
            assert_eq!(v.failed, sync.failed);
            assert_eq!(v.rays, sync.rays);
            for id in [v.spots[0].id, v.failed[0].id] {
                assert_eq!(
                    ray_path(&d, frame.as_ref(), id).unwrap(),
                    ray_path(&d, &run, id).unwrap()
                );
            }
        }
    }
}
