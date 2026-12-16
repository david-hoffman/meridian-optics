use super::*;

fn near(got: f64, expected: f64) {
    assert!((got - expected).abs() < 1e-12, "{got} != {expected}");
}

fn transmitted(surface: &[Surface], xy: [f64; 2]) -> (Vector, Vector) {
    let rays = trace(surface, &[xy]).unwrap();
    let Outcome::Transmitted {
        position,
        direction,
    } = rays[0]
    else {
        panic!("unexpected outcome {:?}", rays[0])
    };
    near(dot(direction, direction), 1.0);
    (position, direction)
}

#[test]
fn singlet_matches_independent_meridional_trace() {
    // See docs/optics.md. Check both interface locations, not just focus.
    let lens = singlet();
    let xy = [0.0, 0.005];
    let (front, _) = transmitted(&lens[..1], xy);
    near(front[2], 0.0002506281446690023);
    let (p, d) = transmitted(&lens, xy);
    near(p[1], 0.004_848_954_888_495_503);
    near(p[2], 0.004764320918599257);
    near(d[1], -0.09928642914501214);
    near(d[2], 0.9950588952356702);
    let focus = p[2] - p[1] * d[2] / d[1];
    near(focus - lens[1].vertex_z, 0.0483610499574372);
}

#[test]
fn axis_and_rotational_symmetry() {
    let lens = singlet();
    let (p, d) = transmitted(&lens, [0.0, 0.0]);
    assert_eq!(p, [0.0, 0.0, 0.005]);
    assert_eq!(d, [0.0, 0.0, 1.0]);
    let (p, d) = transmitted(&lens, [0.0, 0.005]);
    let (rotated, direction) = transmitted(&lens, [-0.003, 0.004]);
    near(rotated[0], -0.6 * p[1]);
    near(rotated[1], 0.8 * p[1]);
    near(rotated[2], p[2]);
    near(direction[0], -0.6 * d[1]);
    near(direction[1], 0.8 * d[1]);
    near(direction[2], d[2]);
}

#[test]
fn plane_obeys_snells_law() {
    let mut lens = singlet();
    lens[1].radius = None;
    let xy = [0.005, 0.0];
    let (_, before) = transmitted(&lens[..1], xy);
    let (p, after) = transmitted(&lens, xy);
    near(p[2], lens[1].vertex_z);
    near(after[0], 1.5 * before[0]);
}

#[test]
fn mixed_batch_preserves_slots_and_first_failure() {
    let mut lens = singlet();
    lens[1].semi_diameter = 0.002;
    let ray = |height| [0.0, height];
    let failed = |surface, reason| Outcome::Failed { surface, reason };
    let rays = trace(
        &lens,
        &[ray(0.005), ray(0.02), ray(0.0), ray(0.1), ray(f64::NAN)],
    )
    .unwrap();
    assert_eq!(rays[0], failed(1, Failure::Clipped));
    assert_eq!(rays[1], failed(0, Failure::Clipped));
    assert!(matches!(rays[2], Outcome::Transmitted { .. }));
    assert_eq!(rays[3], failed(0, Failure::Miss));
    assert_eq!(rays[4], failed(0, Failure::InvalidInput));
}

#[test]
fn grazing_and_total_internal_reflection_are_explicit() {
    let mut lens = singlet();
    lens[0].radius = None;
    lens[1].radius = Some(-0.010);
    lens[1].vertex_z = 0.020;
    let rays = trace(&lens, &[[0.009, 0.0], [0.010, 0.0]]).unwrap();
    assert_eq!(
        rays[0],
        Outcome::Failed {
            surface: 1,
            reason: Failure::TotalInternalReflection
        }
    );
    assert_eq!(
        rays[1],
        Outcome::Failed {
            surface: 1,
            reason: Failure::Grazing
        }
    );
}

#[test]
fn negative_radius_skips_far_cap_even_if_encountered_first() {
    let mut s = singlet()[1];
    s.vertex_z = 10.0;
    let (p, _) = transmitted(&[s], [s.semi_diameter, 0.0]);
    near(
        p[2],
        10.0 - 0.050 + (0.050_f64.powi(2) - 0.010_f64.powi(2)).sqrt(),
    );
}

#[test]
fn malformed_prescriptions_rejected_even_for_empty_batch() {
    let first = singlet()[0];
    for s in [
        Surface {
            n_after: 0.0,
            ..first
        },
        Surface {
            n_after: f64::NAN,
            ..first
        },
        Surface {
            semi_diameter: -0.01,
            ..first
        },
        Surface {
            vertex_z: LAUNCH_Z,
            ..first
        },
        Surface {
            radius: Some(0.001),
            ..first
        },
        Surface {
            radius: Some(f64::INFINITY),
            ..first
        },
    ] {
        assert_eq!(trace(&[s], &[]).unwrap_err().surface, 0);
    }
    let mut lens = singlet();
    lens[1].vertex_z = 0.001; // Positive center thickness but overlapping edges.
    assert_eq!(trace(&lens, &[]).unwrap_err().surface, 1);
}

#[test]
fn a_narrow_stop_does_not_hide_crossing_edges() {
    let [front, rear] = singlet();
    let stop = Surface {
        vertex_z: 0.0004,
        radius: None,
        semi_diameter: 0.001,
        n_after: 1.5,
    };
    let rear = Surface {
        vertex_z: 0.0008,
        ..rear
    };
    assert_eq!(trace(&[front, stop, rear], &[]).unwrap_err().surface, 2);
}

#[test]
fn snell_at_thirty_degrees_and_either_side_of_critical_angle() {
    let normal = [0.0, 0.0, -1.0];
    let incident = |angle: f64| [angle.to_radians().sin(), 0.0, angle.to_radians().cos()];
    let d = incident(30.0);
    let in_glass = refract(d, normal, 1.0 / 1.5).unwrap();
    near(in_glass[0], 1.0 / 3.0);
    let restored = refract(in_glass, normal, 1.5).unwrap();
    near(restored[0], d[0]);
    near(restored[2], d[2]);
    assert!(refract(incident(41.0), normal, 1.5).is_ok());
    assert_eq!(
        refract(incident(42.0), normal, 1.5),
        Err(Failure::TotalInternalReflection)
    );
}
