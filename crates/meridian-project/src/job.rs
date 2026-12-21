//! Deterministic CPU jobs shared by the CLI and desktop. Only the requested
//! chunk's paths need to be in memory during a full diagnostic export.
use crate::Design;
use meridian_core::{
    Backend, Cpu, Failure, Outcome, Paths, RayResult,
    first_order::{self, Conjugate, ConjugateError, FirstOrder},
    spot::{self, Analysis, Pupil},
};
use std::{
    collections::BTreeMap,
    error::Error,
    sync::atomic::{AtomicBool, Ordering},
};

pub type JobError = Box<dyn Error + Send + Sync>;

#[derive(Debug)]
pub struct Report {
    pub revision: u64,
    pub first_order: FirstOrder,
    pub spot: Analysis,
    pub status_counts: BTreeMap<&'static str, usize>,
    pub failures: BTreeMap<String, BTreeMap<&'static str, usize>>,
}

pub fn status(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Transmitted { .. } => "transmitted",
        Outcome::Failed { reason, .. } => match reason {
            Failure::InvalidInput => "invalid_input",
            Failure::Miss => "miss",
            Failure::Clipped => "clipped",
            Failure::Grazing => "grazing",
            Failure::TotalInternalReflection => "total_internal_reflection",
            Failure::NonForward => "non_forward",
            Failure::Numerical => "numerical",
        },
    }
}

pub struct Run {
    pub pupil: Pupil,
    pub results: Vec<RayResult>,
    pub report: Report,
}

/// One isotropic point in incident air. All lengths in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointSource {
    /// Positive axial distance in front of the first vertex.
    pub distance_m: f64,
    /// Signed y position of the point, x = 0.
    pub height_m: f64,
    /// Projected radius of the selected disk on the first face.
    pub radius_m: f64,
}

/// Temporary illumination of an immutable 1.0 design at 1 W/sr.
/// A singular paraxial result need not prevent a physical trace.
#[derive(Debug)]
pub struct PointPreview {
    pub revision: u64,
    pub source: PointSource,
    pub conjugate: Result<Conjugate, ConjugateError>,
    /// Fluxes in watts. The current spot uses the saved detector.
    pub spot: Analysis,
    pub failures: BTreeMap<String, BTreeMap<&'static str, usize>>,
}

struct Traced {
    results: Vec<RayResult>,
    status_counts: BTreeMap<&'static str, usize>,
    failures: BTreeMap<String, BTreeMap<&'static str, usize>>,
    spot: Analysis,
}

fn check(cancel: &AtomicBool) -> Result<(), JobError> {
    if cancel.load(Ordering::Relaxed) {
        Err(meridian_core::Cancelled.into())
    } else {
        Ok(())
    }
}

impl Design {
    /// Replace only the illumination for this calculation. Later stops
    /// and apertures remain in the physical trace. No design is modified.
    pub fn preview_point_source(
        &self,
        source: PointSource,
        cancel: &AtomicBool,
    ) -> Result<PointPreview, JobError> {
        check(cancel)?;
        if self.imaging().is_some() || self.wavelengths().len() != 1 {
            return Err("point preview requires one wavelength in a version 1.0 design".into());
        }
        // Compiled projects put the first vertex at z = 0.
        let sampling = self.prescription().analysis;
        let pupil = spot::point_source_checked(
            self.system(),
            [0., source.height_m, -source.distance_m],
            source.radius_m,
            sampling.rings,
            sampling.azimuths,
            || check(cancel),
        )?;
        let traced = self.trace_pupil(&pupil, Paths::None, cancel, |batch| {
            for ray in batch {
                // D07 also flags shallow intersections in the roundoff
                // band as grazing. Those rays may still carry power.
                if let Outcome::Failed {
                    surface,
                    reason: Failure::InvalidInput | Failure::Numerical | Failure::Grazing,
                } = ray.outcome
                {
                    return Err(format!(
                        "point-source ray {} unresolved at {} ({})",
                        ray.id,
                        self.surface_id(surface),
                        status(ray.outcome)
                    )
                    .into());
                }
            }
            Ok(())
        })?;
        let conjugate = first_order::conjugate(self.system(), source.distance_m);
        check(cancel)?;
        Ok(PointPreview {
            revision: self.revision(),
            source,
            conjugate,
            spot: traced.spot,
            failures: traced.failures,
        })
    }

    /// Keep terminal states for cheap refocus. Select a few ray IDs for layout.
    pub fn analyze(&self, selected: &[u64], cancel: &AtomicBool) -> Result<Run, JobError> {
        self.run(Paths::Selected(selected), cancel, |_| Ok(()))
    }

    pub(crate) fn run(
        &self,
        paths: Paths<'_>,
        cancel: &AtomicBool,
        consume: impl FnMut(&mut [RayResult]) -> Result<(), JobError>,
    ) -> Result<Run, JobError> {
        if self.imaging().is_some() {
            return Err("use compare for a multi-field design".into());
        }
        check(cancel)?;
        let first_order = first_order::analyze(self.system(), self.beam_diameter_m())?;
        let sampling = self.prescription().analysis;
        let pupil = spot::disk_checked(
            self.beam_diameter_m() / 2.0,
            self.launch_z_m(),
            sampling.rings,
            sampling.azimuths,
            || check(cancel),
        )?;
        let traced = self.trace_pupil(&pupil, paths, cancel, consume)?;
        Ok(Run {
            pupil,
            results: traced.results,
            report: Report {
                revision: self.revision(),
                first_order,
                spot: traced.spot,
                status_counts: traced.status_counts,
                failures: traced.failures,
            },
        })
    }

    fn trace_pupil(
        &self,
        pupil: &Pupil,
        paths: Paths<'_>,
        cancel: &AtomicBool,
        mut consume: impl FnMut(&mut [RayResult]) -> Result<(), JobError>,
    ) -> Result<Traced, JobError> {
        let mut results = Vec::with_capacity(pupil.rays.len());
        let mut status_counts = BTreeMap::new();
        let mut failures: BTreeMap<String, BTreeMap<_, _>> = BTreeMap::new();
        // At most 65,536 hits per chunk, even for the longest supported trains.
        let chunk = (65536 / self.system().surfaces().len()).min(4096);
        for rays in pupil.rays.chunks(chunk) {
            let mut batch = Cpu.trace_batch(self.system(), rays, paths, cancel)?;
            for ray in &batch {
                let reason = status(ray.outcome);
                *status_counts.entry(reason).or_default() += 1;
                if let Outcome::Failed { surface, .. } = ray.outcome {
                    let counts = failures
                        .entry(self.surface_id(surface).to_owned())
                        .or_default();
                    *counts.entry(reason).or_default() += 1;
                }
            }
            consume(&mut batch)?;
            results.extend(batch);
        }
        check(cancel)?;
        let mut spot = spot::analyze_checked(
            &results,
            &pupil.weights,
            self.rear_z_m(),
            self.gap_m(),
            || check(cancel),
        )?;
        // The best sampled gap might intersect unsampled glass at the rim.
        spot.best = spot.best.filter(|fit| self.clears_optics(fit.gap_m));
        check(cancel)?;
        Ok(Traced {
            results,
            status_counts,
            failures,
            spot,
        })
    }
}
