//! W17. Optical path length for a single CPU ray in a centered system.
//! This is an absolute path, before choosing a wavefront reference.
use crate::{
    Outcome, Ray, RayResult, System, batch,
    spot::{self, SpotError, Sum},
};

/// Detector coordinates and vacuum-equivalent path length, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arrival {
    pub position_m: [f64; 3],
    pub optical_path_m: f64,
}

/// All surface interactions, including the terminal hit when present.
#[derive(Clone, Debug, PartialEq)]
pub struct Trace {
    pub ray: RayResult,
    /// Absent for a failed ray. No partial optical length is returned.
    pub detector: Option<Arrival>,
}

/// Trace from the given launch in air to a plane `gap_m` past the rear
/// vertex (past the launch plane for an empty system). The ray carries
/// its original ID and first failure even when it never reaches a plane.
/// For a transmitted ray the detector must be representably downstream
/// of the rear vertex and the final hit. All lengths are in metres.
///
/// ```
/// use meridian_core::{Ray, System, optical_path, singlet};
/// let lens = System::new(singlet().to_vec())?;
/// let ray = Ray { id: 5, position: [0., 0.005, -0.001], direction: [0., 0., 1.] };
/// let trace = optical_path::trace(&lens, ray, 2.9 / 59.)?;
/// let arrival = trace.detector.expect("transmitted marginal ray");
/// assert!((arrival.optical_path_m - 0.05765842275505318).abs() <= 1e-12);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn trace(system: &System, launch: Ray, gap_m: f64) -> Result<Trace, SpotError> {
    let mut path = Vec::new();
    let mut length = Sum::default();
    let mut status = Ok(());
    let outcome = batch::trace_segments(
        system.surfaces(),
        launch,
        Some(&mut path),
        |index, distance| {
            if status.is_ok() {
                status = add_segment(&mut length, index, distance);
            }
        },
    );
    let ray = RayResult {
        id: launch.id,
        outcome,
        path,
    };
    // A physical failure takes precedence over arithmetic on a partial path.
    let Outcome::Transmitted {
        position,
        direction,
    } = outcome
    else {
        return Ok(Trace {
            ray,
            detector: None,
        });
    };
    let (rear, index) = system
        .surfaces()
        .last()
        .map_or((launch.position[2], 1.0), |s| (s.vertex_z, s.n_after));
    let detector_z = rear + gap_m;
    if detector_z <= rear || detector_z <= position[2] {
        return Err(SpotError::InvalidDetector);
    }
    let [x, y] = spot::intercept(outcome, rear, gap_m)?.ok_or(SpotError::Numerical)?;
    status?;
    // Use the same vertex-relative advance as spot::intercept. The final
    // direction is normalized, so the distance is the advance / cos θ.
    let distance = (gap_m - (position[2] - rear)) / direction[2];
    add_segment(&mut length, index, distance)?;
    let detector = Some(Arrival {
        position_m: [x, y, detector_z],
        optical_path_m: length.value,
    });
    Ok(Trace { ray, detector })
}

pub(super) fn add_segment(total: &mut Sum, index: f64, distance: f64) -> Result<(), SpotError> {
    if distance <= 0.0 || !distance.is_normal() {
        return Err(SpotError::Numerical);
    }
    total.add_product(index, distance, 1.0)?;
    if !total.value.is_finite() {
        return Err(SpotError::Numerical);
    }
    Ok(())
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod limits;
