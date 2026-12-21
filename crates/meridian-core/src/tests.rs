use super::*;
use std::sync::atomic::AtomicBool;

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

fn plane(vertex_z: f64, n_after: f64) -> Surface {
    Surface {
        vertex_z,
        radius: None,
        semi_diameter: 0.010,
        n_after,
    }
}

fn launch(id: u64, x: f64) -> Ray {
    Ray {
        id,
        position: [x, 0.0, LAUNCH_Z],
        direction: [0.0, 0.0, 1.0],
    }
}

fn near_vector(actual: Vector, expected: Vector) {
    for (a, b) in actual.into_iter().zip(expected) {
        near(a, b);
    }
}

#[test]
fn plate_before_legacy_launch_uses_arbitrary_origin_and_3d_direction() {
    // sin(theta) = 1/2 in air and 1/3 in glass. The transverse unit
    // direction (3/5, 4/5) is preserved through both planes.
    let plate = vec![plane(-0.003, 1.5), plane(0.002, 1.0)];
    assert!(trace(&plate, &[]).is_err());
    let system = System::new(plate).unwrap();
    let cos_air = 3.0_f64.sqrt() / 2.0;
    let cos_glass = 8.0_f64.sqrt() / 3.0;
    let ray = Ray {
        id: 918,
        position: [-0.001, 0.002, -0.004],
        direction: [3.0, 4.0, 10.0 * cos_air],
    };
    let result = Cpu
        .trace_batch(&system, &[ray], Paths::All, &AtomicBool::new(false))
        .unwrap()
        .pop()
        .unwrap();
    assert_eq!(result.id, ray.id);
    assert_eq!(result.path.len(), 2);
    let front = result.path[0];
    let travel_air = 0.001 / 3.0_f64.sqrt();
    near_vector(
        front.position,
        [-0.001 + 0.6 * travel_air, 0.002 + 0.8 * travel_air, -0.003],
    );
    near_vector(front.direction.unwrap(), [0.2, 4.0 / 15.0, cos_glass]);
    let travel = travel_air + 0.005 / 8.0_f64.sqrt();
    let Outcome::Transmitted {
        position,
        direction,
    } = result.outcome
    else {
        panic!("plate failed")
    };
    near_vector(
        position,
        [-0.001 + 0.6 * travel, 0.002 + 0.8 * travel, 0.002],
    );
    near_vector(direction, [0.3, 0.4, cos_air]);
    assert_eq!(
        result.path[1],
        Interaction {
            surface: 1,
            position,
            direction: Some(direction)
        }
    );
}

#[test]
fn backend_preserves_order_failures_and_selected_path_endpoints() {
    let mut lens = singlet();
    lens[1].semi_diameter = 0.002;
    let system = System::new(lens.to_vec()).unwrap();
    let rays = [
        launch(45, 0.005),
        launch(2, 0.0),
        launch(12, 0.100),
        launch(77, 0.020),
        launch(9, f64::NAN),
    ];
    let legacy = trace(&lens, &rays.map(|r| [r.position[0], r.position[1]])).unwrap();
    let backend: &dyn Backend = &Cpu;
    let results = backend
        .trace_batch(
            &system,
            &rays,
            Paths::Selected(&[12, 45, 77, 9]),
            &AtomicBool::new(false),
        )
        .unwrap();
    let direct = system.trace(&rays);
    assert_eq!(results.len(), rays.len());
    for (i, result) in results.iter().enumerate() {
        assert_eq!(result.id, rays[i].id);
        assert_eq!(result.outcome, legacy[i]);
        assert_eq!(direct[i].id, result.id);
        assert_eq!(direct[i].outcome, result.outcome);
        assert!(direct[i].path.is_empty());
    }
    let partial = &results[0].path;
    assert_eq!(partial.len(), 2);
    assert_eq!(partial[0].surface, 0);
    assert!(partial[0].direction.is_some());
    assert_eq!(partial[1].surface, 1);
    assert_eq!(partial[1].direction, None);
    near_vector(
        partial[1].position,
        [0.004848954888495503, 0.0, 0.004764320918599257],
    );
    assert!(results[1].path.is_empty()); // transmitted but unrequested
    assert!(results[2].path.is_empty()); // missed
    assert_eq!(results[3].path.len(), 1);
    assert_eq!(results[3].path[0].direction, None);
    assert!(results[4].path.is_empty()); // invalid
}

