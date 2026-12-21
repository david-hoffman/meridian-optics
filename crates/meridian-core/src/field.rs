//! I02. Aim a local family of forward rays at one centered stop.
//! See docs/field.md for conventions, solver limits and sampling.

use crate::{
    Failure, Outcome, Ray, Surface, System, batch, first_order, intersect, radial_distance, unit,
};
use std::{f64::consts::FRAC_PI_2, fmt};

/// Object coordinates are absolute. Positive field angles point toward +x or +y.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Field {
    /// Projected angles. Incident slopes are tan(ax), tan(ay).
    Infinite {
        angles_rad: [f64; 2],
        launch_z_m: f64,
    },
    Finite {
        object_m: [f64; 3],
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pupil {
    /// Absolute z measured along +z, including for virtual images.
    pub z_m: f64,
    pub radius_m: f64,
}

/// Paraxial images of the stop. None means at infinity within resolution.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pupils {
    pub entrance: Option<Pupil>,
    pub exit: Option<Pupil>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AimError {
    InvalidStop,
    InvalidField,
    InvalidTarget,
    Singular,
    Numerical,
    Trace { surface: usize, reason: Failure },
    NoConvergence { iterations: usize, residual_m: f64 },
}

impl fmt::Display for AimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStop => f.write_str("stop index outside system"),
            Self::InvalidField => {
                f.write_str("expected a finite forward field launched before all surfaces")
            }
            Self::InvalidTarget => f.write_str("expected a finite point within the stop aperture"),
            Self::Singular => f.write_str("singular field-to-stop map"),
            Self::Numerical => f.write_str("aiming or pupil calculation outside numerical range"),
            Self::Trace { surface, reason } => {
                write!(f, "trial ray failed at surface {surface} ({reason:?})")
            }
            Self::NoConvergence {
                iterations,
                residual_m,
            } => write!(
                f,
                "aiming stalled after {iterations} steps with residual {residual_m} m"
            ),
        }
    }
}

impl std::error::Error for AimError {}

// A contiguous subtrain of the validated system retains its geometry.
fn transfer(surfaces: &[Surface]) -> Result<[[f64; 2]; 2], AimError> {
    let subtrain = System {
        surfaces: surfaces.into(),
    };
    first_order::analyze(&subtrain, 1.0)
        .map(|result| result.matrix)
        .map_err(|_| AimError::Numerical)
}

const RESOLUTION: f64 = 32.0 * f64::EPSILON;

/// Image the stop through the preceding and following optics in reduced
/// coordinates. The aperture belongs to surface `stop` (zero-based).
pub fn pupils(system: &System, stop: usize) -> Result<Pupils, AimError> {
    let s = system.surfaces();
    let aperture = s.get(stop).ok_or(AimError::InvalidStop)?.semi_diameter;
    let [[a, b], _] = transfer(&s[..=stop])?;
    // Refraction at the stop changes neither A,B of the prefix nor B,D of
    // the suffix. The incident medium of the whole system is air.
    Ok(Pupils {
        entrance: image(s[0].vertex_z, b, a, aperture)?.map(|(p, _)| p),
        exit: exit_image(system, stop)?.map(|(p, _)| p),
    })
}

pub(crate) fn exit_image(system: &System, stop: usize) -> Result<Option<(Pupil, f64)>, AimError> {
    let s = system.surfaces();
    let aperture = s.get(stop).ok_or(AimError::InvalidStop)?.semi_diameter;
    let [[_, b], [_, d]] = transfer(&s[stop..])?;
    let back = s[s.len() - 1];
    image(back.vertex_z, -back.n_after * b, d, aperture)
}

