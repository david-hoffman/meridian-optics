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
    /// The current and best spots are also absent on unresolved launches.
    /// Inspect [Report::unresolved_count] before interpreting an empty spot.
    pub spot: Analysis,
    /// Distinct launch rings with at least one confirmed transmission.
    pub transmitted_rings: usize,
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
            Failure::CriticalAngle => "critical_angle",
            Failure::TotalInternalReflection => "total_internal_reflection",
            Failure::NonForward => "non_forward",
            Failure::Numerical => "numerical",
        },
    }
}

// The saved status vocabulary is shared by launch jobs, aimed samples
// and exported counts. A failed aim has no known launch. D07 grazing
// includes unresolved shallow hits, even if an endpoint is available.
pub(crate) fn unresolved_status(s: &str) -> bool {
    matches!(
        s,
        "invalid_input" | "numerical" | "grazing" | "critical_angle"
    ) || s.starts_with("aim_")
}

impl Report {
    /// Each collimated launch has the same positive area.
    pub fn unresolved_count(&self) -> usize {
        self.status_counts
            .iter()
            .filter(|(reason, _)| unresolved_status(reason))
            .map(|(_, count)| count)
            .sum()
    }

    /// A complete azimuth sweep at one radius can have zero sampled
    /// blur even though the rest of the pupil focuses elsewhere.
    pub fn sampling_warning(&self) -> Option<&'static str> {
        (self.transmitted_rings == 1 && self.unresolved_count() == 0).then_some(
            "Only one sampled radius contributes. Increase the ring count to check focus.",
        )
    }

    /// Refuse a spot, detector change or cache entry built on an
    /// incomplete bundle. Raw diagnostic exports remain available.
    pub fn require_resolved(&self) -> Result<(), JobError> {
        if self.unresolved_count() > 0 {
            for (surface, counts) in &self.failures {
                if let Some(reason) = counts.keys().find(|s| unresolved_status(s)) {
                    let reason = reason.replace('_', " ");
                    return Err(format!(
                        "Trace unresolved at {surface} ({reason}). Check geometry and sampling."
                    )
                    .into());
                }
            }
            return Err("Unresolved launch rays".into());
        }
        Ok(())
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
    transmitted_rings: usize,
    results: Vec<RayResult>,
    status_counts: BTreeMap<&'static str, usize>,
    failures: BTreeMap<String, BTreeMap<&'static str, usize>>,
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
                if let Outcome::Failed { surface, .. } = ray.outcome
                    && unresolved_status(status(ray.outcome))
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
            spot: self.resolved_spot(&traced, &pupil, cancel)?,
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
        let spot = if traced
            .status_counts
            .keys()
            .any(|&reason| unresolved_status(reason))
        {
            // This launch disk has equal positive weights. Only the counts
            // are needed, even if fitting the surviving rays would overflow.
            let transmitted = traced
                .status_counts
                .get("transmitted")
                .copied()
                .unwrap_or(0);
            Analysis {
                transmitted,
                total_flux: 1.,
                valid_flux: transmitted as f64 / pupil.rays.len() as f64,
                current: None,
                best: None,
            }
        } else {
            self.resolved_spot(&traced, &pupil, cancel)?
        };
        Ok(Run {
            pupil,
            results: traced.results,
            report: Report {
                revision: self.revision(),
                first_order,
                spot,
                transmitted_rings: traced.transmitted_rings,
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
        // The sampler assigns consecutive IDs in ring order. Keep
        // the end of the last occupied ring across chunk boundaries.
        let azimuths = self.prescription().analysis.azimuths as u64;
        let mut next_ring = 0;
        let mut transmitted_rings = 0;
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
                } else if ray.id >= next_ring {
                    transmitted_rings += 1;
                    next_ring = (ray.id / azimuths + 1) * azimuths;
                }
            }
            consume(&mut batch)?;
            results.extend(batch);
        }
        check(cancel)?;
        Ok(Traced {
            transmitted_rings,
            results,
            status_counts,
            failures,
        })
    }

    fn resolved_spot(
        &self,
        traced: &Traced,
        pupil: &Pupil,
        cancel: &AtomicBool,
    ) -> Result<Analysis, JobError> {
        let mut spot = spot::analyze_checked(
            &traced.results,
            &pupil.weights,
            self.rear_z_m(),
            self.gap_m(),
            || check(cancel),
        )?;
        // The best sampled gap might intersect unsampled glass at the rim.
        spot.best = spot.best.filter(|fit| self.clears_optics(fit.gap_m));
        check(cancel)?;
        Ok(spot)
    }
}
