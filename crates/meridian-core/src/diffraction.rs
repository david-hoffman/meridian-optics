//! W23. Scalar paraxial diffraction on a sampled square exit plane.
//! The user supplies the complex pupil, including any amplitude weighting.
use crate::spot::Sum;
use std::{f64::consts::TAU, fmt};

/// Maximum FFT side. At this limit the two output arrays total 96 MiB.
pub const MAX_SIDE: usize = 2048;

#[derive(Clone, Copy, Debug)]
pub struct Grid {
    /// Samples across the unpadded square.
    pub side: usize,
    /// Power of two, at least twice the unpadded side.
    pub padded_side: usize,
    pub pupil_pitch_m: f64,
    /// Propagation distance in the final homogeneous medium.
    pub distance_m: f64,
    pub vacuum_m: f64,
    pub image_index: f64,
}

/// Complex field relative to the converging sphere. Use zero amplitude
/// outside the clear aperture. All inputs must be finite.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    /// Nonnegative field amplitude. The absolute scale cancels.
    pub amplitude: f64,
    /// Signed unwrapped phase in waves, with positive exponent.
    pub waves: f64,
}

/// One mutually incoherent spectral component. Supply the field on its
/// own pupil grid relative to a common image origin and orientation.
#[derive(Clone, Copy, Debug)]
pub struct Line<'a> {
    pub grid: Grid,
    pub samples: &'a [Sample],
    /// Positive relative detected energy, including throughput and detector
    /// response. Each pupil is normalized separately before combining lines.
    pub weight: f64,
}

/// Both arrays are square, row major, with zero at (side/2, side/2).
/// Columns increase toward +x, rows toward +y. Flip rows for screen y.
#[derive(Debug)]
pub struct Image {
    pub side: usize,
    /// Physical separation of neighboring PSF samples.
    pub pitch_m: f64,
    /// Separation of neighboring OTF samples in cycles per metre.
    pub frequency_step_per_m: f64,
    /// Point spread per unit area. Integrated over one period this is one.
    pub psf_per_m2: Vec<f64>,
    /// Complex incoherent optical transfer [real, imaginary]. MTF is its magnitude.
    pub otf: Vec<[f64; 2]>,
    /// Adjacent illuminated samples differ by at least half a wave in x or y.
    /// A false value cannot rule out variations between samples.
    pub phase_alias_risk: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    EmptySpectrum,
    InvalidWeight(usize),
    IncompatibleAxes(usize),
    InvalidGrid,
    InsufficientPadding,
    InvalidScale,
    InvalidSample(usize),
    DarkPupil,
    Numerical,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySpectrum => f.write_str("expected at least one spectral line"),
            Self::InvalidWeight(i) => write!(f, "expected a positive finite energy at line {i}"),
            Self::IncompatibleAxes(i) => {
                write!(f, "image axes at line {i} differ from the first line")
            }
            Self::InvalidGrid => write!(
                f,
                "expected a square pupil with power-of-two padded side up to {MAX_SIDE}"
            ),
            Self::InsufficientPadding => {
                f.write_str("pad to twice the pupil side or more to avoid circular overlap")
            }
            Self::InvalidScale => {
                f.write_str("expected positive finite distances, index and wavelength")
            }
            Self::InvalidSample(i) => write!(
                f,
                "invalid amplitude or unresolved phase at pupil sample {i}"
            ),
            Self::DarkPupil => f.write_str("pupil has zero incident power"),
            Self::Numerical => f.write_str("diffraction scale or dynamic range cannot be resolved"),
        }
    }
}

impl std::error::Error for Error {}

impl Grid {
    fn scales(self, count: usize) -> Result<(f64, f64), Error> {
        let m = self.padded_side;
        if !m.is_power_of_two()
            || m > MAX_SIDE
            || self.side < 2
            || self.side > m
            || self.side * self.side != count
        {
            return Err(Error::InvalidGrid);
        }
        if m < 2 * self.side {
            return Err(Error::InsufficientPadding);
        }
        let positive = |x: f64| x.is_normal() && x > 0.;
        if ![
            self.pupil_pitch_m,
            self.distance_m,
            self.vacuum_m,
            self.image_index,
        ]
        .into_iter()
        .all(positive)
        {
            return Err(Error::InvalidScale);
        }
        let wavelength = self.vacuum_m / self.image_index;
        let width = self.pupil_pitch_m * m as f64;
        let angular_step = wavelength / width;
        let pitch = angular_step * self.distance_m;
        let period = pitch * m as f64;
        let step = 1. / period;
        let area = pitch * pitch;
        if ![
            wavelength,
            width,
            angular_step,
            pitch,
            period,
            step,
            step * m as f64,
            area,
            1. / area,
        ]
        .into_iter()
        .all(positive)
        {
            return Err(Error::Numerical);
        }
        Ok((pitch, step))
    }
}

