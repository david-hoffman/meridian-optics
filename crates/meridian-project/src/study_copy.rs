//! An opt-in conversion between two different pupil conventions.
//! The source remains a version 1.0 project. See docs/project-versions.md.
use crate::{
    Design,
    comparison::{Comparison, LineReport},
    job::{JobError, Run},
    schema::{FieldSpec, Imaging, ObjectKind, Version},
};
use meridian_core::{Cancelled, spot};
use std::sync::atomic::{AtomicBool, Ordering};

fn check(cancel: &AtomicBool) -> Result<(), JobError> {
    if cancel.load(Ordering::Relaxed) {
        return Err(Cancelled.into());
    }
    Ok(())
}

impl Design {
    /// Construct a separate 1.1 study for a monochromatic, on-axis 1.0
    /// project with a first-surface stop. Both CPU analyses must succeed and
    /// agree on the common area rays. This operation never writes a file.
    pub fn verified_study_copy(
        &self,
        revision: u64,
        cancel: &AtomicBool,
    ) -> Result<Self, JobError> {
        self.checked_study(revision, cancel)
            .map(|(design, _)| design)
    }

    // The desktop needs the verified report itself. Do not run a second
    // comparison or pair a report with a separately compiled document.
    pub(crate) fn checked_study(
        &self,
        revision: u64,
        cancel: &AtomicBool,
    ) -> Result<(Self, Comparison), JobError> {
        check(cancel)?;
        let p = self.prescription();
        if p.schema != (Version { major: 1, minor: 0 }) {
            return Err("A study copy requires a version 1.0 project.".into());
        }
        if self.wavelengths().len() != 1 {
            return Err("A study copy requires exactly one wavelength.".into());
        }
        if self.stop() != 0 {
            return Err("The stop must be the first surface to preserve the launch disk.".into());
        }
        // Conversion to SI can hide a one-step excess in the file units.
        // Design::compile checks the SI radius independently.
        if p.object.beam_diameter > 2.0 * p.surfaces[0].semi_diameter {
            return Err("The incident beam overfills the first-surface stop.".into());
        }

        let mut copy = p.clone();
        copy.schema.minor = 1;
        copy.object.kind = ObjectKind::InfiniteFields;
        copy.imaging = Some(Imaging {
            fields: vec![FieldSpec {
                angle_deg: 0.,
                weight: 1.,
            }],
            reference_line: 0,
        });
        let study = Self::compile(copy, revision)?;
        let launch = self.analyze(&[], cancel)?;
        launch.report.require_resolved()?;
        let comparison = study.compare(cancel)?;
        let field = &comparison.fields[0];
        if comparison.unresolved_flux != 0. || field.combined.is_none() {
            return Err("The study has unresolved area rays.".into());
        }
        self.verify_area(&launch, &field.lines[0], cancel)?;
        if launch.report.spot.transmitted == 0 {
            return Err("There are no transmitted area rays to verify at the detector.".into());
        }
        check(cancel)?;
        Ok((study, comparison))
    }

    fn verify_area(
        &self,
        run: &Run,
        line: &LineReport,
        cancel: &AtomicBool,
    ) -> Result<(), JobError> {
        // Compare the conditional line, whose weight sequence and order
        // are identical to the launch disk. The field uses normalized
        // spectral weights and can round its aggregate flux differently.
        let n = run.results.len();
        if n != line.samples.len() || line.metrics.map(|m| m.spot) != Some(run.report.spot) {
            return Err("Study area count or spot differs from the source.".into());
        }
        for (i, (result, sample)) in run.results.iter().zip(&line.samples).enumerate() {
            if i % 4096 == 0 {
                check(cancel)?;
            }
            let ray = run.pupil.rays[i];
            let [x, y, _] = ray.position;
            let same = sample
                .aimed
                .is_ok_and(|a| a.ray == ray && a.outcome == result.outcome);
            if !same
                || sample.id != result.id
                || sample.target_m != [x, y]
                || sample.weight != run.pupil.weights[i]
                || sample.sensor_m
                    != spot::intercept(result.outcome, self.rear_z_m(), self.gap_m())?
            {
                return Err(format!("study area ray {} differs from the source", result.id).into());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn study_copy_rejects_one_changed_ray_even_if_the_report_is_unchanged() {
        let cancel = AtomicBool::new(false);
        let src = Design::load(include_str!("../../../examples/singlet.json"), 1).unwrap();
        let dst = src.verified_study_copy(2, &cancel).unwrap();
        let run = src.analyze(&[], &cancel).unwrap();
        let mut report = dst.compare(&cancel).unwrap();
        let line = &mut report.fields[0].lines[0];
        let original = line.samples[7];
        for i in 0..5 {
            let s = &mut line.samples[7];
            *s = original;
            match i {
                0 => s.weight = s.weight.next_up(),
                1 => s.target_m[0] = s.target_m[0].next_down(),
                2 => s.aimed.as_mut().unwrap().ray.id += 1,
                3 => s.sensor_m = None,
                _ => s.id += 1,
            }
            let err = src.verify_area(&run, line, &cancel).unwrap_err();
            assert!(err.to_string().contains("area ray 7"), "{err}");
        }
        line.samples[7] = original;
        src.verify_area(&run, line, &cancel).unwrap();
        cancel.store(true, Ordering::Relaxed);
        let err = src.verify_area(&run, line, &cancel).unwrap_err();
        assert!(err.is::<Cancelled>());
    }
}
