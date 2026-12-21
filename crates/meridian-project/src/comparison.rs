//! Common-detector imaging jobs. Each sample addresses a point in the
//! transverse projection of the stop. Keep field, spectrum and ray order.

mod sampling;
pub use sampling::{SamplingMismatch, check_sampling};

use crate::{
    Design, DesignError, invalid,
    job::{JobError, status},
    positive,
    schema::{Imaging, Wavelength},
};
use meridian_core::{
    Cancelled, Failure, Outcome, RayResult,
    field::{self, AimError, AimedRay, Aimer, Field},
    first_order::{self, FirstOrder},
    imaging::{self, Analysis},
    spot::{self, Pupil},
};
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicBool, Ordering},
};

pub const MAX_COMBINATIONS: usize = 4096;
pub const FAN_POINTS: usize = 21;
const CHECK_INTERVAL: usize = 4096;

#[derive(Debug)]
pub struct Comparison {
    pub revision: u64,
    /// One transfer per wavelength in source order. Only interpret the
    /// f-number when the entrance pupil is finite. For a singular pupil
    /// the transfer uses the stop diameter and aiming reports a failure.
    pub first_order: Vec<FirstOrder>,
    pub fields: Vec<FieldReport>,
    /// RMS about each field's own combined centroid, weighted by the
    /// field's requested weight times its transmitted fraction.
    pub rms_radius_m: Option<f64>,
    /// Confirmed transmitted fraction of the requested stop-area weight.
    pub valid_flux: f64,
    /// Fraction with no established physical outcome. A nonzero fraction
    /// suppresses the aggregate RMS but leaves every sample available.
    pub unresolved_flux: f64,
    /// Shortest wavelength BFL minus longest wavelength BFL.
    pub axial_color_m: Option<f64>,
    // Failure of the cross-field fit does not invalidate the actual plane.
    pub(crate) common_gap_m: Result<Option<f64>, spot::SpotError>,
}

#[derive(Debug)]
pub struct FieldReport {
    pub lines: Vec<LineReport>,
    /// None if any positive-weight ray was unresolved. A fully resolved
    /// but dark field has an analysis with no current spot.
    pub combined: Option<Analysis>,
    /// Rectilinear reference height, −tan(field) / C for incident air.
    pub ideal_y_m: Option<f64>,
    /// Departure of the reference chief. Analysis uses the centroid instead.
    pub distortion_percent: Option<f64>,
    pub valid_flux: f64,
    pub unresolved_flux: f64,
}

#[derive(Debug)]
pub struct LineReport {
    pub metrics: Option<Analysis>,
    pub samples: Vec<Sample>,
    pub chief: Sample,
    pub fan: Vec<Sample>,
    pub valid_flux: f64,
    pub unresolved_flux: f64,
    /// Counts and failure locations are for the area samples alone.
    pub status_counts: BTreeMap<&'static str, usize>,
    pub failures: BTreeMap<String, BTreeMap<&'static str, usize>>,
}

impl LineReport {
    /// Signed angle of this line's physical chief ray in image space,
    /// in radians from +z toward +y. A missing detector hit has no
    /// measured angle. This probe is independent of area transmission.
    pub fn chief_image_angle_rad(&self) -> Option<f64> {
        self.chief.sensor_m?;
        let Outcome::Transmitted {
            direction: [_, y, z],
            ..
        } = self.chief.aimed.ok()?.outcome
        else {
            return None;
        };
        (y.is_finite() && z.is_finite() && z > 0.).then(|| y.atan2(z))
    }
}

/// Non-transmitting, zero-weight meridional probes when every selected
/// area sample transmits. Counts describe samples, never lost power.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProbeWarning {
    pub blocked: usize,
    pub unresolved: usize,
}

/// Check one field and either one or all of its spectral lines. Use each
/// line's hit fraction (an integer count divided by the disk size), since a
/// weighted average or a displayed percentage can round to 100%. A clear
/// fan does not rule out clipping between probes or away from the meridian.
pub fn probe_warning(lines: &[LineReport]) -> Option<ProbeWarning> {
    if lines.iter().any(|line| line.valid_flux != 1.) {
        return None;
    }
    let mut blocked = 0;
    let mut unresolved = 0;
    for probe in lines.iter().flat_map(|line| &line.fan) {
        // A missing chief suppresses every departure, even for rays
        // reaching the detector. Look at the individual outcomes instead.
        if probe.unresolved() {
            unresolved += 1;
        } else if probe.failed_surface().is_some() {
            blocked += 1;
        }
    }
    (blocked + unresolved > 0).then_some(ProbeWarning {
        blocked,
        unresolved,
    })
}