/// Compute a normalized monochromatic PSF and its complex incoherent OTF.
/// Provide unpadded samples in row-major order. Padding refines the PSF
/// pitch without widening its periodic field. Refine pupil pitch separately
/// to test convergence. See the W23 sampling and alias checks.
pub fn monochromatic(grid: Grid, samples: &[Sample]) -> Result<Image, Error> {
    polychromatic(&[Line {
        grid,
        samples,
        weight: 1.,
    }])
}

/// Sum incoherent PSFs and transform the resulting probability masses
/// once. Take the magnitude of the returned complex OTF to obtain MTF.
/// All lines must have equal padded side and equal image pitch (within
/// 8 machine epsilons relative to the first). No interpolation, alignment
/// or wavelength-dependent recentering is performed. Omit zero-energy lines.
pub fn polychromatic(lines: &[Line<'_>]) -> Result<Image, Error> {
    let first = lines.first().ok_or(Error::EmptySpectrum)?;
    let m = first.grid.padded_side;
    let (pitch_m, frequency_step_per_m) = first.grid.scales(first.samples.len())?;
    let mut max_weight = 0_f64;
    for (i, line) in lines.iter().enumerate() {
        if !line.weight.is_finite() || line.weight <= 0. {
            return Err(Error::InvalidWeight(i));
        }
        max_weight = max_weight.max(line.weight);
        let (pitch, _) = line.grid.scales(line.samples.len())?;
        if line.grid.padded_side != m || (pitch - pitch_m).abs() > 8. * f64::EPSILON * pitch_m {
            return Err(Error::IncompatibleAxes(i));
        }
    }
    let mut energy = Sum::default();
    for line in lines {
        energy.add(line.weight / max_weight);
    }

    let roots = roots(m, false);
    let mut field = vec![[0., 0.]; m * m];
    let mut phase_alias_risk = false;
    if lines.len() == 1 {
        // Transform in place without allocating a second full grid.
        phase_alias_risk = pixel_masses(first, &mut field, &roots)?;
    } else {
        let mut combined: Vec<_> = (0..m * m).map(|_| Sum::default()).collect();
        for line in lines {
            let fraction = (line.weight / max_weight) / energy.value;
            if !fraction.is_normal() {
                return Err(Error::Numerical);
            }
            field.fill([0., 0.]);
            phase_alias_risk |= pixel_masses(line, &mut field, &roots)?;
            for (sum, pixel) in combined.iter_mut().zip(&field) {
                sum.add_product(fraction, pixel[0], 1.)
                    .map_err(|_| Error::Numerical)?;
            }
        }
        for (pixel, sum) in field.iter_mut().zip(combined) {
            *pixel = [sum.value, 0.];
        }
    }
    let area = pitch_m * pitch_m;
    let mut psf_per_m2: Vec<_> = field.iter().map(|z| z[0] / area).collect();
    butterflies(&mut field, m, &roots);
    center(&mut psf_per_m2, m);
    center(&mut field, m);
    Ok(Image {
        side: m,
        pitch_m,
        frequency_step_per_m,
        psf_per_m2,
        otf: field,
        phase_alias_risk,
    })
}

// The caller validates the grid and provides a zeroed field.
fn pixel_masses(
    line: &Line<'_>,
    field: &mut [[f64; 2]],
    roots: &[[f64; 2]],
) -> Result<bool, Error> {
    let samples = line.samples;
    let n = line.grid.side;
    let m = line.grid.padded_side;
    let mut peak = 0_f64;
    let mut phase_alias_risk = false;
    for (i, &s) in samples.iter().enumerate() {
        let w = s.waves.abs();
        if !s.amplitude.is_finite()
            || s.amplitude < 0.
            || !w.is_finite()
            || (s.amplitude > 0. && w.next_up() - w > 1e-8)
        {
            return Err(Error::InvalidSample(i));
        }
        if s.amplitude > 0. {
            peak = peak.max(s.amplitude);
            let jump = |t: Sample| t.amplitude > 0. && (t.waves - s.waves).abs() >= 0.5;
            phase_alias_risk |=
                (i % n != 0 && jump(samples[i - 1])) || (i >= n && jump(samples[i - n]));
        }
    }
    if peak == 0. {
        return Err(Error::DarkPupil);
    }
    // A translation of the discrete pupil changes only the field phase.
    // We retain intensity, so the first sample can occupy FFT index zero.
    let mut power = Sum::default();
    for (i, s) in samples.iter().enumerate() {
        if s.amplitude == 0. {
            continue;
        }
        let a = s.amplitude / peak;
        if !(a * a).is_normal() {
            return Err(Error::Numerical);
        }
        let (sin, cos) = (TAU * s.waves.fract()).sin_cos();
        field[(i / n) * m + i % n] = [a * cos, a * sin];
        power.add(a * a);
    }
    butterflies(field, m, roots);
    // Parseval fixes the scale from pupil power before either transform.
    let total = (m * m) as f64 * power.value;
    for z in field {
        let mass = z[0].mul_add(z[0], z[1] * z[1]) / total;
        *z = [mass, 0.];
    }
    Ok(phase_alias_risk)
}

fn center<T>(data: &mut [T], m: usize) {
    data.rotate_left(m * m / 2);
    for row in data.chunks_exact_mut(m) {
        row.rotate_left(m / 2);
    }
}

fn roots(m: usize, inverse: bool) -> Vec<[f64; 2]> {
    let sign = if inverse { TAU } else { -TAU };
    (0..m / 2)
        .map(|k| {
            let (sin, cos) = (sign * k as f64 / m as f64).sin_cos();
            [cos, sin]
        })
        .collect()
}

/// Transform a row-major complex field in place without shifting the origin.
/// Entries are [real, imaginary], with DC at index 0. The forward transform
/// uses a negative exponent. Only the inverse divides by `side²`. Use
/// power-of-two sides from 2 through [MAX_SIDE]. Discard data on error.
pub fn transform_square(data: &mut [[f64; 2]], side: usize, inverse: bool) -> Result<(), Error> {
    if !(2..=MAX_SIDE).contains(&side) || !side.is_power_of_two() || side * side != data.len() {
        return Err(Error::InvalidGrid);
    }
    if let Some(i) = data.iter().position(|z| z.iter().any(|x| !x.is_finite())) {
        return Err(Error::InvalidSample(i));
    }
    if inverse {
        let scale = 1. / data.len() as f64;
        for value in data.iter_mut().flatten() {
            *value *= scale;
        }
    }
    butterflies(data, side, &roots(side, inverse));
    if data.iter().flatten().any(|x| !x.is_finite()) {
        return Err(Error::Numerical);
    }
    Ok(())
}

// Unnormalized radix-2 transform. Transpose after each
// dimension so both sets of butterflies use contiguous rows.
fn butterflies(data: &mut [[f64; 2]], m: usize, roots: &[[f64; 2]]) {
    let shift = usize::BITS - m.trailing_zeros();
    for _ in 0..2 {
        for row in data.chunks_exact_mut(m) {
            for i in 0..m {
                let j = i.reverse_bits() >> shift;
                if j > i {
                    row.swap(i, j);
                }
            }
            let mut size = 2;
            while size <= m {
                for part in row.chunks_exact_mut(size) {
                    let (left, right) = part.split_at_mut(size / 2);
                    for (k, (a, b)) in left.iter_mut().zip(right).enumerate() {
                        let [c, s] = roots[k * (m / size)];
                        let x = c.mul_add(b[0], -s * b[1]);
                        let y = c.mul_add(b[1], s * b[0]);
                        *b = [a[0] - x, a[1] - y];
                        *a = [a[0] + x, a[1] + y];
                    }
                }
                size *= 2;
            }
        }
        for y in 0..m {
            for x in 0..y {
                data.swap(y * m + x, x * m + y);
            }
        }
    }
}

#[cfg(test)]
mod transform_tests {
    use super::*;

    #[test]
    fn complex_fft_sign_and_inverse_scale() {
        let mut field = vec![[0., 0.]; 64];
        field[3 * 8 + 2] = [1.5, -0.75];
        let original = field.clone();
        transform_square(&mut field, 8, false).unwrap();
        for (i, [re, im]) in field.iter().copied().enumerate() {
            let phase = -TAU * (2 * (i % 8) + 3 * (i / 8)) as f64 / 8.;
            let (s, c) = phase.sin_cos();
            assert!((re - 1.5 * c - 0.75 * s).abs() < 2e-14);
            assert!((im - 1.5 * s + 0.75 * c).abs() < 2e-14);
        }
        transform_square(&mut field, 8, true).unwrap();
        for (got, want) in field.iter().flatten().zip(original.iter().flatten()) {
            assert!((got - want).abs() < 1e-14);
        }
    }

    #[test]
    fn fft_rejects_invalid_shape_and_sample() {
        let mut field = [[0., 0.]; 16];
        for side in [0, 1, 2, 3, usize::MAX] {
            assert_eq!(
                transform_square(&mut field, side, false),
                Err(Error::InvalidGrid)
            );
        }
        field[4][0] = f64::INFINITY;
        assert_eq!(
            transform_square(&mut field, 4, false),
            Err(Error::InvalidSample(4))
        );
    }
}