// Preserve the vertex-relative gap for phase calculations. Subtracting a
// large absolute vertex coordinate again can erase a small displacement.
fn image(z: f64, offset: f64, denom: f64, aperture: f64) -> Result<Option<(Pupil, f64)>, AimError> {
    if denom.abs() <= RESOLUTION {
        return Ok(None);
    }
    let gap = offset / denom;
    let z_m = z + gap;
    let radius_m = aperture / denom.abs();
    if !z_m.is_finite() || !radius_m.is_finite() || radius_m == 0.0 {
        return Err(AimError::Numerical);
    }
    Ok(Some((Pupil { z_m, radius_m }, gap)))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AimedRay {
    pub ray: Ray,
    /// Mathematical hit with upstream clear apertures extended. Even an
    /// aimed ray may be vignetted. Use outcome to check physical transmission.
    pub stop_hit_m: [f64; 3],
    pub residual_m: f64,
    pub iterations: usize,
    /// Full physical trace including all clear apertures.
    pub outcome: Outcome,
}

/// Aim a single ray. Reuse [`Aimer`] for multiple samples of a field.
pub fn aim(
    system: &System,
    stop: usize,
    field: Field,
    target_m: [f64; 2],
    id: u64,
) -> Result<AimedRay, AimError> {
    Aimer::new(system, stop, field)?.aim(target_m, id)
}

const MAX_STEPS: usize = 20;

/// Prepared paraxial seed and trial geometry for a single object field.
///
/// ```
/// use meridian_core::{Outcome, System, field::{Aimer, Field}, singlet};
///
/// let lens = System::new(singlet().to_vec())?;
/// let field = Field::Infinite { angles_rad: [0.0, 0.03], launch_z_m: -0.001 };
/// let job = Aimer::new(&lens, 1, field)?;
/// let chief = job.aim([0.0, 0.0], 91)?;
/// assert!(chief.residual_m <= 2e-14);
/// assert!(matches!(chief.outcome, Outcome::Transmitted { .. }));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct Aimer<'a> {
    system: &'a System,
    prefix: Vec<Surface>,
    stop: Surface,
    field: Field,
    slope: [f64; 2],
    scale: f64,
    offset: [f64; 2],
}

#[derive(Clone, Copy)]
struct Trial {
    ray: Ray,
    hit: [f64; 3],
}

impl Trial {
    fn residual(self, goal: [f64; 3]) -> f64 {
        let [x, y, z] = self.hit;
        (x - goal[0]).hypot(y - goal[1]).hypot(z - goal[2])
    }
}

impl<'a> Aimer<'a> {
    pub fn new(system: &'a System, stop: usize, field: Field) -> Result<Self, AimError> {
        let s = system.surfaces();
        let aperture = *s.get(stop).ok_or(AimError::InvalidStop)?;
        let [[a, b], _] = transfer(&s[..=stop])?;
        // u is the unbent intersection with the plane of the first vertex.
        // Paraxial stop height = A u + B incident_slope = scale u + offset.
        let (launch_z, slope, scale, offset) = match field {
            Field::Infinite {
                angles_rad,
                launch_z_m,
            } => {
                if !angles_rad.iter().all(|t| t.abs() < FRAC_PI_2) {
                    return Err(AimError::InvalidField);
                }
                let slope = angles_rad.map(f64::tan);
                (launch_z_m, slope, a, slope.map(|v| b * v))
            }
            Field::Finite {
                object_m: [x, y, z],
            } => {
                if !x.is_finite() || !y.is_finite() {
                    return Err(AimError::InvalidField);
                }
                let ratio = b / (s[0].vertex_z - z);
                (z, [0.0; 2], a + ratio, [-ratio * x, -ratio * y])
            }
        };
        if !launch_z.is_finite()
            || s.iter()
                .any(|p| launch_z >= p.vertex_z.min(p.z_at(p.semi_diameter)))
        {
            return Err(AimError::InvalidField);
        }
        if !scale.is_finite() || !offset.into_iter().all(f64::is_finite) {
            return Err(AimError::Numerical);
        }
        if scale.abs() <= RESOLUTION * a.abs().max(1.0) {
            return Err(AimError::Singular);
        }
        let mut prefix = s[..stop].to_vec();
        for p in &mut prefix {
            p.semi_diameter = p.radius.map_or(f64::MAX, f64::abs);
        }
        Ok(Self {
            system,
            prefix,
            stop: aperture,
            field,
            slope,
            scale,
            offset,
        })
    }

