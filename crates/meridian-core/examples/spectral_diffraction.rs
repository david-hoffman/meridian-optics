//! W24. Opposing image shifts can cancel contrast at a chosen frequency.
use meridian_core::diffraction::{Error, Grid, Image, Line, Sample, polychromatic};

fn disk(n: usize, k: usize, vacuum_m: f64, image_index: f64, sign: f64) -> (Grid, Vec<Sample>) {
    let grid = Grid {
        side: n,
        padded_side: 32 * k,
        pupil_pitch_m: 0.010 / n as f64,
        distance_m: 0.050,
        vacuum_m,
        image_index,
    };
    let scale = vacuum_m / image_index * grid.distance_m / 0.010;
    let coord = |i| (i as f64 + 0.5) / n as f64 - 0.5;
    let mut samples = Vec::with_capacity(n * n);
    for y in (0..n).map(coord) {
        for x in (0..n).map(coord) {
            samples.push(Sample {
                amplitude: if x * x + y * y <= 0.25 { 1. } else { 0. },
                waves: sign * (1e-6 * x - 0.5e-6 * y) / scale,
            });
        }
    }
    (grid, samples)
}

fn pair(k: usize, weights: [f64; 2]) -> Result<Image, Error> {
    let (a, blue) = disk(8 * k, k, 450e-9, 1.5, 1.);
    let (b, green) = disk(6 * k, k, 500e-9, 1.25, -1.);
    polychromatic(&[
        Line {
            grid: a,
            samples: &blue,
            weight: weights[0],
        },
        Line {
            grid: b,
            samples: &green,
            weight: weights[1],
        },
    ])
}

fn main() -> Result<(), Error> {
    // Continuous clear-disk overlaps at 250 cycles/mm. Swap them to
    // balance two OTFs whose phases differ by pi.
    let balance = [0.3910022189557708, 0.5339745413895207];
    println!(
        "k,blue_fraction,pitch_um,center_per_um2,otf_re_250_per_mm,otf_im_250_per_mm,mtf,phase_alias_risk"
    );
    for (k, weights) in [
        (1, [1., 3.]),
        (1, [13., 16.]),
        (1, balance),
        (8, balance),
        (16, balance),
        (32, balance),
    ] {
        let image = pair(k, weights)?;
        let center = (image.side / 2) * (image.side + 1);
        let lag = (250_000. / image.frequency_step_per_m).round() as usize;
        let [re, im] = image.otf[center + lag];
        println!(
            "{k},{},{},{},{re},{im},{},{}",
            weights[0] / weights.iter().sum::<f64>(),
            image.pitch_m * 1e6,
            image.psf_per_m2[center] * 1e-12,
            re.hypot(im),
            image.phase_alias_risk
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 2e-14, "{actual} vs {expected}");
    }

    #[test]
    fn tilted_disks_cancel_despite_nonzero_monochromatic_contrast() {
        // A shift by 3 cells overlaps 28/52 and 14/32 lit samples.
        // Opposing 1 µm displacements give phases -π/2 and +π/2.
        let image = pair(1, [13., 16.]).unwrap();
        let c = 16 * 33;
        near(image.pitch_m * 1e6, 0.375);
        near(image.frequency_step_per_m * 3. / 250_000., 1.);
        let [re, im] = image.otf[c + 3];
        near(re.hypot(im), 0.);

        // Direct finite phasor sums, independent of the FFT.
        let image = pair(1, [1., 3.]).unwrap();
        for (i, expected) in [
            (c, 0.08351592371969511),
            (c + 3 - 32, 0.08715556334163221),
            (c - 3 + 32, 0.16467007019566257),
        ] {
            near(image.psf_per_m2[i] * 1e-12, expected);
        }
        let [re, im] = image.otf[c + 3];
        near(re, 0.);
        near(im, (3. * 14. / 32. - 28. / 52.) / 4.);
        assert!(!image.phase_alias_risk);
    }

    #[test]
    fn physical_balance_converges_with_pupil_refinement() {
        // W06 circular overlap at 3/8 and 1/2 cutoff respectively.
        let overlap = |nu: f64| {
            let angle = 2. * nu.acos();
            (angle - angle.sin()) / std::f64::consts::PI
        };
        let weights = [overlap(0.5), overlap(0.375)];
        for (k, bound) in [(1, 0.025), (8, 0.0018), (16, 0.00043), (32, 0.000084)] {
            let image = pair(k, weights).unwrap();
            let c = (image.side / 2) * (image.side + 1);
            let [re, im] = image.otf[c + 3 * k];
            assert!(re.hypot(im) < bound, "k={k}: {re}, {im}");
            if k == 32 {
                // Midpoint counts at 256 and 192 samples across the disk.
                near(
                    im,
                    (weights[1] * 11328. / 28968. - weights[0] * 27476. / 51468.)
                        / (weights[0] + weights[1]),
                );
            }
            let total = image
                .psf_per_m2
                .chunks_exact(image.side)
                .map(|row| row.iter().sum::<f64>())
                .sum::<f64>()
                * image.pitch_m.powi(2);
            assert!((total - 1.).abs() < 1e-11);
        }
    }
}
