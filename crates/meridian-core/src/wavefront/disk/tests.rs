use super::*;
use crate::{Ray, System};

fn reference(system: &System, x: f64) -> Reference<'_> {
    let launch = Ray {
        id: 33,
        position: [x, 0., 0.],
        direction: [0., 0., 1.],
    };
    Reference::new(system, launch, 0.001, 0.005, 500e-9).unwrap()
}

#[test]
fn prescribed_modes_match_continuous_moments_and_direct_residuals() {
    // W05. All four functions have unit RMS under uniform disk area.
    let m = project::<ProjectionError>(
        4,
        8,
        |_, x, y| {
            let u = x * x + y * y;
            Ok(0.25 + x / 4. - y / 8. + 3_f64.sqrt() * (u - 0.5) / 16.)
        },
        || Ok(()),
    )
    .unwrap();
    for (actual, expected) in [
        (m.piston, 0.25),
        (m.tilt_x, 0.125),
        (m.tilt_y, -0.0625),
        (m.defocus, 1. / 32.),
        (m.rms, 85_f64.sqrt() / 32.),
        (m.without_piston, 21_f64.sqrt() / 32.),
        (m.without_tilts, 1. / 32.),
        (m.residual, 0.),
    ] {
        assert!((actual - expected).abs() < 1e-14, "{actual} vs {expected}");
    }
}

#[test]
fn sampling_and_launch_precision_are_checked_before_reporting_a_disk() {
    let system = System::new(vec![]).unwrap();
    let r = reference(&system, 0.);
    for radius in [0., -1., f64::NAN, f64::INFINITY, f64::from_bits(1)] {
        assert_eq!(
            r.project_launch_disk(radius, 1, 4),
            Err(ProjectionError::InvalidRadius)
        );
    }
    for (panels, angles) in [
        (0, 4),
        (1, 0),
        (1, 2),
        (usize::MAX, 3),
        (2, usize::MAX),
        (1, spot::MAX_SAMPLES),
    ] {
        assert_eq!(
            r.project_launch_disk_checked(
                0.001,
                panels,
                angles,
                || -> Result<(), ProjectionError> { panic!("invalid grid reached callback") }
            ),
            Err(ProjectionError::InvalidGrid)
        );
    }
    let offset = reference(&system, 2_f64.powi(54));
    assert_eq!(
        offset.project_launch_disk(0.001, 1, 4),
        Err(ProjectionError::UnresolvedLaunch { id: 0 })
    );
}

#[test]
fn cancellation_discards_both_partial_passes_and_the_final_value() {
    #[derive(Debug, PartialEq)]
    struct Cancelled;
    impl From<ProjectionError> for Cancelled {
        fn from(error: ProjectionError) -> Self {
            panic!("{error}")
        }
    }
    let system = System::new(vec![]).unwrap();
    let r = reference(&system, 0.);
    // Two rings, 4097 samples each. Check at 0, 4096 and 8192 in
    // each pass, plus once after reduction.
    for stop in 1..=7 {
        let mut count = 0;
        let result = r.project_launch_disk_checked(0.001, 1, 4097, || {
            count += 1;
            if count == stop {
                Err(Cancelled)
            } else {
                Ok(())
            }
        });
        assert_eq!(result, Err(Cancelled));
        assert_eq!(count, stop);
    }
}

#[test]
fn unsafe_phase_and_nonfinite_field_values_are_errors() {
    let lens = System::new(vec![crate::Surface {
        vertex_z: 1e9,
        radius: None,
        semi_diameter: 0.01,
        n_after: 1.,
    }])
    .unwrap();
    let r = reference(&lens, 0.);
    assert_eq!(
        r.project_launch_disk(0.001, 1, 4),
        Err(ProjectionError::Phase {
            id: 0,
            source: Error::UnresolvedPath
        })
    );
    for bad in [f64::NAN, f64::INFINITY] {
        let result = project::<ProjectionError>(1, 4, |_, _, _| Ok(bad), || Ok(()));
        assert_eq!(result, Err(ProjectionError::Numerical));
    }
}

#[test]
fn radial_and_angular_refinement_expose_different_aliases() {
    // Two radial nodes can fit u² with piston and defocus on this grid.
    // Continuous area gives E[u^k]=1/(k+1) and residual² = 1/180.
    let radial = |panels| {
        project::<ProjectionError>(panels, 8, |_, x, y| Ok((x * x + y * y).powi(2)), || Ok(()))
            .unwrap()
            .residual
    };
    assert!(radial(1) < 1e-14);
    let target = (1. / 180_f64).sqrt();
    let mut previous = (radial(2) - target).abs();
    for panels in [4, 8, 16, 32, 64] {
        let error = (radial(panels) - target).abs();
        assert!(error < previous / 15.);
        previous = error;
    }
    assert!(previous < 1e-8);

    // The squared astigmatism contains a fourth harmonic. Four angles
    // sample only its maxima. Eight recover unit RMS. Direct subtraction
    // also resolves the mode far below a large piston.
    let angular = |angles, amplitude| {
        project::<ProjectionError>(
            2,
            angles,
            |_, x, y| Ok(1. + amplitude * 6_f64.sqrt() * (x * x - y * y)),
            || Ok(()),
        )
        .unwrap()
        .residual
    };
    assert!((angular(4, 1.) - 2_f64.sqrt()).abs() < 1e-14);
    assert!((angular(8, 1.) - 1.).abs() < 1e-14);
    assert!((angular(8, 1e-9) - 1e-9).abs() < 1e-15);
}

#[test]
fn rms_does_not_require_a_representable_squared_phase() {
    for phase in [1e-180, 1e180] {
        let m = project::<ProjectionError>(2, 8, |_, _, _| Ok(phase), || Ok(())).unwrap();
        assert!((m.rms / phase - 1.).abs() < 1e-14);
        assert!((m.piston / phase - 1.).abs() < 1e-14);
    }
}
