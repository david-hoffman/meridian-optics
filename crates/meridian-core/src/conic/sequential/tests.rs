use super::*;
use crate::optical_path;

fn surface(r: Option<f64>, k: f64, even: [f64; 2], aperture: f64) -> Surface {
    Surface {
        base: crate::Surface {
            vertex_z: 0.,
            radius: r,
            semi_diameter: aperture,
            n_after: 1.5,
        },
        k,
        even,
    }
}

fn ray(position: Vector, direction: Vector) -> Ray {
    Ray {
        id: 73,
        position,
        direction,
    }
}

fn trace(lens: &System, ray: Ray) -> Trace {
    lens.trace_batch(&[ray], &AtomicBool::new(false))
        .unwrap()
        .remove(0)
}

fn close(x: f64, expected: f64) {
    // W04 controls, in metres or direction cosines.
    assert!((x - expected).abs() <= 1e-12, "{x} vs {expected}");
}

fn components(actual: Vector, expected: Vector) {
    for (x, y) in actual.into_iter().zip(expected) {
        close(x, y);
    }
}

#[test]
fn ellipsoid_has_equal_optical_path_across_the_clear_aperture() {
    let mut ellipsoid = surface(Some(0.005), -0.64, [0.; 2], 0.006);
    ellipsoid.base.n_after = 1.25;
    let lens = System::new(vec![ellipsoid], -0.001, 0.025).unwrap();
    for i in 0..=60 {
        let launch = ray([0., f64::from(i) / 10000., -0.001], [0., 0., 1.]);
        let hit = trace(&lens, launch).detector.unwrap();
        components(hit.position_m, [0., 0., 0.025]);
        close(hit.optical_path_m, 0.03225);
    }
    let launch = ray([0.003, 0.004, -0.001], [0., 0., 1.]);
    let path = trace(&lens, launch).path;
    components(path[0].position, [0.003, 0.004, 0.025 / 9.]);
    components(
        path[0].direction.unwrap(),
        [-27., -36., 200.].map(|v| v / 205.),
    );
}

#[test]
fn skew_ray_through_two_aspheres_matches_decimal_sag_and_refraction() {
    // W01 independent 80-digit trace. Units here are m.
    let front = surface(Some(0.020), -1., [1e5, -8e8], 0.006);
    let mut rear = surface(Some(-0.030), 0.5, [3e3, -1e7], 0.006);
    rear.base.vertex_z = 0.004;
    rear.base.n_after = 1.;
    let lens = System::new(vec![front, rear], -0.003, 0.026).unwrap();
    let launch = ray([0.003, 0.004, -0.003], [0.05, -0.03, 1.]);
    let result = trace(&lens, launch);
    assert_eq!(result.id, 73);
    assert_eq!(result.path.len(), 2);
    let [front, rear] = [&result.path[0], &result.path[1]];
    assert_eq!((front.surface, rear.surface), (0, 1));
    components(
        front.position,
        [
            0.003184130711586385,
            0.003889521573048169,
            0.000682614231727696,
        ],
    );
    components(
        lens.surfaces[0].normal_at(front.position).unwrap(),
        [0.1745950172752055, 0.2132736208873459, -0.9612652821028498],
    );
    components(
        front.direction.unwrap(),
        [
            -0.02661798430544936,
            -0.09312957081415055,
            0.9952981291811449,
        ],
    );
    components(
        rear.position,
        [
            0.003105593819500481,
            0.00361474092215042,
            0.003619261156896941,
        ],
    );
    let [x, y, z] = rear.position;
    components(
        lens.surfaces[1].normal_at([x, y, z - 0.004]).unwrap(),
        [
            -0.1034572229709097,
            -0.1204185348440509,
            -0.9873175676960071,
        ],
    );
    components(
        rear.direction.unwrap(),
        [-0.0942370862606288, -0.202908346137329, 0.9746525404680997],
    );
    let arrival = result.detector.unwrap();
    components(
        arrival.position_m,
        [0.000941647664985596, -0.001044600243476136, 0.026],
    );
    close(arrival.optical_path_m, 0.03107743635778833);
    let limited = trace(&lens.with_split_budget(0), launch);
    assert!(limited.path.is_empty());
    assert!(matches!(
        limited.detector,
        Err(Stop::Unresolved {
            surface: 0,
            splits: 0,
            ..
        })
    ));
}

#[test]
fn planes_and_signed_sphere_limits_keep_the_scalar_path() {
    for radius in [None, Some(0.005), Some(-0.005)] {
        let s = surface(radius, 0., [0.; 2], 0.004);
        let lens = System::new(vec![s], -0.012, 0.025).unwrap();
        let legacy = crate::System::new(vec![s.base]).unwrap();
        for direction in [[0., 0., 1.], [-0.1, 0.08, 1.]] {
            let r = ray([0.003, 0., -0.012], direction);
            let control = optical_path::trace(&legacy, r, 0.025).unwrap();
            let result = trace(&lens, r);
            assert_eq!(result.path, control.ray.path);
            assert_eq!(result.detector.unwrap(), control.detector.unwrap());
        }
    }
}

