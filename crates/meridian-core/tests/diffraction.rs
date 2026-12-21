//! W23. Midpoint samples of the W06 clear disk and W07 tilted disk.
use meridian_core::diffraction::{Grid, Image, Sample, monochromatic};
use std::f64::consts::{PI, TAU};

const EPS: f64 = 1e-11;
const FIRST_DARK_UM: f64 = 2.43933978253301;
const FIRST_ENERGY: f64 = 0.837784869173314;

fn near(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} vs {expected}, tolerance {tolerance}"
    );
}

fn at(image: &Image, x: isize, y: isize) -> usize {
    let c = (image.side / 2) as isize;
    (c + y) as usize * image.side + (c + x) as usize
}

fn disk(n: usize, k: usize, tilt: f64) -> Image {
    let grid = Grid {
        side: n,
        padded_side: k * n,
        pupil_pitch_m: 0.010 / n as f64,
        distance_m: 0.050,
        vacuum_m: 500e-9,
        image_index: 1.25,
    };
    // Coordinates in diameters. The W07 phase ramp translates the image
    // by (1, -0.5) µm, or (1/2, -1/4) in units of λF/D = 2 µm.
    let coord = |i| (i as f64 + 0.5) / n as f64 - 0.5;
    let mut samples = Vec::with_capacity(n * n);
    for y in (0..n).map(coord) {
        for x in (0..n).map(coord) {
            samples.push(Sample {
                amplitude: if x * x + y * y <= 0.25 { 1. } else { 0. },
                waves: tilt * (0.5 * x - 0.25 * y),
            });
        }
    }
    let image = monochromatic(grid, &samples).unwrap();
    assert_eq!(image.side, k * n);
    assert_eq!(image.psf_per_m2.len(), image.side.pow(2));
    assert_eq!(image.otf.len(), image.side.pow(2));
    near(image.pitch_m * 1e6, 2. / k as f64, EPS);
    near(image.frequency_step_per_m * n as f64 / 500_000., 1., EPS);
    assert!(image.psf_per_m2.iter().all(|&v| v >= 0.));
    let total: f64 = image
        .psf_per_m2
        .chunks_exact(image.side)
        .map(|row| row.iter().sum::<f64>())
        .sum();
    near(total * image.pitch_m.powi(2), 1., EPS);
    let [re, im] = image.otf[at(&image, 0, 0)];
    near(re, 1., EPS);
    near(im, 0., EPS);
    image
}

#[test]
fn refining_the_disk_at_nyquist_approaches_the_airy_peak_and_half_cutoff() {
    // Independent integer counts of lit cells and overlap with a disk
    // shifted by half its diameter. The continuum limits are W06.
    for (n, lit, overlap, tolerance) in [
        (32, 812., 320., 4e-3),
        (64, 3228., 1264., 1e-3),
        (128, 12892., 5048., 1e-3),
        (256, 51468., 20120., 1e-4),
    ] {
        let image = disk(n, 2, 0.);
        let peak = image.psf_per_m2[at(&image, 0, 0)] * 1e-12;
        let [re, im] = image.otf[at(&image, (n / 2) as isize, 0)];
        near(peak, lit / (4 * n * n) as f64, EPS);
        near(re, overlap / lit, EPS);
        near(im, 0., EPS);
        near(peak, PI / 16., tolerance);
        near(re, 0.391002218955771, tolerance);
    }
}

#[test]
fn reversing_tilt_moves_the_peak_and_conjugates_the_transfer() {
    for sign in [-1_isize, 1] {
        let image = disk(128, 4, sign as f64);
        let psf = &image.psf_per_m2;
        let (peak, &maximum) = psf
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.total_cmp(b))
            .unwrap();
        assert_eq!(peak, at(&image, 2 * sign, -sign));
        near(maximum * 1e-12, 0.19671630859375, EPS);
        near(psf[at(&image, 2 * sign, 0)] * 1e-12, 0.168211462581671, EPS);
        near(psf[at(&image, 0, sign)] * 1e-12, 0.04858573810424073, EPS);
        // For lag (a,b), each common disk cell contributes the same
        // phase -2π(a/2-b/4)/128. Check both signs, including the last
        // nonzero axial bin, cutoff, and a diagonal beyond cutoff.
        for (a, b, count) in [
            (64, 0, 5048.),
            (0, 64, 5048.),
            (32, 32, 7218.),
            (127, 0, 16.),
            (128, 0, 0.),
            (129, 0, 0.),
            (96, 96, 0.),
        ] {
            let phase = -TAU * (sign * (2 * a - b)) as f64 / 512.;
            for direction in [-1, 1] {
                let [re, im] = image.otf[at(&image, direction * a, direction * b)];
                near(re, count / 12892. * phase.cos(), EPS);
                near(im, direction as f64 * count / 12892. * phase.sin(), EPS);
            }
        }
    }
}

fn energy(image: &Image, radius_pixels: f64) -> f64 {
    let limit = radius_pixels.floor() as isize;
    let mut total = 0.;
    for y in -limit..=limit {
        for x in -limit..=limit {
            if (x * x + y * y) as f64 <= radius_pixels.powi(2) {
                total += image.psf_per_m2[at(image, x, y)];
            }
        }
    }
    total * image.pitch_m.powi(2)
}

#[test]
fn padding_refines_encircled_energy_at_constant_field_width() {
    // Independent row sums. A row of L centered pixels contributes
    // sin(π L q_x/N)/sin(π q_x/N) times its vertical phasor, with
    // limit L at zero. Sum squared fields over pixel centers in the disk.
    for (k, ring, crop) in [
        (2, 0.8346700532329513, 0.9048636945055095),
        (4, 0.8380679622838828, 0.9053863065724869),
        (8, 0.837808238160347, 0.9061414383394246),
    ] {
        let image = disk(64, k, 0.);
        let encircled = energy(&image, FIRST_DARK_UM * k as f64 / 2.);
        near(encircled, ring, EPS);
        near(energy(&image, 2. * k as f64), crop, EPS);
        if k == 8 {
            near(encircled, FIRST_ENERGY, 3e-5);
            // The first dark radius lies between pixels 9 and 10.
            // The nearest sampled minimum has small positive intensity.
            let row = &image.psf_per_m2[at(&image, 0, 0)..];
            assert!(row[..=10].windows(2).all(|pair| pair[0] > pair[1]));
            assert!(row[10] < row[11]);
            near(row[10] * 1e-12, 7.940592205002568e-5, EPS);
        }
    }
}

#[cfg(not(debug_assertions))]
#[test]
fn refined_disk_retains_the_four_micron_crop_loss() {
    let image = disk(256, 8, 0.);
    near(energy(&image, 4. * FIRST_DARK_UM), FIRST_ENERGY, 3e-5);
    near(energy(&image, 16.), 0.905953063137447, EPS);
}