    /// Pairs of (sample ID, `[x, y]` in metres). Errors keep their input slots.
    pub fn aim_batch(&self, targets: &[(u64, [f64; 2])]) -> Vec<Result<AimedRay, AimError>> {
        targets.iter().map(|&(id, xy)| self.aim(xy, id)).collect()
    }

    /// Aim at absolute transverse coordinates on the stop's actual cap.
    pub fn aim(&self, target_m: [f64; 2], id: u64) -> Result<AimedRay, AimError> {
        self.solve(target_m, id, MAX_STEPS)
    }

    fn solve(&self, target: [f64; 2], id: u64, limit: usize) -> Result<AimedRay, AimError> {
        let radius = self.stop.semi_diameter;
        let h = radial_distance(target[0], target[1]);
        if !h.is_finite() || h > radius {
            return Err(AimError::InvalidTarget);
        }
        let requested = [target[0], target[1], self.stop.z_at(h)];
        let tol = (2e-12 * radius).min(1e-13);
        let mut goal = requested;
        let mut u = std::array::from_fn(|k| (goal[k] - self.offset[k]) / self.scale);
        // With no preceding optics the direct line to the sag is exact.
        if self.prefix.is_empty() {
            let v = self.stop.vertex_z;
            u = match self.field {
                Field::Infinite { .. } => {
                    std::array::from_fn(|k| self.slope[k].mul_add(v - goal[2], goal[k]))
                }
                Field::Finite { object_m: p } => std::array::from_fn(|k| {
                    p[k] + (goal[k] - p[k]) * ((v - p[2]) / (goal[2] - p[2]))
                }),
            };
        }
        let mut trial = self.trial(u, id)?;
        let mut iterations = 0;
        loop {
            let residual_m = trial.residual(requested);
            if residual_m <= tol && radial_distance(trial.hit[0], trial.hit[1]) <= radius {
                return Ok(AimedRay {
                    ray: trial.ray,
                    stop_hit_m: trial.hit,
                    residual_m,
                    iterations,
                    outcome: batch::trace_one(self.system.surfaces(), trial.ray, None),
                });
            }
            // A mathematical rim hit can land outside the aperture after
            // rounding. Correct only an actual overshoot, then recheck the
            // physical aperture and residual against the original request.
            if residual_m <= tol && h > 0.0 && goal == requested {
                let cosine = self
                    .stop
                    .radius
                    .map_or(1.0, |r| (1.0 - (h / r).powi(2)).sqrt());
                let inset = 0.25 * tol * cosine;
                let [x, y] = target.map(|v| v * (1.0 - inset / h));
                goal = [x, y, self.stop.z_at(radial_distance(x, y))];
            }
            let error = trial.residual(goal);
            let stalled = AimError::NoConvergence {
                iterations,
                residual_m,
            };
            if iterations >= limit {
                return Err(stalled);
            }
            let step = self.step(u, trial, goal)?;
            // A step may leave the cap or reach TIR. Backtrack until the
            // actual three-dimensional miss distance strictly decreases.
            let mut factor = 1.0;
            let mut accepted = None;
            for _ in 0..12 {
                let next = std::array::from_fn(|k| u[k] + factor * step[k]);
                if let Ok(candidate) = self.trial(next, id)
                    && candidate.residual(goal) < error
                {
                    accepted = Some((next, candidate));
                    break;
                }
                factor *= 0.5;
            }
            (u, trial) = accepted.ok_or(stalled)?;
            iterations += 1;
        }
    }

