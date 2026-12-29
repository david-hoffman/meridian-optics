//! W01. One ordered pass through each prescribed interface.
use super::{
    Error, Term, clearance,
    intersection::{
        self,
        asphere::{self, Search},
    },
    normalize, polynomial, power,
};
use crate::{
    Cancelled, Failure, Interaction, Outcome, Ray, Vector, advance, batch, dot, intersect_segment,
    optical_path::{Arrival, add_segment},
    radial_distance, refract, spot,
};
use std::sync::atomic::{AtomicBool, Ordering};

/// A centered interface with signed vertex radius and absolute outgoing index
/// in `base`. A plane base may still have polynomial sag.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub base: crate::Surface,
    /// Dimensionless conic constant. Ignored on a plane base.
    pub k: f64,
    /// Coefficients [A4, A6] in m⁻³ and m⁻⁵.
    pub even: [f64; 2],
}

/// Validated interfaces between a launch plane in air and a plane detector.
#[derive(Clone, Debug)]
pub struct System {
    surfaces: Box<[Surface]>,
    launch_z_m: f64,
    detector_z_m: f64,
    splits: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InvalidSystem {
    /// Nonpositive or nonfinite index at this zero-based surface.
    Index { surface: usize },
    /// Clearance sheet 0 is the launch, 1..=N the interfaces and N+1 the detector.
    Clearance(clearance::Issue),
}

impl std::fmt::Display for InvalidSystem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Index { surface } => write!(f, "invalid refractive index at surface {surface}"),
            Self::Clearance(issue) => write!(f, "clearance failed (sheet 0 is launch): {issue:?}"),
        }
    }
}

impl std::error::Error for InvalidSystem {}

/// A stopped trace has no detector result. Surface indices are zero-based.
/// N denotes the final propagation from the N interfaces to the detector.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stop {
    Failed {
        surface: usize,
        reason: Failure,
    },
    /// First undecided interval along this ray, measured in metres from
    /// the previous hit or launch. No physical loss has been established.
    Unresolved {
        surface: usize,
        distance_m: [f64; 2],
        splits: usize,
    },
}

/// Retains confirmed hits in order, including a clipped or TIR point.
#[derive(Clone, Debug, PartialEq)]
pub struct Trace {
    pub id: u64,
    pub path: Vec<Interaction>,
    pub detector: Result<Arrival, Stop>,
}

impl System {
    /// Validate every overlapping pair, including both end planes over
    /// each interface's full aperture. Coordinates are absolute metres.
    pub fn new(
        surfaces: Vec<Surface>,
        launch_z_m: f64,
        detector_z_m: f64,
    ) -> Result<Self, InvalidSystem> {
        let radius = surfaces
            .iter()
            .map(|s| s.base.semi_diameter)
            .filter(|r| r.is_finite())
            .fold(1., f64::max);
        let plane = |vertex_m| clearance::Sheet {
            vertex_m,
            semi_diameter_m: radius,
            radius_m: None,
            k: 0.,
            even: &[],
        };
        let mut sheets = vec![plane(launch_z_m)];
        for (surface, s) in surfaces.iter().enumerate() {
            if !s.base.n_after.is_finite() || s.base.n_after <= 0. {
                return Err(InvalidSystem::Index { surface });
            }
            sheets.push(clearance::Sheet {
                vertex_m: s.base.vertex_z,
                semi_diameter_m: s.base.semi_diameter,
                radius_m: s.base.radius,
                k: s.k,
                even: &s.even,
            });
        }
        sheets.push(plane(detector_z_m));
        clearance::check(&sheets, 256).map_err(InvalidSystem::Clearance)?;
        Ok(Self {
            surfaces: surfaces.into_boxed_slice(),
            launch_z_m,
            detector_z_m,
            splits: 256,
        })
    }

    /// Set the subdivision limit per polynomial contact (default 256).
    /// A smaller limit can return [Stop::Unresolved] sooner.
    pub fn with_split_budget(mut self, splits: usize) -> Self {
        self.splits = splits;
        self
    }

    /// Rays must start at the declared launch z. Each input keeps its ID
    /// and slot. Cancellation discards the entire batch.
    pub fn trace_batch(&self, rays: &[Ray], cancel: &AtomicBool) -> Result<Vec<Trace>, Cancelled> {
        if cancel.load(Ordering::Relaxed) {
            return Err(Cancelled);
        }
        let mut results = Vec::with_capacity(rays.len());
        for &ray in rays {
            let mut path = Vec::new();
            let detector = self.follow(ray, &mut path);
            if cancel.load(Ordering::Relaxed) {
                return Err(Cancelled);
            }
            results.push(Trace {
                id: ray.id,
                path,
                detector,
            });
        }
        Ok(results)
    }

