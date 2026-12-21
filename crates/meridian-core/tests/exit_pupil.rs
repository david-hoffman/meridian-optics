//! W20. Project the same physical exit rays to the paraxial stop image.
use meridian_core::{
    Ray, Surface, System, singlet,
    wavefront::{Error, Reference},
};
const WAVELENGTH: f64 = 587.5618e-9;
const FOCUS: f64 = 2.9 / 59.;

fn axial() -> Ray {
    Ray {
        id: 0,
        position: [0., 0., -0.001],
        direction: [0., 0., 1.],
    }
}

fn near(x: f64, y: f64, tolerance: f64) {
    assert!((x - y).abs() <= tolerance, "{x} vs {y}");
}

#[test]
fn virtual_stop_image_preserves_the_physical_trace() {
    let lens = System::new(singlet().to_vec()).unwrap();
    for gap in [0.001, 0.005] {
        let plane = Reference::new(&lens, axial(), gap, FOCUS, WAVELENGTH).unwrap();
        let pupil = plane.exit_pupil(0).unwrap();
        // B = 10/3 mm and D = 29/30 for the reduced-angle matrix.
        near(pupil.geometry().z_m, 0.045 / 29., 1e-15);
        near(pupil.geometry().radius_m, 0.300 / 29., 1e-15);
        let center = pupil.sample(0, [0., 0.]).unwrap().point.unwrap();
        assert_eq!(center.phase.waves, 0.);
        let xy = [0.005, 0.];
        let projected = pupil.sample(5, xy).unwrap();
        assert_eq!(plane.sample(5, xy).unwrap().trace, projected.trace);
        let hit = projected.point.unwrap();
        near(hit.position_m[0], 0.005169506027893, 1e-14);
        assert_eq!(hit.position_m[2], pupil.geometry().z_m);
        near(hit.phase.waves, -3.237636073774, 1e-8);
        let lost = pupil.sample(42, [0.012, 0.]).unwrap();
        assert_eq!(lost.trace.ray.id, 42);
        assert!(lost.point.is_none() && lost.trace.detector.is_none());
    }
}

#[test]
fn tilted_chief_keeps_zero_phase_at_its_own_projected_location() {
    let lens = System::new(singlet().to_vec()).unwrap();
    let chief = Ray {
        position: [-0.00005, 0., -0.001],
        direction: [0.05, 0., 1.],
        ..axial()
    };
    let plane = Reference::new(&lens, chief, 0.001, FOCUS, WAVELENGTH).unwrap();
    let pupil = plane.exit_pupil(0).unwrap();
    let sample = pupil.sample(1, [chief.position[0], 0.]).unwrap();
    let point = sample.point.unwrap();
    assert_eq!(point.phase.opd_m, 0.);
    let last = sample.trace.ray.path.last().unwrap();
    let [dx, _, dz] = last.direction.unwrap();
    let x = last.position[0] + dx / dz * (point.position_m[2] - last.position[2]);
    near(point.position_m[0], x, 1e-14);
}

#[test]
fn invalid_stop_and_unresolved_physical_paths_have_no_phase() {
    let lens = System::new(singlet().to_vec()).unwrap();
    let plane = Reference::new(&lens, axial(), 0.001, FOCUS, WAVELENGTH).unwrap();
    assert_eq!(plane.exit_pupil(2).unwrap_err(), Error::InvalidStop);
    let mut distant = axial();
    distant.position[2] = -100.;
    let remote = Reference::new(&lens, distant, 0.001, FOCUS, WAVELENGTH).unwrap();
    assert!(matches!(remote.exit_pupil(0), Err(Error::UnresolvedPath)));
}

#[test]
fn translating_the_plate_does_not_change_its_sphere_excess() {
    // Binary-exact glass thickness, non-dyadic pupil offset. The full
    // launch and exit paths of these parallel rays are identical.
    let thickness = 1. / 256.;
    for z in [0., 2.0_f64.powi(20), 2.0_f64.powi(42)] {
        let front = Surface {
            vertex_z: z,
            radius: None,
            semi_diameter: 0.010,
            n_after: 1.5,
        };
        let rear = Surface {
            vertex_z: z + thickness,
            n_after: 1.,
            ..front
        };
        let system = System::new(vec![front, rear]).unwrap();
        let ray = Ray {
            position: [0., 0., z - thickness],
            ..axial()
        };
        let plane = Reference::new(&system, ray, 0.001, 0.008 - thickness / 1.5, 500e-9).unwrap();
        let pupil = plane.exit_pupil(0).unwrap();
        let point = pupil.sample(2, [0.006, 0.]).unwrap().point.unwrap();
        // 6-8-10 mm triangle in air. Excess = +2 mm.
        near(point.phase.waves, 4000., 1e-8);
    }
}

