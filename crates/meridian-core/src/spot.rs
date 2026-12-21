//! Equal-area pupil quadrature and centroid-referenced geometric spot fitting.
//! See docs/spot.md for conventions, equations and numerical checks.

mod point;
pub use point::{point_source, point_source_checked};

use crate::{Outcome, Ray, RayResult, radial_distance};
use std::{f64::consts::TAU, fmt};

/// Limit memory for a single generated pupil.
pub const MAX_SAMPLES: usize = 1 << 20;

// Check by sample count even when a pupil consists of a single ring.
const CHECK_INTERVAL: usize = 4096;

#[derive(Clone, Debug, PartialEq)]
pub struct Pupil {
    pub rays: Vec<Ray>,
    /// Incident flux per sample, in launch order.
    pub weights: Vec<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// From rear vertex toward +z.
    pub gap_m: f64,
    pub centroid_m: [f64; 2],
    /// About the weighted centroid at this gap.
    pub rms_radius_m: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Analysis {
    /// Number of transmitted rays, including zero-weight diagnostics.
    pub transmitted: usize,
    /// Sum of all launch weights.
    pub total_flux: f64,
    /// Sum of transmitted weights. No Fresnel or absorption losses.
    pub valid_flux: f64,
    /// Undefined without positive transmitted flux.
    pub current: Option<Spot>,
    /// Unique minimum strictly beyond the rear vertex and sampled exits, if any.
    pub best: Option<Spot>,
}

/// Centered moments of one resolved field for [common_gap_m]. The
/// covariance pass scales samples by their maximum weight. Its denominator
/// stays separate from the field's reported transmitted fraction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FocusFit {
    pq: f64,
    qq: f64,
    flux: f64,
    min_gap: f64,
    rear_z_m: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpotError {
    InvalidPupil,
    InvalidPointSource,
    UnresolvedVisibility,
    UnresolvedSolidAngle,
    InvalidSampling,
    UnresolvedRing,
    InvalidWeights,
    InvalidDetector,
    Numerical,
}

impl fmt::Display for SpotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidPupil => {
                "expected a positive finite pupil radius and a finite launch z in metres"
            }
            Self::InvalidPointSource => {
                "expected a finite object before the optics and a disk within the first aperture"
            }
            Self::UnresolvedVisibility => {
                "cannot establish visibility across the entrance disk from this object"
            }
            Self::UnresolvedSolidAngle => {
                "estimated solid angle exceeds a hemisphere, refine the entrance sampling"
            }
            Self::InvalidSampling => {
                "expected at least one ring and three azimuths, at most 1048576 samples"
            }
            Self::UnresolvedRing => "cannot represent the requested pupil ring at f64 precision",
            Self::InvalidWeights => "expected one finite nonnegative weight per outcome",
            Self::InvalidDetector => "detector must lie beyond the rear vertex and every exit",
            Self::Numerical => {
                "invalid transmitted ray or spot calculation outside numerical range"
            }
        })
    }
}

impl std::error::Error for SpotError {}

// Rounding each Cartesian component independently can put only some
// azimuths outside a coincident entrance aperture. Preserve the ring's
// f64 radius under the kernel's radius test, without an aperture epsilon.
fn ring_point(rho: f64, angle: f64) -> Result<[f64; 2], SpotError> {
    let (sin, cos) = angle.sin_cos();
    let (x, y) = (rho * cos, rho * sin);
    // Allow one extra step for target-dependent sin_cos rounding.
    let neighbors = |v: f64| {
        let (lo, hi) = (v.next_down(), v.next_up());
        [v, lo, hi, lo.next_down(), hi.next_up()]
    };
    for u in neighbors(x) {
        for v in neighbors(y) {
            if radial_distance(u, v) == rho {
                return Ok([u, v]);
            }
        }
    }
    Err(SpotError::UnresolvedRing)
}

/// Uniform collimated disk, ring-major IDs, first azimuth at +x.
/// Equal intervals of squared radius give identical area weights.
pub fn disk(
    radius_m: f64,
    launch_z_m: f64,
    rings: usize,
    azimuths: usize,
) -> Result<Pupil, SpotError> {
    disk_checked(radius_m, launch_z_m, rings, azimuths, || Ok(()))
}

/// Generate a [disk] with a cooperative cancellation check. After validating
/// the parameters, call `check` before allocation, every 4,096 samples and
/// before returning the pupil. An error discards all partial results.
pub fn disk_checked<E: From<SpotError>>(
    radius_m: f64,
    launch_z_m: f64,
    rings: usize,
    azimuths: usize,
    mut check: impl FnMut() -> Result<(), E>,
) -> Result<Pupil, E> {
    if !(radius_m.is_finite() && radius_m > 0.0 && launch_z_m.is_finite()) {
        return Err(SpotError::InvalidPupil.into());
    }
    let count = rings
        .checked_mul(azimuths)
        .ok_or(SpotError::InvalidSampling)?;
    if rings == 0 || azimuths < 3 || count > MAX_SAMPLES {
        return Err(SpotError::InvalidSampling.into());
    }
    check()?;
    let mut rays = Vec::with_capacity(count);
    let mut weights = Vec::with_capacity(count);
    let weight = 1.0 / count as f64;
    for i in 0..rings {
        let rho = radius_m * ((i as f64 + 0.5) / rings as f64).sqrt();
        if rho == 0.0 {
            return Err(SpotError::UnresolvedRing.into());
        }
        for j in 0..azimuths {
            if !rays.is_empty() && rays.len().is_multiple_of(CHECK_INTERVAL) {
                check()?;
            }
            weights.push(weight);
            let [x, y] = ring_point(rho, TAU * j as f64 / azimuths as f64)?;
            rays.push(Ray {
                id: rays.len() as u64,
                position: [x, y, launch_z_m],
                direction: [0.0, 0.0, 1.0],
            });
        }
    }
    check()?;
    Ok(Pupil { rays, weights })
}

