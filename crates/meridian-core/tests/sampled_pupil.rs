//! W23. Compare every bin to a small nonperiodic pupil calculation.
use meridian_core::diffraction::{Error, Grid, Sample, monochromatic};
use std::f64::consts::TAU;

fn grid() -> Grid {
    Grid {
        side: 3,
        padded_side: 8,
        pupil_pitch_m: 0.001,
        distance_m: 0.050,
        vacuum_m: 500e-9,
        image_index: 1.25,
    }
}

#[test]
fn compare_asymmetric_pupil_to_direct_sums() {
    let g = grid();
    let input: Vec<_> = (0_i32..9)
        .map(|i| Sample {
            amplitude: f64::from((i * 7) % 11) / 7.,
            waves: f64::from(i * i) / 40.,
        })
        .collect();
    let energy: f64 = input.iter().map(|s| s.amplitude * s.amplitude).sum();
    let image = monochromatic(g, &input).unwrap();
    assert_eq!(image.side, 8);
    assert!((image.pitch_m - 2.5e-6).abs() < 1e-20);
    assert!((image.frequency_step_per_m - 50_000.).abs() < 1e-10);
    for y in -4_i32..4 {
        for x in -4_i32..4 {
            let (mut re, mut im, mut a, mut b) = (0., 0., 0., 0.);
            for row in 0..3 {
                for col in 0..3 {
                    let p = input[(row * 3 + col) as usize];
                    let arg = TAU * (p.waves - f64::from((col - 1) * x + (row - 1) * y) / 8.);
                    re += p.amplitude * arg.cos();
                    im += p.amplitude * arg.sin();
                    if (0..3).contains(&(row + y)) && (0..3).contains(&(col + x)) {
                        let q = input[((row + y) * 3 + col + x) as usize];
                        let phase = TAU * (p.waves - q.waves);
                        a += p.amplitude * q.amplitude * phase.cos();
                        b += p.amplitude * q.amplitude * phase.sin();
                    }
                }
            }
            let index = ((y + 4) * 8 + x + 4) as usize;
            let mass = image.psf_per_m2[index] * image.pitch_m.powi(2);
            assert!((mass - (re * re + im * im) / (64. * energy)).abs() < 2e-14);
            let [real, imaginary] = image.otf[index];
            assert!((real - a / energy).abs() < 2e-14);
            assert!((imaginary - b / energy).abs() < 2e-14);
        }
    }
}

#[test]
fn reject_invalid_grids_and_distinguish_phase_aliasing() {
    let g = grid();
    let mut samples = [Sample {
        amplitude: 1.,
        waves: 0.,
    }; 9];
    let run = |g| monochromatic(g, &samples);
    for invalid in [
        Grid {
            side: usize::MAX,
            ..g
        },
        Grid {
            padded_side: 12,
            ..g
        },
        Grid {
            padded_side: 4096,
            ..g
        },
        Grid { side: 0, ..g },
    ] {
        assert!(matches!(run(invalid), Err(Error::InvalidGrid)));
    }
    assert!(matches!(
        run(Grid {
            padded_side: 4,
            ..g
        }),
        Err(Error::InsufficientPadding)
    ));
    assert!(matches!(
        monochromatic(g, &samples[..8]),
        Err(Error::InvalidGrid)
    ));
    for invalid in [
        Grid { vacuum_m: 0., ..g },
        Grid {
            image_index: f64::NAN,
            ..g
        },
        Grid {
            distance_m: -1.,
            ..g
        },
        Grid {
            pupil_pitch_m: f64::INFINITY,
            ..g
        },
        Grid {
            distance_m: 1e300,
            ..g
        },
        Grid {
            distance_m: 1e-300,
            ..g
        },
    ] {
        assert!(run(invalid).is_err());
    }
    assert!(!run(g).unwrap().phase_alias_risk);
    samples[4].waves = 0.5;
    assert!(monochromatic(g, &samples).unwrap().phase_alias_risk);
    samples[4].amplitude = 0.;
    assert!(!monochromatic(g, &samples).unwrap().phase_alias_risk);
    samples[4].amplitude = -1.;
    assert!(matches!(
        monochromatic(g, &samples),
        Err(Error::InvalidSample(4))
    ));
    samples[4].amplitude = 1.;
    samples[4].waves = f64::INFINITY;
    assert!(matches!(
        monochromatic(g, &samples),
        Err(Error::InvalidSample(4))
    ));
    samples[4].waves = 1e20;
    assert!(monochromatic(g, &samples).is_err());
    samples.fill(Sample {
        amplitude: 0.,
        waves: 0.,
    });
    assert!(matches!(monochromatic(g, &samples), Err(Error::DarkPupil)));
}

#[test]
fn reject_a_subnormal_angular_step_even_if_distance_masks_it() {
    let g = Grid {
        vacuum_m: 1e-300,
        image_index: 1.,
        pupil_pitch_m: 1.25e21,
        distance_m: 1e300,
        ..grid()
    };
    // λ / padded width = 1e-322. Multiplying this rounded value by
    // the propagation distance would return a plausible but wrong pitch.
    let samples = [Sample {
        amplitude: 1.,
        waves: 0.,
    }; 9];
    assert!(matches!(monochromatic(g, &samples), Err(Error::Numerical)));
}

#[test]
fn piston_and_overall_amplitude_do_not_change_the_normalized_image() {
    let mut samples = [Sample {
        amplitude: 1.,
        waves: 0.,
    }; 9];
    samples[0].amplitude = 0.;
    samples[4].waves = 0.25;
    let reference = monochromatic(grid(), &samples).unwrap();
    for s in &mut samples {
        s.amplitude *= 1e300;
        s.waves -= 100.375;
    }
    let changed = monochromatic(grid(), &samples).unwrap();
    for (x, y) in reference.psf_per_m2.iter().zip(&changed.psf_per_m2) {
        assert!(((x - y) * reference.pitch_m.powi(2)).abs() < 2e-14);
    }
    for (x, y) in reference
        .otf
        .iter()
        .flatten()
        .zip(changed.otf.iter().flatten())
    {
        assert!((x - y).abs() < 2e-14);
    }
    samples[0].amplitude = 1e-300;
    assert!(matches!(
        monochromatic(grid(), &samples),
        Err(Error::Numerical)
    ));
}
