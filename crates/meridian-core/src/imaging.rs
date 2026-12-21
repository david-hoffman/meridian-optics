//! Geometric imaging metrics at one field and a common detector.
//! See docs/imaging.md for weighting, axes, reference heights and limits.

use std::{
    cmp::Reverse,
    collections::{BinaryHeap, binary_heap::PeekMut},
};

use crate::{
    Outcome, RayResult, radial_distance,
    spot::{self, Expansion, SpotError, Sum, factors},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Analysis {
    /// Current and best combined spots, with incident and transmitted flux.
    pub spot: spot::Analysis,
    /// Radii enclosing at least 50% and 80% of transmitted weight at the detector.
    pub ee50_m: Option<f64>,
    pub ee80_m: Option<f64>,
    /// Minimum tangential and sagittal variance gaps from the rear vertex.
    pub tangential_gap_m: Option<f64>,
    pub sagittal_gap_m: Option<f64>,
    /// Radial centroid departure relative to the ideal height. Positive outward.
    pub distortion_percent: Option<f64>,
}

const CHECK_INTERVAL: usize = 4096;

fn project(v: [f64; 2], axis: [f64; 2]) -> f64 {
    v[0] * axis[0] + v[1] * axis[1]
}

// A product can vanish on rotation before the covariance is formed.
// Keep exact zero factors and exact cancellation between normal terms.
fn residual(v: [f64; 2], axis: [f64; 2]) -> Result<f64, SpotError> {
    let mut sum = Sum::default();
    sum.add_product(1., v[0], axis[0])?;
    sum.add_product(1., v[1], axis[1])?;
    if sum.value != 0. && !sum.value.is_normal() {
        return Err(SpotError::Numerical);
    }
    Ok(sum.value)
}

fn difference(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

// Centered position/slope products along one transverse axis.
#[derive(Default)]
struct Focus {
    pq: Sum,
    qq: Sum,
    slope_scale: f64,
}

impl Focus {
    fn gap(&self, flux: f64, min_gap: f64, rear_z_m: f64) -> Result<Option<f64>, SpotError> {
        if !self.qq.value.is_finite() || !self.pq.value.is_finite() {
            return Err(SpotError::Numerical);
        }
        // A projection perpendicular to a family of rays may pick up a
        // spurious slope spread from rotating and rounding the components.
        if self.qq.rms(flux)? <= 32.0 * f64::EPSILON * self.slope_scale {
            return Ok(None);
        }
        let gap = self.pq.stationary_gap(&self.qq)?;
        if !(rear_z_m + gap).is_finite() {
            return Err(SpotError::Numerical);
        }
        Ok((gap > min_gap).then_some(gap))
    }
}

// The discrete cumulative distribution is right-continuous. The first
// radius reaching a threshold contains every sample tied at that radius.
fn encircled_energy<E: From<SpotError>>(
    points: &mut [(f64, f64)],
    valid_flux: f64,
    mut check: impl FnMut() -> Result<(), E>,
) -> Result<(f64, f64), E> {
    // Sort bounded runs. Merge only as far as EE80. A heap entry is
    // (radius bits, slot) for the next point of a run. All distances are
    // nonnegative and finite, so the bit order is the numerical order.
    let mut heads = BinaryHeap::with_capacity(points.len().div_ceil(CHECK_INTERVAL));
    for (run, chunk) in points.chunks_mut(CHECK_INTERVAL).enumerate() {
        check()?;
        chunk.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        heads.push(Reverse((chunk[0].0.to_bits(), run * CHECK_INTERVAL)));
    }
    // Preserve exact input weights at quantile boundaries. Scale by a
    // power of two only when necessary to keep 5× the sum finite.
    let scale = if valid_flux > f64::MAX / 8.0 {
        0.125
    } else {
        1.0
    };
    // Signs of 2 × prefix − total and 5 × prefix − 4 × total. Split
    // the factor 5 into 4 + 1 to avoid rounding the product itself.
    let mut ee50 = Expansion::default();
    // Balance is exact, so summing whole runs gives the same total.
    for chunk in points.chunks(CHECK_INTERVAL) {
        check()?;
        for &(_, w) in chunk {
            ee50.add(-w * scale);
        }
    }
    let mut ee80 = ee50.times_four();
    let mut half = None;
    let mut consumed = 0_usize;
    while let Some(mut head) = heads.peek_mut() {
        if consumed.is_multiple_of(CHECK_INTERVAL) {
            check()?;
        }
        consumed += 1;
        let Reverse((_, i)) = *head;
        let (radius, w) = points[i];
        let next = i + 1;
        if next == points.len() || next.is_multiple_of(CHECK_INTERVAL) {
            PeekMut::pop(head);
        } else {
            *head = Reverse((points[next].0.to_bits(), next));
        }
        let weight = w * scale;
        if half.is_none() {
            ee50.add(2.0 * weight);
            if ee50.nonnegative() {
                half = Some(radius);
            }
        }
        ee80.add(4.0 * weight);
        ee80.add(weight);
        if ee80.nonnegative() {
            return Ok((half.ok_or(SpotError::Numerical)?, radius));
        }
    }
    Err(SpotError::Numerical.into())
}

/// Combine wavelength × pupil weights in ray order, without recentering
/// each wavelength. The ideal image vector defines the tangential axis.
/// For a zero ideal height choose +y and report no percentage distortion.
pub fn analyze(
    results: &[RayResult],
    weights: &[f64],
    rear_z_m: f64,
    gap_m: f64,
    ideal_height_m: [f64; 2],
) -> Result<Analysis, SpotError> {
    analyze_checked(results, weights, rear_z_m, gap_m, ideal_height_m, || Ok(()))
}

/// As [analyze], with cooperative cancellation before each group of at most
/// 4,096 samples in every pass, including sorting, and before publication.
/// The callback's first error discards all partial results.
pub fn analyze_checked<E: From<SpotError>>(
    results: &[RayResult],
    weights: &[f64],
    rear_z_m: f64,
    gap_m: f64,
    ideal_height_m: [f64; 2],
    check: impl FnMut() -> Result<(), E>,
) -> Result<Analysis, E> {
    Ok(analyze_with_fit_checked(results, weights, rear_z_m, gap_m, ideal_height_m, check)?.0)
}

/// As [analyze_checked], returning the coefficients for [spot::common_gap_m]
/// from the same ray pass. Combine colors before fitting each field.
pub fn analyze_with_fit_checked<E: From<SpotError>>(
    results: &[RayResult],
    weights: &[f64],
    rear_z_m: f64,
    gap_m: f64,
    ideal_height_m: [f64; 2],
    mut check: impl FnMut() -> Result<(), E>,
) -> Result<(Analysis, spot::FocusFit), E> {
    let radius = radial_distance(ideal_height_m[0], ideal_height_m[1]);
    if radius != 0.0 && !radius.is_normal() {
        return Err(SpotError::Numerical.into());
    }
    let (spot, fit) =
        spot::analyze_with_fit_checked(results, weights, rear_z_m, gap_m, &mut check)?;
    let mut report = Analysis {
        spot,
        ee50_m: None,
        ee80_m: None,
        tangential_gap_m: None,
        sagittal_gap_m: None,
        distortion_percent: None,
    };
    let Some(current) = spot.current else {
        return Ok((report, fit));
    };
    let tangential = if radius == 0.0 {
        [0.0, 1.0]
    } else {
        let axis = ideal_height_m.map(|v| v / radius);
        // Losing a component of the reference direction can hide a focus.
        for k in 0..2 {
            if ideal_height_m[k] != 0. && !axis[k].is_normal() {
                return Err(SpotError::Numerical.into());
            }
        }
        let delta = difference(current.centroid_m, ideal_height_m);
        let percent = (project(delta, axis) / radius) * 100.0;
        if !percent.is_finite() {
            return Err(SpotError::Numerical.into());
        }
        report.distortion_percent = Some(percent);
        axis
    };
    let sagittal = [tangential[1], -tangential[0]];
    let samples = results.iter().zip(weights);
    let mut max_weight = 0.0_f64;
    for (i, (r, &w)) in samples.clone().enumerate() {
        if i.is_multiple_of(CHECK_INTERVAL) {
            check()?;
        }
        if matches!(r.outcome, Outcome::Transmitted { .. }) {
            max_weight = max_weight.max(w);
        }
    }
    let mut points = Vec::with_capacity(spot.transmitted);
    let mut min_gap = 0.0_f64;
    let mut flux = Sum::default();
    let (mut mean_p, mut mean_q) = ([0.0; 2], [0.0; 2]);
    let (mut t, mut s) = (Focus::default(), Focus::default());
    for (i, (result, &weight)) in samples.enumerate() {
        if i.is_multiple_of(CHECK_INTERVAL) {
            check()?;
        }
        let Outcome::Transmitted {
            position,
            direction,
        } = result.outcome
        else {
            continue;
        };
        min_gap = min_gap.max(position[2] - rear_z_m);
        if weight == 0.0 {
            continue;
        }
        let w = weight / max_weight;
        let xy = spot::intercept(result.outcome, rear_z_m, gap_m)?.ok_or(SpotError::Numerical)?;
        let [x, y] = difference(xy, current.centroid_m);
        let distance = radial_distance(x, y);
        if !distance.is_finite() {
            return Err(SpotError::Numerical.into());
        }
        points.push((distance, weight));

        // Fit about the rear vertex, independent of the current detector.
        // Project the centered increments before forming the two products.
        let q = [direction[0] / direction[2], direction[1] / direction[2]];
        let p = std::array::from_fn(|k| q[k].mul_add(rear_z_m - position[2], position[k]));
        let (dp, dq) = (difference(p, mean_p), difference(q, mean_q));
        let (step, b) = factors(&mut flux, w);
        for (fit, axis) in [(&mut t, tangential), (&mut s, sagittal)] {
            if b != 0. {
                let slope = residual(dq, axis)?;
                let position = if slope == 0. { 0. } else { residual(dp, axis)? };
                fit.pq.add_product(b, slope, position)?;
                fit.qq.add_square(b, slope)?;
            }
            for k in 0..2 {
                fit.slope_scale = fit.slope_scale.max((q[k] * axis[k]).abs());
            }
        }
        for k in 0..2 {
            mean_p[k] = step.update(mean_p[k], p[k], dp[k]);
            mean_q[k] = step.update(mean_q[k], q[k], dq[k]);
        }
    }
    let (ee50, ee80) = encircled_energy(&mut points, spot.valid_flux, &mut check)?;
    report.ee50_m = Some(ee50);
    report.ee80_m = Some(ee80);
    report.tangential_gap_m = t.gap(flux.value, min_gap, rear_z_m)?;
    report.sagittal_gap_m = s.gap(flux.value, min_gap, rear_z_m)?;
    check()?;
    Ok((report, fit))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Failure, LAUNCH_Z, Surface, System};

    fn near(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 1e-12, "{actual} != {expected}");
    }

    fn ray(id: u64, position: [f64; 3], slope: [f64; 2]) -> RayResult {
        RayResult {
            id,
            outcome: Outcome::Transmitted {
                position,
                direction: [slope[0], slope[1], 1.0],
            },
            path: vec![],
        }
    }

    fn clipped() -> RayResult {
        RayResult {
            id: 20,
            outcome: Outcome::Failed {
                surface: 0,
                reason: Failure::Clipped,
            },
            path: vec![],
        }
    }

    #[test]
    fn interrupt_each_pass_and_retry_without_rounding_changes() {
        let mut rays = Vec::new();
        let mut weights = Vec::new();
        for i in 0..13033 {
            let x = ((37 * i % 97) as f64 - 48.) / 1024.;
            let y = ((11 * i % 67) as f64 - 33.) / 1024.;
            rays.push(if i % 11 == 0 {
                clipped()
            } else {
                ray(i, [x, y, 0.], [-2. * x, -3. * y])
            });
            weights.push((13 * i % 31) as f64 / 32.);
        }
        let run = |stop| {
            let mut polls = 0;
            analyze_checked(
                &rays,
                &weights,
                0.,
                0.25,
                [3., 4.],
                || -> Result<(), Box<dyn std::error::Error>> {
                    polls += 1;
                    if polls == stop {
                        Err(crate::Cancelled.into())
                    } else {
                        Ok(())
                    }
                },
            )
        };
        // 17 spot polls (4 passes plus handoff), 4 each for max and
        // projected fits, 3 each for run sorts, total and prefix, then handoff.
        for stop in 1..=35 {
            assert!(
                run(stop).unwrap_err().is::<crate::Cancelled>(),
                "poll {stop}"
            );
        }
        let a = run(36).unwrap();
        assert_eq!(a, analyze(&rays, &weights, 0., 0.25, [3., 4.]).unwrap());
        // Pre-I08 scalar bits on the dyadic inputs above.
        assert_eq!(
            [
                a.ee50_m,
                a.ee80_m,
                a.tangential_gap_m,
                a.sagittal_gap_m,
                a.distortion_percent
            ]
            .map(|v| v.unwrap().to_bits()),
            [
                0x3f8a26938bb15a16,
                0x3f94064cf8482cb6,
                0x3fd9029509f352ff,
                0x3fdbfe17a30290c3,
                0xc05900009bfcb738
            ]
        );
    }

    #[test]
    fn equal_radius_runs_preserve_exact_boundaries() {
        // Three runs and a short tail. Every five rays put half the
        // energy on axis and 80% inside radius 1. One ULP can move both.

        for (outer, expected) in [(2., (0., 1.)), (2.0_f64.next_up(), (1., 2.))] {
            let mut points: Vec<_> = [(0., 10.), (1., 3.), (1., 3.), (2., 2.), (2., 2.)]
                .into_iter()
                .cycle()
                .take(5 * 2501)
                .collect();
            points.last_mut().unwrap().1 = outer;
            assert_eq!(
                encircled_energy(&mut points, 50020., || Ok::<_, SpotError>(())).unwrap(),
                expected
            );
        }
    }

    #[test]
    fn polychromatic_spot_uses_one_transmitted_centroid() {
        // Two colors. Six units of flux at y=3, four at y=8, two lost.
        // Their own centroids differ from the combined centroid at y=5.
        for sign in [1.0, -1.0] {
            let rays = [
                ray(0, [-1.0, sign * 3.0, 0.0], [0.0; 2]),
                ray(1, [1.0, sign * 3.0, 0.0], [0.0; 2]),
                ray(2, [-4.0, sign * 8.0, 0.0], [0.0; 2]),
                ray(3, [4.0, sign * 8.0, 0.0], [0.0; 2]),
                clipped(),
                ray(21, [1e200, 0.0, 0.0], [0.0; 2]),
            ];
            let weights = [3.0, 3.0, 2.0, 2.0, 2.0, 0.0];
            let a = analyze(&rays, &weights, 0.0, 1.0, [0.0, sign * 4.0]).unwrap();
            near(a.spot.total_flux, 12.0);
            near(a.spot.valid_flux, 10.0);
            let spot = a.spot.current.unwrap();
            near(spot.centroid_m[0], 0.0);
            near(spot.centroid_m[1], sign * 5.0);
            near(spot.rms_radius_m, 13.0_f64.sqrt());
            near(a.ee50_m.unwrap(), 5.0_f64.sqrt());
            near(a.ee80_m.unwrap(), 5.0);
            near(a.distortion_percent.unwrap(), 25.0);
            assert_eq!((a.tangential_gap_m, a.sagittal_gap_m), (None, None));
            let b = analyze(&rays, &weights, 0.0, 1.0, [0.0, sign * 10.0]).unwrap();
            near(b.distortion_percent.unwrap(), -50.0);
        }
    }

    #[test]
    fn light_ray_affects_energy_distortion_and_both_directional_fits() {
        let t = 2f64.powi(-60);
        let rays = [ray(0, [1., 0., 0.], [0.; 2]), ray(1, [0.; 3], [0.; 2])];
        let a = analyze(&rays, &[t, 1.], 0., 1., [t, 0.]).unwrap();
        assert_eq!((a.ee50_m, a.ee80_m), (Some(t), Some(t)));
        assert_eq!(a.distortion_percent, Some(0.));

        // In each axis the stationary pair has a common slope, so the
        // unique moving ray must meet its weighted center at best focus.
        // Swapping coordinates and slopes exercises both running means.
        for (p, q, expected) in [(1., 0., t), (0., 1., 0.5)] {
            let rays = [
                ray(0, [p, -p, 0.], [q, -q]),
                ray(1, [0.; 3], [0.; 2]),
                ray(2, [q, -q, 0.], [p, -p]),
            ];
            let a = analyze(&rays, &[t, 1., 1.], 0., 1., [1., 0.]).unwrap();
            assert_eq!(a.spot.best.unwrap().gap_m, expected);
            assert_eq!(a.tangential_gap_m, Some(expected));
            assert_eq!(a.sagittal_gap_m, Some(expected));
        }
    }

    #[test]
    fn a_faint_residual_survives_opposing_bright_rays() {
        // In exact binary weights the bright pair contributes +13 and
        // -13. Normalizing by 13 before multiplying would break the tie.
        for exponent in [-26, -40, -52, -53, -60] {
            let t = 2f64.powi(exponent);
            // t/(1+t), retaining the correction when 1+t rounds to 1.
            let center = t - t * t / (1. + t);
            for scale in [2f64.powi(-1000), 1., 2f64.powi(1020)] {
                let mut rays = [1., -13., 1.].map(|x| ray(0, [x, 1.1, 0.], [0.; 2]));
                let mut weights = [13., 1., 14. * t].map(|w| scale * w);
                for _ in 0..3 {
                    let a = analyze(&rays, &weights, 0., 1., [center, 0.]).unwrap();
                    assert_eq!(a.spot.current.unwrap().centroid_m, [center, 1.1]);
                    assert_eq!(a.distortion_percent, Some(0.));
                    rays.rotate_left(1);
                    weights.rotate_left(1);
                }
            }
        }
    }

    #[test]
    fn identical_hits_keep_zero_radius_at_extreme_scales() {
        for x in [f64::MIN_POSITIVE, 1.5, f64::MAX] {
            let rays: [_; 4] = std::array::from_fn(|i| ray(i as u64, [x, 1., 0.], [0.; 2]));
            let weights = [0.83, 1.66, 0.83 * 3., 2f64.powi(-80)];
            let a = analyze(&rays, &weights, 0., 1., [0.; 2]).unwrap();
            assert_eq!(a.spot.current.unwrap().centroid_m, [x, 1.]);
            assert_eq!((a.ee50_m, a.ee80_m), (Some(0.), Some(0.)));
        }
    }

    #[test]
    fn constant_axis_stays_exact_even_with_transverse_spread() {
        // The ±1 pair cancels. A spurious one-ulp shift in the constant
        // coordinate would make EE50 nonzero despite the central majority.
        let t = 41. / 101.;
        let weights = [t, t, 3. * t, 2f64.powi(-80), 0.];
        for x in [f64::MIN_POSITIVE, -f64::MIN_POSITIVE] {
            for axis in 0..2 {
                let mut center = [0.; 2];
                center[axis] = x;
                let mut rays = [1., -1., 0., 0., 0.].map(|y| {
                    let mut p = [0.; 3];
                    p[axis] = x;
                    p[1 - axis] = y;
                    ray(0, p, [0.; 2])
                });
                rays[4] = ray(4, [1., 1., 0.], [0.; 2]);
                let a = analyze(&rays, &weights, 0., 1., [0.; 2]).unwrap();
                assert_eq!(a.spot.current.unwrap().centroid_m, center);
                assert_eq!((a.ee50_m, a.ee80_m), (Some(0.), Some(1.)));
            }
        }
    }

    #[test]
    fn independent_line_foci_in_a_rotated_field() {
        // The signed deviations along T and S are ±(2-g), ±(4-g)/2.
        // The centroid also moves, with slope 0.5 T − 0.25 S.
        let xy = |t: f64, s: f64| [0.6 * t + 0.8 * s, 0.8 * t - 0.6 * s];
        let mut rays = Vec::new();
        for t in [-1.0, 1.0] {
            for s in [-1.0, 1.0] {
                let [x, y] = xy(10.0 + 0.125 + 1.75 * t, -0.0625 + 1.875 * s);
                rays.push(ray(
                    rays.len() as u64,
                    [x, y, 3.25],
                    xy(0.5 - t, -0.25 - 0.5 * s),
                ));
            }
        }
        for gap in [1.5, 5.0, 1e9] {
            let a = analyze(&rays, &[1.0; 4], 3.0, gap, [6.0, 8.0]).unwrap();
            near(a.tangential_gap_m.unwrap(), 2.0);
            near(a.sagittal_gap_m.unwrap(), 4.0);
            near(a.spot.best.unwrap().gap_m, 2.4);
            if gap == 1.5 {
                near(a.distortion_percent.unwrap(), 7.5);
                near(a.spot.current.unwrap().rms_radius_m, 1.8125_f64.sqrt());
            }
        }
    }

    #[test]
    fn exact_thresholds_include_the_boundary_sample() {
        // 50% at the center, 30% at radius 1, 20% at radius 2.
        let rays = [0.0, 1.0, -1.0, 2.0, -2.0].map(|x| ray(0, [x, 0.0, 0.0], [0.0; 2]));
        for scale in [f64::from_bits(1), 1.0, 1e300, 2_f64.powi(1019)] {
            let weights = [10.0, 3.0, 3.0, 2.0, 2.0].map(|w| scale * w);
            let a = analyze(&rays, &weights, 0.0, 1.0, [0.0; 2]).unwrap();
            near(a.ee50_m.unwrap(), 0.0);
            near(a.ee80_m.unwrap(), 1.0);
            assert_eq!(a.distortion_percent, None);
        }
        // Decimal scaling can change the actual binary weights. Exact
        // rational addition of these f64s puts the center just below 50%.
        let weights = [10.0, 3.0, 3.0, 2.0, 2.0].map(|w| 1e-300 * w);
        let a = analyze(&rays, &weights, 0.0, 1.0, [0.0; 2]).unwrap();
        near(a.ee50_m.unwrap(), 1.0);
        // Seven is not a power of two. Rounding 1/7 and 2/7 separately
        // before checking the 80% threshold can pick the outermost ray.
        let rays = [0.0, 1.0, 1.5].map(|x| ray(0, [x, 0.0, 0.0], [0.0; 2]));
        let a = analyze(&rays, &[7.0, 1.0, 2.0], 0.0, 1.0, [0.0; 2]).unwrap();
        near(a.ee80_m.unwrap(), 0.6);

        // Equal binary weights sum to exactly 80% at sample 56. The
        // separately rounded prefix and total may suggest a shortfall.
        let mut points: Vec<_> = (1..=70).map(|i| (i as f64, 1.0 / 70.0)).collect();
        assert_eq!(
            encircled_energy(&mut points, 1.0, || Ok::<_, SpotError>(())).unwrap(),
            (35.0, 56.0)
        );
        // Conversely, one representable step greater in the outer sample
        // is enough to change the answer at an exact boundary.
        let mut points = [(1.0, 4.0), (2.0, 1.0_f64.next_up())];
        assert_eq!(
            encircled_energy(&mut points, 5.0, || Ok::<_, SpotError>(())).unwrap(),
            (1.0, 2.0)
        );
    }

    #[test]
    fn uniform_disk_encircled_energy_converges_with_sampling() {
        let plate = System::new(vec![Surface {
            vertex_z: 0.0,
            radius: None,
            semi_diameter: 0.010,
            n_after: 1.5,
        }])
        .unwrap();
        let radius = 0.005;
        let mut previous = [f64::INFINITY; 2];
        for rings in [10, 20, 40, 80, 160] {
            let disk = spot::disk(radius, LAUNCH_Z, rings, 8).unwrap();
            let rays = plate.trace(&disk.rays);
            let a = analyze(&rays, &disk.weights, 0.0, 0.01, [0.0; 2]).unwrap();
            for (i, (fraction, r)) in [(0.5_f64, a.ee50_m), (0.8, a.ee80_m)]
                .into_iter()
                .enumerate()
            {
                let r = r.unwrap();
                near(r, radius * (fraction - 0.5 / rings as f64).sqrt());
                let err = (r - radius * fraction.sqrt()).abs();
                assert!(err < 0.51 * previous[i]);
                previous[i] = err;
            }
        }
    }

    #[test]
    fn absent_flux_and_unresolvable_or_obstructed_foci() {
        let dark = analyze(&[clipped()], &[1.0], 0.0, 1.0, [0.0, 1.0]).unwrap();
        assert_eq!(dark.spot.current, None);
        assert_eq!(
            (dark.ee50_m, dark.ee80_m, dark.distortion_percent),
            (None, None, None)
        );
        assert_eq!((dark.tangential_gap_m, dark.sagittal_gap_m), (None, None));
        // Sagittal focus at 0.25 m lies behind one of the exits.
        let rays = [
            ray(0, [0.0; 3], [0.0; 2]),
            ray(1, [0.25, 0.0, 0.5], [1.0, 0.0]),
        ];
        let a = analyze(&rays, &[1.0; 2], 0.0, 1.0, [0.0; 2]).unwrap();
        assert_eq!((a.tangential_gap_m, a.sagittal_gap_m), (None, None));

        // A family confined to the sagittal direction has no T focus.
        let rays = [-0.3, 0.2, 0.7].map(|t| ray(0, [0.8 * t, -0.6 * t, 0.0], [-0.8 * t, 0.6 * t]));
        let a = analyze(&rays, &[1.0; 3], 0.0, 2.0, [3.0, 4.0]).unwrap();
        assert_eq!(a.tangential_gap_m, None);
        near(a.sagittal_gap_m.unwrap(), 1.0);
    }

    #[test]
    fn rotation_must_not_erase_a_forward_crossing() {
        let x = 2f64.powi(-1000);
        let u = 2f64.powi(-100);
        // Projected height xu rounds to zero. The crossing xu/(u+u)
        // is x/2, well inside the normal range.
        let rays = [
            ray(0, [x, 0., 0.], [-1., -u]),
            ray(1, [-x, 0., 0.], [1., u]),
        ];
        for axis in [[u, 1.], [1., -u]] {
            assert_eq!(
                analyze(&rays, &[1.; 2], 0., 1., axis),
                Err(SpotError::Numerical)
            );
        }
        // Normalizing the ideal height can already lose its x component,
        // hiding a tangential crossing at 2^500 × 2^-1100 = 2^-600.
        let p = 2f64.powi(500);
        let rays = [
            ray(0, [p, 0., 0.], [0., -1.]),
            ray(1, [-p, 0., 0.], [0., 1.]),
        ];
        assert_eq!(
            analyze(&rays, &[1.; 2], 0., 1., [x, 1. / u]),
            Err(SpotError::Numerical)
        );

        // The first sample has zero covariance weight. A parallel family
        // needs no position projection even on later samples.
        let parallel = [ray(0, [x, 0., 0.], [0.; 2]), ray(1, [x, 1., 0.], [0.; 2])];
        let a = analyze(&parallel, &[1.; 2], 0., 1., [u, 1.]).unwrap();
        assert_eq!((a.tangential_gap_m, a.sagittal_gap_m), (None, None));
    }

    #[test]
    fn directional_covariance_is_checked_after_projection() {
        let a = 2.0_f64.powi(-510);
        let d = 2.0_f64.powi(-507);
        let y = (-3. * a).next_up().next_up();
        let rays = [
            ray(0, [4. * a, y, 0.], [-d, -d / 2.]),
            ray(1, [-4. * a, -y, 0.], [d, d / 2.]),
        ];
        // Both Cartesian terms and their sum are normal. Projection
        // onto (3,4)/5 almost cancels the position difference.
        let fit = spot::analyze(&rays, &[1.; 2], 0., 1.).unwrap();
        assert!(fit.best.is_some());
        for axis in [[3., 4.], [-4., 3.]] {
            assert_eq!(
                analyze(&rays, &[1.; 2], 0., 1., axis),
                Err(SpotError::Numerical)
            );
        }
    }

    #[test]
    fn tiny_crossing_must_not_split_into_two_line_foci() {
        // Both projected radii vanish at 2^-60 m. Subnormal products
        // used to put the reported T and S gaps on opposite sides.
        let x = 2.0_f64.powi(-567);
        let d = 2.0_f64.powi(-507);
        let rays = [ray(0, [x, 0., 0.], [-d, 0.]), ray(1, [-x, 0., 0.], [d, 0.])];
        assert_eq!(
            analyze(&rays, &[1.; 2], 0., 1., [3., 4.]),
            Err(SpotError::Numerical)
        );
    }

    #[test]
    fn malformed_inputs_are_errors() {
        let rays = [ray(0, [0.0; 3], [0.0; 2])];
        assert_eq!(
            analyze(&rays, &[], 0.0, 1.0, [0.0; 2]),
            Err(SpotError::InvalidWeights)
        );
        assert_eq!(
            analyze(&rays, &[1.0], 0.0, 0.0, [0.0; 2]),
            Err(SpotError::InvalidDetector)
        );
        for invalid in [[f64::NAN, 0.0], [0.0, f64::INFINITY], [f64::MAX; 2]] {
            assert_eq!(
                analyze(&rays, &[1.0], 0.0, 1.0, invalid),
                Err(SpotError::Numerical)
            );
        }
    }
}
