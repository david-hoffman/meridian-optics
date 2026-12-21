//! Paraxial imaging of a finite object in air.

use crate::{System, span::Span};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Conjugate {
    /// From the last vertex along +z in the final medium. Negative for a virtual image.
    pub image_gap_m: f64,
    /// Image height divided by object height. Negative for an inverted image.
    pub magnification: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConjugateError {
    MissingVertices,
    InvalidObjectDistance,
    /// The outgoing angular coefficient cannot be distinguished from zero.
    UnresolvedDirection,
    /// The image cannot be distinguished from contact with the last vertex.
    UnresolvedGap,
    Numerical,
}

impl fmt::Display for ConjugateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::MissingVertices => "conjugate requires at least one optical surface",
            Self::InvalidObjectDistance => "expected positive finite object distance in metres",
            Self::UnresolvedDirection => "image at infinity or outgoing angle unresolved",
            Self::UnresolvedGap => "image at the last vertex or gap sign unresolved",
            Self::Numerical => "conjugate outside reliable numerical range",
        })
    }
}

impl std::error::Error for ConjugateError {}

/// Compute the paraxial image of a real object in air. Supply the positive
/// distance from the object plane to the first vertex in metres. The result
/// describes a signed conjugate, without checking apertures, cap clearance,
/// detector reach or the quality of the finite-aperture image.
///
/// ```
/// use meridian_core::{first_order::conjugate, singlet, System};
/// let lens = System::new(singlet().to_vec())?;
/// let image = conjugate(&lens, 0.100)?;
/// assert!((image.image_gap_m - 0.100).abs() < 1e-14);
/// assert!((image.magnification + 1.).abs() < 1e-14);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn conjugate(system: &System, object_distance_m: f64) -> Result<Conjugate, ConjugateError> {
    use ConjugateError::*;
    if !object_distance_m.is_finite() || object_distance_m <= 0. {
        return Err(InvalidObjectDistance);
    }
    let surfaces = system.surfaces();
    let mut vertex = surfaces.first().ok_or(MissingVertices)?.vertex_z;
    let mut index = 1.;

    // Propagate the second column from the object plane directly. In
    // vertex-matrix notation the final column is (As+B, Cs+D). Forming
    // those sums from a rounded matrix can hide cancellation in the train.
    let (mut h, mut u) = (object_distance_m, 1.);
    let (mut height, mut angle) = (Span::outward(h, h), Span::point(u));
    for surface in surfaces {
        if surface.vertex_z != vertex {
            let gap = (surface.vertex_z - vertex) / index;
            h = gap.mul_add(u, h);
            height = height + Span::difference(surface.vertex_z, vertex).over(index) * angle;
        }
        if let Some(radius) = surface.radius
            && surface.n_after != index
        {
            let power = (surface.n_after - index) / radius;
            u = (-power).mul_add(h, u);
            angle = angle - Span::difference(surface.n_after, index).over(radius) * height;
        }
        vertex = surface.vertex_z;
        index = surface.n_after;
    }
    if ![height.0, height.1, angle.0, angle.1, h, u]
        .into_iter()
        .all(f64::is_finite)
    {
        return Err(Numerical);
    }
    if angle.0 <= 0. && angle.1 >= 0. {
        return Err(UnresolvedDirection);
    }
    if height.0 <= 0. && height.1 >= 0. {
        return Err(UnresolvedGap);
    }

    // Reduced-angle transfer has unit determinant. Once the image-plane
    // height is independent of input angle, its height gain is 1/u.
    let magnification = 1. / u;
    let image_gap_m = (-h / u) * index;
    let gain = Span::outward(1. / angle.1, 1. / angle.0);
    let gap = -height * gain * Span::point(index);
    let precise = |value: f64, bounds: Span| {
        let tolerance = f64::EPSILON.sqrt() * value.abs();
        value.is_finite()
            && value != 0.
            && (value - bounds.0).abs() <= tolerance
            && (value - bounds.1).abs() <= tolerance
    };
    if !precise(magnification, gain) || !precise(image_gap_m, gap) {
        return Err(Numerical);
    }
    Ok(Conjugate {
        image_gap_m,
        magnification,
    })
}

#[cfg(test)]
mod tests {
    use super::{ConjugateError::*, *};
    use crate::{Surface, first_order::analyze, singlet};

    fn check(system: &System, distance: f64, expected_gap: f64, expected_m: f64) {
        let image = conjugate(system, distance).unwrap();
        for (actual, expected) in [
            (image.image_gap_m, expected_gap),
            (image.magnification, expected_m),
        ] {
            assert!(
                (actual - expected).abs() <= 1.0e-12 * expected.abs(),
                "{actual} vs {expected}"
            );
        }
    }

