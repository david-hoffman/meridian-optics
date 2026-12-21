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

/// G07. Compare the host generator with fixed inputs independently of GPU guard decisions.
#[test]
fn replay_inputs() {
    use meridian_core::{Backend, Cpu, Paths};

    fn bits(x: f64) -> String {
        format!("{:016x}", x.to_bits())
    }
    let case = Case::new(corpus::Scene::Train, 1024);
    for (i, surface) in case.system.surfaces().iter().enumerate() {
        println!(
            "G07 surface {} {} {} {} {}",
            i + 1,
            bits(surface.vertex_z),
            surface.radius.map_or_else(|| "plane".into(), bits),
            bits(surface.semi_diameter),
            bits(surface.n_after),
        );
    }
    let rows = include_str!("../g07-launches.txt").lines();
    assert_eq!(rows.clone().count(), 12);
    for line in rows {
        let mut fields = line.split_whitespace();
        let index: usize = fields.next().unwrap().parse().unwrap();
        let mut word = || f64::from_bits(u64::from_str_radix(fields.next().unwrap(), 16).unwrap());
        let native = case.pupil.rays[index];
        let fixed = Ray {
            id: index as u64,
            position: [word(), word(), word()],
            direction: [word(), word(), word()],
        };
        assert_eq!(fields.next(), None);
        assert_eq!(native.id, fixed.id);
        // A separate evaluation for diagnosis, outside the production sampler.
        let theta = std::f64::consts::TAU * (index % 1024) as f64 / 1024.0;
        let rho = 0.005 * (((index / 1024) as f64 + 0.5) / 1024.0).sqrt();
        let (_, cos) = theta.sin_cos();
        println!(
            "G07-angle {index} cos={} raw_x={} selected_x={}",
            bits(cos),
            bits(rho * cos),
            bits(native.position[0]),
        );
        let pair = [native, fixed];
        let results = Cpu
            .trace_batch(&case.system, &pair, Paths::All, &AtomicBool::new(false))
            .unwrap();
        assert_eq!(results.len(), pair.len());
        assert!(same_status(&results[0], &results[1]));
        for ((kind, ray), result) in ["native", "fixed"].into_iter().zip(pair).zip(results) {
            assert_eq!(result.id, ray.id);
            let hit = result.path.last().unwrap();
            assert_eq!(hit.surface, 9);
            let outcome = match result.outcome {
                Outcome::Transmitted { .. } => "transmitted",
                Outcome::Failed {
                    surface: 9,
                    reason: Failure::Clipped,
                } => "Clipped@S10",
                other => panic!("unexpected result for launch {index}: {other:?}"),
            };
            println!(
                "G07 {kind} {index} {} {} {outcome} {}",
                ray.position.map(bits).join(" "),
                ray.direction.map(bits).join(" "),
                hit.position.map(bits).join(" "),
            );
        }
    }
}