    fn trial(&self, u: [f64; 2], id: u64) -> Result<Trial, AimError> {
        let z = self.system.surfaces()[0].vertex_z;
        let (position, d) = match self.field {
            Field::Infinite { launch_z_m, .. } => {
                let [x, y] = self.slope;
                let dz = launch_z_m - z;
                (
                    [x.mul_add(dz, u[0]), y.mul_add(dz, u[1]), launch_z_m],
                    [x, y, 1.0],
                )
            }
            Field::Finite { object_m: p } => (p, [u[0] - p[0], u[1] - p[1], z - p[2]]),
        };
        let ray = Ray {
            id,
            position,
            direction: unit(d).map_err(|_| AimError::Numerical)?,
        };
        let (p, d) = match batch::trace_one(&self.prefix, ray, None) {
            Outcome::Transmitted {
                position,
                direction,
            } => (position, direction),
            Outcome::Failed { surface, reason } => return Err(AimError::Trace { surface, reason }),
        };
        let hit = intersect(self.stop, p, d).map_err(|reason| AimError::Trace {
            surface: self.prefix.len(),
            reason,
        })?;
        Ok(Trial {
            ray,
            hit: hit.position,
        })
    }

    fn step(&self, u: [f64; 2], trial: Trial, goal: [f64; 3]) -> Result<[f64; 2], AimError> {
        let column = |axis: usize| -> Result<[f64; 2], AimError> {
            let h = f64::EPSILON.cbrt() * self.stop.semi_diameter.max(u[axis].abs());
            let shifted = |step: f64| {
                let mut p = u;
                p[axis] += step;
                self.trial(p, trial.ray.id)
            };
            let (lo, hi, delta) = match (shifted(-h), shifted(h)) {
                (Ok(lo), Ok(hi)) => (lo, hi, 2.0 * h),
                (Ok(lo), _) => (lo, trial, h),
                (_, Ok(hi)) => (trial, hi, h),
                (Err(e), _) => return Err(e),
            };
            Ok(std::array::from_fn(|i| (hi.hit[i] - lo.hit[i]) / delta))
        };
        let [a, c] = column(0)?;
        let [b, d] = column(1)?;
        let det = a.mul_add(d, -b * c);
        let scale = a.abs().max(b.abs()).max(c.abs()).max(d.abs());
        if !det.is_finite() {
            return Err(AimError::Numerical);
        }
        if det.abs() <= RESOLUTION * scale * scale {
            return Err(AimError::Singular);
        }
        let x = goal[0] - trial.hit[0];
        let y = goal[1] - trial.hit[1];
        Ok([(x * d - y * b) / det, (y * a - x * c) / det])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Backend, Cpu, Paths, spot};
    use std::sync::atomic::AtomicBool;

    fn plane(vertex_z: f64, semi_diameter: f64) -> Surface {
        Surface {
            vertex_z,
            semi_diameter,
            radius: None,
            n_after: 1.0,
        }
    }

    fn lens(front: f64) -> System {
        System::new(vec![
            Surface {
                radius: Some(0.050),
                n_after: 1.5,
                ..plane(0.0, front)
            },
            Surface {
                n_after: 1.5,
                ..plane(0.018, 0.003)
            },
            Surface {
                radius: Some(-0.075),
                ..plane(0.024, 0.012)
            },
        ])
        .unwrap()
    }

    fn near(x: f64, y: f64) {
        assert!((x - y).abs() < 1e-12, "{x} vs {y}");
    }

    fn check(p: [f64; 3], expected: [f64; 3]) {
        for (a, b) in p.into_iter().zip(expected) {
            near(a, b);
        }
    }

    fn infinite(x: f64, y: f64) -> Field {
        Field::Infinite {
            angles_rad: [x.atan(), y.atan()],
            launch_z_m: -0.001,
        }
    }

