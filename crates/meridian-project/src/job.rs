//! Deterministic CPU jobs shared by the CLI and desktop. Only the requested
//! chunk's paths need to be in memory during a full diagnostic export.
use crate::Design;
use meridian_core::{
    Backend, Cpu, Failure, Outcome, Paths, RayResult,
    first_order::{self, FirstOrder},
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

impl Design {
    /// Keep terminal states for cheap refocus. Select a few ray IDs for layout.
    pub fn analyze(&self, selected: &[u64], cancel: &AtomicBool) -> Result<Run, JobError> {
        self.run(Paths::Selected(selected), cancel, |_| Ok(()))
    }

    pub(crate) fn run(
        &self,
        paths: Paths<'_>,
        cancel: &AtomicBool,
        mut consume: impl FnMut(&mut [RayResult]) -> Result<(), JobError>,
    ) -> Result<Run, JobError> {
        if self.imaging().is_some() {
            return Err("use compare for a multi-field design".into());
        }
        let check = || -> Result<(), JobError> {
            if cancel.load(Ordering::Relaxed) {
                Err(meridian_core::Cancelled.into())
            } else {
                Ok(())
            }
        };
        check()?;
        let first_order = first_order::analyze(self.system(), self.beam_diameter_m())?;
        let sampling = self.prescription().analysis;
        let pupil = spot::disk_checked(
            self.beam_diameter_m() / 2.0,
            self.launch_z_m(),
            sampling.rings,
            sampling.azimuths,
            check,
        )?;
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
        check()?;
        let mut spot = spot::analyze_checked(
            &results,
            &pupil.weights,
            self.rear_z_m(),
            self.gap_m(),
            check,
        )?;
        // The best sampled gap might intersect unsampled glass at the rim.
        spot.best = spot.best.filter(|fit| self.clears_optics(fit.gap_m));
        check()?;
        Ok(Run {
            pupil,
            results,
            report: Report {
                revision: self.revision(),
                first_order,
                spot,
                status_counts,
                failures,
            },
        })
    }
}
