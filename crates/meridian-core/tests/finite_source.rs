//! W22. Trace directions from one finite object point.
use meridian_core::{
    Failure, Outcome, Ray, Surface, System,
    wavefront::{Error, Reference},
};

const WAVELENGTH: f64 = 500e-9;

fn chief() -> Ray {
    Ray {
        id: 1,
        position: [-0.003, 0., -0.004],
        direction: [3., 0., 4.],
    }
}

#[test]
fn oblique_point_in_air_has_no_extra_plane_wave_tilt() {
    let air = System::new(vec![]).unwrap();
    let reference = Reference::new(&air, chief(), 0.004, 0.008, WAVELENGTH).unwrap();
    // O = (−3,0,−4), center = (+3,0,+4) mm. Both broken lengths
    // through x = ±3 mm are (4 + √52) mm. The chief length is 10 mm.
    let expected = (2. * 13_f64.sqrt() - 6.) * 1e-3;
    for direction in [[0., 0., 1.], [6., 0., 4.]] {
        let sample = reference.sample_from_point(8, direction).unwrap();
        assert_eq!(sample.trace.ray.id, 8);
        let phase = sample.phase.unwrap();
        assert!((phase.opd_m - expected).abs() < 1e-16);
        assert!((phase.waves - expected / WAVELENGTH).abs() < 1e-8);
    }
    let axis = reference.sample_from_point(9, [6., 0., 8.]).unwrap();
    assert_eq!(axis.phase.unwrap().opd_m, 0.);
    assert_eq!(axis.trace.detector.unwrap().optical_path_m, 0.005);
}

fn immersed() -> System {
    System::new(vec![
        Surface {
            vertex_z: 0.,
            radius: None,
            semi_diameter: 0.005,
            n_after: 1.5,
        },
        Surface {
            vertex_z: 0.006,
            radius: None,
            semi_diameter: 0.010,
            n_after: 1.25,
        },
    ])
    .unwrap()
}

#[test]
fn off_axis_source_refracts_to_an_immersed_plane_and_virtual_pupil() {
    let system = immersed();
    let reference = Reference::new(&system, chief(), 0.002, 0.010, WAVELENGTH).unwrap();
    let pupil = reference.exit_pupil(0).unwrap();
    assert!((pupil.geometry().z_m - 0.001).abs() < 1e-15);
    // Independently computed from conserved transverse optical momentum.
    // The skew ray has the chief's path length but a different sphere term.
    for (direction, plane_waves, pupil_waves) in [
        ([3., 0., 4.], 0., 0.),
        ([0., 0., 1.], 7049.03226797571, 1999.15431138676),
        ([0., 3., 4.], 15285.307572853537, 4443.595785811965),
    ] {
        let plane = reference.sample_from_point(42, direction).unwrap();
        let image = pupil.sample_from_point(42, direction).unwrap();
        assert_eq!(plane.trace, image.trace);
        assert_eq!(plane.trace.ray.id, 42);
        assert!((plane.phase.unwrap().waves - plane_waves).abs() < 1e-8);
        assert!((image.point.unwrap().phase.waves - pupil_waves).abs() < 1e-8);
    }
}

#[test]
fn point_launch_failures_keep_the_ray_and_have_no_phase() {
    let system = immersed();
    let reference = Reference::new(&system, chief(), 0.002, 0.010, WAVELENGTH).unwrap();
    let pupil = reference.exit_pupil(0).unwrap();
    for (direction, reason) in [
        ([-1., 0., 1.], Failure::Clipped),
        ([0., 0., -1.], Failure::InvalidInput),
        ([0., 0., 0.], Failure::InvalidInput),
        ([0., f64::NAN, 1.], Failure::InvalidInput),
    ] {
        let plane = reference.sample_from_point(55, direction).unwrap();
        let image = pupil.sample_from_point(55, direction).unwrap();
        assert_eq!(plane.trace, image.trace);
        assert_eq!(plane.trace.ray.id, 55);
        assert_eq!(
            plane.trace.ray.outcome,
            Outcome::Failed { surface: 0, reason }
        );
        assert_eq!(plane.trace.detector, None);
        assert_eq!(plane.phase, None);
        assert_eq!(image.point, None);
    }
}

#[test]
fn point_samples_retain_path_spacing_checks() {
    let air = System::new(vec![]).unwrap();
    let ray = Ray {
        direction: [0., 0., 1.],
        ..chief()
    };
    let reference = Reference::new(&air, ray, 0.004, 0.008, WAVELENGTH).unwrap();
    // At 40 m one step exceeds 1e-8 waves. No coarse absolute term
    // can be excused by the choice of a nearby reference path.
    assert_eq!(
        reference
            .sample_from_point(7, [10_000., 0., 1.])
            .unwrap_err(),
        Error::UnresolvedPath
    );
}

#[test]
fn curved_stop_changes_sign_across_the_paraxial_conjugate() {
    // Single spherical interface in mm. Object distance 200 and power
    // 0.01/mm give image distance 1.5/(0.01 - 1/200) = 300 mm.
    let system = System::new(vec![Surface {
        vertex_z: 0.,
        radius: Some(0.050),
        semi_diameter: 0.010,
        n_after: 1.5,
    }])
    .unwrap();
    let ray = Ray {
        id: 0,
        position: [0., 0., -0.200],
        direction: [0., 0., 1.],
    };
    // Aim at ±5 mm on the cap. The angle construction and the 70-digit
    // reference are documented in docs/wavefront-reference.md.
    let sag_mm = 25. / (50. + 2475_f64.sqrt());
    for (focus, plane_waves, pupil_waves) in [
        (0.200, 62.07802840444623, 61.87682456517963),
        (0.400, -31.94880631322297, -32.00607983728576),
    ] {
        let reference = Reference::new(&system, ray, 0.002, focus, WAVELENGTH).unwrap();
        let pupil = reference.exit_pupil(0).unwrap();
        for x in [-5., 5.] {
            let direction = [x, 0., 200. + sag_mm];
            let plane = reference.sample_from_point(1, direction).unwrap();
            let image = pupil.sample_from_point(1, direction).unwrap();
            assert!((plane.phase.unwrap().waves - plane_waves).abs() < 1e-8);
            assert!((image.point.unwrap().phase.waves - pupil_waves).abs() < 1e-8);
        }
    }
}
