//! W18. Signed phase samples on a plane in the final homogeneous medium.
//!
//! One incident plane wave or finite object point at one wavelength.
//! The reference sphere sets the phase on the plane. Its center is the
//! reference ray's intercept at a specified downstream focus gap. The
//! caller chooses the plane. W20 can project to the paraxial exit pupil.
use crate::{
    Failure, Outcome, Ray, System, batch,
    optical_path::{self, Arrival, Trace},
    spot::{self, SpotError, Sum},
};
use std::{f64::consts::TAU, fmt};

const RESOLUTION_WAVES: f64 = 1e-8;

mod disk;
pub use disk::{DiskModes, ProjectionError};
mod pupil;
pub use pupil::{ExitPupil, PupilPoint, PupilSample};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidWavelength,
    UnresolvedPath,
    InvalidFocus,
    InvalidStop,
    InfinitePupil,
    ReferenceLost {
        id: u64,
        surface: usize,
        reason: Failure,
    },
    Trace(SpotError),
    Numerical,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidWavelength => {
                f.write_str("expected a positive normal vacuum wavelength in metres")
            }
            Self::InvalidStop => f.write_str("stop is outside the optical system"),
            Self::InfinitePupil => f.write_str("no finite paraxial exit pupil"),
            Self::UnresolvedPath => f.write_str("phase inputs cannot resolve 1e-8 waves"),
            Self::InvalidFocus => f.write_str(
                "focus must be resolvably downstream of the observation plane and any chosen pupil",
            ),
            Self::ReferenceLost {
                id,
                surface,
                reason,
            } => write!(
                f,
                "reference ray {id} failed at surface {surface}: {reason:?}"
            ),
            Self::Trace(e) => e.fmt(f),
            Self::Numerical => f.write_str("phase calculation outside numerical range"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Trace(e) => Some(e),
            _ => None,
        }
    }
}

/// Phase relative to the reference ray, using exp(iφ − iωt).
/// Neither waves nor radians are wrapped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Phase {
    pub opd_m: f64,
    pub waves: f64,
    pub radians: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub trace: Trace,
    /// A lost sample keeps its failure and has no phase.
    pub phase: Option<Phase>,
}

#[derive(Clone, Debug)]
pub struct Reference<'a> {
    system: &'a System,
    launch: Ray,
    direction: [f64; 3],
    plane_gap_m: f64,
    wavelength_m: f64,
    image_index: f64,
    reference: Arrival,
    exit_direction: [f64; 3],
    center: [f64; 3],
    focus_gap_m: f64,
}