    #[test]
    fn singlet_matches_independent_surface_vergences() {
        let lens = System::new(singlet().into()).unwrap();
        // See docs/first-order.md for the exact signed distances.
        check(&lens, 0.100, 0.100, -1.);
        check(&lens, 0.050, 3.100, -60.);
        check(&lens, 0.025, -1.1 / 19., 40. / 19.);
        let front = 2.9_f64 / 59.;
        for distance in [front.next_down(), front, front.next_up()] {
            assert_eq!(conjugate(&lens, distance), Err(UnresolvedDirection));
        }
        // A nonzero rounded angle is insufficient to report a reliable gap.
        for offset in [-1.0e-12, 1.0e-12] {
            assert_eq!(conjugate(&lens, front + offset), Err(Numerical));
        }
        for delta in [-1.0e-6, 1.0e-6] {
            let image = conjugate(&lens, front + delta).unwrap();
            assert_eq!(image.image_gap_m.signum(), delta.signum());
            assert_eq!(image.magnification.signum(), -delta.signum());
        }
    }

    #[test]
    fn finite_conjugates_exist_for_afocal_trains() {
        let mut plate = singlet();
        for surface in &mut plate {
            surface.radius = None;
        }
        let system = System::new(plate.into()).unwrap();
        assert!(analyze(&system, 0.010).unwrap().focal.is_none());
        check(&system, 0.100, -0.310 / 3., 1.);

        // Telescope with 300 mm reduced spacing. Exit slope is -1/2
        // the input slope. The two powers cancel for collimated input.
        let mut telescope = singlet();
        telescope[1].radius = Some(-0.100);
        telescope[1].vertex_z = 0.450;
        let system = System::new(telescope.into()).unwrap();
        assert!(analyze(&system, 0.010).unwrap().focal.is_none());
        check(&system, 0.100, 0.200, -2.);
        check(&system, 0.200, -0.200, -2.);
        for distance in [0.15_f64.next_down(), 0.15, 0.15_f64.next_up()] {
            assert_eq!(conjugate(&system, distance), Err(UnresolvedGap));
        }
    }

    #[test]
    fn asymmetric_train_uses_the_final_index_only_for_gap_conversion() {
        let surface = |vertex_z, radius, n_after| Surface {
            vertex_z,
            radius,
            n_after,
            semi_diameter: 0.010,
        };
        let system = System::new(vec![
            surface(0.0, None, 1.5),
            surface(0.030, Some(0.100), 1.0),
            surface(0.070, Some(-0.050), 1.25),
        ])
        .unwrap();
        check(&system, 0.100, -5.75 / 63., 25. / 63.);

        // Single plane, with no chosen world origin or preassigned beam.
        let plane = System::new(vec![surface(1.0e12, None, 1.5)]).unwrap();
        check(&plane, 1.0e-8, -1.5e-8, 1.);
    }

    #[test]
    fn exact_unit_relays_can_still_lose_the_interval_bound() {
        // Powers 8/m, reduced separation 1/4 m, end spaces 1/8 m.
        // Each relay is exactly -I. With binary-exact geometry even
        // a long train retains its nominal result, but independent
        // endpoint bounds cannot assume the repeated cancellations.
        let surface = |vertex_z, radius, n_after| Surface {
            vertex_z,
            radius,
            n_after,
            semi_diameter: 0.010,
        };
        let relays = |count| {
            let mut train = vec![surface(0., None, 1.)];
            for i in 0..count {
                let z = f64::from(i) * 0.625;
                train.push(surface(z + 0.125, Some(0.0625), 1.5));
                train.push(surface(z + 0.500, Some(-0.0625), 1.));
            }
            train.push(surface(f64::from(count) * 0.625, None, 1.));
            System::new(train).unwrap()
        };
        check(&relays(1), 0.0625, -0.0625, -1.);
        check(&relays(2), 0.0625, -0.0625, 1.);
        let long = relays(12);
        assert_eq!(analyze(&long, 0.01).unwrap().matrix, [[1., 0.], [0., 1.]]);
        assert_eq!(conjugate(&long, 0.0625), Err(Numerical));
    }

    #[test]
    fn invalid_inputs_and_unreliable_arithmetic_are_diagnostic() {
        assert_eq!(
            conjugate(&System::new(vec![]).unwrap(), 1.),
            Err(MissingVertices)
        );
        let lens = System::new(singlet().into()).unwrap();
        for distance in [-1., 0., f64::NAN, f64::INFINITY] {
            assert_eq!(conjugate(&lens, distance), Err(InvalidObjectDistance));
        }
        assert_eq!(conjugate(&lens, 1.0e308), Err(Numerical));
        let plane = System::new(vec![Surface {
            radius: None,
            ..singlet()[0]
        }])
        .unwrap();
        assert_eq!(conjugate(&plane, 1.5e308), Err(Numerical));
        assert_eq!(conjugate(&plane, f64::from_bits(1)), Err(UnresolvedGap));
    }
}