impl std::fmt::Display for ProbeWarning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let word = |n| if n == 1 { "probe" } else { "probes" };
        if self.blocked > 0 {
            write!(f, "{} blocked fan {}", self.blocked, word(self.blocked))?;
        }
        if self.unresolved > 0 {
            if self.blocked > 0 {
                f.write_str(", ")?;
            }
            write!(
                f,
                "{} unresolved fan {}",
                self.unresolved,
                word(self.unresolved)
            )?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    /// Within this field and line, disk first, then chief, then fan.
    pub id: u64,
    pub target_m: [f64; 2],
    /// Conditional on this field and line. Chief and fan carry zero.
    pub weight: f64,
    pub aimed: Result<AimedRay, AimError>,
    pub sensor_m: Option<[f64; 2]>,
    /// Signed tangential fan departure from this wavelength's chief.
    pub fan_y_m: Option<f64>,
}

impl Sample {
    pub fn status(&self) -> &'static str {
        match self.aimed {
            Ok(a) => status(a.outcome),
            Err(AimError::InvalidStop) => "aim_invalid_stop",
            Err(AimError::InvalidField) => "aim_invalid_field",
            Err(AimError::InvalidTarget) => "aim_invalid_target",
            Err(AimError::Singular) => "aim_singular",
            Err(AimError::Numerical) => "aim_numerical",
            Err(AimError::Trace { reason, .. }) => match reason {
                Failure::InvalidInput => "aim_trace_invalid_input",
                Failure::Miss => "aim_trace_miss",
                Failure::Clipped => "aim_trace_clipped",
                Failure::Grazing => "aim_trace_grazing",
                Failure::TotalInternalReflection => "aim_trace_total_internal_reflection",
                Failure::NonForward => "aim_trace_non_forward",
                Failure::Numerical => "aim_trace_numerical",
            },
            Err(AimError::NoConvergence { .. }) => "aim_no_convergence",
        }
    }

    pub fn failed_surface(&self) -> Option<usize> {
        match self.aimed {
            Ok(AimedRay {
                outcome: Outcome::Failed { surface, .. },
                ..
            })
            | Err(AimError::Trace { surface, .. }) => Some(surface),
            _ => None,
        }
    }

    /// Aiming failed or the trace did not establish a physical outcome.
    /// A blocked ray with a known outcome is resolved.
    pub fn unresolved(&self) -> bool {
        matches!(
            self.aimed,
            Err(_)
                | Ok(AimedRay {
                    outcome: Outcome::Failed {
                        reason: Failure::Numerical | Failure::InvalidInput,
                        ..
                    },
                    ..
                })
        )
    }
}

fn check(cancel: &AtomicBool) -> Result<(), JobError> {
    if cancel.load(Ordering::Relaxed) {
        Err(Cancelled.into())
    } else {
        Ok(())
    }
}

// Compensated sums are small here (one term per field or color). Keeping
// them in source order makes the reported flux independent of scheduling.
fn sum(terms: impl Iterator<Item = f64>) -> f64 {
    let (mut total, mut error) = (0.0, 0.0);
    for term in terms {
        let corrected = term - error;
        let next = total + corrected;
        error = (next - total) - corrected;
        total = next;
    }
    total
}

fn finite(x: f64) -> Result<f64, JobError> {
    if x.is_finite() {
        Ok(x)
    } else {
        Err("imaging result outside numerical range".into())
    }
}

fn fractions(
    axis: &str,
    values: impl Iterator<Item = f64> + Clone,
) -> Result<Vec<f64>, DesignError> {
    let total = sum(values.clone());
    if !positive(total) {
        return Err(invalid(axis, "expected positive weights with a finite sum"));
    }
    Ok(values.map(|x| x / total).collect())
}

// Use the same sums and operation order at load time and at trace time.
// One ulp in either denominator can change whether a ray is subnormal.
pub(super) fn normalized_weights(
    config: &Imaging,
    lines: &[Wavelength],
    samples: usize,
) -> Result<(Vec<f64>, Vec<f64>), DesignError> {
    let fields = fractions("imaging.fields", config.fields.iter().map(|f| f.weight))?;
    let colors = fractions("wavelengths", lines.iter().map(|l| l.weight))?;
    for (i, field) in fields.iter().enumerate() {
        for (j, color) in colors.iter().enumerate() {
            if !(field * color / samples as f64).is_normal() {
                return Err(invalid(
                    "imaging",
                    &format!(
                        "normalized sample weight outside numerical range. Check field {} and line {} against the other weights.",
                        i + 1,
                        j + 1,
                    ),
                ));
            }
        }
    }
    Ok((fields, colors))
}

// Parallel interfaces conserve n sin θ. A curved boundary between equal
// indices is also neutral. Never infer this property from a small power.
fn parallel_exit(system: &meridian_core::System) -> Option<f64> {
    let mut index = 1.;
    for surface in system.surfaces() {
        if surface.radius.is_some() && surface.n_after != index {
            return None;
        }
        index = surface.n_after;
    }
    Some(index)
}