    #[test]
    fn pupils_match_reduced_angle_imaging() {
        let p = pupils(&lens(0.012), 1).unwrap();
        let entrance = p.entrance.unwrap();
        let exit = p.exit.unwrap();
        near(entrance.z_m, 0.150 / 11.0);
        near(entrance.radius_m, 0.075 / 22.0);
        near(exit.z_m, 0.024 - 0.300 / 73.0);
        near(exit.radius_m, 0.225 / 73.0);

        // A 10 m^-1 surface images a stop at 150 mm in index 1.5 to infinity.
        let s = System::new(vec![lens(0.012).surfaces()[0], plane(0.150, 0.003)]).unwrap();
        let p = pupils(&s, 1).unwrap();
        assert!(p.entrance.is_none());
        assert_eq!(
            p.exit,
            Some(Pupil {
                z_m: 0.150,
                radius_m: 0.003
            })
        );
        assert!(matches!(
            Aimer::new(&s, 1, infinite(0.0, 0.0)),
            Err(AimError::Singular)
        ));
    }

    #[test]
    fn real_pupil_estimates_converge_quadratically() {
        // Intersect two incident lines going through one stop point, then
        // their exiting lines. Shrink field and height together.
        let s = lens(0.012);
        let p = pupils(&s, 1).unwrap();
        let mut last = None;
        for k in 0..=4 {
            let e = 0.01 * 0.5_f64.powi(k);
            let line = |p: [f64; 3], d: [f64; 3]| {
                let slope = d[1] / d[2];
                (p[1] - p[2] * slope, slope)
            };
            let [a, b] = [0.0, e].map(|slope| {
                let r = aim(&s, 1, infinite(0.0, slope), [0.0, 0.003 * e], 0).unwrap();
                let Outcome::Transmitted {
                    position,
                    direction,
                } = r.outcome
                else {
                    panic!("unexpected loss")
                };
                [
                    line(r.ray.position, r.ray.direction),
                    line(position, direction),
                ]
            });
            let mut error = 0.0_f64;
            for (i, reference) in [p.entrance.unwrap(), p.exit.unwrap()]
                .into_iter()
                .enumerate()
            {
                let z = (b[i].0 - a[i].0) / (a[i].1 - b[i].1);
                let radius = (a[i].0 + z * a[i].1) / e;
                error = error
                    .max((z - reference.z_m).abs())
                    .max((radius - reference.radius_m).abs());
            }
            if let Some(previous) = last {
                let ratio = error / previous;
                assert!((0.23..0.27).contains(&ratio), "ratio {ratio}");
            }
            last = Some(error);
        }
        assert!(last.unwrap() < 1e-9);
    }

