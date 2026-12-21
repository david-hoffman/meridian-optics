//! W19. Uniform projected area at launch. Each phase is evaluated at
//! its own traced hit in the common observation plane.
use super::{Error, Reference};
use crate::{
    Failure, Outcome,
    spot::{self, Sum},
};
use std::{f64::consts::TAU, fmt};

/// Signed disk coefficients and direct RMS values, all in waves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiskModes {
    pub samples: usize,
    /// Mean signed phase on the sampled disk.
    pub piston: f64,
    /// Coefficients of 2X and 2Y in normalized launch coordinates.
    pub tilt_x: f64,
    pub tilt_y: f64,
    /// Coefficient of √3 (2X² + 2Y² − 1).
    pub defocus: f64,
    pub rms: f64,
    pub without_piston: f64,
    /// RMS after subtracting piston and both tilts.
    pub without_tilts: f64,
    /// RMS after also subtracting defocus.
    pub residual: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectionError {
    InvalidRadius,
    InvalidGrid,
    UnresolvedLaunch {
        id: u64,
    },
    Lost {
        id: u64,
        surface: usize,
        reason: Failure,
    },
    Phase {
        id: u64,
        source: Error,
    },
    Numerical,
}

impl fmt::Display for ProjectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRadius => {
                f.write_str("expected a positive normal launch radius in metres")
            }
            Self::InvalidGrid => write!(
                f,
                "expected at least one panel and three angles, at most {} samples",
                spot::MAX_SAMPLES
            ),
            Self::UnresolvedLaunch { id } => {
                write!(f, "cannot resolve launch offset of sample {id}")
            }
            Self::Lost {
                id,
                surface,
                reason,
            } => write!(f, "sample {id} failed at surface {surface}: {reason:?}"),
            Self::Phase { id, source } => write!(f, "sample {id}: {source}"),
            Self::Numerical => f.write_str("disk projection outside numerical range"),
        }
    }
}

impl std::error::Error for ProjectionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Phase { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl Reference<'_> {
    /// Integrate over a disk centered on the reference launch. Use two
    /// Gauss nodes per panel in squared fractional radius and equally
    /// spaced azimuths starting on +x. IDs start at zero in radius-major
    /// order. Reject the first missing phase. Nodes exclude the rim, so
    /// success only establishes transmission at the sampled positions.
    ///
    /// The weights describe launch area. They do not establish exit-pupil
    /// area or irradiance. Refine both dimensions to check convergence.
    pub fn project_launch_disk(
        &self,
        radius_m: f64,
        panels: usize,
        azimuths: usize,
    ) -> Result<DiskModes, ProjectionError> {
        self.project_launch_disk_checked(radius_m, panels, azimuths, || Ok(()))
    }

    /// Check before allocation, at most 4096 samples apart during tracing
    /// and RMS reduction, and once before returning the complete result.
    pub fn project_launch_disk_checked<E: From<ProjectionError>>(
        &self,
        radius_m: f64,
        panels: usize,
        azimuths: usize,
        check: impl FnMut() -> Result<(), E>,
    ) -> Result<DiskModes, E> {
        if !radius_m.is_normal() || radius_m <= 0. {
            return Err(ProjectionError::InvalidRadius.into());
        }
        project(
            panels,
            azimuths,
            |id, x, y| {
                let [cx, cy, _] = self.launch.position;
                let offset = |center: f64, unit: f64| {
                    let position = radius_m.mul_add(unit, center);
                    let error = (position - center) / radius_m - unit;
                    if !error.is_finite() || error.abs() > 1e-12 {
                        return Err(ProjectionError::UnresolvedLaunch { id });
                    }
                    Ok(position)
                };
                let xy = [offset(cx, x)?, offset(cy, y)?];
                let sample = self
                    .sample(id, xy)
                    .map_err(|source| ProjectionError::Phase { id, source })?;
                if let Outcome::Failed { surface, reason } = sample.trace.ray.outcome {
                    return Err(ProjectionError::Lost {
                        id,
                        surface,
                        reason,
                    });
                }
                sample
                    .phase
                    .map(|p| p.waves)
                    .ok_or(ProjectionError::Numerical)
            },
            check,
        )
    }
}

fn project<E: From<ProjectionError>>(
    panels: usize,
    azimuths: usize,
    mut phase: impl FnMut(u64, f64, f64) -> Result<f64, ProjectionError>,
    mut check: impl FnMut() -> Result<(), E>,
) -> Result<DiskModes, E> {
    const INTERVAL: usize = 4096;
    let samples = panels
        .checked_mul(2)
        .and_then(|rings| rings.checked_mul(azimuths))
        .filter(|&n| n > 0 && n <= spot::MAX_SAMPLES && azimuths >= 3)
        .ok_or(ProjectionError::InvalidGrid)?;
    check()?;
    let mut values = Vec::with_capacity(samples);
    let mut sums: [Sum; 4] = Default::default();
    let weight = 1. / samples as f64;
    let root = 3_f64.sqrt();
    for panel in 0..panels {
        for shift in [-root / 6., root / 6.] {
            let u = (panel as f64 + 0.5 + shift) / panels as f64;
            let r = u.sqrt();
            let focus = root * (2. * u - 1.);
            for j in 0..azimuths {
                let i = values.len();
                if i != 0 && i.is_multiple_of(INTERVAL) {
                    check()?;
                }
                let (s, c) = (TAU * j as f64 / azimuths as f64).sin_cos();
                let (x, y) = (r * c, r * s);
                let waves = phase(i as u64, x, y)?;
                let basis = [1., 2. * x, 2. * y, focus];
                for (sum, mode) in sums.iter_mut().zip(basis) {
                    sum.add_product(weight, waves, mode)
                        .map_err(|_| ProjectionError::Numerical)?;
                }
                values.push((waves, 2. * x, 2. * y, focus));
            }
        }
    }
    let [piston, tilt_x, tilt_y, defocus] = sums.map(|s| s.value);
    // Compute residuals pointwise. Subtracting integrated squared
    // coefficients can lose the entire residual of an almost pure mode.
    let mut norms = [0_f64; 4];
    for (i, (w, x, y, d)) in values.into_iter().enumerate() {
        if i.is_multiple_of(INTERVAL) {
            check()?;
        }
        let centered = w - piston;
        let detrended = (-tilt_y).mul_add(y, (-tilt_x).mul_add(x, centered));
        let residual = (-defocus).mul_add(d, detrended);
        for (norm, v) in norms.iter_mut().zip([w, centered, detrended, residual]) {
            *norm = norm.hypot(v);
        }
    }
    let rms = norms.map(|v| v / (samples as f64).sqrt());
    if !rms.iter().all(|x| x.is_finite()) {
        return Err(ProjectionError::Numerical.into());
    }
    check()?;
    let [rms, without_piston, without_tilts, residual] = rms;
    Ok(DiskModes {
        samples,
        piston,
        tilt_x,
        tilt_y,
        defocus,
        rms,
        without_piston,
        without_tilts,
        residual,
    })
}

#[cfg(test)]
mod tests;
