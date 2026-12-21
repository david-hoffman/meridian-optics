//! One detector for all wavelengths and fields. A trial always requires a
//! new comparison at the stored gap before showing its optical results.
use crate::{Design, job::JobError, worker::ImagingSnapshot};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FocusCriterion {
    /// Minimum sampled radius about each field's moving centroid.
    Rms,
    /// Back focal length of the prescription's reference wavelength.
    Paraxial,
}

impl ImagingSnapshot {
    /// The full weighted spot at the actual detector, when all area
    /// samples are resolved and some light reaches the image.
    pub fn resolved_rms_m(&self) -> Result<f64, JobError> {
        let report = self.report();
        if report.unresolved_flux > 0. {
            return Err("Unresolved area rays prevent a weighted focus comparison".into());
        }
        report
            .rms_radius_m
            .ok_or_else(|| "No transmitted area rays".into())
    }

    /// Read a solved gap in metres without retracing or moving the detector.
    /// A line selected for display never changes the paraxial reference.
    pub fn focus_gap_m(&self, criterion: FocusCriterion) -> Result<f64, JobError> {
        self.resolved_rms_m()?;
        let report = self.report();
        let gap_m = match criterion {
            FocusCriterion::Rms => report
                .common_gap_m?
                .ok_or("No unique forward RMS minimum clear of the optics")?,
            FocusCriterion::Paraxial => {
                let reference = self.design().imaging().unwrap().reference_line;
                report.first_order[reference]
                    .focal
                    .ok_or("The reference system is afocal")?
                    .bfl_m
            }
        };
        self.design().checked_gap(gap_m)
    }
}

impl Design {
    fn checked_gap(&self, gap_m: f64) -> Result<f64, JobError> {
        if gap_m <= 0. || !self.clears_optics(gap_m) {
            return Err(
                "The focus must be forward of the rear vertex and clear every surface".into(),
            );
        }
        Ok(gap_m)
    }

    /// Compile an independent copy at a new rear-vertex gap in metres.
    /// Retain the original file units and validate the rounded stored value.
    pub fn trial_detector(&self, gap_m: f64, revision: u64) -> Result<Self, JobError> {
        self.checked_gap(gap_m)?;
        let mut copy = self.prescription().clone();
        copy.surfaces.last_mut().unwrap().gap = gap_m / copy.units.length.metres();
        Ok(Self::compile(copy, revision)?)
    }
}