    #[test]
    fn tilted_chief_and_marginals_match_independent_stationary_paths() {
        // See docs/field-validation.md and tools/field_reference.py.
        for (a, b) in [(0.0, 1.0), (0.6, 0.8)] {
            let field = infinite(0.1 * a, 0.1 * b);
            let point = Field::Finite {
                object_m: [-0.010 * a, -0.010 * b, -0.100],
            };
            let targets = [(4, -0.003), (1, 0.0), (8, 0.003)].map(|(id, y)| (id, [a * y, b * y]));
            for (f, launches, incident, outgoing) in [
                (
                    field,
                    [
                        -0.004872968184092175,
                        -0.0014618598693417586,
                        0.0019508949644204316,
                    ],
                    [0.09950371902099892; 3],
                    [
                        0.1633018726922795,
                        0.11009200228442455,
                        0.056736040583061614,
                    ],
                ),
                (
                    point,
                    [-0.010; 3],
                    [0.05791407108190678, 0.08767177635617328, 0.1172619990567281],
                    [
                        0.11729736797101882,
                        0.09699412181812453,
                        0.07638382545147632,
                    ],
                ),
            ] {
                let s = lens(0.012);
                let result = Aimer::new(&s, 1, f).unwrap().aim_batch(&targets);
                assert_eq!(result.len(), 3);
                for (i, solution) in result.into_iter().enumerate() {
                    let aimed = solution.unwrap();
                    let (id, [x, y]) = targets[i];
                    assert_eq!(aimed.ray.id, id);
                    check(
                        aimed.ray.position,
                        [
                            a * launches[i],
                            b * launches[i],
                            if f == field { -0.001 } else { -0.100 },
                        ],
                    );
                    check(
                        aimed.ray.direction,
                        [
                            a * incident[i],
                            b * incident[i],
                            (1.0_f64 - incident[i] * incident[i]).sqrt(),
                        ],
                    );
                    check(aimed.stop_hit_m, [x, y, 0.018]);
                    assert!(aimed.residual_m <= 6e-15);
                    assert!(aimed.iterations > 0 && aimed.iterations <= MAX_STEPS);
                    let rays = Cpu
                        .trace_batch(&s, &[aimed.ray], Paths::All, &AtomicBool::new(false))
                        .unwrap();
                    assert_eq!(aimed.outcome, rays[0].outcome);
                    assert_eq!(aimed.stop_hit_m, rays[0].path[1].position);
                    let Outcome::Transmitted { direction, .. } = aimed.outcome else {
                        panic!("unexpected loss")
                    };
                    check(
                        direction,
                        [
                            a * outgoing[i],
                            b * outgoing[i],
                            (1.0_f64 - outgoing[i] * outgoing[i]).sqrt(),
                        ],
                    );

                    let narrowed = aim(&lens(0.003), 1, f, [x, y], id).unwrap();
                    assert_eq!(narrowed.ray, aimed.ray);
                    if i == 0 {
                        assert_eq!(
                            narrowed.outcome,
                            Outcome::Failed {
                                surface: 0,
                                reason: Failure::Clipped
                            }
                        );
                    } else {
                        assert_eq!(narrowed.outcome, aimed.outcome);
                    }
                }
            }
        }
    }

    #[test]
    fn curved_stop_targets_sag_at_a_skew_field() {
        let s = System::new(vec![Surface {
            radius: Some(0.013),
            ..plane(0.0, 0.008)
        }])
        .unwrap();
        // The 5-12-13 triangle puts the target at z=1 mm.
        let a = aim(&s, 0, infinite(0.2, -0.1), [0.003, 0.004], 7).unwrap();
        check(a.stop_hit_m, [0.003, 0.004, 0.001]);
        check(a.ray.position, [0.0026, 0.0042, -0.001]);
        let b = aim(
            &s,
            0,
            Field::Finite {
                object_m: [0.004, -0.003, -0.009],
            },
            [0.003, 0.004],
            2,
        )
        .unwrap();
        near(b.ray.direction[0] / b.ray.direction[2], -0.1);
        near(b.ray.direction[1] / b.ray.direction[2], 0.7);
    }

    #[test]
    fn vignetting_matches_equal_disk_overlap_on_the_stop() {
        let s = System::new(vec![plane(0.0, 0.001), plane(0.01, 0.001)]).unwrap();
        let a = Aimer::new(&s, 1, infinite(0.1, 0.0)).unwrap();
        let (rings, azimuths) = (64, 256);
        let samples = spot::disk(0.001, -0.001, rings, azimuths).unwrap();
        let mut count = 0;
        for r in samples.rays {
            let [x, y, _] = r.position;
            match a.aim([x, y], r.id).unwrap().outcome {
                Outcome::Transmitted { .. } => count += 1,
                Outcome::Failed {
                    surface: 0,
                    reason: Failure::Clipped,
                } => (),
                other => panic!("unexpected outcome {other:?}"),
            }
        }
        let fraction = count as f64 / (rings * azimuths) as f64;
        let reference = 2.0 / 3.0 - 3.0_f64.sqrt() / std::f64::consts::TAU;
        let bound = 1.0 / azimuths as f64 + 1.0 / (6 * rings) as f64;
        assert!((fraction - reference).abs() <= bound, "{fraction}");
    }

