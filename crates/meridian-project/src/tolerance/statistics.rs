//! Deterministic draws and yield estimates. Samples are independent draws
//! under the assumed uniform fabrication model, not production measurements.
use super::{Perturbation, Plan, Reading, Sensitivity, Slope, Summary, Trial};

pub(super) struct Stream(pub u64);

impl Stream {
    // SplitMix64. One state transition per input in row order, even for
    // trials whose optics will be invalid. The high 53 bits give U in [0,1).
    pub fn draw(&mut self, p: &Perturbation) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        let bits = (z ^ (z >> 31)) >> 11;
        let u = bits as f64 / (1_u64 << 53) as f64;
        (2. * u - 1.) * p.half_width
    }
}

impl Slope {
    pub(super) fn estimate(points: &[Trial; 4], step: f64, read: fn(&Trial) -> &Reading) -> Self {
        let difference = |i: usize, h: f64| {
            let lo = read(&points[i]);
            let hi = read(&points[i + 1]);
            let slope = (hi.rms_um? - lo.rms_um?) / (2. * h);
            slope.is_finite().then_some(slope)
        };
        let coarse = difference(0, step);
        let fine = difference(2, step / 2.);
        let failure = if coarse.is_none() || fine.is_none() {
            Some(
                points
                    .iter()
                    .find_map(|t| read(t).failure.clone())
                    .unwrap_or_else(|| "unresolved central difference".into()),
            )
        } else {
            None
        };
        Self {
            coarse,
            fine,
            failure,
        }
    }
}

// The Wilson score interval keeps nonzero uncertainty at 0 and 100% yield.
fn wilson(pass: usize, total: usize) -> [f64; 2] {
    let z = 1.959963984540054;
    let n = total as f64;
    let p = pass as f64 / n;
    let a = z * z / n;
    let shift = p + a / 2.;
    let spread = (a * (p * (1. - p) + a / 4.)).sqrt();
    [
        if pass == 0 {
            0.
        } else {
            (shift - spread) / (1. + a)
        },
        if pass == total {
            1.
        } else {
            (shift + spread) / (1. + a)
        },
    ]
}

impl Summary {
    pub(super) fn measure(
        plan: &Plan,
        trials: &[Trial],
        slopes: &[Sensitivity],
        read: fn(&Trial) -> &Reading,
        derivative: fn(&Sensitivity) -> &Slope,
    ) -> Self {
        // RMS is nonnegative. Normalize deviations before accumulating to
        // avoid squaring large physical values or subtracting second moments.
        let valid = trials.iter().filter_map(|t| read(t).rms_um);
        let count = valid.clone().count();
        let passed = valid.clone().filter(|&r| r <= plan.limit_um).count();
        let mean_um = (count > 0).then(|| {
            valid
                .clone()
                .enumerate()
                .fold(0., |mean, (i, r)| mean + (r - mean) / (i + 1) as f64)
        });
        let sigma_um = mean_um.filter(|_| count > 1).map(|mean| {
            valid.fold(0_f64, |sum, r| {
                sum.hypot((r - mean) / ((count - 1) as f64).sqrt())
            })
        });
        // Independent uniform errors over [-a,a] have variance a²/3.
        // If a derivative failed there is no complete linear prediction.
        let linear_sigma_um = slopes
            .iter()
            .zip(&plan.errors)
            .try_fold(0_f64, |sum, (s, p)| {
                let slope = derivative(s);
                if slope.failure.is_some() {
                    return None;
                }
                let estimate = sum.hypot(slope.fine? * (p.half_width / 3_f64.sqrt()));
                estimate.is_finite().then_some(estimate)
            });
        Self {
            passed,
            failed: trials.len() - count,
            yield_fraction: passed as f64 / trials.len() as f64,
            wilson95: wilson(passed, trials.len()),
            mean_um,
            sigma_um,
            linear_sigma_um,
        }
    }
}

#[test]
fn score_interval_keeps_uncertainty_at_extremes() {
    let none = wilson(0, 10);
    let all = wilson(10, 10);
    assert_eq!(none[0], 0.);
    assert_eq!(all[1], 1.);
    assert!((none[1] - 0.2775327998628892).abs() < 1e-14);
    assert!((all[0] - 0.7224672001371107).abs() < 1e-14);
}
