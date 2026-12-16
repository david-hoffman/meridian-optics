//! A shared diagram needs a common sampling rule, field and spectrum.
//! Compatibility is checked once when the second study arrives.
use crate::{
    Design,
    schema::{LengthUnit, WavelengthUnit},
};

/// The first difference preventing a shared field and wavelength selection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum SamplingMismatch {
    Version,
    Pupil,
    Diameter,
    Fields,
    Spectrum,
    Reference,
    LineWeights,
    FieldWeights,
}

impl std::fmt::Display for SamplingMismatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Version => "Both projects must use version 1.1.",
            Self::Pupil => "The stop sampling patterns differ.",
            Self::Diameter => "The illuminated stop diameters differ.",
            Self::Fields => "The field angles or their order differ.",
            Self::Spectrum => "The wavelengths or their order differ.",
            Self::Reference => "The reference line indices differ.",
            Self::LineWeights => "The relative wavelength weights differ.",
            Self::FieldWeights => "The relative field weights differ.",
        })
    }
}

impl std::error::Error for SamplingMismatch {}

// Compare each w_i / w_0 by exact cross multiplication. A one-bit change
// to a relative weight may move a discrete EE threshold to another annulus.
fn same_weights(left: &[f64], right: &[f64]) -> bool {
    // Positive binary64 x = m * 2^(e - 1075), with m odd. The implicit
    // high bit is absent on subnormals, which use the minimum exponent.
    fn parts(x: f64) -> (u128, u32) {
        let bits = x.to_bits();
        let exp = (bits >> 52) as u32;
        let mantissa = (bits & ((1 << 52) - 1)) | (u64::from(exp != 0) << 52);
        let zeros = mantissa.trailing_zeros();
        ((mantissa >> zeros) as u128, exp.max(1) + zeros)
    }
    if left.is_empty()
        || left.len() != right.len()
        || left
            .iter()
            .chain(right)
            .any(|&w| !(w.is_finite() && w > 0.))
    {
        return false;
    }
    let (l0, le0) = parts(left[0]);
    let (r0, re0) = parts(right[0]);
    left.iter().zip(right).all(|(&l, &r)| {
        let (lm, le) = parts(l);
        let (rm, re) = parts(r);
        // Each product occupies at most 106 bits.
        lm * r0 == rm * l0 && le + re0 == re + le0
    })
}

// Compare nominal dimensions as the shortest round-tripping decimals
// in the saved prescription. Scaling SI floats may introduce another
// rounding. Neither the design nor any computed intercept is changed.
fn nominal(a: f64, ap: i32, b: f64, bp: i32) -> bool {
    if ap == bp {
        return a == b;
    }
    let key = |v: f64, power: i32| {
        // Use the project writer itself. Rust's default scientific
        // formatter rounds some shortest decimal ties differently.
        let text = serde_json::to_string(&v).expect("finite prescription dimension");
        let (m, e) = text.split_once('e').map_or((text.as_str(), 0), |(m, e)| {
            (m, e.parse::<i32>().expect("decimal exponent"))
        });
        let fraction = m.split_once('.').map_or(0, |(_, f)| f.len() as i32);
        let digits = m.replace('.', "");
        let significant = digits.trim_end_matches('0');
        let zeros = (digits.len() - significant.len()) as i32;
        (
            significant.trim_start_matches('0').to_owned(),
            power + e - fraction + zeros,
        )
    };
    key(a, ap) == key(b, bp)
}

