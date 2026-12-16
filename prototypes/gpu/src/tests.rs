use super::*;
use meridian_core::{Failure, Ray, Surface, System};
use wire::{CAPACITY, MAX_SURFACES};

fn sample(x: f64) -> Ray {
    Ray {
        id: x.to_bits(),
        position: [x, 0.0, -0.001],
        direction: [0.0, 0.0, 1.0],
    }
}

#[test]
fn unsupported_models_are_rejected_before_upload() {
    let planes = (0..=MAX_SURFACES)
        .map(|i| Surface {
            vertex_z: i as f64 * 0.001,
            radius: None,
            semi_diameter: 0.01,
            n_after: 1.0,
        })
        .collect();
    assert!(wire::surfaces(&System::new(planes).unwrap()).is_err());
    let distant = Surface {
        vertex_z: 2.0f64.powi(45),
        radius: Some(0.05),
        semi_diameter: 0.01,
        n_after: 1.0,
    };
    assert_eq!(distant.z_at(0.005), distant.vertex_z);
    assert!(wire::surfaces(&System::new(vec![distant]).unwrap()).is_err());
}

#[test]
#[ignore = "requires a Vulkan or Metal adapter, software allowed"]
fn boundary_parity_retries_and_partial_chunks() {
    let mut probe = Probe(Ok(Device::open(true).unwrap()));
    let job = Job {
        revision: 45,
        latest: &AtomicU64::new(45),
        cancel: &AtomicBool::new(false),
    };
    let mut check = |surfaces: Vec<Surface>, rays: &[Ray]| {
        let system = System::new(surfaces).unwrap();
        let preview = probe.trace(&job, &system, rays).unwrap();
        assert_eq!(preview.fallback, None);
        assert_eq!(preview.results.len(), rays.len());
        assert_eq!(preview.chunks, rays.len().div_ceil(CAPACITY));
        let cpu = system.trace(rays);
        for (r, d) in cpu.iter().zip(&preview.results) {
            assert!(same_status(r, d), "{r:?} vs {d:?}");
            if let (
                Outcome::Transmitted {
                    position: p,
                    direction: a,
                },
                Outcome::Transmitted {
                    position: q,
                    direction: b,
                },
            ) = (r.outcome, d.outcome)
            {
                for i in 0..3 {
                    assert!((p[i] - q[i]).abs() < 1e-7);
                    assert!((a[i] - b[i]).abs() < 1e-6);
                }
            }
        }
        preview
    };
    let plane = Surface {
        vertex_z: 0.0,
        radius: None,
        semi_diameter: 0.01,
        n_after: 1.0,
    };
    let mut inputs = vec![sample(0.0); CAPACITY + 65];
    for (i, ray) in inputs.iter_mut().enumerate() {
        ray.id = u64::MAX - i as u64;
    }
    inputs[1].position[0] = f64::NAN;
    inputs[2].direction[2] = -1.0;
    inputs[3].position[0] = 0.01;
    inputs[4].position[0] = 0.01_f64.next_up();
    inputs[CAPACITY].position[0] = 0.011;
    inputs[CAPACITY + 64].position[2] = 0.01;
    let p = check(vec![plane], &inputs);
    assert_eq!(p.deferred, [2, 0, 2, 0, 0]);
    let tiny = Surface {
        semi_diameter: 1e-6,
        ..plane
    };
    let oblique = Ray {
        id: 13,
        position: [1.2000010000001, 0., -1.6],
        direction: [-3., 0., 4.],
    };
    let p = check(vec![tiny], &[oblique]);
    assert_eq!(p.deferred[2], 1);
    assert_eq!(
        p.results[0].outcome,
        Outcome::Failed {
            surface: 0,
            reason: Failure::Clipped,
        }
    );
    // Carry the larger scale through intermediate interfaces.
    let p = check(
        vec![
            Surface {
                semi_diameter: 1.0,
                ..plane
            },
            Surface {
                vertex_z: 1e-6,
                ..tiny
            },
        ],
        &[Ray {
            position: [1.200000995, 0., -1.599999],
            ..oblique
        }],
    );
    assert_eq!(p.deferred[2], 1);
    assert!(matches!(p.results[0].outcome, Outcome::Transmitted { .. }));
    let sphere = Surface {
        radius: Some(0.01),
        ..plane
    };
    let r = check(vec![sphere], &[sample(0.01), sample(0.0101), sample(0.007)]);
    assert_eq!(r.deferred[1], 1);
    assert_eq!(
        r.results[0].outcome,
        Outcome::Failed {
            surface: 0,
            reason: Failure::Grazing
        }
    );
    let lens = vec![
        Surface {
            n_after: 1.5,
            ..plane
        },
        Surface {
            radius: Some(-0.01),
            vertex_z: 0.020,
            ..plane
        },
    ];
    let rays = [sample(0.006), sample(0.01 / 1.5), sample(0.008)];
    let r = check(lens, &rays);
    assert_eq!(r.deferred[3], 1);
    assert_eq!(
        r.results[2].outcome,
        Outcome::Failed {
            surface: 1,
            reason: Failure::TotalInternalReflection
        }
    );
    // A tilted ray near a small cap's critical angle. The local
    // normal and index ratio both amplify angular error.
    let high_contrast = check(
        vec![Surface {
            radius: Some(0.001),
            semi_diameter: 0.001,
            n_after: 0.25,
            ..plane
        }],
        &[Ray {
            position: [-0.016678121871409532, 0., -0.095],
            direction: [0.17369384765625, 0., 0.984799699068987],
            ..sample(0.)
        }],
    );
    assert_eq!(high_contrast.deferred[3], 1);
    assert!(matches!(
        high_contrast.results[0].outcome,
        Outcome::Transmitted { .. }
    ));
    let skew = Ray {
        direction: [0.05, -0.15, 1.0],
        ..sample(0.003)
    };
    check(
        vec![Surface {
            radius: Some(-1e8),
            n_after: 1.5,
            ..plane
        }],
        &[skew],
    );
    // Local z survives translation to a distant global coordinate frame.
    let shift = 1e4;
    let distant = Ray {
        position: [0.003, 0.0, shift - 0.001],
        ..skew
    };
    check(
        vec![Surface {
            vertex_z: shift,
            radius: Some(0.1),
            ..plane
        }],
        &[distant],
    );
}