struct Exit {
    xy: [f64; 2],
    slope: [f64; 2],
    z_from_rear: f64,
}

impl Exit {
    fn at(&self, gap: f64) -> [f64; 2] {
        std::array::from_fn(|k| self.slope[k].mul_add(gap - self.z_from_rear, self.xy[k]))
    }
}

fn exit(outcome: Outcome, rear: f64) -> Result<Option<Exit>, SpotError> {
    let Outcome::Transmitted {
        position: [x, y, z],
        direction: [dx, dy, dz],
    } = outcome
    else {
        return Ok(None);
    };
    if ![x, y, z, dx, dy, dz].into_iter().all(f64::is_finite) || dz <= 0.0 {
        return Err(SpotError::Numerical);
    }
    Ok(Some(Exit {
        xy: [x, y],
        slope: [dx / dz, dy / dz],
        z_from_rear: z - rear,
    }))
}

fn check_detector(rear: f64, gap: f64) -> Result<(), SpotError> {
    if !rear.is_finite() || !gap.is_finite() || gap <= 0.0 || !(rear + gap).is_finite() {
        return Err(SpotError::InvalidDetector);
    }
    Ok(())
}

/// Project a transmitted outcome onto the given detector. A failed ray has
/// no intercept. Every coordinate and gap is in metres.
pub fn intercept(
    outcome: Outcome,
    rear_z_m: f64,
    gap_m: f64,
) -> Result<Option<[f64; 2]>, SpotError> {
    check_detector(rear_z_m, gap_m)?;
    let Some(ray) = exit(outcome, rear_z_m)? else {
        return Ok(None);
    };
    if gap_m <= ray.z_from_rear {
        return Err(SpotError::InvalidDetector);
    }
    let xy = ray.at(gap_m);
    if !xy.into_iter().all(f64::is_finite) {
        return Err(SpotError::Numerical);
    }
    Ok(Some(xy))
}

// Kahan summation keeps small contributions in large f64 batches.
#[derive(Default)]
pub(crate) struct Sum {
    pub(crate) value: f64,
    carry: f64,
}

impl Sum {
    pub(crate) fn add_square(&mut self, weight: f64, delta: f64) -> Result<(), SpotError> {
        self.add_product(weight, delta, delta)
    }

    // A lost signed increment can turn a real focus into a zero gap.
    // A zero weight or a genuine zero residual is still valid.
    pub(crate) fn add_product(&mut self, weight: f64, x: f64, y: f64) -> Result<(), SpotError> {
        let term = weight * x * y;
        if !term.is_normal() && weight != 0.0 && x != 0.0 && y != 0.0 {
            return Err(SpotError::Numerical);
        }
        self.add(term);
        Ok(())
    }

    pub(crate) fn stationary_gap(&self, qq: &Self) -> Result<f64, SpotError> {
        let gap = -self.value / qq.value;
        // Normal increments can leave a subnormal sum after cancellation.
        if self.value != 0.0 && (!self.value.is_normal() || !gap.is_normal()) {
            return Err(SpotError::Numerical);
        }
        Ok(gap)
    }

    pub(crate) fn rms(&self, flux: f64) -> Result<f64, SpotError> {
        let variance = self.value / flux;
        let radius = if variance < f64::MIN_POSITIVE && self.value > 0.0 {
            // Keep the precision of a normal sum when division loses bits.
            self.value.sqrt() / flux.sqrt()
        } else {
            variance.sqrt()
        };
        if !radius.is_finite() {
            return Err(SpotError::Numerical);
        }
        Ok(radius)
    }

    pub(crate) fn add(&mut self, term: f64) {
        let y = term - self.carry;
        let new = self.value + y;
        self.carry = (new - self.value) - y;
        self.value = new;
    }
}

// Keep the signed sum as nonoverlapping terms, smallest first. Each
// ordered FastTwoSum retains the low part lost by the floating addition.
#[derive(Default)]
pub(crate) struct Expansion(Vec<f64>);

impl Expansion {
    pub(crate) fn add(&mut self, mut x: f64) {
        let mut next = 0;
        for i in 0..self.0.len() {
            let mut y = self.0[i];
            if x.abs() < y.abs() {
                std::mem::swap(&mut x, &mut y);
            }
            let high = x + y;
            let low = y - (high - x);
            if low != 0.0 {
                self.0[next] = low;
                next += 1;
            }
            x = high;
        }
        self.0.truncate(next);
        if x != 0.0 {
            self.0.push(x);
        }
    }

    fn add_product(&mut self, x: f64, y: f64) {
        let product = x * y;
        self.add(product);
        let residual = x.mul_add(y, -product);
        if residual != 0.0 {
            self.add(residual);
        }
    }

    fn value(&self) -> f64 {
        self.0.iter().sum()
    }

    pub(crate) fn times_four(&self) -> Self {
        Self(self.0.iter().map(|x| x * 4.).collect())
    }

    pub(crate) fn nonnegative(&self) -> bool {
        self.0.last().is_none_or(|&x| x > 0.0)
    }
}

// A light contribution can disappear in a rounded partial mean and
// become decisive when two brighter rays cancel. At high weight contrast
// retain signed detector moments alongside the centered variance fit.
struct Moments {
    unit: f64,
    limit: f64,
    weight: Expansion,
    first: Option<[f64; 2]>,
    varies: [bool; 2],
    sums: [Option<Expansion>; 2],
}

impl Moments {
    fn new(largest: f64, count: usize) -> Self {
        Self {
            // An exact binary shift avoids rounding the relative weights.
            unit: f64::from_bits(largest.to_bits() & 0x7ff0_0000_0000_0000).max(f64::MIN_POSITIVE),
            // Each scaled weight is < 2. Leave room for a signed sum
            // and its quotient correction. Keep the centered estimate
            // on an axis where the raw numerator could overflow.
            limit: f64::MAX / (8. * count as f64),
            weight: Expansion::default(),
            first: None,
            varies: [false; 2],
            sums: std::array::from_fn(|_| Some(Expansion::default())),
        }
    }

