//! W02–03. Axial image quality at the detector of a saved imaging design.
//! All wavelengths have their own traced exit pupil and one common image grid.
use crate::{Design, comparison::normalized_weights};
use meridian_core::diffraction::Image;
use serde::Serialize;
use std::{
    fmt,
    sync::atomic::{AtomicBool, Ordering},
};

mod pupil;

const ANNULI: usize = 4096;

/// Resolution parameter for the W31 grid family.
pub const LAGS: [usize; 5] = [8, 32, 64, 128, 256];

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Quality {
    pub revision: u64,
    /// Distance from the rear vertex to the detector.
    pub gap_m: f64,
    /// Equal-area incident annuli per spectral line.
    pub annuli: usize,
    pub lag: usize,
    pub side: usize,
    pub padded_side: usize,
    /// PSF pixel pitch in the image plane, in metres.
    pub pitch_m: f64,
    /// OTF bin spacing in cycles per metre.
    pub frequency_step_per_m: f64,
    pub lines: Vec<Wavefront>,
    pub weighted: Profile,
}

/// Signed Zernike coefficients in waves. Uniform area on the mapped exit
/// disk, normalized to its actual rim. The basis is 1, 2x, 2y, √3(2ρ²−1).
/// Symmetry makes both tilts identically zero. No mode is removed for PSF.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Wavefront {
    /// Vacuum wavelength.
    pub wavelength_m: f64,
    /// Saved relative detected energy before normalization.
    pub weight: f64,
    pub image_index: f64,
    /// Exit plane to detector in the final medium.
    pub distance_m: f64,
    /// Absolute paraxial exit plane z, possibly virtual.
    pub pupil_z_m: f64,
    /// Traced radius in the exit plane at the incident disk edge.
    pub rim_m: f64,
    /// Spacing of Cartesian samples in the exit plane.
    pub pupil_pitch_m: f64,
    /// Pairs of normalized exit radius and unwrapped waves relative
    /// to the chief ray. Includes both center and rim.
    pub waves: Vec<[f64; 2]>,
    pub piston: f64,
    pub tilt_x: f64,
    pub tilt_y: f64,
    pub defocus: f64,
    /// RMS after subtracting the mean.
    pub without_piston: f64,
    /// RMS after subtracting all four modes.
    pub residual: f64,
    pub profile: Profile,
}

