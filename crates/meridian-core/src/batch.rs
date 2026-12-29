use super::{Failure, Outcome, Surface, System, Vector, intersect_segment, refract, unit};
use std::sync::atomic::{AtomicBool, Ordering};

/// A sample in incident air (n = 1). Directions need not have unit length
/// but must have a positive z component. Coordinates are in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub id: u64,
    pub position: [f64; 3],
    pub direction: [f64; 3],
}

/// A finite hit, including the terminal point of a clipped or TIR ray.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interaction {
    /// Zero-based index in [`System::surfaces`].
    pub surface: usize,
    pub position: [f64; 3],
    /// Outgoing unit vector. Absent if transmission failed at this hit.
    pub direction: Option<[f64; 3]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RayResult {
    pub id: u64,
    pub outcome: Outcome,
    /// In surface order. Empty if unrequested or if there was no hit.
    pub path: Vec<Interaction>,
}

/// Keep complete paths for every ray, no rays, or a small selection by ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paths<'a> {
    None,
    All,
    Selected(&'a [u64]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cancelled;

impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("trace cancelled")
    }
}

impl std::error::Error for Cancelled {}

/// Select one backend per request. A completed batch contains one result
/// per input, in order, with matching IDs. Cancellation discards the batch.
///
/// ```
/// use meridian_core::{Backend, Cpu, Paths, Ray, System, singlet};
/// use std::sync::atomic::AtomicBool;
///
/// let lens = System::new(singlet().to_vec())?;
/// let ray = Ray { id: 8, position: [0.0, 0.005, -0.001], direction: [0.0, 0.0, 1.0] };
/// let cancel = AtomicBool::new(false);
/// let results = Cpu.trace_batch(&lens, &[ray], Paths::Selected(&[8]), &cancel)?;
/// assert_eq!(results[0].id, 8);
/// assert_eq!(results[0].path.len(), 2);
/// assert!((results[0].path[1].position[1] - 0.004848954888495503).abs() < 1e-12);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub trait Backend {
    fn trace_batch(
        &self,
        system: &System,
        rays: &[Ray],
        paths: Paths<'_>,
        cancel: &AtomicBool,
    ) -> Result<Vec<RayResult>, Cancelled>;
}

/// Scalar double-precision reference backend.
pub struct Cpu;

impl Backend for Cpu {
    fn trace_batch(
        &self,
        system: &System,
        rays: &[Ray],
        paths: Paths<'_>,
        cancel: &AtomicBool,
    ) -> Result<Vec<RayResult>, Cancelled> {
        if cancel.load(Ordering::Relaxed) {
            return Err(Cancelled);
        }
        let mut results = Vec::with_capacity(rays.len());
        for &ray in rays {
            results.push(system.trace_ray(ray, paths));
            if cancel.load(Ordering::Relaxed) {
                return Err(Cancelled);
            }
        }
        Ok(results)
    }
}

impl System {
    /// Trace on the CPU without path storage. Use [`Backend::trace_batch`]
    /// with [`Cpu`] for path selection and cancellation.
    pub fn trace(&self, rays: &[Ray]) -> Vec<RayResult> {
        rays.iter()
            .map(|&ray| self.trace_ray(ray, Paths::None))
            .collect()
    }

    fn trace_ray(&self, ray: Ray, paths: Paths<'_>) -> RayResult {
        let record = match paths {
            Paths::None => false,
            Paths::All => true,
            Paths::Selected(ids) => ids.contains(&ray.id),
        };
        let mut path = Vec::new();
        let outcome = trace_one(self.surfaces(), ray, record.then_some(&mut path));
        RayResult {
            id: ray.id,
            outcome,
            path,
        }
    }
}

pub(super) fn incident_direction(ray: Ray) -> Option<Vector> {
    let d = ray.direction;
    if !ray.position.into_iter().chain(d).all(f64::is_finite) || d[2] <= 0.0 {
        return None;
    }
    // Scaling first avoids overflow and underflow of the squared length.
    let scale = d[0].abs().max(d[1].abs()).max(d[2]);
    unit(d.map(|x| x / scale)).ok().filter(|v| v[2] > 0.0)
}

#[inline]
pub(super) fn trace_one(
    surfaces: &[Surface],
    ray: Ray,
    path: Option<&mut Vec<Interaction>>,
) -> Outcome {
    trace_segments(surfaces, ray, path, |_, _| {})
}

// Keep the ordinary trace free of extra allocation and path arithmetic.
pub(super) fn trace_segments(
    surfaces: &[Surface],
    ray: Ray,
    mut path: Option<&mut Vec<Interaction>>,
    mut measure: impl FnMut(f64, f64),
) -> Outcome {
    let Some(mut direction) = incident_direction(ray) else {
        return Outcome::Failed {
            surface: 0,
            reason: Failure::InvalidInput,
        };
    };
    // Every supported surface is centred. An entire ray launched on
    // the axis stays on it even at extreme index contrast. A rounded
    // intermediate direction alone cannot prove normal incidence.
    let on_axis = ray.position[..2] == [0., 0.] && ray.direction[..2] == [0., 0.];
    let mut position = ray.position;
    let mut index = 1.0;
    for (surface, &s) in surfaces.iter().enumerate() {
        let hit =
            match intersect_segment(s, position, direction, |distance| measure(index, distance)) {
                Ok(hit) => hit,
                Err(reason) => return Outcome::Failed { surface, reason },
            };
        position = hit.position;
        let outgoing = transmit_cap(s, &hit, direction, index, on_axis);
        if let Some(ref mut points) = path {
            points.push(Interaction {
                surface,
                position,
                direction: outgoing.ok(),
            });
        }
        direction = match outgoing {
            Ok(d) => d,
            Err(reason) => return Outcome::Failed { surface, reason },
        };
        index = s.n_after;
    }
    Outcome::Transmitted {
        position,
        direction,
    }
}

// Shared by the scalar tracer and conventional rows of an aspheric system.
pub(super) fn transmit_cap(
    s: Surface,
    hit: &super::Hit,
    direction: Vector,
    index: f64,
    on_axis: bool,
) -> Result<Vector, Failure> {
    let position = hit.position;
    let outside = crate::radial_distance(position[0], position[1]) > s.semi_diameter;
    // An oblique grazing position is only a double-root estimate.
    // Only the axial test determines an exact contact at the rim.
    if hit.grazing && (!outside || direction[0] != 0. || direction[1] != 0.) {
        Err(Failure::Grazing)
    } else if outside {
        Err(Failure::Clipped)
    } else {
        let ratio = index / s.n_after;
        if on_axis && ratio.is_finite() && ratio > 0. {
            Ok(direction)
        } else {
            refract(direction, hit.normal, ratio)
        }
    }
}