    fn add(&mut self, xy: [f64; 2], w: f64) {
        let w = w / self.unit;
        self.weight.add(w);
        let first = self.first.get_or_insert(xy);
        for (k, (sum, x)) in self.sums.iter_mut().zip(xy).enumerate() {
            self.varies[k] |= x != first[k];
            if x.abs() > self.limit {
                *sum = None;
            } else if let Some(s) = sum {
                s.add_product(w, x);
            }
        }
    }

    fn refine(self, center: &mut [f64; 2]) {
        let total = self.weight.value();
        for (k, sum) in self.sums.into_iter().enumerate() {
            // Constant axes already have their exact means, even where
            // a product residual would underflow on one axis alone.
            if !self.varies[k] {
                continue;
            }
            if let Some(mut s) = sum {
                // Correct the rounded quotient, including the low parts
                // of the denominator.
                let q = s.value() / total;
                for &w in &self.weight.0 {
                    s.add_product(-q, w);
                }
                center[k] = q + s.value() / total;
            }
        }
    }
}

// Update from the heavier endpoint. If w greatly exceeds W, w/(W+w)
// can round to 1 and erase the entire old mean. The equivalent step
// from the new sample uses the smaller fraction W/(W+w) directly.
pub(crate) struct MeanStep {
    from_sample: bool,
    fraction: f64,
}

impl MeanStep {
    pub(crate) fn update(&self, mean: f64, sample: f64, delta: f64) -> f64 {
        let anchor = if self.from_sample { sample } else { mean };
        self.fraction.mul_add(delta, anchor)
    }
}

// Keep the centered product factor Ww/(W+w) and input order unchanged.
pub(crate) fn factors(flux: &mut Sum, w: f64) -> (MeanStep, f64) {
    let old = flux.value;
    flux.add(w);
    let prior = old / flux.value;
    let from_sample = w > old;
    let fraction = if from_sample { -prior } else { w / flux.value };
    (
        MeanStep {
            from_sample,
            fraction,
        },
        w * prior,
    )
}

/// Fit a detector position in the homogeneous image medium. Supply weights
/// in the same order as results. The current detector must be ahead of all
/// transmitted rays. No additional ray tracing or clipping occurs.
pub fn analyze(
    results: &[RayResult],
    weights: &[f64],
    rear_z_m: f64,
    gap_m: f64,
) -> Result<Analysis, SpotError> {
    analyze_checked(results, weights, rear_z_m, gap_m, || Ok(()))
}

/// Fit a spot as in [analyze], checking for cancellation before each group
/// of at most 4,096 samples in every pass and before returning the analysis.
/// An error discards the partial fit. Sums always span the full input.
pub fn analyze_checked<E: From<SpotError>>(
    results: &[RayResult],
    weights: &[f64],
    rear_z_m: f64,
    gap_m: f64,
    check: impl FnMut() -> Result<(), E>,
) -> Result<Analysis, E> {
    Ok(analyze_with_fit_checked(results, weights, rear_z_m, gap_m, check)?.0)
}

/// As [analyze_checked], also retaining the coefficients for [common_gap_m].
pub fn analyze_with_fit_checked<E: From<SpotError>>(
    results: &[RayResult],
    weights: &[f64],
    rear_z_m: f64,
    gap_m: f64,
    mut check: impl FnMut() -> Result<(), E>,
) -> Result<(Analysis, FocusFit), E> {
    if results.len() != weights.len() {
        return Err(SpotError::InvalidWeights.into());
    }
    check_detector(rear_z_m, gap_m)?;
    let samples = results.iter().zip(weights);
    // Change weight units before forming products to avoid tiny squared
    // distances losing all significance under an arbitrary flux scale.
    let mut max_weight = 0.0_f64;
    for (i, (r, &w)) in samples.clone().enumerate() {
        if i.is_multiple_of(CHECK_INTERVAL) {
            check()?;
        }
        if !w.is_finite() || w < 0.0 {
            return Err(SpotError::InvalidWeights.into());
        }
        if matches!(r.outcome, Outcome::Transmitted { .. }) {
            max_weight = max_weight.max(w);
        }
    }
    let (mut transmitted, mut min_gap) = (0, 0.0_f64);
    let (mut total, mut valid) = (Sum::default(), Sum::default());
    let (mut mean_p, mut mean_q) = ([0.0; 2], [0.0; 2]);
    let (mut pq, mut qq) = (Sum::default(), Sum::default());
    let mut flux = Sum::default();
    let mut min_weight = f64::INFINITY;
    for (i, (r, &w)) in samples.clone().enumerate() {
        if i.is_multiple_of(CHECK_INTERVAL) {
            check()?;
        }
        total.add(w);
        let Some(ray) = exit(r.outcome, rear_z_m)? else {
            continue;
        };
        transmitted += 1;
        min_gap = min_gap.max(ray.z_from_rear);
        if w == 0.0 {
            continue;
        }
        // Fit relative to the rear vertex so the result is independent
        // of how far the initial detector lies from focus.
        let p = ray.at(0.0);
        valid.add(w);
        min_weight = min_weight.min(w);
        let relative = w / max_weight;
        if !relative.is_normal() {
            return Err(SpotError::Numerical.into());
        }
        let (step, b) = factors(&mut flux, relative);
        for k in 0..2 {
            let dp = p[k] - mean_p[k];
            let dq = ray.slope[k] - mean_q[k];
            pq.add_product(b, dq, dp)?;
            qq.add_square(b, dq)?;
            mean_p[k] = step.update(mean_p[k], p[k], dp);
            mean_q[k] = step.update(mean_q[k], ray.slope[k], dq);
        }
    }
    if gap_m <= min_gap {
        return Err(SpotError::InvalidDetector.into());
    }
    if ![total.value, valid.value, pq.value, qq.value]
        .into_iter()
        .all(f64::is_finite)
    {
        return Err(SpotError::Numerical.into());
    }
    let mut analysis = Analysis {
        transmitted,
        valid_flux: valid.value,
        total_flux: total.value,
        current: None,
        best: None,
    };
    let fit = FocusFit {
        pq: pq.value,
        qq: qq.value,
        flux: flux.value,
        min_gap,
        rear_z_m,
    };
    if valid.value == 0.0 {
        check()?;
        return Ok((analysis, fit));
    }
    // Project from the actual exits and evaluate centered residuals.
    // Subtracting raw second moments can destroy a nearly perfect focus.
    let mut measure = |gap: f64| -> Result<Spot, E> {
        let mut centroid_m = [0.0; 2];
        // Weight disparity alone could consume half the fraction bits.
        let mut moments = (min_weight / valid.value <= f64::EPSILON.sqrt())
            .then(|| Moments::new(max_weight, results.len()));
        let (mut flux, mut variance) = (Sum::default(), Sum::default());
        for (i, (r, &w)) in samples.clone().enumerate() {
            if i.is_multiple_of(CHECK_INTERVAL) {
                check()?;
            }
            if w == 0.0 {
                continue;
            }
            if let Some(xy) = intercept(r.outcome, rear_z_m, gap)? {
                if let Some(sums) = &mut moments {
                    sums.add(xy, w);
                }
                let (step, b) = factors(&mut flux, w / max_weight);
                for k in 0..2 {
                    let delta = xy[k] - centroid_m[k];
                    variance.add_square(b, delta)?;
                    centroid_m[k] = step.update(centroid_m[k], xy[k], delta);
                }
            }
        }
        if let Some(sums) = moments {
            sums.refine(&mut centroid_m);
        }
        let rms_radius_m = variance.rms(flux.value)?;
        Ok(Spot {
            gap_m: gap,
            centroid_m,
            rms_radius_m,
        })
    };
    analysis.current = Some(measure(gap_m)?);
    if qq.value > 0.0 {
        let best = pq.stationary_gap(&qq)?;
        if best > min_gap {
            analysis.best = Some(measure(best)?);
        }
    }
    check()?;
    Ok((analysis, fit))
}