struct Job<'a> {
    design: &'a Design,
    disk: Pupil,
    colors: Vec<f64>,
    parallel_indices: Vec<Option<f64>>,
    spectral_samples: Vec<f64>,
    check: &'a dyn Fn() -> Result<(), JobError>,
}

impl Job<'_> {
    // Directions can differ by an ulp after traversing a dispersive
    // plate. If every surviving color has the same physical slope,
    // the whole spot translates rigidly even with asymmetric clipping.
    fn parallel_field(&self, angle_deg: f64, lines: &[LineReport]) -> bool {
        let mut common = None;
        for (line, &exit) in lines.iter().zip(&self.parallel_indices) {
            if line.valid_flux == 0. {
                continue;
            }
            let Some(n) = exit else { return false };
            if angle_deg != 0. && *common.get_or_insert(n) != n {
                return false;
            }
        }
        true
    }

    fn metrics(
        &self,
        rays: &[RayResult],
        weights: &[f64],
        ideal_y_m: Option<f64>,
        parallel: bool,
    ) -> Result<(Analysis, Option<spot::FocusFit>), JobError> {
        (self.check)()?;
        let d = self.design;
        let (mut m, fit) = imaging::analyze_with_fit_checked(
            rays,
            weights,
            d.rear_z_m(),
            d.gap_m(),
            [0.0, ideal_y_m.unwrap_or(0.0)],
            self.check,
        )?;
        if parallel {
            m.spot.best = None;
            m.tangential_gap_m = None;
            m.sagittal_gap_m = None;
            (self.check)()?;
            return Ok((m, None));
        }
        // The fit sees sampled exit points. The physical sensor must clear
        // the entire optical train, even where no samples hit the edge.
        m.spot.best = m.spot.best.filter(|s| d.clears_optics(s.gap_m));
        m.tangential_gap_m = m.tangential_gap_m.filter(|&g| d.clears_optics(g));
        m.sagittal_gap_m = m.sagittal_gap_m.filter(|&g| d.clears_optics(g));
        (self.check)()?;
        Ok((m, Some(fit)))
    }

    fn line(
        &self,
        index: usize,
        field: Field,
        ideal_y_m: Option<f64>,
        rays: &mut Vec<RayResult>,
    ) -> Result<LineReport, JobError> {
        let d = self.design;
        (self.check)()?;
        let aimer = Aimer::new(d.system_at(index), d.stop(), field);
        let sample = |id, target_m, weight| -> Result<Sample, JobError> {
            (self.check)()?;
            let aimed = match &aimer {
                Ok(a) => a.aim(target_m, id),
                Err(e) => Err(*e),
            };
            let sensor_m = match aimed {
                Ok(a) => spot::intercept(a.outcome, d.rear_z_m(), d.gap_m())?,
                Err(_) => None,
            };
            Ok(Sample {
                id,
                target_m,
                weight,
                aimed,
                sensor_m,
                fan_y_m: None,
            })
        };

        let n = self.disk.rays.len();
        let mut samples = Vec::with_capacity(n);
        let mut status_counts = BTreeMap::new();
        let mut failures: BTreeMap<String, BTreeMap<_, _>> = BTreeMap::new();
        let (mut valid, mut unresolved) = (0, 0);
        let start = rays.len();
        for (ray, &weight) in self.disk.rays.iter().zip(&self.disk.weights) {
            let [x, y, _] = ray.position;
            let s = sample(ray.id, [x, y], weight)?;
            *status_counts.entry(s.status()).or_default() += 1;
            if let Some(i) = s.failed_surface() {
                let counts = failures.entry(d.surface_id(i).to_owned()).or_default();
                *counts.entry(s.status()).or_insert(0usize) += 1;
            }
            valid += usize::from(s.sensor_m.is_some());
            unresolved += usize::from(s.unresolved());
            if let Ok(a) = s.aimed {
                rays.push(RayResult {
                    id: s.id,
                    outcome: a.outcome,
                    path: vec![],
                });
            }
            samples.push(s);
        }
        let metrics = if unresolved == 0 {
            Some(
                self.metrics(
                    &rays[start..],
                    &self.disk.weights,
                    ideal_y_m,
                    self.parallel_indices[index].is_some(),
                )?
                .0,
            )
        } else {
            None
        };

        let chief = sample(n as u64, [0.0; 2], 0.0)?;
        let mut fan = Vec::with_capacity(FAN_POINTS);
        for j in 0..FAN_POINTS {
            let fraction = 2.0 * j as f64 / (FAN_POINTS - 1) as f64 - 1.0;
            let y = 0.5 * d.beam_diameter_m() * fraction;
            let mut s = sample((n + 1 + j) as u64, [0.0, y], 0.0)?;
            if let (Some(point), Some(center)) = (s.sensor_m, chief.sensor_m) {
                s.fan_y_m = Some(finite(point[1] - center[1])?);
            }
            fan.push(s);
        }
        Ok(LineReport {
            metrics,
            samples,
            chief,
            fan,
            valid_flux: valid as f64 / n as f64,
            unresolved_flux: unresolved as f64 / n as f64,
            status_counts,
            failures,
        })
    }

    fn field(
        &self,
        angle_deg: f64,
        reference: usize,
        power_per_m: Option<f64>,
    ) -> Result<(FieldReport, Option<spot::FocusFit>), JobError> {
        let angle = angle_deg.to_radians();
        let field = Field::Infinite {
            angles_rad: [0.0, angle],
            launch_z_m: self.design.launch_z_m(),
        };
        let ideal_y_m = power_per_m
            .map(|power| finite(angle.tan() / power))
            .transpose()?;
        let mut rays = Vec::with_capacity(self.disk.rays.len() * self.colors.len());
        let mut lines = Vec::with_capacity(self.colors.len());
        for i in 0..self.colors.len() {
            lines.push(self.line(i, field, ideal_y_m, &mut rays)?);
        }
        let weighted = |f: fn(&LineReport) -> f64| {
            sum(lines.iter().zip(&self.colors).map(|(line, w)| w * f(line)))
        };
        (self.check)()?;
        let valid_flux = weighted(|line| line.valid_flux);
        let unresolved_flux = weighted(|line| line.unresolved_flux);
        let (combined, fit) = if unresolved_flux == 0.0 {
            let parallel = self.parallel_field(angle_deg, &lines);
            let (mut m, fit) = self.metrics(&rays, &self.spectral_samples, ideal_y_m, parallel)?;
            // Normalize only the reported fluxes, after selecting EE radii.
            m.spot.valid_flux /= m.spot.total_flux;
            m.spot.total_flux = 1.0;
            (Some(m), fit)
        } else {
            (None, None)
        };
        let distortion_percent = match (ideal_y_m, lines[reference].chief.sensor_m) {
            (Some(ideal), Some([_, y])) if ideal != 0.0 => {
                Some(finite(100.0 * ((y - ideal) / ideal))?)
            }
            _ => None,
        };
        Ok((
            FieldReport {
                lines,
                combined,
                ideal_y_m,
                distortion_percent,
                valid_flux,
                unresolved_flux,
            },
            fit,
        ))
    }
}

