//! W02–03. Reproduce the W30–33 continuous controls with the public product path.
use meridian_project::{
    Design,
    quality::{Error, compute},
};
use std::sync::atomic::AtomicBool;

const CROWN: &str = include_str!("../../../examples/crown.json");
const ACHROMAT: &str = include_str!("../../../examples/achromat.json");

#[test]
fn dispersive_designs_converge_to_continuous_transfer() {
    // Independent Decimal ray traces and overlap integrals in
    // docs/dispersive-pupil.md. Hard-edge sampling need not be monotonic.
    for (source, rim_nm, center_um2, signed_100, signed_187) in [
        (CROWN, -1234.010118, 0.01011087, 0.126268, -0.000524470),
        (ACHROMAT, 48.766508, 0.02396253, 0.302439, 0.007973860),
    ] {
        let design = Design::load(source, 7).unwrap();
        for (lag, power, psf, otf) in [(32, 0.006, 0.00018, 0.004), (64, 0.0018, 0.000035, 0.002)] {
            let q = compute(&design, lag, &AtomicBool::new(false)).unwrap();
            assert_eq!(q.revision, 7);
            assert_eq!(q.gap_m, design.gap_m());
            assert_eq!((q.side, q.padded_side), (4 * lag, 8 * lag));
            assert!((q.pitch_m * 1e6 - 1.25).abs() < 1e-14);
            assert!((q.frequency_step_per_m * lag as f64 - 100_000.).abs() < 1e-9);
            let blue = &q.lines[0];
            let rim = blue.waves.last().unwrap();
            assert_eq!(rim[0], 1.);
            assert!((rim[1] * blue.wavelength_m * 1e9 - rim_nm).abs() < 1e-6);
            for profile in q.lines.iter().map(|w| &w.profile).chain([&q.weighted]) {
                assert!((profile.power_ratio - 1.).abs() < power);
                assert!((profile.energy - 1.).abs() < 2e-12);
                assert!(profile.otf.iter().all(|z| z[1].abs() < 2e-12));
                assert!((profile.mtf[0] - 1.).abs() < 2e-12);
                assert!(profile.mtf[17 * lag / 8] < 2e-12);
                assert!(!profile.phase_alias_risk);
            }
            let mix = &q.weighted;
            assert!((mix.psf_per_m2[0] * 1e-12 - center_um2).abs() < psf);
            assert!((mix.otf[lag][0] - signed_100).abs() < otf);
            let bin = 15 * lag / 8;
            assert!((mix.otf[bin][0] - signed_187).abs() < otf);
            assert!((mix.otf[bin][0] - 0.25 * blue.profile.otf[bin][0]).abs() < 2e-12);
            assert_eq!(mix.mtf[bin], mix.otf[bin][0].hypot(mix.otf[bin][1]));
        }
    }
}

#[test]
fn cancelled_invalid_and_clipped_pupils_never_return_a_partial_profile() {
    let design = Design::load(CROWN, 1).unwrap();
    assert_eq!(
        compute(&design, 32, &AtomicBool::new(true)).unwrap_err(),
        Error::Cancelled
    );
    let run = |d: &Design, lag| compute(d, lag, &AtomicBool::new(false));
    assert!(run(&design, usize::MAX).is_err());
    let mut p = design.prescription().clone();
    p.surfaces[1].semi_diameter = 4.;
    let clipped = Design::compile(p, 2).unwrap();
    assert!(run(&clipped, 32).unwrap_err().to_string().contains("ring"));
    let mut p = design.prescription().clone();
    p.imaging.as_mut().unwrap().fields[1].angle_deg = 1.;
    assert!(run(&Design::compile(p, 2).unwrap(), 32).is_err());
    let mut p = design.prescription().clone();
    p.stop = p.surfaces[1].id.clone();
    assert!(run(&Design::compile(p, 2).unwrap(), 32).is_err());
    assert!(run(&design, 8).unwrap().weighted.phase_alias_risk);
}

#[test]
fn immersed_plane_uses_medium_wavelength_and_adapted_scale() {
    use meridian_project::schema::Medium;
    let mut p = Design::load(CROWN, 1).unwrap().prescription().clone();
    p.surfaces.truncate(1);
    p.surfaces[0].medium = Medium::Constant { index: 1.5 };
    p.surfaces[0].gap = 250.;
    p.object.beam_diameter = 0.25;
    p.wavelengths.truncate(1);
    p.wavelengths[0].value = 500.;
    p.imaging.as_mut().unwrap().reference_line = 0;
    let design = Design::compile(p, 2).unwrap();
    let q = compute(&design, 32, &AtomicBool::new(false)).unwrap();
    let line = &q.lines[0];
    assert_eq!(q.weighted, line.profile);
    // 0.25 mm / ((500 nm / 1.5) × 250 mm) = 3 cycles/mm.
    assert!((q.weighted.cutoff_per_m - 3000.).abs() < 1e-10);
    assert_eq!(q.frequency_step_per_m * 32., 100_000. / 64.);
    assert_eq!(line.pupil_z_m, 0.);
    assert_eq!(line.distance_m, 0.25);
    assert!(!q.weighted.phase_alias_risk);
    // A plane wave gains exactly the reference-sphere correction.
    for &[radius, waves] in &line.waves {
        let x = radius * 0.125e-3;
        let expected = 1.5 * x.powi(2) / (0.25 + 0.25_f64.hypot(x)) / 500e-9;
        assert!((waves - expected).abs() < 1e-9);
    }
}