fn immersed(radius: f64) -> System {
    System::new(vec![
        Surface {
            vertex_z: 0.,
            radius: None,
            semi_diameter: 0.00101,
            n_after: 1.5,
        },
        Surface {
            vertex_z: 0.1,
            radius: Some(radius),
            semi_diameter: 0.008,
            n_after: 1.2,
        },
    ])
    .unwrap()
}

#[test]
fn real_pupil_in_an_immersed_image_space() {
    // B = 1/15 m, power = 30/m, D = -1. The stop images 80 mm
    // downstream of the rear vertex. Sample from either side of it.
    let lens = immersed(-0.010);
    for gap in [0.020, 0.100] {
        let plane = Reference::new(&lens, axial(), gap, 0.120, WAVELENGTH).unwrap();
        let pupil = plane.exit_pupil(0).unwrap();
        near(pupil.geometry().z_m, 0.180, 1e-15);
        near(pupil.geometry().radius_m, 0.00101, 1e-15);
        // Snell in mm. The 1 mm ray hits z = 90 + sqrt(99). Incidence
        // and transmission sines are 1/10 and 1/8. Resolve the transmitted
        // direction along normal and tangent, then travel 80.0754700291533
        // mm. Count the extra length and the sphere excess at index 1.2.
        let hit = pupil.sample(1, [0.001, 0.]).unwrap().point.unwrap();
        near(hit.position_m[0], -0.001014519094411438, 1e-14);
        // The paraxial image of the stop is not a second hard aperture.
        assert!(hit.position_m[0].abs() > pupil.geometry().radius_m);
        near(hit.phase.opd_m, 0.000030811844415696, 1e-14);
        near(hit.phase.waves, 52.44017636220742, 1e-8);
    }
}

#[test]
fn focus_upstream_of_the_pupil_and_infinite_stop_image_are_distinct() {
    for (radius, error) in [
        (-0.010, Error::InvalidFocus),
        (-0.020, Error::InfinitePupil),
    ] {
        let lens = immersed(radius);
        let plane = Reference::new(&lens, axial(), 0.020, 0.040, WAVELENGTH).unwrap();
        assert_eq!(plane.exit_pupil(0).unwrap_err(), error);
    }
}

#[test]
fn signed_extension_must_itself_resolve_the_wavelength() {
    // 25.001 m physical, -45 m correction, -19.999 m extrapolated.
    // Only the correction is spaced too coarsely at 500 nm.
    let front = Surface {
        vertex_z: 0.,
        radius: None,
        semi_diameter: 0.01,
        n_after: 1.,
    };
    let rear = Surface {
        vertex_z: 16.,
        n_after: 1.5,
        ..front
    };
    let system = System::new(vec![front, rear]).unwrap();
    let plane = Reference::new(&system, axial(), 6., 8., 500e-9).unwrap();
    assert_eq!(plane.sample(1, [0., 0.]).unwrap().phase.unwrap().waves, 0.);
    assert_eq!(plane.exit_pupil(0).unwrap_err(), Error::UnresolvedPath);
}

#[test]
fn curved_sag_must_be_resolvable_at_the_vertex() {
    // A 3-4-5 mm spherical cap has 1 mm sag. At this vertex a rounded
    // 0.9765625 mm hit changes the OPD by more than 17 waves.
    let lens = |z| {
        System::new(vec![Surface {
            vertex_z: z,
            radius: Some(0.005),
            semi_diameter: 0.004,
            n_after: 1.5,
        }])
        .unwrap()
    };
    let waves = |z| {
        let system = lens(z);
        let ray = Ray {
            position: [0., 0., z - 1. / 1024.],
            ..axial()
        };
        let pupil = Reference::new(&system, ray, 0.002, 0.006, 500e-9)?.exit_pupil(0)?;
        Ok(pupil.sample(1, [0.003, 0.])?.point.unwrap().phase.waves)
    };
    near(waves(0.).unwrap(), 1368.80791742, 1e-8);
    assert_eq!(waves(2.0_f64.powi(42)), Err(Error::UnresolvedPath));
}

#[test]
fn long_sphere_excess_can_be_unresolved_even_with_short_paths() {
    let air = System::new(vec![Surface {
        vertex_z: 0.,
        radius: None,
        semi_diameter: 1001.,
        n_after: 1.,
    }])
    .unwrap();
    let plane = Reference::new(&air, axial(), 0.001, 0.006, 500e-9).unwrap();
    let pupil = plane.exit_pupil(0).unwrap();
    assert_eq!(
        pupil.sample(1, [1000., 0.]).unwrap_err(),
        Error::UnresolvedPath
    );
}