    fn follow(&self, ray: Ray, path: &mut Vec<Interaction>) -> Result<Arrival, Stop> {
        let mut position = ray.position;
        let mut direction = batch::incident_direction(ray)
            .filter(|_| position[2] == self.launch_z_m)
            .ok_or(Stop::Failed {
                surface: 0,
                reason: Failure::InvalidInput,
            })?;
        let on_axis = position[..2] == [0., 0.] && ray.direction[..2] == [0., 0.];
        let mut index = 1.;
        let mut length = spot::Sum::default();
        for (surface, s) in self.surfaces.iter().enumerate() {
            let failed = |reason| Stop::Failed { surface, reason };
            let hit = if s.even == [0.; 2] && (s.base.radius.is_none() || s.k == 0.) {
                // Preserve the existing plane and sphere kernel, including
                // its conservative oblique grazing policy.
                let mut distance = 0.;
                let h = intersect_segment(s.base, position, direction, |d| distance = d)
                    .map_err(failed)?;
                let outgoing = batch::transmit_cap(s.base, &h, direction, index, on_axis);
                Step {
                    distance,
                    position: h.position,
                    outgoing,
                }
            } else {
                self.aspheric_step(
                    surface,
                    position,
                    direction,
                    index / s.base.n_after,
                    on_axis,
                )?
            };
            path.push(Interaction {
                surface,
                position: hit.position,
                direction: hit.outgoing.ok(),
            });
            direction = hit.outgoing.map_err(failed)?;
            add_segment(&mut length, index, hit.distance)
                .map_err(|_| failed(Failure::Numerical))?;
            position = hit.position;
            index = s.base.n_after;
        }
        let numerical = Stop::Failed {
            surface: self.surfaces.len(),
            reason: Failure::Numerical,
        };
        let rear = self
            .surfaces
            .last()
            .map_or(self.launch_z_m, |s| s.base.vertex_z);
        let gap = self.detector_z_m - rear;
        let outcome = Outcome::Transmitted {
            position,
            direction,
        };
        let [x, y] = spot::intercept(outcome, rear, gap)
            .ok()
            .flatten()
            .ok_or(numerical)?;
        add_segment(
            &mut length,
            index,
            (gap - (position[2] - rear)) / direction[2],
        )
        .map_err(|_| numerical)?;
        Ok(Arrival {
            position_m: [x, y, self.detector_z_m],
            optical_path_m: length.value,
        })
    }

    fn aspheric_step(
        &self,
        surface: usize,
        start: Vector,
        d: Vector,
        ratio: f64,
        on_axis: bool,
    ) -> Result<Step, Stop> {
        let s = self.surfaces[surface];
        let p = [start[0], start[1], start[2] - s.base.vertex_z];
        let numerical = Stop::Failed {
            surface,
            reason: Failure::Numerical,
        };
        // One metre or a larger power of two keeps each binary64 direction
        // component exact and covers all possible clear hits before the detector.
        let distance = (self.detector_z_m - start[2]) / d[2];
        if !distance.is_finite() || distance <= 0. || distance >= power(1023) {
            return Err(numerical);
        }
        let scale = power((Term::new(distance, 0).e + 1).max(0));
        let delta = d.map(|x| x * scale);
        let a = s.base.semi_diameter;
        let search = if let (Some(r), [0., 0.]) = (s.base.radius, s.even) {
            intersection::segment_with_aperture(r, s.k, a, p, delta)
                .map(|hit| hit.map_or(Search::Miss, Search::Hit))
        } else {
            asphere::segment_with_aperture(s.base.radius, s.k, s.even, a, p, delta, self.splits)
        };
        let hit = match search.map_err(|_| numerical)? {
            Search::Miss => {
                return Err(Stop::Failed {
                    surface,
                    reason: Failure::Miss,
                });
            }
            Search::Unresolved { bounds, splits } => {
                return Err(Stop::Unresolved {
                    surface,
                    distance_m: bounds.map(|t| t * scale),
                    splits,
                });
            }
            Search::Hit(hit) => hit,
        };
        let distance = scale * hit.contact.upper;
        let position = advance(start, d, distance);
        if !position.iter().copied().all(f64::is_finite) {
            return Err(numerical);
        }
        let outgoing = if hit.clipped {
            Err(Failure::Clipped)
        } else if hit.contact.grazing {
            Err(Failure::Grazing)
        } else if on_axis && ratio.is_finite() && ratio > 0. {
            Ok(d)
        } else {
            // Adjacent parameter bounds can straddle a critical angle or
            // give very different directions near a singular geometry.
            let transmit = |t| {
                let n = s
                    .normal_at(advance(p, delta, t))
                    .map_err(|_| Failure::Numerical)?;
                if dot(d, n) >= 0. {
                    return Err(Failure::Numerical);
                }
                refract(d, n, ratio)
            };
            let upper = transmit(hit.contact.upper);
            let lower = transmit(hit.contact.lower);
            match (lower, upper) {
                (Ok(a), Ok(b)) if a.into_iter().zip(b).all(|(x, y)| (x - y).abs() <= 1e-12) => {
                    Ok(b)
                }
                (Err(a), Err(b)) if a == b => Err(b),
                _ => Err(Failure::Numerical),
            }
        };
        Ok(Step {
            distance,
            position,
            outgoing,
        })
    }
}

struct Step {
    distance: f64,
    position: Vector,
    outgoing: Result<Vector, Failure>,
}

impl Surface {
    // W04 implicit gradient at a certified contact. Computing q from
    // rounded x,y would lose the normal near a vertical rim. Instead use
    // w = |R| - sign(R)(1+K)(z-P), retaining both terms of 1+K.
    fn normal_at(self, [x, y, z]: Vector) -> Result<Vector, Error> {
        let h = radial_distance(x, y);
        if !h.is_finite() || !z.is_finite() {
            return Err(Error::Numerical);
        }
        let (mut p, dp) = polynomial(&self.even, Term::new(h, 0));
        let (sign, w) = if let Some(r) = self.base.radius {
            let sign = Term::new(r.signum(), 0);
            p.push(Term::new(-z, 0));
            let mut w = p
                .times(sign)
                .add(&p.times(Term::new(self.k * r.signum(), 0)));
            w.push(Term::new(r.abs(), 0));
            (sign, w.value()?)
        } else {
            (Term::default(), Term::new(1., 0))
        };
        let mut slope = dp.times(Term::new(w.m, w.e + 1));
        slope.push(sign);
        normalize(x, y, slope.value()?, w)
    }
}

#[cfg(test)]
mod tests;
