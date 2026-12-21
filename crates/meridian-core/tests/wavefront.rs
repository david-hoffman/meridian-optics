//! W18. Signed phase on a common plane, with no fitted terms removed.
use meridian_core::{Ray, Surface, System, singlet, wavefront::Reference};
use std::f64::consts::TAU;

const MM: f64 = 1e-3;
const FOCUS: f64 = 2.9 / 59.0;
const WAVELENGTH: f64 = 587.5618e-9;

fn through_front_center(slope: f64) -> Ray {
    Ray {
        id: 7,
        position: [-slope * MM, 0.0, -MM],
        direction: [slope, 0.0, 1.0],
    }
}

fn near(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} vs {expected}"
    );
}

// Independent 80-digit decimal calculation in mm. Intersect each unit ray
// from p with sphere center c using b = (p-c)·d and the vertex-cap root
// t = -b - sign(R) sqrt(b² - |p-c|² + R²). Conserve tangential n*d.
// Evaluate both phases at z = 6. Reference the sphere to the central
// ray's intersection with z = 5 + 2900/59 + shift.
#[test]
fn moving_only_the_reference_center_changes_signed_phase() {
    let system = System::new(singlet().to_vec()).unwrap();
    for (shift, opd_um, waves) in [
        (0.0, -1.896913612208914, -3.228449521750587),
        (0.1, -2.374045578069912, -4.040503616930018),
        (-0.1, -1.417810019195867, -2.413039818442701),
    ] {
        let focus = FOCUS + shift * MM;
        let reference =
            Reference::new(&system, through_front_center(0.0), MM, focus, WAVELENGTH).unwrap();
        let [x, y, z] = reference.center_m();
        near(x, 0.0, 1e-12);
        near(y, 0.0, 1e-12);
        near(z, 5.0 * MM + focus, 1e-12);
        let sample = reference.sample(19, [0.005, 0.0]).unwrap();
        let arrival = sample.trace.detector.unwrap();
        near(arrival.position_m[0], 4.725659509549705 * MM, 1e-12);
        near(arrival.position_m[2], 6.0 * MM, 1e-12);
        near(arrival.optical_path_m, 9.266772166896904 * MM, 1e-12);
        let phase = sample.phase.unwrap();
        near(phase.opd_m, opd_um * 1e-6, 1e-14);
        near(phase.waves, waves, 1e-8);
        near(phase.radians, TAU * waves, TAU * 1e-8);
    }
}

#[test]
fn tilted_plane_wave_preserves_meridional_asymmetry_under_reflection() {
    let system = System::new(singlet().to_vec()).unwrap();
    for sign in [-1.0, 1.0] {
        let ray = through_front_center(sign * 0.05);
        let reference = Reference::new(&system, ray, MM, FOCUS, WAVELENGTH).unwrap();
        let [x, y, z] = reference.center_m();
        near(x, sign * 2.541970423449778 * MM, 1e-12);
        near(y, 0.0, 1e-12);
        near(z, 5.0 * MM + FOCUS, 1e-12);
        // At +5 mm the launch, traced and reference terms in mm are
        // +0.24968808471946117, -0.25504790995962609, +0.003819899178047.
        for (dx, dy, hx, hy, opd_um, waves) in [
            (
                5.0,
                0.0,
                4.946893971761626,
                0.0,
                -1.539926062117925,
                -2.620875050280541,
            ),
            (
                -5.0,
                0.0,
                -4.50315188574471,
                0.0,
                -4.175332994182699,
                -7.106202265332258,
            ),
            (
                0.0,
                5.0,
                0.2224731967704563,
                4.725195534997723,
                -2.357033079761842,
                -4.011549218757655,
            ),
        ] {
            let xy = [ray.position[0] + sign * dx * MM, dy * MM];
            let sample = reference.sample(73, xy).unwrap();
            assert_eq!(sample.trace.ray.id, 73);
            let [x, y, _] = sample.trace.detector.unwrap().position_m;
            near(x, sign * hx * MM, 1e-12);
            near(y, hy * MM, 1e-12);
            let phase = sample.phase.unwrap();
            near(phase.opd_m, opd_um * 1e-6, 1e-14);
            near(phase.waves, waves, 1e-8);
            near(phase.radians, TAU * waves, TAU * 1e-8);
        }
    }
}

#[test]
fn immersed_plane_counts_index_once_and_uses_vacuum_wavelength() {
    let system = System::new(vec![Surface {
        vertex_z: 0.0,
        radius: None,
        semi_diameter: 0.004,
        n_after: 1.5,
    }])
    .unwrap();
    for (wavelength, waves) in [(500e-9, 3000.0), (1000e-9, 1500.0)] {
        let reference =
            Reference::new(&system, through_front_center(0.0), MM, 0.005, wavelength).unwrap();
        let sample = reference.sample(71, [0.003, 0.0]).unwrap();
        // Equal incident paths. The sphere contributes 1.5 × (5 − 4) mm.
        near(sample.trace.detector.unwrap().optical_path_m, 0.0025, 1e-12);
        let phase = sample.phase.unwrap();
        near(phase.opd_m, 0.0015, 1e-14);
        near(phase.waves, waves, 1e-8);
        near(phase.radians, TAU * waves, TAU * 1e-8);
    }
}
