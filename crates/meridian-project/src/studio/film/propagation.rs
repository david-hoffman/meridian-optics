//! P06. Forward angular-spectrum propagation of a periodic scalar complex field.
use super::Complex;
use meridian_core::diffraction::{MAX_SIDE, transform_square};
use std::f64::consts::{PI, TAU};

/// Equal input and output pitch in a homogeneous, transparent medium.
/// x increases with columns, y with rows. The field is periodic on the grid.
/// Distances are millimetres. All phases include the axial carrier.
#[derive(Clone, Copy, Debug)]
pub struct Plane {
    pub side: usize,
    pub pitch_mm: f64,
    pub wavelength_nm: f64,
    pub index: f64,
    pub distance_mm: f64,
}

impl Plane {
    /// Evaluate each spatial harmonic at the observation plane. Propagating
    /// modes retain their magnitude. Evanescent modes decay for positive z.
    pub fn propagate(self, input: &[[f64; 2]]) -> Result<Vec<[f64; 2]>, String> {
        let n = self.side;
        if !(2..=MAX_SIDE).contains(&n)
            || !n.is_power_of_two()
            || input.len() != n * n
            || !(1e-9..=1e6).contains(&self.pitch_mm)
            || !(1.0..=1e7).contains(&self.wavelength_nm)
            || !(1e-4..=100.).contains(&self.index)
            || !(0.0..=1e6).contains(&self.distance_mm)
        {
            return Err("Invalid scalar plane, wavelength, index or propagation distance".into());
        }
        let in_medium = self.wavelength_nm * 1e-6 / self.index;
        let waves = self.distance_mm / in_medium;
        if waves.next_up() - waves > 1e-8 {
            return Err("Propagation phase exceeds available precision".into());
        }
        let mut output = input.to_vec();
        transform_square(&mut output, n, false).map_err(|e| e.to_string())?;
        let spacing = in_medium / (n as f64 * self.pitch_mm);
        // The transfer depends on squared frequency. Fold the unshifted
        // harmonics, treating the Nyquist frequency only once.
        let sine2: Vec<_> = (0..n)
            .map(|i| (i.min(n - i) as f64 * spacing).powi(2))
            .collect();
        for (i, v) in output.iter_mut().enumerate() {
            let q = sine2[i % n] + sine2[i / n];
            if q <= 1. {
                let k = (1. - q).sqrt();
                // Keep the small relative phase separate from the common
                // carrier to resolve low spatial frequencies over long paths.
                let relative = -waves * q / (1. + k);
                let (s, c) = (TAU * (waves.fract() + relative.fract())).sin_cos();
                let z = Complex(v[0], v[1]) * Complex(c, s);
                *v = [z.0, z.1];
            } else {
                let decay = (-TAU * waves * (q - 1.).sqrt()).exp();
                v[0] *= decay;
                v[1] *= decay;
            }
        }
        transform_square(&mut output, n, true).map_err(|e| e.to_string())?;
        Ok(output)
    }
}

/// A fundamental Gaussian beam from a flat-phase waist in the exit medium.
/// The sample pitch places ±4 paraxial output radii on the grid.
pub struct Beam {
    pub plane: Plane,
    pub rayleigh_mm: f64,
    pub predicted_mm: f64,
    pub measured_mm: f64,
    pub norm_ratio: f64,
    /// Center to +x. Squared field relative to the original axial peak.
    pub radial_intensity: Vec<f64>,
}