/// G06. A separate replay, with no timing or fixed device-specific retry count.
#[test]
#[ignore = "requires a Vulkan or Metal adapter, software allowed"]
fn retry_evidence() {
    use meridian_core::{Backend, Cpu, Paths};

    let case = Case::new(corpus::Scene::Train, 1024);
    let rays = &case.pupil.rays;
    let job = Job {
        revision: 1,
        latest: &AtomicU64::new(1),
        cancel: &AtomicBool::new(false),
    };
    let device = Device::open(true).unwrap();
    println!(
        "G06 {} n={} adapter={:?}",
        case.name,
        rays.len(),
        device.info
    );
    let p = Probe(Ok(device)).trace(&job, &case.system, rays).unwrap();
    assert_eq!(p.fallback, None);
    assert_eq!(p.chunks, rays.len().div_ceil(CAPACITY));
    assert_eq!(p.results.len(), rays.len());
    assert!(p.retries.len() < rays.len());
    let full = case.system.trace(rays);
    assert!(p.results.iter().zip(&full).all(|(a, b)| same_status(a, b)));
    let mut counts = [0; wire::RETRIES.len()];
    let mut transmitted = 0;
    let mut previous = None;
    for (number, retry) in p.retries.iter().enumerate() {
        let i = retry.index;
        assert!(previous.is_none_or(|last| last < i));
        previous = Some(i);
        assert_eq!(retry.id, rays[i].id);
        assert_eq!(p.results[i], full[i]);
        counts[retry.reason] += 1;
        let replay = Cpu
            .trace_batch(&case.system, &rays[i..=i], Paths::All, job.cancel)
            .unwrap();
        let result = &replay[0];
        assert_eq!(result.id, retry.id);
        assert_eq!(result.outcome, full[i].outcome);
        if matches!(result.outcome, Outcome::Transmitted { .. }) {
            transmitted += 1;
        }
        if number < 32 {
            // A guarded surface need not be the final CPU interaction.
            let hit = retry
                .surface
                .and_then(|s| result.path.iter().find(|h| h.surface == s));
            let point = hit.map(|h| h.position);
            let guard = retry
                .surface
                .map_or_else(|| "input".into(), |s| format!("S{}", s + 1));
            let outcome = match result.outcome {
                Outcome::Transmitted { .. } => "transmitted".into(),
                Outcome::Failed { surface, reason } => format!("{reason:?}@S{}", surface + 1),
            };
            println!(
                "G06 launch={i} id={} reason={} guard={guard} cpu={outcome} hit_m={point:?}",
                retry.id,
                wire::RETRIES[retry.reason]
            );
        }
    }
    assert_eq!(counts, p.deferred);
    println!(
        "G06 checked={} transmitted={transmitted} failed={} printed={}",
        p.retries.len(),
        p.retries.len() - transmitted,
        p.retries.len().min(32)
    );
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
    inputs[CAPACITY + 1].position[0] = 0.01;
    inputs[CAPACITY + 64].position[2] = 0.01;
    let p = check(vec![plane], &inputs);
    assert_eq!(p.deferred, [2, 0, 3, 0, 0]);
    // The same chunk-local slot can represent an invalid input in the
    // first chunk and a transmitted rim hit in the second.
    assert_eq!(
        p.retries
            .iter()
            .map(|r| (r.index, r.surface, r.reason))
            .collect::<Vec<_>>(),
        [
            (1, None, 0),
            (2, None, 0),
            (3, Some(0), 2),
            (4, Some(0), 2),
            (CAPACITY + 1, Some(0), 2),
        ]
    );
    let reference = System::new(vec![plane]).unwrap().trace(&inputs);
    for retry in &p.retries {
        assert_eq!(retry.id, u64::MAX - retry.index as u64);
        assert_eq!(p.results[retry.index], reference[retry.index]);
    }
    assert!(matches!(p.results[3].outcome, Outcome::Transmitted { .. }));
    assert_eq!(
        p.results[4].outcome,
        Outcome::Failed {
            surface: 0,
            reason: Failure::Clipped
        }
    );
    // S1 passes cleanly. At S2 the exact boundary and its outer
    // neighbour collapse to the same f32 value but require distinct results.
    let rear = Surface {
        vertex_z: 0.001,
        semi_diameter: 0.005,
        ..plane
    };
    let pair = [sample(0.005), sample(0.005_f64.next_up())];
    let p = check(vec![plane, rear], &pair);
    assert_eq!(p.deferred, [0, 0, 2, 0, 0]);
    assert_eq!(p.retries.len(), 2);
    assert!(p.retries.iter().all(|r| r.surface == Some(1)));
    assert!(matches!(p.results[0].outcome, Outcome::Transmitted { .. }));
    assert_eq!(
        p.results[1].outcome,
        Outcome::Failed {
            surface: 1,
            reason: Failure::Clipped
        }
    );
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
    // Only the CPU can label the ambiguous critical angle. The
    // shader must return a retry, never a provisional physical loss.
    assert_eq!(
        r.results[1].outcome,
        Outcome::Failed {
            surface: 1,
            reason: Failure::CriticalAngle
        }
    );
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