/// Positive x cuts starting at the center. Multiply the zero-based bin
/// by pitch_m for PSF radius, by frequency_step_per_m for OTF frequency.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Profile {
    pub psf_per_m2: Vec<f64>,
    /// Real and imaginary parts. The real part retains contrast reversals.
    pub otf: Vec<[f64; 2]>,
    pub mtf: Vec<f64>,
    /// Integrated over the entire 2D periodic image.
    pub energy: f64,
    /// Cartesian pupil power / incident disk power, before normalization.
    pub power_ratio: f64,
    /// An adjacent illuminated sample pair differs by at least half a wave.
    /// Absence does not guarantee resolved phase or a resolved pupil rim.
    pub phase_alias_risk: bool,
    /// Continuous support bound. The mixture uses the largest line cutoff.
    pub cutoff_per_m: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Cancelled,
    Invalid(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => f.write_str("image quality calculation cancelled"),
            Self::Invalid(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for Error {}

/// Compute at the current detector without refocusing or changing the project.
/// Requires a 1.1 on-axis field with the illuminated stop first, lossless
/// centered transport, and a clear, upright, increasing sampled pupil map.
/// The phase reference is the converging sphere centered on the axial
/// detector intercept. Positive phase uses exp(+iφ), relative to the chief.
///
/// The 4L square is padded to 8L to avoid circular autocorrelation overlap.
/// Padding refines only the image pitch. Increase L (see [LAGS]) and compare
/// the PSF, signed transfer and power ratio at fixed physical coordinates.
/// Check [Profile::phase_alias_risk] even when power is close to unity.
/// Cancellation is checked between radial traces, Cartesian rows and FFTs.
/// No partial result is returned.
pub fn compute(design: &Design, lag: usize, cancel: &AtomicBool) -> Result<Quality, Error> {
    check(cancel)?;
    if !LAGS.contains(&lag) {
        return Err(Error::Invalid(format!("expected lag in {LAGS:?}")));
    }
    let imaging = design
        .imaging()
        .filter(|s| s.fields.iter().any(|f| f.angle_deg == 0.))
        .ok_or_else(|| {
            Error::Invalid("image quality requires a 1.1 project with a 0° field".into())
        })?;
    if design.stop() != 0 {
        return Err(Error::Invalid(
            "image quality requires the first surface to be the stop".into(),
        ));
    }
    let (_, fractions) = normalized_weights(imaging, design.wavelengths(), 1)
        .map_err(|e| Error::Invalid(e.to_string()))?;
    let mut plans = Vec::with_capacity(fractions.len());
    let mut max_cutoff: f64 = 0.;
    for i in 0..fractions.len() {
        check(cancel)?;
        let plan = pupil::Plan::new(design, i).map_err(|e| e.line(i))?;
        max_cutoff = max_cutoff.max(plan.cutoff);
        plans.push(plan);
    }
    // W31: 100 cycles/mm at bin L for the supplied pair. Scale by
    // powers of two for other apertures, keeping the highest cutoff
    // between 1.75L and 3.5L with room for zero response beyond it.
    let anchor = 100_000. * (max_cutoff / 175_000.).log2().floor().exp2();
    let step = anchor / lag as f64;
    let mut lines = Vec::with_capacity(plans.len());
    for (i, plan) in plans.into_iter().enumerate() {
        lines.push(plan.compute(lag, step, cancel).map_err(|e| e.line(i))?);
    }
    check(cancel)?;
    let weighted = Profile::combine(&lines, &fractions, max_cutoff);
    check(cancel)?;
    Ok(Quality {
        revision: design.revision(),
        gap_m: design.gap_m(),
        annuli: ANNULI,
        lag,
        side: 4 * lag,
        padded_side: 8 * lag,
        pitch_m: 1. / ((8 * lag) as f64 * step),
        frequency_step_per_m: step,
        lines,
        weighted,
    })
}

impl Error {
    fn line(self, i: usize) -> Self {
        match self {
            Self::Cancelled => Self::Cancelled,
            Self::Invalid(message) => Self::Invalid(format!("line {}: {message}", i + 1)),
        }
    }
}

fn check(cancel: &AtomicBool) -> Result<(), Error> {
    if cancel.load(Ordering::Relaxed) {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}

fn sum(terms: impl Iterator<Item = f64>) -> f64 {
    let (mut total, mut error) = (0., 0.);
    for term in terms {
        let corrected = term - error;
        let next = total + corrected;
        error = (next - total) - corrected;
        total = next;
    }
    total
}

impl Profile {
    fn cut(image: Image, step: f64, power_ratio: f64, cutoff: f64) -> Result<Self, Error> {
        if (image.frequency_step_per_m - step).abs() > 8. * f64::EPSILON * step {
            return Err(Error::Invalid("unresolved common image axes".into()));
        }
        let center = image.side / 2 * (image.side + 1);
        let bins = center..center + image.side / 2;
        let otf = image.otf[bins.clone()].to_vec();
        let area = image.pitch_m.powi(2);
        let energy = sum(image.psf_per_m2.iter().map(|s| s * area));
        if !energy.is_normal() {
            return Err(Error::Invalid("unresolved image energy".into()));
        }
        Ok(Self {
            psf_per_m2: image.psf_per_m2[bins].to_vec(),
            mtf: otf.iter().map(|[x, y]| x.hypot(*y)).collect(),
            otf,
            energy,
            power_ratio,
            phase_alias_risk: image.phase_alias_risk,
            cutoff_per_m: cutoff,
        })
    }

    // Fourier transformation is linear. Adding registered complex OTF
    // cuts is equivalent to transforming the incoherent PSF sum, while
    // avoiding a second full image buffer. Magnitude must come last.
    fn combine(lines: &[Wavefront], fractions: &[f64], cutoff: f64) -> Self {
        let mean = |value: &dyn Fn(&Profile) -> f64| {
            sum(lines
                .iter()
                .zip(fractions)
                .map(|(line, w)| value(&line.profile) * w))
        };
        let bins = 0..lines[0].profile.otf.len();
        let otf: Vec<_> = bins
            .clone()
            .map(|i| [0, 1].map(|j| mean(&|p| p.otf[i][j])))
            .collect();
        Self {
            psf_per_m2: bins.map(|i| mean(&|p| p.psf_per_m2[i])).collect(),
            mtf: otf.iter().map(|[x, y]| x.hypot(*y)).collect(),
            otf,
            energy: mean(&|p| p.energy),
            power_ratio: mean(&|p| p.power_ratio),
            phase_alias_risk: lines.iter().any(|line| line.profile.phase_alias_risk),
            cutoff_per_m: cutoff,
        }
    }
}
