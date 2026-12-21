//! W20. Sample the outgoing wave on the paraxial image of a centered stop.
use super::{Arrival, Error, Outcome, Phase, Reference, Trace};
use crate::field::{self, AimError, Pupil};
use crate::{Ray, Surface, span::Span};

/// Paraxial pupil geometry paired with a physical reference ray.
#[derive(Clone, Debug)]
pub struct ExitPupil<'a> {
    plane: Reference<'a>,
    pupil: Pupil,
    gap_m: f64,
    reference: Arrival,
}

/// A continuation of an outgoing ray in the homogeneous image medium.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PupilPoint {
    pub position_m: [f64; 3],
    pub phase: Phase,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PupilSample {
    /// The physical trace ends on the original observation plane.
    pub trace: Trace,
    /// Absent for a lost ray. A virtual point is not a physical hit.
    pub point: Option<PupilPoint>,
}

// Bound the height B and reduced angle D of a unit-angle ray from
// the stop center. At the focus gap f, its height is B + f D/n.
// A focus strictly beyond the axis crossing has the sign of D.
// This avoids dividing by a possibly ill-conditioned D.
fn beyond_pupil(suffix: &[Surface], focus: f64) -> bool {
    let (mut b, mut d) = (Span::ZERO, Span::point(1.));
    for pair in suffix.windows(2) {
        let (front, rear) = (pair[0], pair[1]);
        let gap = Span::difference(rear.vertex_z, front.vertex_z).over(front.n_after);
        b = b + gap * d;
        if let Some(radius) = rear.radius {
            let power = Span::difference(rear.n_after, front.n_after).over(radius);
            d = d - power * b;
        }
    }
    let index = suffix.last().unwrap().n_after;
    let height = Span::point(index) * b + Span::point(focus) * d;
    (d.0 > 0. && height.0 > 0.) || (d.1 < 0. && height.1 < 0.)
}

impl<'a> Reference<'a> {
    /// Project to the finite paraxial exit pupil of a zero-based stop.
    /// The sphere center must be provably downstream of both planes.
    /// Uncertain pupil ordering returns [Error::InvalidFocus]. As with
    /// [Reference::sample], supply a chief ray if that is the desired reference.
    pub fn exit_pupil(&self, stop: usize) -> Result<ExitPupil<'a>, Error> {
        let (pupil, gap_m) = field::exit_image(self.system, stop)
            .map_err(|e| match e {
                AimError::InvalidStop => Error::InvalidStop,
                _ => Error::Numerical,
            })?
            .ok_or(Error::InfinitePupil)?;
        if self.focus_gap_m <= gap_m
            || self.center[2] <= pupil.z_m
            || !beyond_pupil(&self.system.surfaces()[stop..], self.focus_gap_m)
        {
            return Err(Error::InvalidFocus);
        }
        let reference = self.project(self.reference, self.exit_direction, pupil.z_m, gap_m)?;
        Ok(ExitPupil {
            plane: self.clone(),
            pupil,
            gap_m,
            reference,
        })
    }

    fn project(
        &self,
        hit: Arrival,
        direction: [f64; 3],
        z_m: f64,
        gap_m: f64,
    ) -> Result<Arrival, Error> {
        // The physical trace stops at the observation plane. In particular a
        // virtual pupil uses a negative distance, without crossing glass again.
        let [dx, dy, dz] = direction;
        let advance = gap_m - self.plane_gap_m;
        let t = advance / dz;
        let correction = self.image_index * t;
        if advance != 0. && (!t.is_normal() || !correction.is_normal()) {
            return Err(Error::Numerical);
        }
        let x = t.mul_add(dx, hit.position_m[0]);
        let y = t.mul_add(dy, hit.position_m[1]);
        if !x.is_finite() || !y.is_finite() {
            return Err(Error::Numerical);
        }
        // A small extrapolated path cannot recover lost physical precision.
        self.resolve(hit.optical_path_m.max(correction.abs()))?;
        let optical_path_m = t.mul_add(self.image_index, hit.optical_path_m);
        self.resolve(optical_path_m.abs())?;
        Ok(Arrival {
            position_m: [x, y, z_m],
            optical_path_m,
        })
    }
}

impl ExitPupil<'_> {
    /// The radius images the clear stop. It implies neither uniform flux
    /// nor an additional aperture for extrapolated nonparaxial rays.
    pub fn geometry(&self) -> Pupil {
        self.pupil
    }

    /// Launch at the supplied absolute x and y coordinates in metres.
    pub fn sample(&self, id: u64, xy: [f64; 2]) -> Result<PupilSample, Error> {
        self.sample_ray(self.plane.plane_launch(id, xy))
    }

    /// Project a finite-source sample to this pupil. The direction leaves
    /// the reference ray's object point, as in [Reference::sample_from_point].
    pub fn sample_from_point(&self, id: u64, direction: [f64; 3]) -> Result<PupilSample, Error> {
        self.sample_ray(self.plane.point_launch(id, direction))
    }

    fn sample_ray(&self, launch: Ray) -> Result<PupilSample, Error> {
        let trace = self.plane.trace(launch)?;
        let point = match trace.ray.outcome {
            Outcome::Failed { .. } => None,
            Outcome::Transmitted { direction, .. } => {
                let physical = trace.detector.ok_or(Error::Numerical)?;
                let hit = self
                    .plane
                    .project(physical, direction, self.pupil.z_m, self.gap_m)?;
                let phase = self.plane.phase(launch, hit, self.reference, self.gap_m)?;
                Some(PupilPoint {
                    position_m: hit.position_m,
                    phase,
                })
            }
        };
        Ok(PupilSample { trace, point })
    }
}
