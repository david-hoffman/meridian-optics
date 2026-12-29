//! W20 exit phase, W25 radial transport, and a uniform *exit* area projection.
use super::{ANNULI, Error, Profile, Wavefront, check, sum};
use crate::Design;
use meridian_core::{
    Ray,
    diffraction::{Grid, Sample, monochromatic},
    wavefront::{ExitPupil, Reference},
};
use std::{f64::consts::PI, sync::atomic::AtomicBool};

#[derive(Clone, Copy)]
struct Node {
    rho2: f64,
    waves: f64,
}

fn trace(pupil: &ExitPupil<'_>, ring: usize, radius: f64) -> Result<Node, Error> {
    let r = radius * (ring as f64 / ANNULI as f64).sqrt();
    let ray = pupil
        .sample(ring as u64 + 1, [r, 0.])
        .map_err(|e| Error::Invalid(format!("ring {ring}: {e}")))?;
    let hit = ray.point.ok_or_else(|| {
        Error::Invalid(format!(
            "lost ray at ring {ring}: {:?}",
            ray.trace.ray.outcome
        ))
    })?;
    let [x, y, _] = hit.position_m;
    let rho2 = x * x;
    if y != 0. || (ring == 0 && x != 0.) || (ring != 0 && (x <= 0. || !rho2.is_normal())) {
        return Err(Error::Invalid(format!(
            "expected a centered, upright exit pupil at ring {ring}"
        )));
    }
    Ok(Node {
        rho2,
        waves: hit.phase.waves,
    })
}

/// Measure each true rim before choosing a common image scale. Keep only
/// the geometry here, so memory for the annuli and FFT scales with one line.
pub(super) struct Plan<'a> {
    pupil: ExitPupil<'a>,
    radius: f64,
    weight: f64,
    vacuum_m: f64,
    image_index: f64,
    distance_m: f64,
    rim: Node,
    pub(super) cutoff: f64,
}

impl<'a> Plan<'a> {
    pub(super) fn new(design: &'a Design, i: usize) -> Result<Self, Error> {
        let system = design.system_at(i);
        let line = &design.wavelengths()[i];
        let chief = Ray {
            id: 0,
            position: [0., 0., design.launch_z_m()],
            direction: [0., 0., 1.],
        };
        // The auxiliary plane physically clears even a convex rear sag.
        // Projection back to a virtual pupil is in the final medium.
        let rear = *system.surfaces().last().unwrap();
        let sag = (rear.z_at(rear.semi_diameter) - rear.vertex_z).max(0.);
        let plane_gap = sag.midpoint(design.gap_m());
        let reference = Reference::new(system, chief, plane_gap, design.gap_m(), line.value)
            .map_err(|e| Error::Invalid(e.to_string()))?;
        let pupil = reference
            .exit_pupil(design.stop())
            .map_err(|e| Error::Invalid(e.to_string()))?;
        let distance_m = reference.center_m()[2] - pupil.geometry().z_m;
        let radius = design.beam_diameter_m() * 0.5;
        let rim = trace(&pupil, ANNULI, radius)?;
        let cutoff = 2. * rim.rho2.sqrt() / ((line.value / rear.n_after) * distance_m);
        if !cutoff.is_normal() || cutoff <= 0. {
            return Err(Error::Invalid("unresolved diffraction scale".into()));
        }
        Ok(Self {
            pupil,
            radius,
            weight: line.weight,
            vacuum_m: line.value,
            image_index: rear.n_after,
            distance_m,
            rim,
            cutoff,
        })
    }

