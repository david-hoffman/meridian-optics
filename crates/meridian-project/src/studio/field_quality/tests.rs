use super::*;
use crate::studio::Row;
use std::f64::consts::{PI, TAU};

const LAMBDA: f64 = 587.5618e-6;
const F: f64 = 100.;
const R: f64 = 5.;
static RUN: AtomicBool = AtomicBool::new(false);

fn mirror() -> Lens {
    Lens {
        fields: vec![[0., 1.], [2., 1.]],
        rows: vec![Row {
            radius: -2. * F,
            gap: F,
            semi: R + 1.,
            mirror: true,
            conic: -1.,
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn mtf(image: &Image, stride: usize, lag: usize) -> f64 {
    let m = image.side;
    let [x, y] = image.otf[(m / 2) * (m + 1) + stride * lag];
    x.hypot(y)
}

fn close(a: f64, b: f64, tolerance: f64) {
    assert!(
        (a - b).abs() < tolerance,
        "{a} differs from {b} by more than {tolerance}"
    );
}

#[test]
fn perfect_paraboloid_gives_circular_aperture_transfer() {
    let n = 128;
    let r = calculate(&mirror(), 0, 0, false, n, &RUN).unwrap();
    let im = &r.image;
    let cutoff = 2. * R / (LAMBDA * F * (1. + (R / (2. * F)).powi(2)));
    close(n as f64 * im.frequency_step_per_m * 1e-3, cutoff, 1e-9);
    assert!(!im.phase_alias_risk);
    close(r.rms_waves, 0., 1e-9);
    close(r.pv_waves, 0., 1e-9);
    close(r.strehl, 1., 1e-11);
    close(r.transmission, 1., 1e-12);
    close(
        im.psf_per_m2.iter().sum::<f64>() * im.pitch_m.powi(2),
        1.,
        1e-12,
    );
    for k in [0, n / 8, n / 4, n / 2, 3 * n / 4, n] {
        let v = k as f64 / n as f64;
        let analytic = 2. / PI * (v.acos() - v * (1. - v * v).sqrt());
        for s in [1, im.side] {
            eprintln!("overlap {v}: {} vs {analytic}", mtf(im, s, k));
            close(mtf(im, s, k), analytic, 0.003);
        }
    }
}

// Separate closed-form path for a paraboloid z=−(x²+y²)/(4F). Solve the
// incident line by the quadratic formula. The reflected direction follows
// from the gradient. Detector y is reversed after one reflection.
fn reflected(x: f64, y: f64) -> ([f64; 2], f64) {
    let (sin, cos) = 2_f64.to_radians().sin_cos();
    let t = sin / cos;
    let r2 = x * x + y * y;
    let b = 4. * F + 2. * y * t;
    let z = -2. * r2 / (b + (b * b - 4. * t * t * r2).sqrt());
    let h = y + t * z;
    let u = x / (2. * F);
    let v = h / (2. * F);
    let k = 2. * (cos + sin * v) / (1. + u * u + v * v);
    let back = -z / (cos - k);
    let a = x - k * u * back;
    let b = F * t - (h + (sin - k * v) * back);
    let range = (a * a + b * b + F * F).sqrt();
    let opd = h * sin + z * cos + back + range - F / cos;
    ([a / range / LAMBDA, b / range / LAMBDA], opd / LAMBDA)
}

// Invert the angular map by fixed-point iteration. Use a centered numerical
// determinant rather than triangles or interpolation for the flux factor.
fn inverse(qx: f64, qy: f64) -> (f64, f64) {
    let mut x = 0.;
    let mut y = 0.;
    for _ in 0..7 {
        let ([a, b], _) = reflected(x, y);
        x += F * LAMBDA * (qx - a);
        y -= F * LAMBDA * (qy - b);
    }
    if x * x + y * y > R * R {
        return (0., 0.);
    }
    let ([a, b], w) = reflected(x, y);
    close(a, qx, 1e-8);
    close(b, qy, 1e-8);
    let d = 1e-4;
    let dx = |i| (reflected(x + d, y).0[i] - reflected(x - d, y).0[i]) / (2. * d);
    let dy = |i| (reflected(x, y + d).0[i] - reflected(x, y - d).0[i]) / (2. * d);
    ((dx(0) * dy(1) - dx(1) * dy(0)).abs().sqrt().recip(), w)
}

#[test]
fn oblique_wavefront_direct_phasors_and_sheared_pupil_correlation() {
    let lens = mirror();
    let train = Train::new(&lens, LAMBDA * 1e6).unwrap();
    let chief = chief(&train, 2.).unwrap();
    for [x, y] in [[-1., 2.], [4., -3.], [0., -4.], [0., 5.]] {
        let ray = train.trace(2., [x / R, y / R]).unwrap();
        let a = node(&ray, F, chief.xy, LAMBDA * 1e6, chief.opl).unwrap();
        let (q, w) = reflected(x, y);
        close(a.waves, w, 5e-9);
        close(a.q[0], q[0], 1e-9);
        close(a.q[1], q[1], 1e-9);
    }
    let n = 128;
    let r = calculate(&lens, 1, 0, false, n, &RUN).unwrap();
    let im = &r.image;
    assert!(!im.phase_alias_risk);
    let dq = im.frequency_step_per_m * 1e-3 / 2.;
    let side = 2 * n + 4;
    let q = |i: usize| (i as f64 - (side / 2) as f64) * dq;
    let carrier = 2_f64.to_radians().sin() / LAMBDA;
    let pupil: Vec<_> = (0..side * side)
        .map(|i| inverse(q(i % side), q(i / side) + carrier))
        .collect();
    let amp: f64 = pupil.iter().map(|(a, _)| a).sum();
    let energy: f64 = pupil.iter().map(|(a, _)| a * a).sum();
    let mean: f64 = pupil.iter().map(|(a, w)| a * a * w).sum::<f64>() / energy;
    let rms = (pupil
        .iter()
        .map(|(a, w)| (a * (w - mean)).powi(2))
        .sum::<f64>()
        / energy)
        .sqrt();
    eprintln!("rms {:.7} vs {rms:.7}", r.rms_waves);
    close(r.rms_waves, rms, 0.002);
    let peak = im.psf_per_m2.iter().copied().fold(0_f64, f64::max);
    for (x, y) in [(0, 0), (4, 0), (0, 4), (0, -4), (8, 3)] {
        let (mut re, mut imag) = (0., 0.);
        for (i, &(a, w)) in pupil.iter().enumerate() {
            let phase = w - (x as f64 * q(i % side) + y as f64 * q(i / side)) * im.pitch_m * 1e3;
            re += a * (TAU * phase).cos();
            imag += a * (TAU * phase).sin();
        }
        let origin = (im.side / 2) * (im.side + 1);
        let k = origin.checked_add_signed(y * im.side as isize + x).unwrap();
        let value = im.psf_per_m2[k] / peak * r.strehl;
        let independent = (re * re + imag * imag) / (amp * amp);
        eprintln!("psf {x} {y} {value:.8} vs {independent:.8}");
        close(value, independent, 0.004);
    }
    for lag in [n / 8, n / 4, n / 2] {
        for (dx, dy, s) in [(2 * lag, 0, 1), (0, 2 * lag, im.side)] {
            let (mut re, mut imag) = (0., 0.);
            for j in 0..side - dy {
                for i in 0..side - dx {
                    let (a, u) = pupil[j * side + i];
                    let (b, v) = pupil[(j + dy) * side + i + dx];
                    re += a * b * (TAU * (u - v)).cos();
                    imag += a * b * (TAU * (u - v)).sin();
                }
            }
            let independent = re.hypot(imag) / energy;
            eprintln!("MTF {lag} {s} {:.8} vs {independent:.8}", mtf(im, s, lag));
            close(mtf(im, s, lag), independent, 0.004);
        }
    }
}

// Integrate complex OTF from the PSF on an absolute detector axis,
// irrespective of the wavelength chosen to anchor the image.
fn detector_y(image: &Image, origin: f64, frequency: f64) -> [f64; 2] {
    let mut out = [0.; 2];
    for (j, row) in image.psf_per_m2.chunks_exact(image.side).enumerate() {
        let y = origin + (j as f64 - (image.side / 2) as f64) * image.pitch_m * 1e3;
        let (sin, cos) = (-TAU * frequency * y).sin_cos();
        let mass = row.iter().sum::<f64>() * image.pitch_m.powi(2);
        out[0] += mass * cos;
        out[1] += mass * sin;
    }
    out
}

#[test]
fn triplet_preserves_lateral_color_and_offsets_when_combining_lines() {
    let lens = Lens::triplet();
    let n = 64;
    let first = calculate(&lens, 2, 0, true, n, &RUN).unwrap();
    let last = calculate(&lens, 2, 2, true, n, &RUN).unwrap();
    let red = calculate(&lens, 2, 2, false, n, &RUN).unwrap();
    close(
        (last.reference_mm[1] - first.reference_mm[1]) * 1000.,
        1.639_559,
        1e-6,
    );
    assert_eq!(last.wavefront, red.wavefront);
    assert_eq!(last.rms_waves, red.rms_waves);
    let frequency = first.image.frequency_step_per_m * 1e-3 * 4.;
    for r in [&first, &last, &red] {
        let im = &r.image;
        assert!(!im.phase_alias_risk);
        close(r.transmission, 1., 1e-9);
        let m = im.side;
        let o = (m / 2) * (m + 1);
        let otf = detector_y(im, 0., im.frequency_step_per_m * 1e-3 * 4.);
        for (a, b) in otf.into_iter().zip(im.otf[o + 4 * m]) {
            close(a, b, 2e-12);
        }
        eprintln!(
            "color ref {:?} sr {:.7} rms {:.7} pitch {:.8} detector {:?}",
            r.reference_mm,
            r.strehl,
            r.rms_waves,
            im.pitch_m * 1e6,
            detector_y(im, r.reference_mm[1], frequency)
        );
    }
    let absolute = |r: &Report| detector_y(&r.image, r.reference_mm[1], frequency);
    for (a, b) in absolute(&first).into_iter().zip(absolute(&last)) {
        close(a, b, 0.002);
    }
    assert!((red.strehl - last.strehl).abs() > 0.03);
}

#[test]
fn clipping_undersampling_and_invalid_requests_are_distinct() {
    let mut lens = mirror();
    lens.rows[0].semi = R / 2.;
    let clipped = calculate(&lens, 0, 0, false, 64, &RUN).unwrap();
    assert!(!clipped.image.phase_alias_risk);
    close(clipped.transmission, 0.25, 0.02);
    assert!(
        calculate(&lens, 0, 0, false, 64, &AtomicBool::new(true))
            .unwrap_err()
            .contains("cancelled")
    );
    assert!(calculate(&lens, 2, 0, false, 64, &RUN).is_err());
    assert!(calculate(&lens, 0, 1, false, 64, &RUN).is_err());
    assert!(calculate(&lens, 0, 0, false, 127, &RUN).is_err());
    lens.rows[0].shift[0] = R;
    assert!(
        calculate(&lens, 0, 0, false, 32, &RUN)
            .unwrap_err()
            .contains("chief ray")
    );
    let far = calculate(&Lens::default(), 0, 0, false, 32, &RUN).unwrap();
    assert!(far.image.phase_alias_risk);
}

#[test]
fn an_empty_plane_near_focus_cannot_improve_the_image() {
    let mut lens = Lens::triplet();
    let compare = |l: &Lens| calculate(l, 0, 1, false, 64, &RUN).unwrap();
    let before = compare(&lens);
    lens.rows.last_mut().unwrap().gap = 78.;
    lens.rows.push(Row {
        gap: 1.,
        semi: 20.,
        ..Default::default()
    });
    let after = compare(&lens);
    assert!(!before.outside_near_focus && !after.outside_near_focus);
    close(before.image.pitch_m, after.image.pitch_m, 1e-15);
    close(before.rms_waves, after.rms_waves, 1e-9);
    close(before.strehl, after.strehl, 1e-9);
    // An actual window interface near the caustic cannot be skipped.
    lens.rows.last_mut().unwrap().material = "N-BK7".into();
    assert!(compare(&lens).outside_near_focus);
}