    #[test]
    fn invalid_targets_and_iteration_failures_are_local() {
        let s = lens(0.012);
        let f = infinite(0.0, 0.1);
        assert!(matches!(Aimer::new(&s, 3, f), Err(AimError::InvalidStop)));
        assert_eq!(pupils(&s, 3), Err(AimError::InvalidStop));
        for bad in [
            Field::Infinite {
                angles_rad: [0.0, std::f64::consts::FRAC_PI_2],
                launch_z_m: -0.001,
            },
            Field::Finite {
                object_m: [0.0, 0.0, 0.0],
            },
            Field::Finite {
                object_m: [f64::NAN, 0.0, -0.001],
            },
        ] {
            assert!(matches!(
                Aimer::new(&s, 1, bad),
                Err(AimError::InvalidField)
            ));
        }
        let a = Aimer::new(&s, 1, f).unwrap();
        let results = a.aim_batch(&[
            (1, [0.003_f64.next_up(), 0.0]),
            (0, [0.0; 2]),
            (3, [0.0, f64::NAN]),
        ]);
        assert_eq!(results[0], Err(AimError::InvalidTarget));
        assert_eq!(results[1].unwrap().ray.id, 0);
        assert_eq!(results[2], Err(AimError::InvalidTarget));
        assert!(matches!(
            a.solve([0.0; 2], 3, 0),
            Err(AimError::NoConvergence { iterations: 0, .. })
        ));
    }
    #[test]
    fn exact_rim_aim_does_not_bypass_a_narrower_aperture() {
        let r = 0.003_f64;
        let s = System::new(vec![plane(0.0, r.next_down()), plane(0.01, r)]).unwrap();
        let a = aim(&s, 1, infinite(0.0, 0.0), [r, 0.0], 0).unwrap();
        assert_eq!(a.stop_hit_m, [r, 0.0, 0.01]);
        assert_eq!(
            a.outcome,
            Outcome::Failed {
                surface: 0,
                reason: Failure::Clipped
            }
        );
        let b = aim(&s, 0, infinite(0.0, 0.0), [0.0, 0.0], 0).unwrap();
        assert!(matches!(b.outcome, Outcome::Transmitted { .. }));
        let c = aim(&s, 0, infinite(0.5, 0.0), [0.0, 0.0], 0).unwrap();
        assert_eq!(
            c.outcome,
            Outcome::Failed {
                surface: 1,
                reason: Failure::Clipped
            }
        );
    }

    #[test]
    fn skew_marginal_can_correct_a_small_overshoot() {
        // This target lies one representable radius inside the rim. Roundoff
        // in the incident slope can land just beyond the physical aperture.
        let target = [0.0028531695488854605, 0.0009270509831248422];
        assert_eq!(radial_distance(target[0], target[1]), 0.003_f64.next_down());
        let f = Field::Finite {
            object_m: [0.0, -0.024, -0.100],
        };
        let solved = aim(&lens(0.012), 1, f, target, 11).unwrap();
        assert!(solved.residual_m <= 6e-15);
        assert!(matches!(solved.outcome, Outcome::Transmitted { .. }));
    }

    #[test]
    fn trial_failure_does_not_masquerade_as_valid_vignetting() {
        // With no optical power a parallel ray at y=6 mm cannot intersect
        // a preceding spherical cap of radius 5 mm, even when unmasked.
        let s = System::new(vec![
            Surface {
                radius: Some(0.005),
                ..plane(0.0, 0.004)
            },
            plane(0.010, 0.008),
        ])
        .unwrap();
        let a = Aimer::new(&s, 1, infinite(0.0, 0.0)).unwrap();
        assert_eq!(
            a.aim([0.0, 0.006], 2),
            Err(AimError::Trace {
                surface: 0,
                reason: Failure::Miss
            })
        );
        let vignetted = a.aim([0.0, 0.0045], 3).unwrap();
        assert_eq!(
            vignetted.outcome,
            Outcome::Failed {
                surface: 0,
                reason: Failure::Clipped
            }
        );
    }
}
