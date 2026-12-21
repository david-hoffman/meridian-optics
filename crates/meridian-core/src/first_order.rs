//! Centered paraxial transfer in reduced coordinates (height, n × angle).
//! See docs/first-order.md for the signed distances and independent fixtures.

mod finite;
pub use finite::{Conjugate, ConjugateError, conjugate};

use crate::System;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FirstOrder {
    /// Transfer between the first and last vertices. B is in m and C in 1/m.
    pub matrix: [[f64; 2]; 2],
    pub image_index: f64,
    /// None means afocal within the numerical resolution of the power sum.
    pub focal: Option<FocalData>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FocalData {
    /// Signed image-space effective focal length, measured from H'.
    pub efl_m: f64,
    /// Signed back focal length, measured from the last vertex.
    pub bfl_m: f64,
    /// Front principal plane H relative to the first vertex, positive toward +z.
    pub front_principal_m: f64,
    /// Rear principal plane H' relative to the last vertex, positive toward +z.
    pub rear_principal_m: f64,
    /// Absolute image-space EFL divided by incident beam diameter.
    pub f_number: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirstOrderError {
    InvalidBeamDiameter,
    Numerical,
}

impl fmt::Display for FirstOrderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidBeamDiameter => "expected positive finite beam diameter in metres",
            Self::Numerical => "first-order calculation outside reliable numerical range",
        })
    }
}

impl std::error::Error for FirstOrderError {}