impl Design {
    /// Compare all configured field angles and wavelengths at one physical
    /// detector. A cancelled request never publishes partial results.
    pub fn compare(&self, cancel: &AtomicBool) -> Result<Comparison, JobError> {
        self.compare_checked(&|| check(cancel))
    }

    /// Compare at the saved gap and independently solve one rear gap in
    /// metres minimizing the field-weighted RMS. The report still describes
    /// the original plane. The candidate is absent for unresolved, dark
    /// or flat objectives and minima that fail full optical clearance.
    pub fn compare_with_focus(
        &self,
        cancel: &AtomicBool,
    ) -> Result<(Comparison, Option<f64>), JobError> {
        let report = self.compare(cancel)?;
        let gap_m = report.common_gap_m?;
        Ok((report, gap_m))
    }

    fn compare_checked(
        &self,
        check: &dyn Fn() -> Result<(), JobError>,
    ) -> Result<Comparison, JobError> {
        check()?;
        let config = self
            .imaging()
            .ok_or("imaging settings required for a comparison")?;
        let lines = self.wavelengths();
        let sampling = self.prescription().analysis;
        let n = sampling.rings * sampling.azimuths;
        let combinations = config
            .fields
            .len()
            .checked_mul(lines.len())
            .ok_or("too many field-line combinations")?;
        if combinations == 0
            || combinations > MAX_COMBINATIONS
            || n > spot::MAX_SAMPLES / combinations
        {
            return Err("imaging request exceeds sample or field-line limit".into());
        }
        let (weights, colors) = normalized_weights(config, lines, n)?;
        let mut first_order = Vec::with_capacity(lines.len());
        let mut parallel_indices = Vec::with_capacity(lines.len());
        for i in 0..lines.len() {
            check()?;
            let system = self.system_at(i);
            parallel_indices.push(parallel_exit(system));
            let diameter = self.beam_diameter_m();
            let entrance = field::pupils(system, self.stop())?.entrance;
            let incident = entrance.map_or(diameter, |p| {
                diameter * (p.radius_m / system.surfaces()[self.stop()].semi_diameter)
            });
            first_order.push(first_order::analyze(system, incident)?);
        }
        let reference = config.reference_line;
        // In reduced angles the image scale is B − AD/C = −1/C at
        // paraxial focus. This equals image-space EFL divided by n'.
        let transfer = first_order[reference];
        let power_per_m = transfer.focal.map(|_| -transfer.matrix[1][0]);
        let shortest = lines
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| a.value.total_cmp(&b.value))
            .unwrap()
            .0;
        let longest = lines
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.value.total_cmp(&b.value))
            .unwrap()
            .0;
        let axial_color_m = match (first_order[shortest].focal, first_order[longest].focal) {
            (Some(a), Some(b)) if lines[shortest].value < lines[longest].value => {
                Some(finite(a.bfl_m - b.bfl_m)?)
            }
            _ => None,
        };

        // Each wavelength uses the same equal-area disk. The common 1/N
        // factor cancels. Dividing by the sum of weights here could move
        // an exact EE threshold. Divide by an exact power of two instead,
        // retaining the largest exponent while dropping its fraction.
        let largest = lines
            .iter()
            .map(|l| l.weight)
            .fold(f64::MIN_POSITIVE, f64::max);
        let unit = f64::from_bits(largest.to_bits() & 0x7ff0_0000_0000_0000);
        let mut spectral_samples = Vec::with_capacity(lines.len() * n);
        for line in lines {
            let weight = line.weight / unit;
            for start in (0..n).step_by(CHECK_INTERVAL) {
                check()?;
                let count = (n - start).min(CHECK_INTERVAL);
                spectral_samples.resize(spectral_samples.len() + count, weight);
            }
        }
        let job = Job {
            design: self,
            parallel_indices,
            spectral_samples,
            disk: spot::disk_checked(
                self.beam_diameter_m() / 2.0,
                self.launch_z_m(),
                sampling.rings,
                sampling.azimuths,
                check,
            )?,
            colors,
            check,
        };
        let mut fields = Vec::with_capacity(config.fields.len());
        let mut fits = Vec::with_capacity(config.fields.len());
        for (f, w) in config.fields.iter().zip(&weights) {
            check()?;
            let (field, fit) = job.field(f.angle_deg, reference, power_per_m)?;
            if let Some(fit) = fit {
                fits.push((fit, w * field.valid_flux));
            }
            fields.push(field);
        }
        check()?;
        let valid_flux = sum(fields.iter().zip(&weights).map(|(f, w)| f.valid_flux * w));
        let unresolved_flux = sum(fields
            .iter()
            .zip(&weights)
            .map(|(f, w)| f.unresolved_flux * w));
        check()?;
        let rms_radius_m = if valid_flux > 0.0 && unresolved_flux == 0.0 {
            // The field centroids are different image locations. Avoid
            // including their separation in the blur radius.
            let mut rms = 0.0_f64;
            for (f, w) in fields.iter().zip(weights) {
                if let Some(s) = f.combined.and_then(|a| a.spot.current) {
                    rms = rms.hypot((w * f.valid_flux / valid_flux).sqrt() * s.rms_radius_m);
                }
            }
            Some(finite(rms)?)
        } else {
            None
        };
        // One coefficient pair per resolved, nonparallel field (at most
        // MAX_COMBINATIONS). Keep only the scalar result, never another ray set.
        let common_gap_m = if rms_radius_m.is_some() {
            spot::common_gap_m(fits).map(|gap| gap.filter(|&g| self.clears_optics(g)))
        } else {
            Ok(None)
        };
        check()?;
        Ok(Comparison {
            common_gap_m,
            revision: self.revision(),
            first_order,
            fields,
            rms_radius_m,
            valid_flux,
            unresolved_flux,
            axial_color_m,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{FieldSpec, Medium, Shape};

    const CROWN: &str = include_str!("../../../examples/crown.json");
    const ACHROMAT: &str = include_str!("../../../examples/achromat.json");

    fn near(x: f64, y: f64) {
        assert!((x - y).abs() < 1e-12, "{x} vs {y}");
    }

    mod chief;
    mod parallel;
    mod probes;

    #[test]
    fn independent_achromat_and_crown_comparison() {
        // tools/achromat_reference.py uses an angle-based skew trace and
        // three independent projections for each focus fit.
        for (example, color_mm, rms_um) in [
            (CROWN, -1.535463337766629, 35.1025530551294),
            (ACHROMAT, -2.05779713269294e-8, 27.67230833962997),
        ] {
            let d = Design::load(example, 42).unwrap();
            let report = d.compare(&AtomicBool::new(false)).unwrap();
            assert_eq!(report.revision, 42);
            assert_eq!(report.fields.len(), 4);
            near(report.axial_color_m.unwrap(), color_mm * 1e-3);
            near(report.rms_radius_m.unwrap(), rms_um * 1e-6);
            near(report.valid_flux, 1.0);
            assert_eq!(report.unresolved_flux, 0.0);
            for f in report.fields {
                assert_eq!(f.lines.len(), 3);
                for line in f.lines {
                    let n = line.samples.len();
                    assert_eq!(n, 32 * 16);
                    assert_eq!(line.status_counts["transmitted"], n);
                    assert_eq!(line.chief.id, n as u64);
                    assert_eq!(line.fan.len(), 21);
                    assert_eq!(line.fan[10].fan_y_m, Some(0.0));
                    for (i, sample) in line
                        .samples
                        .iter()
                        .chain([&line.chief])
                        .chain(&line.fan)
                        .enumerate()
                    {
                        assert_eq!(sample.id, i as u64);
                        assert_eq!(sample.aimed.unwrap().ray.id, sample.id);
                        assert_eq!(sample.weight, if i < n { 1.0 / n as f64 } else { 0.0 });
                    }
                }
            }
        }
    }

    #[test]
    fn encircled_energy_respects_an_exact_spectral_boundary() {
        // Reproduce with tools.achromat_reference using WEIGHTS F=2,d=7,C=1
        // and reference_v1(1,8). The inner d and C rings enclose 8/10.
        // Increasing only the outer F weight by one ULP moves EE80 to F.
        let mut p = Design::load(CROWN, 1).unwrap().prescription().clone();
        p.analysis.rings = 1;
        p.analysis.azimuths = 8;
        for scale in [1.0, 2.0_f64.powi(1020), f64::from_bits(1)] {
            let outer = 2.0 * scale;
            for (f, radius_um) in [
                (outer, 19.795617988582425),
                (outer.next_up(), 34.87378274628483),
            ] {
                for (line, w) in p.wavelengths.iter_mut().zip([f, 7.0 * scale, scale]) {
                    line.weight = w;
                }
                let d = Design::compile(p.clone(), 1).unwrap();
                let report = d.compare(&AtomicBool::new(false)).unwrap();
                let a = report.fields[1].combined.unwrap();
                near(a.spot.total_flux, 1.0);
                near(a.spot.valid_flux, 1.0);
                near(a.ee80_m.unwrap(), radius_um * 1e-6);
            }
        }
    }

    #[test]
    fn immersed_image_uses_air_object_field_scale() {
        // A chief incident on the vertex sees an axial normal. Obtain its
        // image height directly with signed Snell refraction, in metres.
        let mut p = Design::load(CROWN, 1).unwrap().prescription().clone();
        p.surfaces.truncate(1);
        p.surfaces[0].shape = Shape::Sphere { radius: 50.0 };
        p.surfaces[0].medium = Medium::Constant { index: 1.5 };
        p.surfaces[0].gap = 150.0;
        p.imaging.as_mut().unwrap().fields = vec![FieldSpec {
            angle_deg: 0.01,
            weight: 1.0,
        }];
        let d = Design::compile(p, 1).unwrap();
        let report = d.compare(&AtomicBool::new(false)).unwrap();
        let field = &report.fields[0];
        let theta = 0.01_f64.to_radians();
        let chief = 0.150 * (theta.sin() / 1.5).asin().tan();
        let ideal = 0.050 / (1.5 - 1.0) * theta.tan();
        near(field.lines[1].chief.sensor_m.unwrap()[1], chief);
        near(field.ideal_y_m.unwrap(), ideal);
        near(
            field.distortion_percent.unwrap(),
            100.0 * (chief - ideal) / ideal,
        );
    }

    #[test]
    fn fixed_plane_distortion_curvature_and_fan_use_distinct_references() {
        let design = Design::load(ACHROMAT, 1).unwrap();
        let report = design.compare(&AtomicBool::new(false)).unwrap();
        let f = &report.fields[3];
        let combined = f.combined.unwrap();
        near(combined.spot.current.unwrap().gap_m, design.gap_m());
        near(combined.ee80_m.unwrap(), 70.6472116703587e-6);
        near(combined.tangential_gap_m.unwrap(), 93.35684009150279e-3);
        near(combined.sagittal_gap_m.unwrap(), 94.45051814181217e-3);
        near(combined.distortion_percent.unwrap(), -0.13444892300580324);
        near(f.distortion_percent.unwrap(), -0.012498911899072596);
        assert_eq!(report.fields[1].distortion_percent, None);
        let d = &f.lines[1];
        near(d.chief.sensor_m.unwrap()[1], 10.509109798447243e-3);
        near(d.fan[0].fan_y_m.unwrap(), 66.31438596624761e-6);
        near(d.fan[20].fan_y_m.unwrap(), -144.15057379223305e-6);
    }

    fn aperture_test(sphere: bool) -> Design {
        let mut p = Design::load(CROWN, 1).unwrap().prescription().clone();
        p.surfaces.truncate(2);
        p.stop = p.surfaces[1].id.clone();
        for s in &mut p.surfaces {
            s.shape = Shape::Plane {};
            s.medium = Medium::Constant { index: 1.0 };
            s.gap = 10.0;
        }
        p.surfaces[0].semi_diameter = 4.0;
        p.surfaces[1].semi_diameter = 8.0;
        p.object.beam_diameter = 16.0;
        p.analysis.rings = 64;
        p.analysis.azimuths = 8;
        let fields = &mut p.imaging.as_mut().unwrap().fields;
        *fields = vec![FieldSpec {
            angle_deg: 0.0,
            weight: 1.0,
        }];
        if sphere {
            p.surfaces[0].shape = Shape::Sphere { radius: 5.0 };
        } else {
            fields.push(FieldSpec {
                angle_deg: 60.0,
                weight: 3.0,
            });
        }
        Design::compile(p, 2).unwrap()
    }

    #[test]
    fn common_plane_must_clear_the_unsampled_rear_cap() {
        // The job's physical placement guard also applies to the aggregate.
        // A 2 mm beam illuminates only the center of this hemisphere.
        let mut p = Design::load(CROWN, 1).unwrap().prescription().clone();
        p.object.beam_diameter = 2.;
        p.surfaces[0].semi_diameter = 1.;
        p.surfaces[1].semi_diameter = 3.;
        p.surfaces[1].shape = Shape::Sphere { radius: 20. };
        p.surfaces[1].medium = Medium::Constant { index: 1.5 };
        p.surfaces[1].gap = 59.;
        p.surfaces[2].semi_diameter = 10.;
        p.surfaces[2].shape = Shape::Sphere { radius: 10. };
        p.surfaces[2].gap = 20.;
        p.imaging
            .as_mut()
            .unwrap()
            .fields
            .retain(|f| f.angle_deg == 0.);
        let design = Design::compile(p, 2).unwrap();
        let (report, common) = design.compare_with_focus(&AtomicBool::new(false)).unwrap();
        near(report.valid_flux, 1.);
        let mut small = design.prescription().clone();
        small.surfaces[2].semi_diameter = 1.;
        let narrow = Design::compile(small, 3).unwrap();
        let (same, sampled) = narrow.compare_with_focus(&AtomicBool::new(false)).unwrap();
        assert_eq!(same.rms_radius_m, report.rms_radius_m);
        let sampled = sampled.unwrap();
        assert!((0.0..0.010).contains(&sampled));
        assert!(!design.clears_optics(sampled));
        assert_eq!(common, None);
        assert!(report.rms_radius_m.is_some());
    }

    #[test]
    fn common_plane_tracks_unequal_color_losses_and_field_weights() {
        let mut p = Design::load(CROWN, 1).unwrap().prescription().clone();
        p.surfaces[2].semi_diameter = 4.925;
        let (report, common) = Design::compile(p, 2)
            .unwrap()
            .compare_with_focus(&AtomicBool::new(false))
            .unwrap();
        // Independent signed-angle trace in tools/common_focus_reference.py.
        let counts = [[499; 3], [512; 3], [499; 3], [487, 485, 485]];
        assert_eq!(report.fields.len(), counts.len());
        for (field, expected) in report.fields.iter().zip(counts) {
            let actual: Vec<_> = field
                .lines
                .iter()
                .map(|l| l.status_counts["transmitted"])
                .collect();
            assert_eq!(actual, expected);
        }
        near(report.valid_flux, 0.9794921875);
        near(common.unwrap(), 97.85650421768526e-3);
    }

    #[test]
    fn transmission_weights_fields_and_keeps_a_dark_field() {
        // First aperture passes 1/4 of the on-axis disk and none of the
        // tilted disk (10 sqrt(3) mm lateral shift, radii 4 and 8 mm).
        let d = aperture_test(false);
        let (report, common) = d.compare_with_focus(&AtomicBool::new(false)).unwrap();
        near(report.valid_flux, 1.0 / 16.0);
        assert_eq!(common, None);
        near(report.rms_radius_m.unwrap(), 0.004 / 2.0_f64.sqrt());
        let dark = &report.fields[1];
        assert_eq!(dark.valid_flux, 0.0);
        assert!(dark.combined.unwrap().spot.current.is_none());
        assert_eq!(dark.lines[0].status_counts["clipped"], 64 * 8);
        assert!(dark.lines[0].fan.iter().all(|s| s.fan_y_m.is_none()));
        assert_eq!(dark.lines[0].chief_image_angle_rad(), None);
    }

    #[test]
    fn unsolved_aims_are_neither_clips_nor_zero_radius_spots() {
        // Squared targets in mm² are 0.5, 1.5, ..., 63.5. Up to 16 they
        // transmit. From 16 to 25 the intended launch clips. Beyond 25
        // the first cap is missed even with its clear aperture extended.
        let design = aperture_test(true);
        let (report, common) = design.compare_with_focus(&AtomicBool::new(false)).unwrap();
        near(report.valid_flux, 16.0 / 64.0);
        near(report.unresolved_flux, 39.0 / 64.0);
        assert_eq!(report.rms_radius_m, None);
        assert_eq!(common, None);
        let field = &report.fields[0];
        assert!(field.combined.is_none());
        let line = &field.lines[0];
        assert!(line.metrics.is_none());
        assert_eq!(line.status_counts["clipped"], 9 * 8);
        assert_eq!(line.status_counts["aim_trace_miss"], 39 * 8);
        assert_eq!(line.samples.len(), 64 * 8);
        assert_eq!(line.samples[63 * 8].failed_surface(), Some(0));
        assert!(line.samples[63 * 8].aimed.is_err());
        assert_eq!(line.samples[63 * 8].sensor_m, None);
    }

    #[test]
    fn singular_entrance_pupil_preserves_every_unresolved_target() {
        let mut p = aperture_test(true).prescription().clone();
        // Power 10/m followed by a reduced gap of 0.1 m gives A = 0
        // at the stop. No unique on-axis launch maps to its center.
        p.surfaces[0].shape = Shape::Sphere { radius: 50.0 };
        p.surfaces[0].medium = Medium::Constant { index: 1.5 };
        p.surfaces[0].gap = 150.0;
        let d = Design::compile(p, 3).unwrap();
        let (report, common) = d.compare_with_focus(&AtomicBool::new(false)).unwrap();
        assert_eq!(report.rms_radius_m, None);
        assert_eq!(common, None);
        near(report.unresolved_flux, 1.0);
        for line in &report.fields[0].lines {
            assert_eq!(line.status_counts["aim_singular"], 64 * 8);
            assert_eq!(line.samples.len(), 64 * 8);
            assert_eq!(line.chief.aimed, Err(AimError::Singular));
            assert_eq!(line.chief_image_angle_rad(), None);
            assert!(line.fan.iter().all(|s| s.aimed == Err(AimError::Singular)));
        }
    }

    #[test]
    fn reversing_lines_and_rescaling_weights_preserve_color_and_rms() {
        let mut p = Design::load(CROWN, 1).unwrap().prescription().clone();
        // Reversing F,d,C leaves d in the same reference slot.
        p.wavelengths.reverse();
        for line in &mut p.wavelengths {
            line.weight *= 1e-200;
        }
        for field in &mut p.imaging.as_mut().unwrap().fields {
            field.weight *= 1e200;
        }
        let (report, common) = Design::compile(p, 2)
            .unwrap()
            .compare_with_focus(&AtomicBool::new(false))
            .unwrap();
        near(report.axial_color_m.unwrap(), -1.535463337766629e-3);
        near(report.rms_radius_m.unwrap(), 35.1025530551294e-6);
        near(common.unwrap(), 97.844008861947e-3);
        assert!(
            report.first_order[0].focal.unwrap().bfl_m > report.first_order[2].focal.unwrap().bfl_m
        );
    }

    #[test]
    fn cancel_preparation_lines_combined_fit_and_publication() {
        use std::cell::Cell;
        let mut p = Design::load(CROWN, 1).unwrap().prescription().clone();
        p.imaging.as_mut().unwrap().fields.truncate(1);
        p.analysis.rings = 1;
        let run = |d: &Design, stop| {
            let polls = Cell::new(0);
            let report = d.compare_checked(&|| {
                polls.set(polls.get() + 1);
                if polls.get() == stop {
                    Err(Cancelled.into())
                } else {
                    Ok(())
                }
            });
            (report, polls.get())
        };
        p.analysis.azimuths = 8205;
        let large = Design::compile(p.clone(), 63).unwrap();
        // Enter, 3 transfers, 3 weight chunks per line, then 3 disk
        // chunks and its handoff. Interrupt inside the oversized ring.
        for stop in 5..=17 {
            let (result, polls) = run(&large, stop);
            assert!(result.unwrap_err().is::<Cancelled>());
            assert_eq!(polls, stop);
        }
        p.analysis.azimuths = 8;
        let small = Design::compile(p, 64).unwrap();
        let (expected, count) = run(&small, 0);
        // 10 preparation polls, 44 per line (including 13 per fit),
        // field reduction, combined fit and 3 final publication checks.
        assert_eq!(count, 10 + 3 * 44 + 1 + 13 + 3);
        // Hit every aim, fit, fan, field reduction and final publication.
        for stop in 1..=count {
            let (result, polls) = run(&small, stop);
            assert!(result.unwrap_err().is::<Cancelled>());
            assert_eq!(polls, stop);
        }
        let retry = small.compare(&AtomicBool::new(false)).unwrap();
        assert_eq!(retry.revision, 64);
        assert_eq!(
            retry.fields[0].combined,
            expected.unwrap().fields[0].combined
        );
    }

    #[test]
    fn cancellation_publishes_no_partial_comparison() {
        let d = Design::load(CROWN, 1).unwrap();
        let err = d.compare_with_focus(&AtomicBool::new(true)).unwrap_err();
        assert!(err.is::<meridian_core::Cancelled>());
        let err = d.compare(&AtomicBool::new(true)).unwrap_err();
        assert!(err.is::<meridian_core::Cancelled>());
    }
}