    pub(super) fn compute(
        self,
        lag: usize,
        step: f64,
        cancel: &AtomicBool,
    ) -> Result<Wavefront, Error> {
        let mut nodes = Vec::with_capacity(ANNULI + 1);
        for i in 0..ANNULI {
            check(cancel)?;
            nodes.push(trace(&self.pupil, i, self.radius)?);
        }
        nodes.push(self.rim);
        let incident_step = self.radius.powi(2) / ANNULI as f64;
        for (i, pair) in nodes.windows(2).enumerate() {
            let span = pair[1].rho2 - pair[0].rho2;
            let irradiance = incident_step / span;
            if !irradiance.is_normal() || irradiance <= 0. {
                return Err(Error::Invalid(format!(
                    "folded or unresolved pupil at ring {}",
                    i + 1
                )));
            }
        }
        let grid = Grid {
            side: 4 * lag,
            padded_side: 8 * lag,
            pupil_pitch_m: (self.vacuum_m / self.image_index) * self.distance_m * step,
            distance_m: self.distance_m,
            vacuum_m: self.vacuum_m,
            image_index: self.image_index,
        };
        let n = grid.side;
        let d = grid.pupil_pitch_m;
        if !d.is_normal() || d <= 0. || self.rim.rho2.sqrt() > 0.5 * n as f64 * d {
            return Err(Error::Invalid("pupil does not fit sampling square".into()));
        }
        let coord = |i: usize| (i as f64 + 0.5 - 0.5 * n as f64) * d;
        let mut samples = Vec::with_capacity(n * n);
        for y in (0..n).map(coord) {
            check(cancel)?;
            for x in (0..n).map(coord) {
                samples.push(sample(&nodes, incident_step, x * x + y * y));
            }
        }
        let power_ratio = sum(samples.iter().map(|s| s.amplitude.powi(2))) * d.powi(2)
            / (PI * self.radius.powi(2));
        if !power_ratio.is_normal() || power_ratio <= 0. {
            return Err(Error::Invalid(
                "unresolved pupil power, refine sampling".into(),
            ));
        }
        check(cancel)?;
        let image = monochromatic(grid, &samples).map_err(|e| Error::Invalid(e.to_string()))?;
        check(cancel)?;
        let profile = Profile::cut(image, step, power_ratio, self.cutoff)?;
        let [piston, defocus, without_piston, residual] = project(&nodes, self.rim.rho2);
        let waves = (0..=256)
            .map(|i| {
                let rho = i as f64 / 256.;
                [
                    rho,
                    sample(&nodes, incident_step, rho * rho * self.rim.rho2).waves,
                ]
            })
            .collect();
        Ok(Wavefront {
            wavelength_m: self.vacuum_m,
            weight: self.weight,
            image_index: self.image_index,
            distance_m: self.distance_m,
            pupil_z_m: self.pupil.geometry().z_m,
            rim_m: self.rim.rho2.sqrt(),
            pupil_pitch_m: d,
            waves,
            piston,
            tilt_x: 0.,
            tilt_y: 0.,
            defocus,
            without_piston,
            residual,
            profile,
        })
    }
}

// Equal incident power per annulus. The irradiance is d(r²)/d(ρ²).
// Phase is interpolated before wrapping, and the physical rim is inclusive.
fn sample(nodes: &[Node], incident_step: f64, rho2: f64) -> Sample {
    let i = nodes.partition_point(|node| node.rho2 < rho2).max(1);
    if i == nodes.len() {
        return Sample {
            amplitude: 0.,
            waves: 0.,
        };
    }
    let (left, right) = (nodes[i - 1], nodes[i]);
    let span = right.rho2 - left.rho2;
    let fraction = (rho2 - left.rho2) / span;
    Sample {
        amplitude: (incident_step / span).sqrt(),
        waves: left.waves + fraction * (right.waves - left.waves),
    }
}

// u = ρ²/rim² is uniform in projected exit area. Two Gauss points
// integrate both the mode products and the squared residual exactly
// for the piecewise linear interpolant. Subtract before squaring so
// that small remaining aberrations survive large piston and defocus.
fn project(nodes: &[Node], rim2: f64) -> [f64; 4] {
    let root = 3_f64.sqrt();
    let quadrature = nodes.windows(2).flat_map(|pair| {
        let (a, b) = (pair[0], pair[1]);
        let weight = (b.rho2 - a.rho2) / rim2 * 0.5;
        [-root / 6., root / 6.].map(move |shift| {
            let t = 0.5 + shift;
            let u = a.rho2 / rim2 + t * (2. * weight);
            let waves = a.waves + t * (b.waves - a.waves);
            (weight, waves, root * (2. * u - 1.))
        })
    });
    let piston = sum(quadrature.clone().map(|(w, y, _)| w * y));
    let defocus = sum(quadrature.clone().map(|(w, y, z)| w * (y - piston) * z));
    let rms = |c: f64| {
        sum(quadrature
            .clone()
            .map(|(w, y, z)| w * (y - piston - c * z).powi(2)))
        .sqrt()
    };
    [piston, defocus, rms(0.), rms(defocus)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_modes_use_exit_area_and_leave_higher_orders() {
        // t=2u−1 is uniform on [−1,1]. The even |t| term has mean 1/2,
        // variance 1/12 and zero projection on the odd √3 t term.
        let nodes = [0., 0.1, 0.5, 0.85, 1.].map(|u: f64| {
            let t = 2. * u - 1.;
            Node {
                rho2: 25e-6 * u,
                waves: 2. - 3. * t + t.abs(),
            }
        });
        let actual = project(&nodes, 25e-6);
        let expected = [
            2.5,
            -3_f64.sqrt(),
            (37_f64 / 12.).sqrt(),
            (1_f64 / 12.).sqrt(),
        ];
        for (a, b) in actual.into_iter().zip(expected) {
            assert!((a - b).abs() < 1e-14);
        }
    }
}