/// Check if two imaging prescriptions use the same requested area samples,
/// ordered field angles, reference line, nominal wavelengths and relative
/// weights. Both inputs must have an imaging definition. This does not
/// require matching lens shapes, clear apertures or detector positions.
/// Physical outcomes such as clipping or resolution can differ.
pub fn check_sampling(left: &Design, right: &Design) -> Result<(), SamplingMismatch> {
    let (Some(l), Some(r)) = (left.imaging(), right.imaging()) else {
        return Err(SamplingMismatch::Version);
    };
    let (a, b) = (left.prescription(), right.prescription());
    let length = |u| match u {
        LengthUnit::M => 0,
        LengthUnit::Mm => -3,
        LengthUnit::Um => -6,
    };
    let spectrum = |u| match u {
        WavelengthUnit::M => 0,
        WavelengthUnit::Um => -6,
        WavelengthUnit::Nm => -9,
    };
    if a.analysis != b.analysis {
        return Err(SamplingMismatch::Pupil);
    }
    if !nominal(
        a.object.beam_diameter,
        length(a.units.length),
        b.object.beam_diameter,
        length(b.units.length),
    ) {
        return Err(SamplingMismatch::Diameter);
    }
    if l.fields.len() != r.fields.len()
        || l.fields
            .iter()
            .zip(&r.fields)
            .any(|(x, y)| x.angle_deg != y.angle_deg)
    {
        return Err(SamplingMismatch::Fields);
    }
    if a.wavelengths.len() != b.wavelengths.len()
        || a.wavelengths.iter().zip(&b.wavelengths).any(|(x, y)| {
            !nominal(
                x.value,
                spectrum(a.units.wavelength),
                y.value,
                spectrum(b.units.wavelength),
            )
        })
    {
        return Err(SamplingMismatch::Spectrum);
    }
    if l.reference_line != r.reference_line {
        return Err(SamplingMismatch::Reference);
    }
    let weights = |d: &Design| d.wavelengths().iter().map(|w| w.weight).collect::<Vec<_>>();
    let field_weights = |d: &Design| {
        d.imaging()
            .unwrap()
            .fields
            .iter()
            .map(|f| f.weight)
            .collect::<Vec<_>>()
    };
    if !same_weights(&weights(left), &weights(right)) {
        return Err(SamplingMismatch::LineWeights);
    }
    if !same_weights(&field_weights(left), &field_weights(right)) {
        return Err(SamplingMismatch::FieldWeights);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::Prescription;
    use SamplingMismatch::*;

    const CROWN: &str = include_str!("../../../../examples/crown.json");
    const ACHROMAT: &str = include_str!("../../../../examples/achromat.json");

    fn compare_change(
        change: impl FnOnce(&mut Prescription),
        expected: Result<(), SamplingMismatch>,
    ) {
        let a = Design::load(CROWN, 1).unwrap();
        let mut b = Design::load(ACHROMAT, 1).unwrap().prescription().clone();
        change(&mut b);
        let b = Design::compile(b, 1).unwrap();
        let reopened = Design::load(b.to_json(), 2).unwrap();
        assert_eq!(check_sampling(&a, &b), expected);
        assert_eq!(check_sampling(&reopened, &a), expected);
    }

    #[test]
    fn sampling_does_not_constrain_the_lens_or_refocus_it() {
        compare_change(|_| {}, Ok(()));
        compare_change(
            |p| {
                p.surfaces[0].semi_diameter = 6.;
                p.surfaces.last_mut().unwrap().gap += 0.25;
                for l in &mut p.wavelengths {
                    l.weight *= 3.;
                }
                for f in &mut p.imaging.as_mut().unwrap().fields {
                    f.weight *= 1e-280;
                }
            },
            Ok(()),
        );
        let simple = Design::load(include_str!("../../../../examples/singlet.json"), 1).unwrap();
        assert_eq!(check_sampling(&simple, &simple), Err(Version));
    }

    #[test]
    fn same_count_is_insufficient_and_indices_are_ordered() {
        compare_change(
            |p| {
                p.analysis.rings = 16;
                p.analysis.azimuths = 32;
            },
            Err(Pupil),
        );
        compare_change(|p| p.object.beam_diameter = 8., Err(Diameter));
        compare_change(
            |p| p.imaging.as_mut().unwrap().fields.swap(0, 2),
            Err(Fields),
        );
        compare_change(|p| p.wavelengths.swap(0, 2), Err(Spectrum));
        compare_change(
            |p| p.imaging.as_mut().unwrap().reference_line = 0,
            Err(Reference),
        );
        compare_change(
            |p| p.wavelengths[2].weight = 1f64.next_up(),
            Err(LineWeights),
        );
        compare_change(
            |p| p.imaging.as_mut().unwrap().fields[1].weight = 3.,
            Err(FieldWeights),
        );
    }

    #[test]
    fn nominal_values_follow_saved_decimal_ties_and_reject_adjacent_inputs() {
        compare_change(
            |p| {
                p.units.wavelength = WavelengthUnit::Um;
                for (l, v) in p
                    .wavelengths
                    .iter_mut()
                    .zip([0.4861327, 0.5875618, 0.6562725])
                {
                    l.value = v;
                }
            },
            Ok(()),
        );
        for (a, pa, b, pb) in [
            (520.0000610351562, -9, 0.5200000610351562, -6),
            (8.000015258789062, -3, 8000.015258789062, -6),
            (0.001, 0, 1000., -6),
            (1e-300, 0, 1e-291, -9),
            (1e300, -3, 1e297, 0),
        ] {
            assert!(nominal(a, pa, b, pb));
            assert!(!nominal(a, pa, b.next_up(), pb));
            assert!(!nominal(a.next_down(), pa, b, pb));
        }
    }

    #[test]
    fn weight_ratios_are_exact_even_when_cross_products_would_overflow() {
        let tiny = f64::from_bits(1);
        assert!(same_weights(&[tiny, 2. * tiny], &[1e300, 2e300]));
        assert!(same_weights(&[1e300, 2e300], &[3e300, 6e300]));
        assert!(same_weights(&[1., 2., 1.], &[0.1, 0.2, 0.1]));
        assert!(!same_weights(&[1., 2., 3.], &[0.1, 0.2, 0.3]));
        // Exactly four fifths at the first radius versus just below EE80.
        assert!(!same_weights(&[4., 1.], &[4., 1f64.next_up()]));
        assert!(!same_weights(&[tiny, tiny], &[tiny, 2. * tiny]));
        assert!(!same_weights(&[1e300, 2e300], &[1e300, 2e300f64.next_up()]));
    }
}