#[test]
fn reject_invalid_domain_and_interior_crossings_before_tracing() {
    let rim = surface(Some(10.), 3., [0.; 2], 5_f64.next_up());
    assert_eq!(
        System::new(vec![rim], -1., 3.).unwrap_err(),
        InvalidSystem::Clearance(clearance::Issue::Invalid {
            index: 1,
            reason: Error::OutsideDomain
        })
    );
    let hump = surface(None, 0., [0.25, -0.0625], 2.);
    let mut stop = surface(None, 0., [0.; 2], 0.75);
    stop.base.vertex_z = 0.25;
    assert!(matches!(
        System::new(vec![hump, stop], -1., 0.5),
        Err(InvalidSystem::Clearance(clearance::Issue::Conflict {
            first: 1,
            second: 3,
            ..
        }))
    ));
    let trough = surface(None, 0., [-0.25, 0.0625], 2.);
    assert!(matches!(
        System::new(vec![trough], -0.5, 1.),
        Err(InvalidSystem::Clearance(clearance::Issue::Conflict {
            first: 0,
            second: 1,
            ..
        }))
    ));
    let mut invalid = hump;
    invalid.base.n_after = f64::NAN;
    assert_eq!(
        System::new(vec![invalid], -1., 1.).unwrap_err(),
        InvalidSystem::Index { surface: 0 }
    );
}

#[test]
fn distinguish_clipping_grazing_oblique_rim_and_miss() {
    for (radius, reason) in [(4., Failure::Clipped), (5., Failure::Grazing)] {
        let face = surface(Some(10.), 3., [0.; 2], radius);
        let system = System::new(vec![face], -0.5, 3.).unwrap();
        let result = trace(&system, ray([5., 0., -0.5], [0., 0., 1.]));
        assert_eq!(result.detector, Err(Stop::Failed { surface: 0, reason }));
        assert_eq!(result.path[0].position, [5., 0., 2.5]);
        assert_eq!(result.path[0].direction, None);
        let miss = trace(&system, ray([6., 0., -0.5], [0., 0., 1.]));
        assert_eq!(
            miss.detector,
            Err(Stop::Failed {
                surface: 0,
                reason: Failure::Miss
            })
        );
        assert!(miss.path.is_empty());
        let oblique = trace(&system, ray([8., 0., -0.5], [-1., 0., 1.]));
        components(oblique.path[0].position, [5., 0., 2.5]);
        assert_eq!(oblique.detector.is_ok(), radius == 5.);
    }
}

#[test]
fn total_internal_reflection_retains_the_second_hit() {
    let mut plane = surface(None, 0., [0.; 2], 0.006);
    plane.base.vertex_z = -0.0005;
    let mut ellipsoid = surface(Some(0.005), -0.64, [0.; 2], 0.006);
    ellipsoid.base.n_after = 1.;
    let lens = System::new(vec![plane, ellipsoid], -0.001, 0.025).unwrap();
    let result = trace(&lens, ray([0.003, 0.004, -0.001], [0., 0., 1.]));
    assert_eq!(
        result.detector,
        Err(Stop::Failed {
            surface: 1,
            reason: Failure::TotalInternalReflection
        })
    );
    assert_eq!(result.path.len(), 2);
    assert_eq!(result.path[1].direction, None);
    components(result.path[1].position, [0.003, 0.004, 0.025 / 9.]);

    // The exact sine of incidence is 5 / sqrt(41). At the critical
    // index ratio, rounding may hide which side of the transition applies.
    plane.base.n_after = 41_f64.sqrt() / 5.;
    let lens = System::new(vec![plane, ellipsoid], -0.001, 0.025).unwrap();
    let result = trace(&lens, ray([0.003, 0.004, -0.001], [0., 0., 1.]));
    assert_eq!(
        result.detector,
        Err(Stop::Failed {
            surface: 1,
            reason: Failure::CriticalAngle
        })
    );
    assert_eq!(result.path[1].direction, None);
}

#[test]
fn first_polynomial_contact_and_a_bounded_search_with_following_rays() {
    let mut hump = surface(None, 0., [0.25, -0.0625], 2.);
    hump.base.n_after = 1.;
    let lens = System::new(vec![hump], -0.0625, 1.).unwrap();
    let incoming = ray([0., 0., -0.0625], [0., 4., 1.]);
    let result = trace(&lens, incoming);
    close(result.path[0].position[1], 0.2541016883650524);
    close(result.detector.unwrap().position_m[1], 4.25);
    let limited = lens.with_split_budget(8);
    let rays = [
        incoming,
        Ray {
            id: 99,
            ..ray([0., 0., 0.], [0., 0., 1.])
        },
        Ray {
            id: 4,
            ..ray([0., 0., -0.0625], [0., 0., 1.])
        },
    ];
    let batch = limited.trace_batch(&rays, &AtomicBool::new(false)).unwrap();
    assert_eq!(
        batch.iter().map(|r| r.id).collect::<Vec<_>>(),
        vec![73, 99, 4]
    );
    assert!(batch[0].path.is_empty());
    let Err(Stop::Unresolved {
        surface: 0,
        distance_m: [lo, hi],
        splits: 8,
    }) = batch[0].detector
    else {
        panic!("{:?}", batch[0]);
    };
    let expected = 0.2541016883650524 * 17_f64.sqrt() / 4.;
    assert!(lo <= expected && hi >= expected && hi.is_finite());
    assert_eq!(
        batch[1].detector,
        Err(Stop::Failed {
            surface: 0,
            reason: Failure::InvalidInput
        })
    );
    close(batch[2].detector.unwrap().optical_path_m, 1.0625);
    assert_eq!(
        limited.trace_batch(&rays, &AtomicBool::new(true)),
        Err(Cancelled)
    );
}
