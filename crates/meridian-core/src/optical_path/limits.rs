use super::trace;
use crate::{
    Backend, Cpu, Failure, Outcome, Paths, Ray, Surface, System, singlet, spot::SpotError,
};
use std::sync::atomic::AtomicBool;

#[test]
fn near_transverse_segment_does_not_depend_on_rounding_the_hit_height() {
    let system = System::new(vec![Surface {
        vertex_z: 0.010,
        radius: Some(-0.005),
        semi_diameter: 0.003,
        n_after: 1.5,
    }])
    .unwrap();
    let launch = Ray {
        id: 71,
        position: [0.002, 0.0, 0.008999999999999949],
        direction: [1.0, 0.0, 1e-13],
    };
    let traced = trace(&system, launch, 0.010).unwrap();
    let arrival = traced.detector.unwrap();
    // Independent 75-digit solution of the sphere quadratic and Snell law.
    assert!((arrival.optical_path_m - 0.047_254_229_412_605_53).abs() < 1e-12);
    assert!((arrival.position_m[0] - 0.03180743529448945).abs() < 1e-12);
    let hit = traced.ray.path[0].position;
    let chord = |p: [f64; 3], q: [f64; 3]| (p[0] - q[0]).hypot(p[2] - q[2]);
    let expected = chord(launch.position, hit) + 1.5 * chord(hit, arrival.position_m);
    assert!(
        (arrival.optical_path_m - expected).abs() < 1e-12,
        "measured {:?}, expected {expected}",
        arrival.optical_path_m
    );
}

fn axial(x: f64) -> Ray {
    Ray {
        id: 42,
        position: [x, 0.0, -0.001],
        direction: [0.0, 0.0, 1.0],
    }
}

fn plane(vertex_z: f64, n_after: f64) -> Surface {
    Surface {
        vertex_z,
        n_after,
        radius: None,
        semi_diameter: 0.01,
    }
}

#[test]
fn first_failure_and_terminal_hit_match_the_full_batch() {
    let mut lens = singlet();
    lens[0].radius = None;
    lens[1].radius = Some(-0.010);
    lens[1].vertex_z = 0.020;
    let system = System::new(lens.to_vec()).unwrap();
    let mut backwards = axial(0.0);
    backwards.direction[2] = -1.0;
    for (launch, surface, reason) in [
        (axial(0.010 / 1.5), 1, Failure::CriticalAngle),
        (axial(0.009), 1, Failure::TotalInternalReflection),
        (axial(0.010), 1, Failure::Grazing),
        (axial(0.011), 0, Failure::Clipped),
        (backwards, 0, Failure::InvalidInput),
    ] {
        let full = Cpu
            .trace_batch(&system, &[launch], Paths::All, &AtomicBool::new(false))
            .unwrap();
        let result = trace(&system, launch, 0.01).unwrap();
        assert_eq!(result.ray, full[0]);
        assert_eq!(result.ray.outcome, Outcome::Failed { surface, reason });
        assert!(result.detector.is_none());
    }
}

#[test]
fn detector_must_clear_the_exit_and_be_representable() {
    let cap = Surface {
        radius: Some(0.005),
        semi_diameter: 0.005,
        ..plane(0.0, 1.0)
    };
    let system = System::new(vec![cap]).unwrap();
    let ray = axial(0.003);
    let sag = cap.z_at(0.003);
    for gap in [f64::NAN, f64::INFINITY, 0.0, -0.001, sag / 2.0, sag] {
        assert_eq!(trace(&system, ray, gap), Err(SpotError::InvalidDetector));
    }
    let distant = System::new(vec![plane(2.0_f64.powi(54), 1.5)]).unwrap();
    assert_eq!(
        trace(&distant, axial(0.0), 1.0),
        Err(SpotError::InvalidDetector)
    );
}

#[test]
fn clipping_takes_precedence_over_overflow_of_a_partial_path() {
    let system = System::new(vec![
        plane(0.0, 1e200),
        Surface {
            semi_diameter: 0.001,
            ..plane(1e200, 1e200)
        },
    ])
    .unwrap();
    let result = trace(&system, axial(0.005), f64::NAN).unwrap();
    assert_eq!(
        result.ray.outcome,
        Outcome::Failed {
            surface: 1,
            reason: Failure::Clipped
        }
    );
    assert_eq!(result.ray.path.len(), 2);
    assert!(result.detector.is_none());
}

#[test]
fn nonrepresentable_contributions_and_sum_fail_closed() {
    for (index, gap) in [(1e200, 1e200), (1e-200, 1e-200), (1.0, f64::from_bits(1))] {
        let system = System::new(vec![plane(0.0, index)]).unwrap();
        assert_eq!(trace(&system, axial(0.0), gap), Err(SpotError::Numerical));
    }
    let mut ray = axial(0.0);
    ray.position[2] = -f64::MAX;
    let system = System::new(vec![plane(0.0, 1.0)]).unwrap();
    assert_eq!(trace(&system, ray, f64::MAX), Err(SpotError::Numerical));
}

#[test]
fn compensation_keeps_four_short_segments_after_a_long_one() {
    let step = f64::EPSILON / 4.0;
    let system = System::new((0..4).map(|i| plane(i as f64 * step, 1.0)).collect()).unwrap();
    let mut ray = axial(0.0);
    ray.position[2] = -1.0;
    let result = trace(&system, ray, step).unwrap().detector.unwrap();
    assert_eq!(result.optical_path_m, 1.0 + f64::EPSILON);
}

#[test]
fn lost_transverse_displacement_does_not_shorten_a_ray() {
    let offset = 2.0_f64.powi(54);
    let system = System::new(vec![Surface {
        semi_diameter: 2.0 * offset,
        ..plane(0.0, 1.0)
    }])
    .unwrap();
    let ray = Ray {
        id: 0,
        position: [offset, 0.0, -1.0],
        direction: [1.0, 0.0, 1.0],
    };
    let detector = trace(&system, ray, 1.0).unwrap().detector.unwrap();
    assert_eq!(detector.position_m[0], offset);
    assert!((detector.optical_path_m - 2.0 * 2.0_f64.sqrt()).abs() < 1e-14);
}