/// A Gaussian is a useful check against a known paraxial limit. It is not
/// a model of the field delivered by a finite lens.
pub fn gaussian(
    waist_mm: f64,
    wavelength_nm: f64,
    index: f64,
    rayleigh_units: f64,
) -> Result<Beam, String> {
    if !(1e-6..=1e3).contains(&waist_mm) || !(0.0..=4.).contains(&rayleigh_units) {
        return Err("Use a positive waist and 0–4 Rayleigh lengths".into());
    }
    let side = 128;
    let rayleigh_mm = PI * waist_mm.powi(2) * index / (wavelength_nm * 1e-6);
    let predicted_mm = waist_mm * rayleigh_units.hypot(1.);
    let pitch_mm = 8. * predicted_mm / side as f64;
    let plane = Plane {
        side,
        pitch_mm,
        wavelength_nm,
        index,
        distance_mm: rayleigh_mm * rayleigh_units,
    };
    let axis = |i: usize| pitch_mm * (i as f64 - side as f64 / 2.);
    let radius2 = |i: usize| axis(i % side).powi(2) + axis(i / side).powi(2);
    let input: Vec<_> = (0..side * side)
        .map(|i| [(-radius2(i) / waist_mm.powi(2)).exp(), 0.])
        .collect();
    let output = plane.propagate(&input)?;
    let intensity = |v: &[f64; 2]| v[0] * v[0] + v[1] * v[1];
    let power = output.iter().map(intensity).sum::<f64>();
    if !power.is_normal() {
        return Err("No resolvable output field".into());
    }
    let moment = output
        .iter()
        .enumerate()
        .map(|(i, v)| intensity(v) * radius2(i))
        .sum::<f64>();
    let center = side * (side / 2) + side / 2;
    Ok(Beam {
        plane,
        rayleigh_mm,
        predicted_mm,
        measured_mm: (2. * moment / power).sqrt(),
        norm_ratio: power / input.iter().map(intensity).sum::<f64>(),
        radial_intensity: output[center..center + side / 2]
            .iter()
            .map(intensity)
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_plane() -> Plane {
        Plane {
            side: 8,
            pitch_mm: 0.000_25,
            wavelength_nm: 500.,
            index: 1.,
            distance_mm: 0.000_125,
        }
    }

    #[test]
    fn single_harmonics_preserve_signed_phase_and_evanescent_decay() {
        let plane = test_plane();
        // λ=0.5 µm, L=2 µm. (1,−2) propagates, (4,0) is grazing,
        // (3,−3) is evanescent. Compare exact Helmholtz plane waves.
        for (a, b) in [(0, 0), (1, -2), (4, 0), (3, -3)] {
            let input: Vec<_> = (0..64)
                .map(|i| {
                    let (s, c) = (TAU * (a * (i % 8) + b * (i / 8)) as f64 / 8.).sin_cos();
                    [c, s]
                })
                .collect();
            let output = plane.propagate(&input).unwrap();
            let d = 16. - (a * a + b * b) as f64;
            let phase = PI / 8. * d.abs().sqrt();
            let gain = if d < 0. {
                Complex((-phase).exp(), 0.)
            } else {
                Complex(phase.cos(), phase.sin())
            };
            for (v, y) in input.iter().zip(output) {
                let expected = Complex(v[0], v[1]) * gain;
                assert!((expected.0 - y[0]).hypot(expected.1 - y[1]) < 2e-14);
            }
        }
    }

    #[test]
    fn gaussian_radius_and_peak_follow_the_paraxial_limit() {
        for distance in [0., 1., 2., 4.] {
            let beam = gaussian(0.05, 550., 1., distance).unwrap();
            assert!((beam.norm_ratio - 1.).abs() < 3e-14);
            // θ ≈ λ/(πw) = 0.0035 rad. The leading nonparaxial
            // correction to w/w_paraxial is at most θ²/2 here.
            assert!((beam.measured_mm / beam.predicted_mm - 1.).abs() < 8e-6);
            assert!((beam.radial_intensity[0] - 1. / (1. + distance * distance)).abs() < 8e-6);
        }
    }

    #[test]
    fn invalid_planes_fail_before_transform() {
        assert!(test_plane().propagate(&[[1., 0.]]).is_err());
        let mut p = test_plane();
        p.distance_mm = -1.;
        assert!(p.propagate(&[[1., 0.]; 64]).is_err());
        assert!(gaussian(0.0, 550., 1.0, 0.).is_err());
    }
}