/// Analyze a validated train in incident air. The beam is collimated.
/// F-number uses the supplied diameter before clipping. The detector gap,
/// clear apertures and finite ray aberrations do not affect this calculation.
pub fn analyze(system: &System, beam_diameter_m: f64) -> Result<FirstOrder, FirstOrderError> {
    if !beam_diameter_m.is_finite() || beam_diameter_m <= 0.0 {
        return Err(FirstOrderError::InvalidBeamDiameter);
    }
    let surfaces = system.surfaces();
    let [mut a, mut b, mut c, mut d] = [1.0, 0.0, 0.0, 1.0];
    // Accumulate A−1 and D−1 directly to preserve sub-ulp principal-plane
    // shifts in weak systems. Track the power scale for cancellation.
    let (mut a_shift, mut d_shift, mut power_scale) = (0.0, 0.0, 0.0);
    let mut index = 1.0;
    let mut z = surfaces.first().map_or(0.0, |s| s.vertex_z);
    for s in surfaces {
        // Left multiply by the translation from the preceding vertex.
        let gap = (s.vertex_z - z) / index;
        if gap == 0.0 && s.vertex_z != z {
            return Err(FirstOrderError::Numerical);
        }
        a = gap.mul_add(c, a);
        b = gap.mul_add(d, b);
        a_shift = gap.mul_add(c, a_shift);

        // Then apply the signed power at this vertex. A plane has zero
        // power even when the gap following it has a different index.
        if let Some(radius) = s.radius {
            let power = (s.n_after - index) / radius;
            if power == 0.0 && s.n_after != index {
                return Err(FirstOrderError::Numerical);
            }
            c = (-power).mul_add(a, c);
            d = (-power).mul_add(b, d);
            d_shift = (-power).mul_add(b, d_shift);
            power_scale = power.abs().mul_add(a.abs(), power_scale);
        }
        z = s.vertex_z;
        index = s.n_after;
    }

    // Every elementary matrix has unit determinant. Reject gross loss of
    // this invariant, including cancellation in very ill-conditioned trains.
    let det = a.mul_add(d, -b * c);
    if !det.is_finite() || (det - 1.0).abs() > f64::EPSILON.sqrt() || !power_scale.is_finite() {
        return Err(FirstOrderError::Numerical);
    }
    let resolution = 8.0 * f64::EPSILON * surfaces.len() as f64 * power_scale;
    let focal = if c.abs() <= resolution {
        None
    } else {
        let efl_m = -index / c;
        let bfl_m = a * efl_m;
        let front_principal_m = d_shift / c;
        let rear_principal_m = a_shift * efl_m;
        let f_number = efl_m.abs() / beam_diameter_m;
        if f_number == 0.0
            || ![efl_m, bfl_m, front_principal_m, rear_principal_m, f_number]
                .into_iter()
                .all(f64::is_finite)
        {
            return Err(FirstOrderError::Numerical);
        }
        Some(FocalData {
            efl_m,
            bfl_m,
            front_principal_m,
            rear_principal_m,
            f_number,
        })
    };
    Ok(FirstOrder {
        matrix: [[a, b], [c, d]],
        image_index: index,
        focal,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Outcome, Surface, singlet, trace};

    fn near(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() <= 1.0e-12,
            "{actual} != {expected}"
        );
    }

    fn with_beam(surfaces: impl Into<Vec<Surface>>) -> FirstOrder {
        analyze(&System::new(surfaces.into()).unwrap(), 0.010).unwrap()
    }

    #[test]
    fn singlet_matches_thick_lens_solution() {
        let result = with_beam(singlet());
        let [[a, b], [c, d]] = result.matrix;
        near(a, 29.0 / 30.0);
        near(b, 1.0 / 300.0);
        near(c, -59.0 / 3.0);
        near(d, 29.0 / 30.0);
        let f = result.focal.unwrap();
        near(f.efl_m, 3.0 / 59.0);
        near(f.bfl_m, 2.9 / 59.0);
        near(f.front_principal_m, 0.1 / 59.0);
        near(f.rear_principal_m, -0.1 / 59.0);
        near(f.f_number, 300.0 / 59.0);
    }

    #[test]
    fn asymmetric_diverging_system_in_immersion() {
        // Independently multiplied in docs/first-order.md.
        let surface = |vertex_z, radius, n_after| Surface {
            vertex_z,
            radius,
            n_after,
            semi_diameter: 0.010,
        };
        let result = with_beam([
            surface(0.0, None, 1.5),
            surface(0.030, Some(0.100), 1.0),
            surface(0.070, Some(-0.050), 1.25),
        ]);
        let [[a, b], [c, d]] = result.matrix;
        near(a, 1.2);
        near(b, 0.064);
        near(c, 11.0);
        near(d, 1.42);
        near(result.image_index, 1.25);
        let f = result.focal.unwrap();
        near(f.efl_m, -1.25 / 11.0);
        near(f.bfl_m, -1.5 / 11.0);
        near(f.front_principal_m, 0.42 / 11.0);
        near(f.rear_principal_m, -0.25 / 11.0);
        near(f.f_number, 125.0 / 11.0);
    }

    #[test]
    fn afocal_plate_and_telescope_have_no_focal_data() {
        let mut plate = singlet();
        for s in &mut plate {
            s.radius = None;
        }
        let result = with_beam(plate);
        assert_eq!(result.focal, None);
        near(result.matrix[0][1], 0.005 / 1.5);

        // P1 = 10/m, P2 = 5/m. Reduced spacing 0.3 m cancels both powers.
        let mut telescope = singlet();
        telescope[1].radius = Some(-0.100);
        telescope[1].vertex_z = 0.450;
        let result = with_beam(telescope);
        near(result.matrix[0][0], -2.0);
        near(result.matrix[1][1], -0.5);
        assert_eq!(result.focal, None);
        telescope[1].vertex_z += 1e-12;
        assert!(with_beam(telescope).focal.unwrap().efl_m < 0.0);
    }

    #[test]
    fn weak_power_retains_principal_plane_offsets() {
        // Very weak power followed by a plane in the same medium.
        // The principal planes coincide even if A rounds to one.
        let mut lens = singlet();
        lens[0].radius = Some(5e15);
        lens[1].radius = None;
        lens[1].n_after = 1.5;
        let f = with_beam(lens).focal.unwrap();
        near(f.efl_m / 1.5e16, 1.0);
        near(f.front_principal_m, 0.0);
        near(f.rear_principal_m, -0.005);
    }

    #[test]
    fn real_ray_crossings_converge_quadratically_to_back_focus() {
        let lens = singlet();
        let bfl = with_beam(lens).focal.unwrap().bfl_m;
        let heights: Vec<_> = (0..=14).map(|i| [0.0, 0.001 * 0.5_f64.powi(i)]).collect();
        let mut previous = None;
        for ray in trace(&lens, &heights).unwrap() {
            let Outcome::Transmitted {
                position,
                direction,
            } = ray
            else {
                panic!("unexpected outcome {ray:?}");
            };
            let crossing = position[2] - position[1] * direction[2] / direction[1];
            let error = (crossing - lens[1].vertex_z - bfl).abs();
            if let Some(larger) = previous {
                let ratio = error / larger;
                assert!((0.24..0.26).contains(&ratio), "error ratio {ratio}");
            }
            previous = Some(error);
        }
        assert!(previous.unwrap() < 1e-12);
    }

    #[test]
    fn rejects_invalid_diameters_and_unrepresentable_results() {
        let system = System::new(singlet().into()).unwrap();
        for diameter in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(
                analyze(&system, diameter),
                Err(FirstOrderError::InvalidBeamDiameter)
            );
        }
        assert_eq!(
            analyze(&system, f64::from_bits(1)),
            Err(FirstOrderError::Numerical)
        );
        let extreme = Surface {
            n_after: f64::MAX,
            ..singlet()[0]
        };
        let system = System::new(vec![extreme]).unwrap();
        assert_eq!(analyze(&system, 0.01), Err(FirstOrderError::Numerical));
    }
}