/// Stationary point of the weighted sum of field variances, in metres
/// from the common rear vertex. Each [FocusFit] must describe a resolved
/// field, with all colors already combined. Supply nonnegative field
/// weights **including** transmitted fraction. A dark field has weight 0.
///
/// Returns None for a flat objective or a minimum at or before a sampled
/// exit. The caller must still check unsampled optical clearances. See
/// docs/common-focus.md for the moving-centroid convention.
pub fn common_gap_m(
    fields: impl IntoIterator<Item = (FocusFit, f64)>,
) -> Result<Option<f64>, SpotError> {
    let (mut pq, mut qq) = (Expansion::default(), Sum::default());
    let mut min_gap = 0.0_f64;
    let mut rear = None;
    for (fit, weight) in fields {
        if !weight.is_finite() || weight < 0. {
            return Err(SpotError::InvalidWeights);
        }
        if weight == 0. {
            continue;
        }
        if fit.flux == 0. {
            return Err(SpotError::InvalidWeights);
        }
        if *rear.get_or_insert(fit.rear_z_m) != fit.rear_z_m {
            return Err(SpotError::InvalidDetector);
        }
        min_gap = min_gap.max(fit.min_gap);
        // Use the centered products before the per-field minimum is
        // filtered. Even a diverging bundle contributes to both sums.
        let scale = weight / fit.flux;
        if !scale.is_normal() {
            return Err(SpotError::Numerical);
        }
        // Opposite covariances can leave a small, decisive signed term.
        // Keep low parts of products and sums across all fields.
        if fit.pq != 0. && !(scale * fit.pq).is_normal() {
            return Err(SpotError::Numerical);
        }
        pq.add_product(scale, fit.pq);
        qq.add_product(scale, fit.qq, 1.)?;
    }
    let pq = Sum {
        value: pq.value(),
        carry: 0.,
    };
    if !pq.value.is_finite() || !qq.value.is_finite() {
        return Err(SpotError::Numerical);
    }
    if qq.value == 0. {
        return Ok(None);
    }
    let gap = pq.stationary_gap(&qq)?;
    if gap <= min_gap {
        return Ok(None);
    }
    check_detector(rear.ok_or(SpotError::InvalidDetector)?, gap)?;
    Ok(Some(gap))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Failure, LAUNCH_Z, Surface, System, singlet};

    fn near(actual: f64, expected: f64, tol: f64) {
        assert!(
            (actual - expected).abs() < tol,
            "{actual} vs {expected} (±{tol})"
        );
    }

    fn result(id: u64, position: [f64; 3], direction: [f64; 3]) -> RayResult {
        RayResult {
            id,
            outcome: Outcome::Transmitted {
                position,
                direction,
            },
            path: vec![],
        }
    }

    fn clipped() -> RayResult {
        RayResult {
            id: 2,
            outcome: Outcome::Failed {
                surface: 0,
                reason: Failure::Clipped,
            },
            path: vec![],
        }
    }

    // U15. Interrupt the actual calculation at a chosen checkpoint.
    // No sleeps, worker scheduling assumptions or test-only loop hooks.
    fn interrupt(at: usize) -> impl FnMut() -> Result<(), Box<dyn std::error::Error>> {
        let mut times = 0;
        move || {
            times += 1;
            if times == at {
                Err(crate::Cancelled.into())
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn interrupt_inside_an_oversized_ring_or_across_ring_boundaries() {
        // Check before launch, after 4,096 and 8,192 samples, and at completion.
        for (rings, azimuths) in [(1, 8229), (2743, 3)] {
            let run = |at| disk_checked(0.005, LAUNCH_Z, rings, azimuths, interrupt(at));
            for at in 1..=4 {
                assert!(run(at).unwrap_err().is::<crate::Cancelled>());
            }
            let pupil = run(5).unwrap();
            assert_eq!(pupil, disk(0.005, LAUNCH_Z, rings, azimuths).unwrap());
            for (i, ray) in pupil.rays.iter().enumerate() {
                assert_eq!(ray.id, i as u64);
                assert_eq!(pupil.weights[i], 1.0 / 8229.0);
            }
        }
    }

    #[test]
    fn interrupt_every_spot_pass_and_preserve_scalar_order() {
        // All inputs are dyadic. Include failures, zero weights and unequal
        // contributions on both sides of each checkpoint.
        let mut rays = Vec::new();
        let mut weights = Vec::new();
        for i in 0..8229 {
            let x = ((37 * i % 97) as f64 - 48.) / 1024.;
            let y = ((11 * i % 67) as f64 - 33.) / 1024.;
            rays.push(if i % 11 == 0 {
                clipped()
            } else {
                result(i, [x, y, 0.], [-2. * x, -3. * y, 1.])
            });
            weights.push((13 * i % 31) as f64 / 32.);
        }
        // Three checks in each of weight validation, fitting and both RMS
        // passes, then a final check before handing out the result.
        let run = |at| analyze_checked(&rays, &weights, 0., 0.25, interrupt(at));
        for at in 1..=13 {
            assert!(run(at).unwrap_err().is::<crate::Cancelled>());
        }
        let fit = run(14).unwrap();
        assert_eq!(fit, analyze(&rays, &weights, 0., 0.25).unwrap());
        // Pre-U15 scalar output for these exact inputs. Guard against
        // restarting the compensated sums at the checkpoint boundaries.
        assert_eq!(fit.transmitted, 7480);
        assert_eq!(fit.total_flux, 3856.75);
        assert_eq!(fit.valid_flux, 3505.9375);
        let bits =
            |s: Spot| [s.gap_m, s.centroid_m[0], s.centroid_m[1], s.rms_radius_m].map(f64::to_bits);
        assert_eq!(
            bits(fit.current.unwrap()),
            [
                0x3fd0000000000000,
                0xbef049ad1897fd42,
                0x3f066cc0adc901f0,
                0x3f8da394a09a5f93
            ]
        );
        assert_eq!(
            bits(fit.best.unwrap()),
            [
                0x3fda78f6633b13c6,
                0xbed681f614dcb834,
                0xbf059bc380c87b06,
                0x3f7ae302619ffcda
            ]
        );
        // Even an entirely dark beam must remain interruptible in both
        // passes and during the final check preceding the early return.
        rays.fill(clipped());
        for at in 1..=7 {
            let err = analyze_checked(&rays, &weights, 0., 0.25, interrupt(at)).unwrap_err();
            assert!(err.is::<crate::Cancelled>());
        }
    }

    #[test]
    fn equal_area_sampling_and_aperture_loss() {
        let pupil = disk(0.005, LAUNCH_Z, 100, 8).unwrap();
        assert_eq!(pupil.rays.len(), 800);
        assert_eq!(pupil.weights, vec![1.0 / 800.0; 800]);
        for (i, r) in pupil.rays.iter().enumerate() {
            assert_eq!(r.id, i as u64);
            let [x, y, z] = r.position;
            assert_eq!(z, LAUNCH_Z);
            assert_eq!(r.direction, [0.0, 0.0, 1.0]);
            near(
                (x * x + y * y) / 0.005_f64.powi(2),
                ((i / 8) as f64 + 0.5) / 100.0,
                1e-14,
            );
        }
        assert!(pupil.rays[0].position[0] > 0.0);
        assert_eq!(pupil.rays[0].position[1], 0.0);
        assert!(pupil.rays[2].position[1] > 0.0);
        let plate = System::new(vec![Surface {
            vertex_z: 0.0,
            radius: None,
            semi_diameter: 0.004,
            n_after: 1.0,
        }])
        .unwrap();
        let results = plate.trace(&pupil.rays);
        let a = analyze(&results, &pupil.weights, 0.0, 0.01).unwrap();
        assert_eq!(a.transmitted, 64 * 8);
        near(a.total_flux, 1.0, 1e-14);
        near(a.valid_flux, 0.64, 1e-14);
        let s = a.current.unwrap();
        near(s.rms_radius_m, 0.004 / 2.0_f64.sqrt(), 1e-12);
        near(s.centroid_m[0], 0.0, 1e-12);
        near(s.centroid_m[1], 0.0, 1e-12);
        assert_eq!(a.best, None);
    }

    #[test]
    fn radial_rounding_agrees_with_high_precision_reference_across_scales() {
        // Signed coordinates for the singlet's (26,9) and (29,1) samples.
        // See docs/spot.md for Decimal derivation of both nearest radii.
        for (x, y, rho) in [
            (
                -0.0021018576628560257,
                -0.0008706179501327818,
                0.002275034340400162,
            ),
            (
                0.002217641669591221,
                0.0009185772560283979,
                0.00240035804620894,
            ),
        ] {
            for scale in [1.0, 2_f64.powi(-900), 2_f64.powi(900)] {
                assert_eq!(radial_distance(x * scale, y * scale), rho * scale);
                assert_eq!(radial_distance(y * scale, -x * scale), rho * scale);
            }
        }
        assert_eq!(
            disk(f64::from_bits(1), 0.0, 4, 4),
            Err(SpotError::UnresolvedRing)
        );
        let tiny = f64::from_bits(1);
        assert_eq!(radial_distance(3.0 * tiny, -4.0 * tiny), 5.0 * tiny);
        assert_eq!(radial_distance(f64::MAX, 0.0), f64::MAX);
        assert_eq!(radial_distance(0.0, 0.0), 0.0);
    }

    #[test]
    fn a_ring_on_the_entrance_rim_stays_rotationally_symmetric() {
        // Ring 4 of 128 has radius 5 mm times sqrt(4.5/128) = 0.9375 mm.
        let pupil = disk(0.005, LAUNCH_Z, 128, 16).unwrap();
        let rim = 0.0009375_f64;
        for (semi_diameter, rings) in [(rim, 5), (rim.next_down(), 4)] {
            let aperture = System::new(vec![Surface {
                vertex_z: 0.0,
                radius: None,
                semi_diameter,
                n_after: 1.0,
            }])
            .unwrap();
            let rays = aperture.trace(&pupil.rays);
            let analysis = analyze(&rays, &pupil.weights, 0.0, 0.02).unwrap();
            assert_eq!(analysis.transmitted, rings * 16);
            let [cx, cy] = analysis.current.unwrap().centroid_m;
            near(cx.hypot(cy), 0.0, 1e-12);
        }
    }

    #[test]
    fn ring_radius_survives_cartesian_rounding_for_large_and_odd_pupils() {
        for (rings, azimuths) in [(1024, 1024), (4096, 3), (512, 11), (256, 131), (1, 80659)] {
            let pupil = disk(0.005, LAUNCH_Z, rings, azimuths).unwrap();
            assert_eq!(pupil.rays.len(), rings * azimuths);
            for (i, ring) in pupil.rays.chunks_exact(azimuths).enumerate() {
                let rho = 0.005 * ((i as f64 + 0.5) / rings as f64).sqrt();
                let (mut sx, mut sy) = (0.0, 0.0);
                for r in ring {
                    let [x, y, _] = r.position;
                    assert_eq!(radial_distance(x, y), rho);
                    sx += x;
                    sy += y;
                }
                near(sx.hypot(sy) / azimuths as f64, 0.0, 1e-12);
            }
        }
    }

    #[test]
    fn asymmetric_bundle_minimizes_about_the_moving_centroid() {
        // Relative to z = 4, the positive-weight rays have coordinates
        // (2+g, 3) and (8-g, 1-g). Their squared separation is
        // 5(g-2)² + 20. The weighted variance is 3/16 times this.
        let rays = [
            result(0, [2.5, 3.0, 4.5], [1.0, 0.0, 1.0]),
            result(1, [8.5, 1.5, 3.5], [-1.0, -1.0, 1.0]),
            clipped(),
            result(3, [f64::MAX, 100.0, 4.0], [1.0, 0.0, 1.0]),
        ];
        let a = analyze(&rays, &[1.0, 3.0, 4.0, 0.0], 4.0, 1.0).unwrap();
        assert_eq!(a.transmitted, 3);
        assert_eq!(a.valid_flux, 4.0);
        assert_eq!(a.total_flux, 8.0);
        let current = a.current.unwrap();
        assert_eq!(current.centroid_m, [6.0, 0.75]);
        near(current.rms_radius_m.powi(2), 75.0 / 16.0, 1e-12);
        let best = a.best.unwrap();
        assert_eq!(best.centroid_m, [5.5, 0.0]);
        near(best.gap_m, 2.0, 1e-12);
        near(best.rms_radius_m.powi(2), 60.0 / 16.0, 1e-12);
        assert_eq!(
            intercept(rays[0].outcome, 4.0, 2.0).unwrap(),
            Some([4.0, 3.0])
        );
        assert_eq!(intercept(rays[2].outcome, 4.0, 2.0).unwrap(), None);
    }

    #[test]
    fn preserve_light_ray_when_the_dominant_ray_arrives_last() {
        // With t < 2^-53, t/(1+t) rounds to t. Include scales where
        // the smaller supplied weight is subnormal and the largest finite.
        for (t, scale) in [
            (2f64.powi(-60), 2f64.powi(-1014)),
            (2f64.powi(-60), 1.),
            (2f64.powi(-60), 2f64.powi(1023)),
            (f64::MIN_POSITIVE, 1.),
        ] {
            for offset in [0., -t, -2. * t] {
                let mut rays = [
                    result(0, [1., -1., 0.], [0., 0., 1.]),
                    result(1, [offset, -offset, 0.], [0., 0., 1.]),
                ];
                let mut weights = [t * scale, scale];
                for _ in 0..2 {
                    let fit = analyze(&rays, &weights, 0., 1.).unwrap();
                    let center = t + offset;
                    assert_eq!(fit.current.unwrap().centroid_m, [center, -center]);
                    rays.reverse();
                    weights.reverse();
                }
            }
        }
    }

    #[test]
    fn weight_units_do_not_change_focus() {
        let rays = [
            result(0, [0.001, 0.0, 0.0], [-0.1, 0.0, 1.0]),
            result(1, [-0.001, 0.0, 0.0], [0.1, 0.0, 1.0]),
        ];
        for w in [1e-320, 1.0, 1e300] {
            let a = analyze(&rays, &[w, w], 0.0, 0.005).unwrap();
            assert_eq!(a.valid_flux, 2.0 * w);
            near(a.current.unwrap().rms_radius_m, 0.0005, 1e-12);
            near(a.best.unwrap().gap_m, 0.01, 1e-12);
            near(a.best.unwrap().rms_radius_m, 0.0, 1e-12);
        }
        assert!(analyze(&rays, &[1e-300, 1e300], 0.0, 0.005).is_err());
    }

    #[test]
    fn projection_uses_distance_from_actual_exit() {
        // Project directly from the exit. Backpropagating to the vertex
        // first would lose the 1 nm transverse displacement in this example.
        let ray = result(0, [1e-9, 0.0, 1.0], [1.0, 0.0, 1e-10]);
        let gap = 1.0 + f64::EPSILON;
        let expected = [1e-9 + f64::EPSILON * 1e10, 0.0];
        assert_eq!(intercept(ray.outcome, 0.0, gap).unwrap(), Some(expected));
        let spot = analyze(&[ray], &[1.0], 0.0, gap).unwrap().current.unwrap();
        assert_eq!(spot.centroid_m, expected);
        assert_eq!(spot.rms_radius_m, 0.0);
    }

    #[test]
    fn dense_reference_and_ring_convergence() {
        let lens = System::new(singlet().to_vec()).unwrap();
        let mut last = [f64::INFINITY; 3];
        for rings in [8, 16, 32, 64, 128] {
            let pupil = disk(0.005, LAUNCH_Z, rings, 12).unwrap();
            let rays = lens.trace(&pupil.rays);
            let a = analyze(&rays, &pupil.weights, 0.005, 2.9 / 59.0).unwrap();
            assert_eq!(a.transmitted, rings * 12);
            let current = a.current.unwrap();
            let best = a.best.unwrap();
            near(
                current.centroid_m[0].hypot(current.centroid_m[1]),
                0.0,
                1e-12,
            );
            // Independent meridional signed-angle trace in docs/optics.md.
            let errors = [
                (current.rms_radius_m - 39.263431e-6).abs(),
                (best.rms_radius_m - 13.108394e-6).abs(),
                (best.gap_m - 0.04862539962).abs(),
            ];
            for (now, before) in errors.into_iter().zip(last) {
                assert!(now < 0.3 * before);
            }
            last = errors;
        }
        assert!(last[0] < 2e-9 && last[1] < 2e-9 && last[2] < 2e-8);
    }

    #[test]
    fn covariance_checks_sign_boundary_and_exact_zeros() {
        let fit = |x, y, dx, dy| {
            let rays = [
                result(0, [x, y, 0.], [dx, dy, 1.]),
                result(1, [-x, -y, 0.], [-dx, -dy, 1.]),
            ];
            analyze(&rays, &[1., 1.], 0., 1.)
        };
        let d = 2.0_f64.powi(-507);
        // The single centered product is -2*x*d. At |product| = 2^-1022
        // the crossover is still resolved exactly in binary64.
        let x = 2.0_f64.powi(-516);
        let best = fit(x, 0., -d, 0.).unwrap().best.unwrap();
        assert_eq!((best.gap_m, best.rms_radius_m), (x / d, 0.));
        assert_eq!(fit(x, 0., d, 0.).unwrap().best, None);
        // Subnormal, rounded to 1 ULP from 0.75 ULP, and lost to zero.
        for x in [x / 2., 3. * 2.0_f64.powi(-570), 2.0_f64.powi(-570)] {
            for slope in [d, -d] {
                assert_eq!(fit(x, 0., slope, 0.), Err(SpotError::Numerical));
            }
        }
        // Each component product is normal. Opposing terms cancel
        // exactly, or leave a subnormal covariance one input step away.
        let m = f64::MIN_POSITIVE;
        assert_eq!(fit(m, -m, -1., -1.).unwrap().best, None);
        assert_eq!(fit(m, -m.next_down(), -1., -1.), Err(SpotError::Numerical));
        // Normal covariance divided by a large slope variance.
        assert_eq!(fit(m / 2., 0., -2., 0.), Err(SpotError::Numerical));
    }

    #[test]
    fn rms_preserves_normal_sum_before_subnormal_division() {
        let mut rays = vec![result(0, [0.; 3], [0., 0., 1.]); 4096];
        let x = 1.3 * 2.0_f64.powi(-510);
        rays[4095] = result(4095, [x, 0., 0.], [0., 0., 1.]);
        let a = analyze(&rays, &[1.; 4096], 0., 1.).unwrap();
        let expected = x * 4095.0_f64.sqrt() / 4096.;
        assert!((a.current.unwrap().rms_radius_m / expected - 1.).abs() <= 2. * f64::EPSILON);
        assert_eq!(a.best, None);
    }

    fn fit(
        rays: &[RayResult],
        weights: &[f64],
        rear: f64,
        gap: f64,
    ) -> Result<FocusFit, SpotError> {
        Ok(analyze_with_fit_checked(rays, weights, rear, gap, || Ok::<_, SpotError>(()))?.1)
    }

    #[test]
    fn common_plane_preserves_the_small_term_between_opposite_covariances() {
        // For each pair x=±1 and dx/dz=kx, the variance is (1+kg)^2.
        // With k=-q,-q²,+q the summed derivative vanishes at 1/(2+q²).
        let bundle = |k| {
            fit(
                &[
                    result(0, [1., 0., 0.], [k, 0., 1.]),
                    result(1, [-1., 0., 0.], [-k, 0., 1.]),
                ],
                &[1., 1.],
                0.,
                4.,
            )
            .unwrap()
        };
        let q = 2f64.powi(-60);
        let (a, b, c) = (bundle(-q), bundle(-q * q), bundle(q));
        for order in [
            [a, b, c],
            [a, c, b],
            [b, a, c],
            [b, c, a],
            [c, a, b],
            [c, b, a],
        ] {
            assert_eq!(
                common_gap_m(order.into_iter().map(|f| (f, 1.))).unwrap(),
                Some(0.5)
            );
        }
    }

    #[test]
    fn common_plane_rejects_incompatible_or_unrepresentable_inputs() {
        let rays = [
            result(0, [1., 0., 1.], [-1., 0., 1.]),
            result(1, [-1., 0., 1.], [1., 0., 1.]),
        ];
        let a = fit(&rays, &[1., 1.], 0., 4.).unwrap();
        let b = fit(&rays, &[1., 1.], 1., 4.).unwrap();
        let dark = fit(&[clipped()], &[1.], 0., 4.).unwrap();
        assert_eq!(
            common_gap_m([(a, 0.5), (b, 0.5)]),
            Err(SpotError::InvalidDetector)
        );
        assert_eq!(
            common_gap_m([(a, f64::MIN_POSITIVE)]),
            Err(SpotError::Numerical)
        );
        assert_eq!(
            common_gap_m([(a, f64::NAN)]),
            Err(SpotError::InvalidWeights)
        );
        assert_eq!(common_gap_m([(dark, 1.)]), Err(SpotError::InvalidWeights));
        assert_eq!(common_gap_m([(dark, 0.)]).unwrap(), None);
        assert_eq!(common_gap_m([(a, 1.), (dark, 0.)]).unwrap(), Some(2.));
    }

    #[test]
    fn common_plane_centers_each_field_and_weights_its_curvature() {
        // Field A has image center (0,0), slopes ±1 and best gap 2.
        // Field B moves along y with slope 3, slopes ±2 about it, best gap 5.
        // RMS² = [3(g-2)² + 4(g-5)²]/4. The minimum is 26/7, not
        // the weighted mean 11/4. Translation and drift must cancel.
        let a = fit(
            &[
                result(0, [2., 0., 0.], [-1., 0., 1.]),
                result(1, [-2., 0., 0.], [1., 0., 1.]),
            ],
            &[1., 1.],
            0.,
            1.,
        )
        .unwrap();
        let b = fit(
            &[
                result(2, [10., 100., 0.], [-2., 3., 1.]),
                result(3, [-10., 100., 0.], [2., 3., 1.]),
            ],
            &[1e-120, 1e-120],
            0.,
            7.,
        )
        .unwrap();
        near(
            common_gap_m([(a, 0.75), (b, 0.25)]).unwrap().unwrap(),
            26. / 7.,
            1e-13,
        );
        assert_eq!(common_gap_m([(a, 1.)]).unwrap(), Some(2.));
        assert!(matches!(
            common_gap_m([(a, -1.)]),
            Err(SpotError::InvalidWeights)
        ));
    }

    #[test]
    fn common_plane_retains_a_diverging_field_and_honors_the_last_exit() {
        let converge = fit(
            &[
                result(0, [3., 0., 0.], [-1., 0., 1.]),
                result(1, [-3., 0., 0.], [1., 0., 1.]),
            ],
            &[1., 1.],
            0.,
            4.,
        )
        .unwrap();
        let diverge = fit(
            &[
                result(0, [1., 0., 0.], [1., 0., 1.]),
                result(1, [-1., 0., 0.], [-1., 0., 1.]),
            ],
            &[1., 1.],
            0.,
            4.,
        )
        .unwrap();
        assert_eq!(common_gap_m([(diverge, 1.)]).unwrap(), None);
        assert_eq!(
            common_gap_m([(converge, 0.5), (diverge, 0.5)]).unwrap(),
            Some(1.)
        );
        assert_eq!(
            common_gap_m([(converge, 0.25), (diverge, 0.75)]).unwrap(),
            None
        );
        let flat = fit(&[result(0, [0., 0., 1.], [0., 0., 1.])], &[1.], 0., 4.).unwrap();
        assert_eq!(common_gap_m([(flat, 1.)]).unwrap(), None);
        assert_eq!(
            common_gap_m([(converge, 0.25), (diverge, 0.25), (flat, 0.5)]).unwrap(),
            None
        );
    }

    #[test]
    fn no_flux_and_no_unique_forward_focus() {
        let parallel = result(0, [0.0; 3], [0.0, 0.0, 1.0]);
        let dark = analyze(&[clipped()], &[1.0], 0.0, 1.0).unwrap();
        assert_eq!(dark.transmitted, 0);
        assert_eq!(dark.valid_flux, 0.0);
        assert_eq!((dark.current, dark.best), (None, None));
        let one = analyze(std::slice::from_ref(&parallel), &[1.0], 0.0, 1.0).unwrap();
        assert_eq!(one.current.unwrap().rms_radius_m, 0.0);
        assert_eq!(one.best, None);
        // Linear extrapolation would put the minimum behind an exit.
        for (x, z) in [(0.5, 0.0), (0.25, 0.5)] {
            let rays = [
                result(0, [0.0; 3], [0.0, 0.0, 1.0]),
                result(1, [x, 0.0, z], [1.0, 0.0, 1.0]),
            ];
            assert_eq!(analyze(&rays, &[1.0, 1.0], 0.0, 1.0).unwrap().best, None);
        }
    }

    #[test]
    fn bad_sampling_weights_geometry_and_numeric_failure() {
        for (r, z, n, m) in [
            (0.0, 0.0, 1, 4),
            (1.0, f64::NAN, 1, 4),
            (1.0, 0.0, 0, 4),
            (1.0, 0.0, 1, 2),
            (1.0, 0.0, usize::MAX, 8),
            (1.0, 0.0, 1, MAX_SAMPLES + 1),
        ] {
            assert!(disk(r, z, n, m).is_err());
        }
        let r = [result(0, [0.0, 0.0, 0.5], [0.0, 0.0, 1.0])];
        assert!(analyze(&r, &[], 0.0, 1.0).is_err());
        for w in [-1.0, f64::NAN, f64::INFINITY] {
            assert!(analyze(&r, &[w], 0.0, 1.0).is_err());
        }
        for g in [0.5, 0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(analyze(&r, &[1.0], 0.0, g).is_err());
        }
        let bad = [result(0, [0.0; 3], [1.0, 0.0, 0.0])];
        assert!(analyze(&bad, &[1.0], 0.0, 1.0).is_err());
        let overflow = [result(0, [f64::MAX; 3], [1.0, 0.0, 1.0])];
        assert!(analyze(&overflow, &[1.0], f64::MAX, f64::MAX).is_err());
    }
}
