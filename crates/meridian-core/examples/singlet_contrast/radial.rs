//! Radial interpolation for the W25 and W31 on-axis experiments in air.
//! The chosen examples have upright pupils and lossless, uniform launch disks.
use super::Result;
use meridian_core::{
    diffraction::{Grid, Sample},
    wavefront::Reference,
};
use std::io;

const FREQUENCY: f64 = 100_000.; // cycles/m

pub(super) struct Node {
    pub(super) radius_squared: f64,
    waves: f64,
}

pub(super) struct Profile {
    pub(super) nodes: Vec<Node>,
    pub(super) distance_m: f64,
    pub(super) incident_step: f64,
}

impl Profile {
    pub(super) fn from_reference(
        reference: &Reference<'_>,
        stop: usize,
        radius: f64,
        rings: usize,
    ) -> Result<Self> {
        if rings == 0 || !radius.is_normal() || radius <= 0. {
            return Err("expected a nonempty radial grid".into());
        }
        let pupil = reference.exit_pupil(stop)?;
        let mut nodes = Vec::with_capacity(rings + 1);
        for i in 0..=rings {
            let r = radius * (i as f64 / rings as f64).sqrt();
            let sample = pupil.sample(i as u64 + 1, [r, 0.])?;
            let point = sample.point.ok_or_else(|| {
                io::Error::other(format!(
                    "lost ray at ring {i}: {:?}",
                    sample.trace.ray.outcome
                ))
            })?;
            let [x, y, _] = point.position_m;
            if y != 0. || x < 0. || (i == 0 && x != 0.) {
                return Err("expected a centered, upright meridional pupil".into());
            }
            nodes.push(Node {
                radius_squared: x * x,
                waves: point.phase.waves,
            });
        }
        let profile = Self {
            nodes,
            distance_m: reference.center_m()[2] - pupil.geometry().z_m,
            incident_step: radius.powi(2) / rings as f64,
        };
        profile.validate()?;
        Ok(profile)
    }

    pub(super) fn validate(&self) -> Result<()> {
        if self.nodes.len() < 2
            || self
                .nodes
                .iter()
                .any(|node| !node.radius_squared.is_finite() || !node.waves.is_finite())
            || self
                .nodes
                .windows(2)
                .any(|pair| pair[1].radius_squared <= pair[0].radius_squared)
        {
            return Err("unresolved or folded annular mapping".into());
        }
        Ok(())
    }

    // d(r²)/d(ρ²) is the ratio of incident to exit annulus areas.
    // Interpolate phase in the same squared-radius coordinate.
    pub(super) fn sample(&self, rho2: f64) -> Sample {
        let i = self
            .nodes
            .partition_point(|node| node.radius_squared < rho2)
            .max(1);
        if i == self.nodes.len() {
            return Sample {
                amplitude: 0.,
                waves: 0.,
            };
        }
        let (left, right) = (&self.nodes[i - 1], &self.nodes[i]);
        let span = right.radius_squared - left.radius_squared;
        let fraction = (rho2 - left.radius_squared) / span;
        Sample {
            amplitude: (self.incident_step / span).sqrt(),
            waves: left.waves + fraction * (right.waves - left.waves),
        }
    }

    pub(super) fn pupil(&self, lag: usize, vacuum_m: f64) -> Result<(Grid, Vec<Sample>)> {
        // Pin 100 cycles/mm to an exact bin at every focus and resolution.
        let d = vacuum_m * self.distance_m * FREQUENCY / lag as f64;
        let n = 4 * lag;
        let m = 2 * n;
        if self.nodes.last().unwrap().radius_squared > (0.5 * n as f64 * d).powi(2) {
            return Err("pupil does not fit the sampling square".into());
        }
        let grid = Grid {
            side: n,
            padded_side: m,
            pupil_pitch_m: d,
            distance_m: self.distance_m,
            vacuum_m,
            image_index: 1.,
        };
        let mut samples = Vec::with_capacity(n * n);
        let coord = |i| (i as f64 + 0.5 - 0.5 * n as f64) * d;
        for y in (0..n).map(coord) {
            for x in (0..n).map(coord) {
                samples.push(self.sample(x * x + y * y));
            }
        }
        Ok((grid, samples))
    }
}