impl<'a> Reference<'a> {
    /// Use indices evaluated for the supplied vacuum wavelength. Both gaps
    /// start at the rear vertex (launch for an empty system), in metres.
    /// The observation plane must clear the exit hits of all sampled rays.
    /// A reference ray is a chief ray only if the caller aimed it as such.
    ///
    /// ```
    /// use meridian_core::{Ray, System, singlet, wavefront::Reference};
    /// let lens = System::new(singlet().to_vec())?;
    /// let chief = Ray { id: 0, position: [0., 0., -0.001], direction: [0., 0., 1.] };
    /// let reference = Reference::new(&lens, chief, 0.001, 2.9 / 59., 587.5618e-9)?;
    /// let rim = reference.sample(1, [0.005, 0.])?.phase.unwrap();
    /// assert!((rim.waves + 3.22844952175).abs() < 1e-8);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn new(
        system: &'a System,
        launch: Ray,
        plane_gap_m: f64,
        focus_gap_m: f64,
        vacuum_wavelength_m: f64,
    ) -> Result<Self, Error> {
        if !vacuum_wavelength_m.is_normal() || vacuum_wavelength_m <= 0.0 {
            return Err(Error::InvalidWavelength);
        }
        let trace = optical_path::trace(system, launch, plane_gap_m).map_err(Error::Trace)?;
        let exit_direction = match trace.ray.outcome {
            Outcome::Transmitted { direction, .. } => direction,
            Outcome::Failed { surface, reason } => {
                return Err(Error::ReferenceLost {
                    id: launch.id,
                    surface,
                    reason,
                });
            }
        };
        let reference = trace.detector.ok_or(Error::Numerical)?;
        let (rear, image_index) = system
            .surfaces()
            .last()
            .map_or((launch.position[2], 1.0), |s| (s.vertex_z, s.n_after));
        let z = rear + focus_gap_m;
        if !z.is_finite() || z <= reference.position_m[2] || focus_gap_m <= plane_gap_m {
            return Err(Error::InvalidFocus);
        }
        let [x, y] = spot::intercept(trace.ray.outcome, rear, focus_gap_m)
            .map_err(Error::Trace)?
            .ok_or(Error::Numerical)?;
        let reference = Self {
            system,
            launch,
            direction: batch::incident_direction(launch).ok_or(Error::Numerical)?,
            plane_gap_m,
            wavelength_m: vacuum_wavelength_m,
            image_index,
            reference,
            exit_direction,
            center: [x, y, z],
            focus_gap_m,
        };
        reference.check_sag_resolution(&trace)?;
        Ok(reference)
    }

    /// Absolute center of the reference sphere in metres.
    pub fn center_m(&self) -> [f64; 3] {
        self.center
    }

    /// Launch at these absolute x and y coordinates, in metres. The
    /// incident direction and launch z are common to the plane wave.
    /// Reject absolute path spacing above 1e−8 waves. This is a resolution
    /// check. Accumulated intersection and refraction errors may be larger.
    pub fn sample(&self, id: u64, xy: [f64; 2]) -> Result<Sample, Error> {
        self.sample_ray(self.plane_launch(id, xy))
    }

    /// Trace from the reference ray's object point in air. Supply a forward
    /// direction, for example from [crate::field::Aimer] for the same point.
    /// The optical path starts at the shared point, with zero launch phase.
    /// Like [Self::sample], a lost ray keeps its failure and has no phase.
    pub fn sample_from_point(&self, id: u64, direction: [f64; 3]) -> Result<Sample, Error> {
        self.sample_ray(self.point_launch(id, direction))
    }

    fn sample_ray(&self, launch: Ray) -> Result<Sample, Error> {
        let trace = self.trace(launch)?;
        let phase = trace
            .detector
            .map(|hit| self.phase(launch, hit, self.reference, self.plane_gap_m))
            .transpose()?;
        Ok(Sample { trace, phase })
    }

    fn plane_launch(&self, id: u64, [x, y]: [f64; 2]) -> Ray {
        Ray {
            id,
            position: [x, y, self.launch.position[2]],
            ..self.launch
        }
    }

    fn point_launch(&self, id: u64, direction: [f64; 3]) -> Ray {
        Ray {
            id,
            direction,
            ..self.launch
        }
    }

    fn trace(&self, launch: Ray) -> Result<Trace, Error> {
        let trace =
            optical_path::trace(self.system, launch, self.plane_gap_m).map_err(Error::Trace)?;
        if trace.detector.is_some() {
            self.check_sag_resolution(&trace)?;
        }
        Ok(trace)
    }

    // A curved hit stores vertex + sag in absolute coordinates. Even a
    // short ray can lose the sag before we form its optical path. Planes
    // add no sag and the sphere comparison uses relative gaps.
    fn check_sag_resolution(&self, trace: &Trace) -> Result<(), Error> {
        let mut before = 1.0_f64;
        for (s, hit) in self.system.surfaces().iter().zip(&trace.ray.path) {
            if s.radius.is_some() {
                let z = s.vertex_z.abs().max(hit.position[2].abs());
                let spacing = (z.next_up() - z) * before.max(s.n_after);
                if spacing / self.wavelength_m > RESOLUTION_WAVES {
                    return Err(Error::UnresolvedPath);
                }
            }
            before = s.n_after;
        }
        Ok(())
    }

    fn phase(
        &self,
        launch: Ray,
        hit: Arrival,
        reference: Arrival,
        gap: f64,
    ) -> Result<Phase, Error> {
        let mut opd = Sum::default();
        let mut longest = hit.optical_path_m.abs().max(reference.optical_path_m.abs());
        // The common incident wave has transverse phase gradients d_x, d_y
        // in optical metres per metre. For a point source both offsets
        // are exactly zero. The full path already starts at the object.
        for i in 0..2 {
            let offset = launch.position[i] - self.launch.position[i];
            longest = longest.max((offset * self.direction[i]).abs());
            opd.add_product(1., offset, self.direction[i])
                .map_err(|_| Error::Numerical)?;
        }
        opd.add(hit.optical_path_m - reference.optical_path_m);
        let excess = sphere_excess(
            self.center,
            hit.position_m,
            reference.position_m,
            self.focus_gap_m - gap,
        )?;
        opd.add_product(self.image_index, excess, 1.)
            .map_err(|_| Error::Numerical)?;
        let opd_m = opd.value;
        let waves = opd_m / self.wavelength_m;
        let radians = TAU * waves;
        if opd_m != 0. && (!opd_m.is_normal() || !waves.is_normal() || !radians.is_normal()) {
            return Err(Error::Numerical);
        }
        // Check individual terms as well as the result. Cancellation can
        // leave a short OPD even when a term was too coarse.
        self.resolve(
            longest
                .max((self.image_index * excess).abs())
                .max(opd_m.abs()),
        )?;
        if waves.abs().next_up() - waves.abs() > RESOLUTION_WAVES {
            return Err(Error::UnresolvedPath);
        }
        Ok(Phase {
            opd_m,
            waves,
            radians,
        })
    }

    fn resolve(&self, length: f64) -> Result<(), Error> {
        if !length.is_finite() {
            return Err(Error::Numerical);
        }
        if (length.next_up() - length) / self.wavelength_m > RESOLUTION_WAVES {
            return Err(Error::UnresolvedPath);
        }
        Ok(())
    }
}

// Rationalize |center - sample| - |center - reference|. Equal axial
// coordinates cancel. The transverse factors retain tiny differences
// even when the two full radii round to the same floating-point number.
fn sphere_excess(
    center: [f64; 3],
    sample: [f64; 3],
    reference: [f64; 3],
    separation_m: f64,
) -> Result<f64, Error> {
    let radius = |p: [f64; 3]| {
        (center[0] - p[0])
            .hypot(center[1] - p[1])
            .hypot(separation_m)
    };
    let denominator = radius(sample) + radius(reference);
    if !denominator.is_normal() {
        return Err(Error::Numerical);
    }
    let mut sum = Sum::default();
    for i in 0..2 {
        let delta = reference[i] - sample[i];
        let offsets = (center[i] - sample[i]) + (center[i] - reference[i]);
        let ratio = offsets / denominator;
        if delta != 0. && offsets != 0. && !ratio.is_normal() {
            return Err(Error::Numerical);
        }
        sum.add_product(1., delta, ratio)
            .map_err(|_| Error::Numerical)?;
    }
    Ok(sum.value)
}

#[cfg(test)]
mod tests;