#[test]
fn forward_direction_is_required_and_magnitude_does_not_matter() {
    let system = System::new(vec![plane(0.0, 1.0)]).unwrap();
    let mut ray = launch(20, 0.0);
    for direction in [
        [0.0; 3],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, -1.0],
        [1.0, 0.0, f64::INFINITY],
        [0.0, f64::NAN, 1.0],
    ] {
        ray.direction = direction;
        assert_eq!(
            system.trace(&[ray])[0].outcome,
            Outcome::Failed {
                surface: 0,
                reason: Failure::InvalidInput
            }
        );
    }
    for scale in [f64::MAX, 1.0, f64::from_bits(1)] {
        ray.direction = [scale, 0.0, scale];
        let Outcome::Transmitted {
            position,
            direction,
        } = system.trace(&[ray])[0].outcome
        else {
            panic!("bad scale")
        };
        near_vector(position, [0.001, 0.0, 0.0]);
        let c = std::f64::consts::FRAC_1_SQRT_2;
        near_vector(direction, [c, 0.0, c]);
    }
    ray.position[2] = 0.0;
    assert_eq!(
        system.trace(&[ray])[0].outcome,
        Outcome::Failed {
            surface: 0,
            reason: Failure::Miss
        }
    );
}

#[test]
fn cancellation_never_returns_partial_work() {
    let system = System::new(vec![]).unwrap();
    let rays = [launch(40, 0.3)];
    let cancel = AtomicBool::new(true);
    assert_eq!(
        Cpu.trace_batch(&system, &[], Paths::None, &cancel),
        Err(Cancelled)
    );
    assert_eq!(
        Cpu.trace_batch(&system, &rays, Paths::All, &cancel),
        Err(Cancelled)
    );
    cancel.store(false, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(
        Cpu.trace_batch(&system, &rays, Paths::All, &cancel)
            .unwrap(),
        system.trace(&rays)
    );
    assert_eq!(
        system.trace(&rays)[0].outcome,
        Outcome::Transmitted {
            position: rays[0].position,
            direction: rays[0].direction
        }
    );
}

#[test]
fn paths_end_at_tir_or_grazing_but_do_not_extend_backwards() {
    let intersected = Surface {
        radius: Some(-0.010),
        ..plane(0.020, 1.0)
    };
    let system = System::new(vec![plane(0.0, 1.5), intersected]).unwrap();
    let rays = [launch(4, 0.009), launch(3, 0.010)];
    let results = Cpu
        .trace_batch(&system, &rays, Paths::All, &AtomicBool::new(false))
        .unwrap();
    for (i, reason) in [Failure::TotalInternalReflection, Failure::Grazing]
        .into_iter()
        .enumerate()
    {
        let result = &results[i];
        assert_eq!(result.outcome, Outcome::Failed { surface: 1, reason });
        assert_eq!(result.path.len(), 2);
        let x = rays[i].position[0];
        near_vector(
            result.path[1].position,
            [x, 0.0, 0.010 + (0.010_f64.powi(2) - x * x).sqrt()],
        );
        assert_eq!(result.path[1].direction, None);
    }
    let reversed = Ray {
        position: [0.010, 0.0, 0.021],
        ..rays[1]
    };
    let result = System::new(vec![intersected]).unwrap().trace(&[reversed]);
    assert_eq!(
        result[0].outcome,
        Outcome::Failed {
            surface: 0,
            reason: Failure::Miss
        }
    );
}

#[test]
fn symmetric_lens_retraces_a_skew_ray_in_reversed_coordinates() {
    // Reflect z about the midplane after reversing propagation. This leaves
    // the symmetric lens and medium ordering unchanged.
    let lens = singlet();
    let system = System::new(lens.to_vec()).unwrap();
    let ray = Ray {
        id: 0,
        position: [0.002, 0.003, -0.008],
        direction: [-0.016, 0.025, 1.0],
    };
    let Outcome::Transmitted {
        position,
        direction,
    } = system.trace(&[ray])[0].outcome
    else {
        panic!("forward trace failed")
    };
    let [x, y, z] = advance(position, direction, 0.004);
    let reverse = Ray {
        id: 1,
        position: [x, y, lens[1].vertex_z - z],
        direction: [-direction[0], -direction[1], direction[2]],
    };
    let Outcome::Transmitted {
        position,
        direction,
    } = system.trace(&[reverse])[0].outcome
    else {
        panic!("reverse trace failed")
    };
    let launch = lens[1].vertex_z - ray.position[2];
    near_vector(
        advance(position, direction, (launch - position[2]) / direction[2]),
        [ray.position[0], ray.position[1], launch],
    );
    near(direction[0] / direction[2], -ray.direction[0]);
    near(direction[1] / direction[2], -ray.direction[1]);
}

#[test]
fn axial_tangency_and_adjacent_representable_heights() {
    // Computing the discriminant as 1 - (r*r/r)*(1/r) can give either sign
    // even at exact tangency. Sweep decimal prescriptions with both signs.
    for mm in 1..=100 {
        let r = f64::from(mm) * 0.001;
        for radius in [r, -r] {
            let system = System::new(vec![Surface {
                radius: Some(radius),
                semi_diameter: r,
                ..plane(0.0, 1.5)
            }])
            .unwrap();
            let rays = [r.next_down(), r, r.next_up()].map(|x| Ray {
                position: [x, 0.0, -1.0],
                ..launch(0, x)
            });
            let results = system.trace(&rays);
            assert!(
                matches!(results[0].outcome, Outcome::Transmitted { .. }),
                "just inside {radius}"
            );
            assert_eq!(
                results[1].outcome,
                Outcome::Failed {
                    surface: 0,
                    reason: Failure::Grazing
                },
                "at {radius}"
            );
            assert_eq!(
                results[2].outcome,
                Outcome::Failed {
                    surface: 0,
                    reason: Failure::Miss
                },
                "just outside {radius}"
            );
        }
    }
}

#[test]
fn oblique_skew_ray_matches_known_spherical_incidence() {
    // A 5-12-13 triangle gives a known hit, normal, and azimuthal tangent.
    // In the incidence plane Snell's law sends sin(theta)=1/2 to 1/3.
    for sign in [1.0, -1.0] {
        let system = System::new(vec![Surface {
            radius: Some(sign * 0.013),
            ..plane(0.0, 1.5)
        }])
        .unwrap();
        let hit = [0.003, 0.004, sign * 0.001];
        let normal = [sign * 3.0 / 13.0, sign * 4.0 / 13.0, -12.0 / 13.0];
        let tangent = [-0.8, 0.6, 0.0];
        let incident: Vector =
            std::array::from_fn(|i| -3.0_f64.sqrt() * normal[i] / 2.0 + tangent[i] / 2.0);
        let expected =
            std::array::from_fn(|i| -8.0_f64.sqrt() * normal[i] / 3.0 + tangent[i] / 3.0);
        let ray = Ray {
            id: 1,
            position: std::array::from_fn(|i| hit[i] - 0.004 * incident[i]),
            direction: incident,
        };
        let Outcome::Transmitted {
            position,
            direction,
        } = system.trace(&[ray])[0].outcome
        else {
            panic!("skew ray failed")
        };
        near_vector(position, hit);
        near_vector(direction, expected);
    }
}

#[test]
fn oblique_tangencies_and_well_resolved_offsets() {
    // The normal (±x,0,-z)/r and direction (±z,0,x) are orthogonal.
    // The second triple also exercises cancellation in the axial shift.
    for (x, z, r, s) in [(3., 4., 5., 1. / 1024.), (91., 4140., 4141., 1. / 65536.)] {
        for sign in [1.0, -1.0] {
            let system = System::new(vec![Surface {
                radius: Some(sign * r * s),
                semi_diameter: r * s,
                ..plane(0.0, 1.5)
            }])
            .unwrap();
            let rays = [-1e-9, 0.0, 1e-9].map(|dx| Ray {
                id: 1,
                position: [(x - sign * z + dx) * s, 0.0, (sign * (r - z) - x) * s],
                direction: [sign * z, 0.0, x],
            });
            let results = Cpu
                .trace_batch(&system, &rays, Paths::All, &AtomicBool::new(false))
                .unwrap();
            assert!(matches!(results[0].outcome, Outcome::Transmitted { .. }));
            assert_eq!(
                results[1].outcome,
                Outcome::Failed {
                    surface: 0,
                    reason: Failure::Grazing
                }
            );
            near_vector(
                results[1].path[0].position,
                [x * s, 0.0, sign * (r - z) * s],
            );
            assert_eq!(results[1].path[0].direction, None);
            assert_eq!(
                results[2].outcome,
                Outcome::Failed {
                    surface: 0,
                    reason: Failure::Miss
                }
            );
        }
    }
}

#[test]
fn a_shallow_ray_hitting_a_nearly_flat_vertex_is_resolved() {
    // Discriminant ~1e-16, well above relative roundoff in this geometry.
    let system = System::new(vec![Surface {
        radius: Some(1e9),
        ..plane(0.0, 1.5)
    }])
    .unwrap();
    let ray = Ray {
        id: 1,
        position: [-0.001, 0.0, -1e-11],
        direction: [1.0, 0.0, 1e-8],
    };
    let Outcome::Transmitted {
        position,
        direction,
    } = system.trace(&[ray])[0].outcome
    else {
        panic!("shallow ray lost")
    };
    near_vector(position, [0.0; 3]);
    near_vector(direction, [2.0 / 3.0, 0.0, 5.0_f64.sqrt() / 3.0]);
}

#[test]
fn midpoint_neighbors_change_aperture_and_axial_sphere_decisions() {
    // Squared integer heights one above and one below odd midpoint squares.
    let unit = 2_f64.powi(-58);
    let n = (1_u64 << 53) + 1;
    let (u, v) = ((3 * n - 4) / 5, (4 * n + 3) / 5);
    let a = (1_u64 << 27) + 2;
    let b = a * a / 2;
    let failed = |reason| Outcome::Failed { surface: 0, reason };
    for (x, y, edge, outside) in [(u, v, n - 1, true), (a, b, b, false)] {
        let (x, y, edge) = (x as f64 * unit, y as f64 * unit, edge as f64 * unit);
        let expected = if outside { edge.next_up() } else { edge };
        for xy in [[x, y], [-y, x], [-x, -y], [y, -x]] {
            let launch = |limit, radius| {
                let s = Surface {
                    vertex_z: 0.,
                    radius,
                    semi_diameter: limit,
                    n_after: 1.,
                };
                trace(&[s], &[xy]).unwrap()[0]
            };
            if outside {
                assert_eq!(launch(edge, None), failed(Failure::Clipped));
                assert_eq!(launch(edge, Some(edge)), failed(Failure::Miss));
            } else {
                assert!(matches!(launch(edge, None), Outcome::Transmitted { .. }));
                assert!(matches!(
                    launch(edge.next_up(), Some(edge.next_up())),
                    Outcome::Transmitted { .. }
                ));
            }
            assert_eq!(launch(expected, Some(expected)), failed(Failure::Grazing));
            for power in [-970, -700, 0, 700, 970] {
                let scale = 2_f64.powi(power);
                assert_eq!(
                    radial_distance(xy[0] * scale, xy[1] * scale),
                    expected * scale
                );
            }
        }
    }
}

#[test]
fn midpoint_ties_include_the_overflow_boundary() {
    for (m, rounded) in [
        (1_801_439_850_948_199_u64, 9_007_199_254_740_996_u64),
        (1_801_439_850_948_201, 9_007_199_254_741_004),
    ] {
        let step = 2_f64.powi(-58);
        assert_eq!(
            radial_distance((3 * m) as f64 * step, (4 * m) as f64 * step),
            rounded as f64 * step
        );
    }
    let x = 6_081_690_782_099_583. * 2_f64.powi(970);
    let y = 16_956_756_496_728_720. * 2_f64.powi(970);
    assert_eq!(radial_distance(x, y.next_down()), f64::MAX);
    assert_eq!(radial_distance(x, y), f64::INFINITY);
    assert_eq!(radial_distance(x, y.next_up()), f64::INFINITY);
}

#[test]
fn subnormal_midpoint_rounds_once() {
    // (t² + 1/2)² exceeds the exact squared height by 1/4 quantum².
    let t = (1_u64 << 26) - 1;
    let x = f64::from_bits(t * t);
    let y = f64::from_bits(t);
    assert_eq!(radial_distance(x, y), x);
    assert_eq!(radial_distance(y.next_up(), x), x.next_up());
}

#[test]
fn midpoint_tail_distinguishes_equality_from_rounding_up() {
    // The upper integer part of the squared radius equals the midpoint
    // square in both cases. Only the second smaller square leaves a tail.
    for extra in [0, 1] {
        let t = (1_u64 << 25) + extra;
        let a = ((1_u64 << 52) + 2 * t) as f64 * 2_f64.powi(-52);
        let b = ((1_u64 << 52) + t) as f64 * 2_f64.powi(-78);
        assert_eq!(radial_distance(a, b).to_bits(), a.to_bits() + extra);
    }
}

#[test]
fn approximate_oblique_contacts_cannot_decide_an_aperture_test() {
    let s = 1. / 1024.;
    for sign in [1., -1.] {
        // Radius 5, tangent height 3 and incidence parallel to
        // (±4, 0, 3). Move the ray a hair toward the axis. The
        // radial coordinate of the incident root decreases for
        // either sign, by order sqrt(delta) instead of delta.
        let trace = |aperture: f64, delta: f64| {
            let system = System::new(vec![Surface {
                radius: Some(sign * 5. * s),
                semi_diameter: aperture * s,
                ..plane(0., 1.)
            }])
            .unwrap();
            system.trace(&[Ray {
                id: 0,
                position: [(3. - sign * 4. - delta) * s, 0., (sign - 3.) * s],
                direction: [sign * 4., 0., 3.],
            }])[0]
                .outcome
        };
        for aperture in [3. - 1e-9, 3. + 1e-9] {
            assert_eq!(
                trace(aperture, 1e-14),
                Outcome::Failed {
                    surface: 0,
                    reason: Failure::Grazing
                }
            );
            assert!(matches!(trace(aperture, 1e-8), Outcome::Transmitted { .. }));
        }
        assert_eq!(
            trace(2., 1e-8),
            Outcome::Failed {
                surface: 0,
                reason: Failure::Clipped
            }
        );
    }
}

#[test]
fn an_uncertain_double_root_outside_the_segment_is_not_a_proven_miss() {
    // Both launches have a forward contact on the vertex cap. For R<0
    // the origin is inside the sphere, but already past closest approach.
    // For R>0 the ray crosses the equator inside the sphere, before
    // reaching closest approach on the far sheet.
    for (radius, position, direction) in [
        (-5., [3. - 1e-14, 0., -1.], [-4., 0., 3.]),
        (1., [1. + 1e-8 - 1e-15, 0., 0.], [-1e-8, 0., 1.]),
    ] {
        let system = System::new(vec![Surface {
            radius: Some(radius),
            semi_diameter: radius.abs(),
            ..plane(0., 1.)
        }])
        .unwrap();
        let ray = Ray {
            id: 0,
            position,
            direction,
        };
        assert_eq!(
            system.trace(&[ray])[0].outcome,
            Outcome::Failed {
                surface: 0,
                reason: Failure::Numerical
            }
        );
    }
}

#[test]
fn critical_incidence_is_independent_of_the_meridional_plane() {
    // For an axis-aligned plane the transmitted sine is n * sin(theta).
    // The critical angle for n = 1.5 is asin(2/3). Rotate in azimuth
    // and then tilt each plane toward +z to keep the transmitted ray forward.
    let critical = (2.0_f64 / 3.).asin();
    for i in 0..64 {
        let (s, c) = (std::f64::consts::TAU * i as f64 / 64.).sin_cos();
        for tilt in [0., 0.3_f64] {
            let (u, w) = tilt.sin_cos();
            let normal = [c * u, s * u, -w];
            let launch = |theta: f64| {
                let (r, z) = (theta - tilt).sin_cos();
                refract([c * r, s * r, z], normal, 1.5)
            };
            for a in [critical.next_down(), critical, critical.next_up()] {
                assert_eq!(launch(a), Err(Failure::CriticalAngle));
            }
            let theta = critical - 1e-8;
            let out = launch(theta).unwrap();
            let beta = (1.5 * theta.sin()).asin() - tilt;
            let expected = [c * beta.sin(), s * beta.sin(), beta.cos()];
            for k in 0..3 {
                assert!((out[k] - expected[k]).abs() < 1e-10);
            }
            assert_eq!(
                launch(critical + 1e-8),
                Err(Failure::TotalInternalReflection)
            );
        }
    }
}

#[test]
fn index_contrast_scales_the_uncertainty_in_the_projected_direction() {
    let axis = [0., 0., 1.];
    let normal = [0., 0., -1.];
    let shallow = unit([1., 0., 1e-12]).unwrap();
    assert_eq!(refract(shallow, normal, 1.), Ok(shallow));
    let into_glass = refract(shallow, normal, 2. / 3.).unwrap();
    near(into_glass[0], 2. / 3.);
    near(into_glass[2], 5_f64.sqrt() / 3.);
    assert_eq!(
        refract(shallow, normal, 1_f64.next_down()),
        Err(Failure::Numerical)
    );
    for ratio in [0., f64::INFINITY, f64::NAN] {
        assert_eq!(refract(axis, normal, ratio), Err(Failure::Numerical));
    }
    // A huge ratio can amplify directional roundoff beyond unity,
    // including when the local direction has rounded to the axis.
    assert_eq!(refract(axis, normal, 1e8), Ok(axis));
    assert_eq!(refract(axis, normal, 1e18), Err(Failure::Numerical));
    // Provenance from the original launch resolves the centred ray.
    let lens = [plane(0., 1e-18), plane(1., 1.)];
    assert_eq!(transmitted(&lens, [0., 0.]).1, axis);
    let tilted = unit([1., 2., 3.]).unwrap();
    assert_eq!(
        refract(tilted, tilted.map(|v| -v), 1e18),
        Err(Failure::Numerical)
    );
    let transmit = |x| refract(unit([x, 0., 1.]).unwrap(), normal, 1e8);
    assert_eq!(transmit(1e-8 + f64::EPSILON), Err(Failure::CriticalAngle));
    assert_eq!(transmit(1e-8 - f64::EPSILON), Err(Failure::CriticalAngle));
    assert!(transmit(1e-9).is_ok());
    assert_eq!(transmit(2e-8), Err(Failure::TotalInternalReflection));
    assert_eq!(
        refract([1e-18, 0., 1.], normal, 1e18),
        Err(Failure::Numerical)
    );
}

#[test]
fn rounded_normal_incidence_can_conceal_a_large_refracted_angle() {
    // The line misses the centre by 3 ulps of the launch z divided
    // by 5. Its sine of incidence is 3 ulps / 25. A rounded hit can
    // still coincide with [3,0,1], yielding exactly opposite vectors.
    let system = System::new(vec![Surface {
        radius: Some(5.),
        semi_diameter: 4.,
        ..plane(0., 1e-20)
    }])
    .unwrap();
    let ray = Ray {
        id: 0,
        position: [6., 0., (-3.0_f64).next_down()],
        direction: [-3., 0., 4.],
    };
    assert_eq!(
        system.trace(&[ray])[0].outcome,
        Outcome::Failed {
            surface: 0,
            reason: Failure::Numerical
        }
    );
}

#[test]
fn a_rounded_axial_exit_is_not_proof_of_normal_incidence() {
    // Solve the first intersection and Snell refraction using the
    // exact binary64 inputs in high precision. The transverse exit
    // is 2.42848e-17. Multiplying by 1.5e20 at the plane exceeds 1,
    // even if that exit has rounded all the way to the axis.
    let system = System::new(vec![
        Surface {
            radius: Some(1.),
            semi_diameter: 0.75,
            ..plane(0., 1.5)
        },
        Surface {
            semi_diameter: 0.75,
            ..plane(1., 1e-20)
        },
    ])
    .unwrap();
    let ray = Ray {
        id: 0,
        position: [0.11858737886574489, 0., -1.],
        direction: [0.33635023430608757, 0., 1.],
    };
    assert_eq!(
        system.trace(&[ray])[0].outcome,
        Outcome::Failed {
            surface: 1,
            reason: Failure::Numerical,
        }
    );
}
