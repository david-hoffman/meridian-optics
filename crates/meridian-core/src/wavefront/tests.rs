use super::*;
use crate::singlet;

const LAMBDA: f64 = 500e-9;

fn axial(x: f64) -> Ray {
    Ray {
        id: 11,
        position: [x, 0.0, -0.001],
        direction: [0.0, 0.0, 1.0],
    }
}

#[test]
fn reference_failure_is_an_error_and_loss_keeps_the_terminal_hit() {
    let system = System::new(singlet().to_vec()).unwrap();
    let clipped = axial(0.011);
    assert_eq!(
        Reference::new(&system, clipped, 0.001, 0.05, LAMBDA).unwrap_err(),
        Error::ReferenceLost {
            id: 11,
            surface: 0,
            reason: Failure::Clipped
        }
    );
    let reference = Reference::new(&system, axial(0.0), 0.001, 0.05, LAMBDA).unwrap();
    let lost = reference.sample(93, [clipped.position[0], 0.0]).unwrap();
    assert_eq!(lost.trace.ray.id, 93);
    assert_eq!(
        lost.trace.ray.outcome,
        Outcome::Failed {
            surface: 0,
            reason: Failure::Clipped
        }
    );
    assert_eq!(lost.trace.ray.path.len(), 1);
    assert!(lost.trace.detector.is_none());
    assert!(lost.phase.is_none());
    let invalid = reference.sample(94, [f64::NAN, 0.0]).unwrap();
    assert_eq!(
        invalid.trace.ray.outcome,
        Outcome::Failed {
            surface: 0,
            reason: Failure::InvalidInput
        }
    );
    assert!(invalid.phase.is_none());
}

#[test]
fn reference_requires_a_wavelength_and_two_distinct_forward_planes() {
    let system = System::new(vec![]).unwrap();
    let new = |z, focus, lambda| Reference::new(&system, axial(0.0), z, focus, lambda);
    for lambda in [f64::NAN, f64::INFINITY, -LAMBDA, 0.0, f64::from_bits(1)] {
        assert_eq!(
            new(0.001, 0.01, lambda).unwrap_err(),
            Error::InvalidWavelength
        );
    }
    for focus in [
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NAN,
        0.0,
        0.001,
        0.0001,
    ] {
        assert_eq!(new(0.001, focus, LAMBDA).unwrap_err(), Error::InvalidFocus);
    }
    assert_eq!(
        new(-0.001, 0.01, LAMBDA).unwrap_err(),
        Error::Trace(SpotError::InvalidDetector)
    );
    let distant = Ray {
        position: [0., 0., 2.0_f64.powi(54)],
        ..axial(0.0)
    };
    assert_eq!(
        Reference::new(&system, distant, 4., 5., LAMBDA).unwrap_err(),
        Error::InvalidFocus
    );
}

#[test]
fn phase_preserves_a_small_spherical_excess_without_subtracting_equal_radii() {
    let system = System::new(vec![]).unwrap();
    let reference = Reference::new(&system, axial(0.0), 0.001, 1.001, LAMBDA).unwrap();
    let zero = reference.sample(21, [0., 0.]).unwrap().phase.unwrap();
    assert_eq!([zero.opd_m, zero.waves, zero.radians], [0.; 3]);
    // sqrt(1 + 10^-20) - 1 = 5e-21 m to within 1.3e-41 m.
    let phase = reference.sample(22, [1e-10, 0.]).unwrap().phase.unwrap();
    assert!((phase.opd_m - 5e-21).abs() < 1e-35);
    assert!((phase.waves - 1e-14).abs() < 1e-28);
}

#[test]
fn nonrepresentable_phase_cannot_be_reported_as_zero_or_infinite() {
    let system = System::new(vec![]).unwrap();
    for (lambda, x) in [(f64::MIN_POSITIVE, 1.), (f64::MAX, 1e-10), (LAMBDA, 1e-200)] {
        let reference = Reference::new(&system, axial(0.0), 0.001, 0.002, lambda).unwrap();
        assert_eq!(reference.sample(29, [x, 0.]).unwrap_err(), Error::Numerical);
    }
}

#[test]
fn axial_translation_keeps_the_vertex_relative_plane_separation() {
    let system = System::new(vec![]).unwrap();
    for z in [0., 2.0_f64.powi(20), 2.0_f64.powi(42)] {
        let ray = Ray {
            position: [0., 0., z],
            ..axial(0.)
        };
        let reference = Reference::new(&system, ray, 0.001, 0.005, LAMBDA).unwrap();
        let phase = reference.sample(23, [0.003, 0.]).unwrap().phase.unwrap();
        // 3-4-5 mm triangle in air. The two absolute z values are rounded.
        assert!((phase.waves - 2000.).abs() < 1e-8, "{z} m gave {phase:?}");
    }
}

#[test]
fn unresolved_common_path_cannot_create_a_spurious_wavefront() {
    let transparent = crate::Surface {
        vertex_z: 0.,
        radius: Some(0.005),
        semi_diameter: 0.004,
        n_after: 1.,
    };
    let system = System::new(vec![transparent]).unwrap();
    for z in [-2.0_f64.powi(20), -2.0_f64.powi(43)] {
        let ray = Ray {
            position: [0., 0., z],
            ..axial(0.)
        };
        let reference = Reference::new(&system, ray, 0.002, 0.006, LAMBDA).unwrap();
        // The plane wave has equal paths. The 1 mm sag splits the common
        // length differently, making f64 absolute path subtraction unsafe.
        assert_eq!(
            reference.sample(23, [0.003, 0.]).unwrap_err(),
            Error::UnresolvedPath
        );
    }
}

#[test]
fn plane_must_clear_each_sample_exit() {
    let system = System::new(vec![crate::Surface {
        vertex_z: 0.,
        radius: Some(0.005),
        semi_diameter: 0.004,
        n_after: 1.,
    }])
    .unwrap();
    let reference = Reference::new(&system, axial(0.), 0.0005, 0.005, LAMBDA).unwrap();
    assert_eq!(
        reference.sample(1, [0.003, 0.]).unwrap_err(),
        Error::Trace(SpotError::InvalidDetector)
    );
}

#[test]
fn a_tilted_launch_contributes_when_both_radii_are_equal() {
    let system = System::new(vec![]).unwrap();
    let ray = Ray {
        direction: [3., 4., 12.],
        ..axial(0.)
    };
    let reference = Reference::new(&system, ray, 0.001, 0.002, LAMBDA).unwrap();
    // The center is 0.25 mm to the right of the reference hit. Both
    // 3D radii agree and the launched plane wave supplies all the OPD.
    let sample = reference.sample(1, [0.0005, 0.]).unwrap().phase.unwrap();
    assert!((sample.opd_m - 3. / 13. * 0.0005).abs() < 1e-16);
}
