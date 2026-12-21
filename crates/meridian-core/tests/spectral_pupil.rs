//! W24. Independent direct sums for incoherent sampled spectral lines.
use meridian_core::diffraction::{Grid, Line, Sample, polychromatic};
use std::f64::consts::TAU;

const M: usize = 8;

fn grid(side: usize, wavelength: f64) -> Grid {
    Grid {
        side,
        padded_side: M,
        pupil_pitch_m: 0.001 * (wavelength / 500e-9),
        distance_m: 0.05,
        vacuum_m: wavelength,
        image_index: 1.0,
    }
}

fn pupil(side: usize, salt: usize) -> Vec<Sample> {
    (0..side * side)
        .map(|i| Sample {
            amplitude: ((i * 7 + salt * 3) % 11 + 1) as f64 / 9.0,
            waves: ((i * i + 3 * i + salt) % 13) as f64 / 37.0,
        })
        .collect()
}

fn verify_direct(lines: &[Line<'_>], image: &meridian_core::diffraction::Image) {
    let m = image.side as i32;
    let mut total = 0.0;
    let mut line_data = Vec::new();
    for line in lines {
        let power: f64 = line.samples.iter().map(|s| s.amplitude.powi(2)).sum();
        total += line.weight;
        line_data.push((line, power));
    }
    for y in -(m / 2)..(m / 2) {
        for x in -(m / 2)..(m / 2) {
            let mut psf_mass = 0.0;
            let (mut otf_re, mut otf_im) = (0.0, 0.0);
            for (line, power) in &line_data {
                let n = line.grid.side as i32;
                let (mut re, mut im) = (0.0, 0.0);
                for row in 0..n {
                    for col in 0..n {
                        let s = line.samples[(row * n + col) as usize];
                        let angle = TAU * (s.waves - (col * x + row * y) as f64 / m as f64);
                        re += s.amplitude * angle.cos();
                        im += s.amplitude * angle.sin();
                    }
                }
                psf_mass += line.weight * (re * re + im * im) / ((m as f64).powi(2) * power);
                for row in 0..n {
                    for col in 0..n {
                        let s = line.samples[(row * n + col) as usize];
                        let rr = row + y;
                        let cc = col + x;
                        if rr >= 0 && rr < n && cc >= 0 && cc < n {
                            let t = line.samples[(rr * n + cc) as usize];
                            let angle = TAU * (s.waves - t.waves);
                            otf_re += line.weight * s.amplitude * t.amplitude * angle.cos() / power;
                            otf_im += line.weight * s.amplitude * t.amplitude * angle.sin() / power;
                        }
                    }
                }
            }
            let i = ((y + m / 2) * m + x + m / 2) as usize;
            let mass = image.psf_per_m2[i] * image.pitch_m.powi(2);
            assert!((mass - psf_mass / total).abs() < 3e-14, "PSF bin ({x},{y})");
            assert!(
                (image.otf[i][0] - otf_re / total).abs() < 3e-14,
                "OTF real ({x},{y})"
            );
            assert!(
                (image.otf[i][1] - otf_im / total).abs() < 3e-14,
                "OTF imag ({x},{y})"
            );
        }
    }
}

#[test]
fn different_spectral_lines_match_direct_nonperiodic_sums() {
    let a = pupil(2, 1);
    let b = pupil(3, 4);
    let lines = [
        Line {
            grid: grid(2, 500e-9),
            samples: &a,
            weight: 0.7,
        },
        Line {
            grid: grid(3, 625e-9),
            samples: &b,
            weight: 1.3,
        },
    ];
    let image = polychromatic(&lines).unwrap();
    assert_eq!(image.side, M);
    assert!((image.pitch_m - 3.125e-6).abs() < 1e-20);
    verify_direct(&lines, &image);
}

#[test]
fn common_weight_scale_and_opposed_tilts() {
    let base = pupil(3, 2);
    let positive: Vec<_> = base
        .iter()
        .enumerate()
        .map(|(i, s)| Sample {
            waves: s.waves + (i % 3) as f64 / 12.0,
            ..*s
        })
        .collect();
    let negative: Vec<_> = base
        .iter()
        .enumerate()
        .map(|(i, s)| Sample {
            waves: s.waves - (i % 3) as f64 / 12.0,
            ..*s
        })
        .collect();
    let lines = [
        Line {
            grid: grid(3, 500e-9),
            samples: &positive,
            weight: 2.0,
        },
        Line {
            grid: grid(3, 500e-9),
            samples: &negative,
            weight: 2.0,
        },
    ];
    let first = polychromatic(&lines).unwrap();
    let scaled = [
        Line {
            weight: 14.0,
            ..lines[0]
        },
        Line {
            weight: 14.0,
            ..lines[1]
        },
    ];
    let second = polychromatic(&scaled).unwrap();
    for (a, b) in first.psf_per_m2.iter().zip(&second.psf_per_m2) {
        assert!(((a - b) * first.pitch_m.powi(2)).abs() < 3e-14);
    }
    for (a, b) in first.otf.iter().flatten().zip(second.otf.iter().flatten()) {
        assert!((a - b).abs() < 3e-14);
    }
    verify_direct(&lines, &first);
}

#[test]
fn incompatible_or_unresolved_spectra_do_not_return_partial_images() {
    use meridian_core::diffraction::Error;

    let samples = pupil(2, 1);
    let a = Line {
        grid: grid(2, 500e-9),
        samples: &samples,
        weight: 1.,
    };
    assert_eq!(polychromatic(&[]).unwrap_err(), Error::EmptySpectrum);
    for weight in [0., -1., f64::NAN, f64::INFINITY] {
        assert_eq!(
            polychromatic(&[a, Line { weight, ..a }]).unwrap_err(),
            Error::InvalidWeight(1)
        );
    }
    let bright = Line {
        weight: f64::MAX,
        ..a
    };
    let faint = Line {
        weight: f64::MIN_POSITIVE,
        ..a
    };
    assert_eq!(
        polychromatic(&[bright, faint]).unwrap_err(),
        Error::Numerical
    );
    // A representable energy fraction can still lose a pixel contribution.
    assert_eq!(polychromatic(&[a, faint]).unwrap_err(), Error::Numerical);
    // A change of wavelength alone moves the axes. Doubling M and
    // halving d restores the pitch, but changes the field width.
    for grid in [
        Grid {
            vacuum_m: 501e-9,
            ..a.grid
        },
        Grid {
            padded_side: M * 2,
            pupil_pitch_m: a.grid.pupil_pitch_m / 2.,
            ..a.grid
        },
    ] {
        assert_eq!(
            polychromatic(&[a, Line { grid, ..a }]).unwrap_err(),
            Error::IncompatibleAxes(1)
        );
    }
    let dark = [Sample {
        amplitude: 0.,
        waves: 0.,
    }; 4];
    assert_eq!(
        polychromatic(&[
            a,
            Line {
                samples: &dark,
                ..a
            }
        ])
        .unwrap_err(),
        Error::DarkPupil
    );
    let mut jump = samples.clone();
    jump[1].waves = 0.125;
    jump[0].waves = 0.625;
    let b = Line {
        samples: &jump,
        ..bright
    };
    for lines in [[bright, b], [b, bright]] {
        let image = polychromatic(&lines).unwrap();
        assert!(image.phase_alias_risk);
        assert!((image.otf[(M / 2) * (M + 1)][0] - 1.).abs() < 1e-14);
    }
    assert!(!polychromatic(&[a]).unwrap().phase_alias_risk);
}
