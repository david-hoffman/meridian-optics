//! Profiles and sequential CPU traces for centered conics with even polynomial sag.
//! See docs/conics.md for geometry, signs, and the independent W04 controls.

use crate::{cap_profile, radial_distance, unit};

pub mod clearance;
pub mod intersection;
mod sequential;

pub use sequential::{InvalidSystem, Stop, Surface, System, Trace};

#[cfg(test)]
mod transmission;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    /// Signed displacement from the vertex in metres.
    pub sag_m: f64,
    /// Unit normal toward the incident side, including horizontal rim normals.
    pub normal: [f64; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// Zero base radius, nonpositive clear radius or z displacement, or a non-finite value.
    InvalidInput,
    /// The point or clear aperture lies outside the real conic domain.
    OutsideDomain,
    /// Unresolved cancellation or unrepresentable output.
    Numerical,
}

// A finite signed mantissa in [1,2) in magnitude, or zero. Exponents
// stay separate through powers, cancellation and normal scaling.
#[derive(Clone, Copy, Default)]
struct Term {
    m: f64,
    e: i64,
}

fn power(e: i64) -> f64 {
    debug_assert!((-1022..=1023).contains(&e));
    f64::from_bits(((e + 1023) as u64) << 52)
}

impl Term {
    fn new(x: f64, e: i64) -> Self {
        if x == 0. {
            return Self::default();
        }
        if x.is_subnormal() {
            return Self::new(x * power(54), e - 54);
        }
        let order = ((x.abs().to_bits() >> 52) as i64) - 1023;
        Self {
            m: x / power(order),
            e: e + order,
        }
    }

    fn at(self, exponent: i64) -> Result<f64, Error> {
        if self.m == 0. {
            return Ok(0.);
        }
        let e = self.e - exponent;
        if !(-1075..=1023).contains(&e) {
            return Err(Error::Numerical);
        }
        // Leave 2⁻³⁸ relative headroom at the zero and overflow boundaries.
        // This allows 16 times the tail budget of Sum::value for subsequent
        // normalization and division. A scaled component at the lower edge
        // cannot grow on normalization since the scaled length is at least 1.
        let margin = power(-38);
        if (e == -1075 && self.m.abs() <= 1. + margin)
            || (e == 1023 && self.m.abs() >= 2. * (1. - margin))
        {
            return Err(Error::Numerical);
        }
        let x = if e < -1022 {
            (self.m * power(-53)) * power(e + 53)
        } else {
            self.m * power(e)
        };
        if x == 0. {
            Err(Error::Numerical)
        } else {
            Ok(x)
        }
    }

    fn abs(self) -> Self {
        Self {
            m: self.m.abs(),
            ..self
        }
    }

    fn product(self, rhs: Self) -> (Self, Self) {
        let p = self.m * rhs.m;
        let e = self.e + rhs.e;
        (Self::new(p, e), Self::new(self.m.mul_add(rhs.m, -p), e))
    }

    // Round upward from the exact high/low pair for nonnegative bounds.
    fn upper((hi, lo): (Self, Self)) -> Self {
        if lo.m > 0. {
            Self::new(hi.m.next_up(), hi.e)
        } else {
            hi
        }
    }

    fn quotient(self, other: Self) -> Self {
        Self::new(self.m / other.m, self.e - other.e)
    }

    // FastTwoSum with exact alignment. Beyond 54 bits even subtraction
    // at a binade boundary leaves the larger term unchanged.
    fn sum(mut self, mut other: Self) -> (Self, Self) {
        if self.m == 0. {
            return (other, self);
        }
        if other.m == 0. {
            return (self, other);
        }
        if (self.e, self.m.abs()) < (other.e, other.m.abs()) {
            std::mem::swap(&mut self, &mut other);
        }
        if self.e - other.e > 54 {
            return (self, other);
        }
        let y = other.m * power(other.e - self.e);
        let s = self.m + y;
        (Self::new(s, self.e), Self::new(y - (s - self.m), self.e))
    }
}

// Nonoverlapping terms, smallest first. Eight suffice for the exact
// radicand and two more for the residual of its square root.
#[derive(Default)]
struct Sum {
    terms: [Term; 10],
    len: usize,
    lost: Term,
}

impl Sum {
    fn discard(&mut self, bound: Term) {
        self.lost = Term::upper(self.lost.sum(bound));
    }

    fn push(&mut self, mut addend: Term) {
        let mut n = 0;
        for i in 0..self.len {
            let (hi, lo) = self.terms[i].sum(addend);
            if lo.m != 0. {
                self.terms[n] = lo;
                n += 1;
            }
            addend = hi;
        }
        if addend.m != 0. {
            if n == self.terms.len() {
                self.discard(self.terms[0].abs());
                self.terms.rotate_left(1);
                n -= 1;
            }
            self.terms[n] = addend;
            n += 1;
        }
        self.len = n;
    }

    fn add(mut self, rhs: &Self) -> Self {
        for &t in &rhs.terms[..rhs.len] {
            self.push(t);
        }
        self.discard(rhs.lost);
        self
    }

    fn times(&self, factor: Term) -> Self {
        let mut out = Self::default();
        for &t in &self.terms[..self.len] {
            let (hi, lo) = t.product(factor);
            out.push(lo);
            out.push(hi);
        }
        out.discard(Term::upper(self.lost.product(factor.abs())));
        out
    }

    fn square(x: Term) -> Self {
        let (hi, lo) = x.product(x);
        let mut out = Self::default();
        out.push(lo);
        out.push(hi);
        out
    }

    fn value(&self) -> Result<Term, Error> {
        // After cancellation neighboring terms can be close in magnitude.
        let total = self.terms[..self.len]
            .iter()
            .fold(Term::default(), |s, &t| s.sum(t).0);
        // Require at least 42 useful bits against accumulated discarded
        // terms. Exact cancellation has no discarded parts.
        if self.lost.m != 0. && (total.m == 0. || total.e - self.lost.e < 43) {
            return Err(Error::Numerical);
        }
        Ok(total)
    }
}

#[derive(Clone, Copy, Default)]
struct Root {
    w: Term,
    correction: Term,
    refinement: Term,
}

// w = |R|q. Keep R², −h² and −K h² separate: 1 + K can round away
// enough information to flatten a true near-rim normal or admit a miss.
fn root(r: Term, h2: &Sum, k: f64) -> Result<Root, Error> {
    let minus = Term::new(-1., 0);
    let d = Sum::square(r)
        .add(&h2.times(minus))
        .add(&h2.times(Term::new(-k, 0)));
    let value = d.value()?;
    if value.m < 0. {
        return Err(Error::OutsideDomain);
    }
    if value.m == 0. {
        return Ok(Root::default());
    }
    let odd = value.e.rem_euclid(2);
    let w = Term::new((value.m * power(odd)).sqrt(), (value.e - odd) / 2);
    let twice_w = Term::new(w.m, w.e + 1);
    let mut residual = d.add(&Sum::square(w).times(minus));
    let correction = residual.value()?.quotient(twice_w);
    if correction.m == 0. {
        return Ok(Root {
            w,
            ..Root::default()
        });
    }
    // Evaluate d - (w + correction)² without rounding the sum back to w.
    // Even the rounding error of the first correction can survive when
    // the polynomial almost cancels the conic sag.
    let (hi, lo) = Term::new(-twice_w.m, twice_w.e).product(correction);
    residual.push(lo);
    residual.push(hi);
    residual = residual.add(&Sum::square(correction).times(minus));
    // A poorly resolved second residual adds no reliable digits. Keep
    // the first correction and its original error allowance in that case.
    let refinement = residual.value().unwrap_or_default().quotient(twice_w);
    Ok(Root {
        w,
        correction,
        refinement,
    })
}

fn times_root(p: &Sum, root: Root) -> Sum {
    let tail = p.times(root.correction);
    let mut product = p.times(root.w).add(&tail);
    if root.refinement.m != 0. {
        product = product.add(&p.times(root.refinement));
    }
    // Retain the original allowance of sixteen epsilons of the first
    // correction, even when the second residual improves the result.
    for t in tail.terms[..tail.len].iter().chain([&tail.lost]) {
        product.discard(Term::new(t.m.abs(), t.e - 48));
    }
    product
}

fn polynomial(even: &[f64], h: Term) -> (Sum, Sum) {
    // Simultaneous Horner for P(u) and P'(u), u = h². The two zero
    // coefficients correspond to the absent linear and constant terms.
    let (mut p, mut derivative) = (Sum::default(), Sum::default());
    for a in even.iter().rev().copied().chain([0., 0.]) {
        derivative = derivative.times(h).times(h).add(&p);
        p = p.times(h).times(h);
        p.push(Term::new(a, 0));
    }
    (p, derivative)
}

/// Evaluate the vertex sheet at [x, y] in metres, without an aperture test.
/// Positive radii place the curvature center toward +z. `None` denotes
/// a plane base. The conic constant is dimensionless.
/// Even coefficients start with A4 in m⁻³, A6 in m⁻⁵ and so on.
///
/// The domain and polynomial use the same rounded binary64 radius as
/// aperture checks. The normal uses the original x and y components.
/// Unmodified spheres retain the axial tracer's arithmetic, including
/// subnormal rounding. Other shapes return [`Error::Numerical`] on a
/// lost nonzero sag or normal component, or unresolved cancellation.
/// They conservatively decline values within a relative 2⁻³⁸ of the
/// half-minimum subnormal or overflow boundary, including exact ±MAX.
pub fn evaluate(
    radius_m: Option<f64>,
    k: f64,
    even: &[f64],
    [x, y]: [f64; 2],
) -> Result<Point, Error> {
    if radius_m.is_some_and(|r| r == 0. || !r.is_finite())
        || !k.is_finite()
        || !x.is_finite()
        || !y.is_finite()
        || even.iter().any(|v| !v.is_finite())
    {
        return Err(Error::InvalidInput);
    }
    let flat = Point {
        sag_m: 0.,
        normal: [0., 0., -1.],
    };
    let simple = even.iter().all(|&v| v == 0.);
    if simple && radius_m.is_none() {
        return Ok(flat);
    }
    let height = radial_distance(x, y);
    if !height.is_finite() {
        return Err(Error::Numerical);
    }
    if simple
        && k == 0.
        && let Some(r) = radius_m
    {
        if height > r.abs() {
            return Err(Error::OutsideDomain);
        }
        let (sag_m, q) = cap_profile(r, height);
        let normal = unit([x / r, y / r, -q]).map_err(|_| Error::Numerical)?;
        return Ok(Point { sag_m, normal });
    }
    if height == 0. {
        return Ok(flat);
    }

    let h = Term::new(height, 0);
    let h2 = Sum::square(h);
    // Multiply the W04 gradient by |R|. A plane uses w = 1, sign = 0.
    let (r, sign, root) = if let Some(radius) = radius_m {
        let r = Term::new(radius.abs(), 0);
        (r, Term::new(radius.signum(), 0), root(r, &h2, k)?)
    } else {
        (
            Term::default(),
            Term::default(),
            Root {
                w: Term::new(1., 0),
                ..Root::default()
            },
        )
    };
    let (p, dp) = polynomial(even, h);
    // Combine with the polynomial before dividing by |R| + w.
    let numerator = h2.times(sign).add(&p.times(r)).add(&times_root(&p, root));
    let sag_m = numerator.value()?.quotient(r.sum(root.w).0).at(0)?;
    let mut factor = times_root(&dp, root).times(Term::new(2., 0));
    factor.push(sign);
    let normal = normalize(x, y, factor.value()?, root.w)?;
    Ok(Point { sag_m, normal })
}

fn normalize(x: f64, y: f64, slope: Term, w: Term) -> Result<[f64; 3], Error> {
    let xyz = [
        slope.product(Term::new(x, 0)).0,
        slope.product(Term::new(y, 0)).0,
        Term::new(-w.m, w.e),
    ];
    let exponent = xyz
        .iter()
        .filter(|t| t.m != 0.)
        .map(|t| t.e)
        .max()
        .ok_or(Error::Numerical)?;
    let [a, b, c] = xyz;
    // The scaled vector has length in [1, 2√3). Use it only for the
    // norm. Dividing a component *after* rounding it to a subnormal
    // can turn an unrepresentable direction into a spurious minimum.
    let scaled = [a.at(exponent)?, b.at(exponent)?, c.at(exponent)?];
    let length = Term::new(crate::dot(scaled, scaled).sqrt(), exponent);
    let [x, y, z] = xyz.map(|v| v.quotient(length).at(0));
    Ok([x?, y?, z?])
}

#[cfg(test)]
mod tests {
    use super::*;
    use Error::*;

    fn point(p: Point, sag: f64, normal: [f64; 3]) {
        assert!(
            (p.sag_m - sag).abs() <= 1e-12 * sag.abs().max(1e-6),
            "{p:?}"
        );
        for (v, target) in p.normal.into_iter().zip(normal) {
            assert!((v - target).abs() < 1e-12, "{p:?}");
        }
        assert!((crate::dot(p.normal, p.normal) - 1.).abs() < 8. * f64::EPSILON);
    }

    #[test]
    fn normalize_before_rounding_a_tiny_transverse_component() {
        // h rounds to 1. For the A4 polynomial the small component is
        // tiny × 4A4/sqrt(1 + (4A4)²), just below or above half an ulp.
        for sign in [-1., 1.] {
            let tiny = sign * f64::from_bits(1);
            for (axis, xy) in [[tiny, 1.], [1., tiny]].into_iter().enumerate() {
                assert_eq!(evaluate(None, 0., &[9. / 64.], xy), Err(Numerical));
                let p = evaluate(None, 0., &[0.15], xy).unwrap();
                assert_eq!(p.normal[axis].to_bits(), tiny.to_bits());
            }
        }
    }

    #[test]
    fn refuse_ambiguous_normal_at_half_the_least_subnormal() {
        // h rounds to 1. For m = 218 and a = 4 A4 the exact binary
        // inputs satisfy (4m²−1)a² < 1, so |N| on the tiny axis rounds to 0.
        for sign in [-1., 1.] {
            let tiny = sign * f64::from_bits(218);
            for xy in [[tiny, 1.], [1., tiny]] {
                assert_eq!(
                    evaluate(None, 0., &[0.0005733960035896539], xy),
                    Err(Numerical)
                );
            }
        }
    }

    #[test]
    fn refuse_ambiguous_sag_around_zero_and_overflow() {
        // For t = 2⁻¹⁰⁷⁵ and 2¹⁰²⁴−2⁹⁷⁰ respectively, the exact
        // residual h² + (1+K)t² − 2|R|t is negative then positive.
        for sign in [-1., 1.] {
            let r = sign * 4.8198132974030896e-287;
            assert_eq!(
                evaluate(
                    Some(r),
                    2.571524495757639e36,
                    &[],
                    [1.4914343206594968e-305, 0.]
                ),
                Err(Numerical)
            );
            let r = sign * 6.591561717217768e307;
            assert_eq!(
                evaluate(
                    Some(r),
                    -1.1989435982828294,
                    &[],
                    [1.7357555118069461e308, 0.]
                ),
                Err(Numerical)
            );
            // P alone reaches the overflow midpoint, before adding B.
            let a = [sign * f64::MAX, sign * 2_f64.powi(970)];
            assert_eq!(evaluate(Some(sign), -0.01, &a, [1., 0.]), Err(Numerical));
        }
    }

    #[test]
    fn range_guards_are_local_and_preserve_the_legacy_rim() {
        for sign in [-1., 1.] {
            let max = sign * f64::MAX;
            let rim = evaluate(Some(max), 0., &[], [max, 0.]).unwrap();
            assert_eq!(rim.sag_m.to_bits(), max.to_bits());
            // A general profile may decline even an exact maximum.
            assert_eq!(evaluate(None, 0., &[max], [1., 0.]), Err(Numerical));
            let gap = 2_f64.powi(-36);
            let large = max * (1. - gap);
            assert_eq!(evaluate(None, 0., &[large], [1., 0.]).unwrap().sag_m, large);
            let a = sign * 2_f64.powi(-75) * (1. + gap);
            let h = 2_f64.powi(-250);
            assert_eq!(
                evaluate(None, 0., &[a], [h, 0.]).unwrap().sag_m,
                sign * f64::from_bits(1)
            );
        }
    }

    #[test]
    fn worked_vertex_sheets_in_metres() {
        let xy = [0.003, 0.004];
        for s in [-1., 1.] {
            point(
                evaluate(Some(s * 0.005), -0.64, &[], xy).unwrap(),
                s * 0.025 / 9.,
                [s * 3., s * 4., -4.].map(|v| v / 41_f64.sqrt()),
            );
        }
        point(
            evaluate(Some(-0.020), -1., &[], xy).unwrap(),
            -0.000625,
            unit([-3., -4., -20.]).unwrap(),
        );
        point(
            evaluate(Some(0.020), -1., &[1e5, -8e8], xy).unwrap(),
            0.000675,
            unit([0.171, 0.228, -1.]).unwrap(),
        );
        point(
            evaluate(
                Some(-0.030),
                0.5,
                &[3e3, -1e7],
                [0.003_128_881_219_814_242_4, 0.003922671268111455],
            )
            .unwrap(),
            -0.00042237560371514955,
            [
                -0.10424153392379372,
                -0.13068737396525626,
                -0.9859282493626399,
            ],
        );
        // Flat base with a turning point and a zero at h = 2 mm.
        let a = [2.5e8, -6.25e13];
        let bump = |h| evaluate(None, 3., &a, [h, 0.]).unwrap();
        point(
            bump((8_f64 / 3.).sqrt() * 0.001),
            0.016 / 27.,
            [0., 0., -1.],
        );
        point(bump(0.002), 0., unit([-4., 0., -1.]).unwrap());
    }

    #[test]
    fn unchanged_legacy_profiles_and_radial_convention() {
        let flat = Point {
            sag_m: 0.,
            normal: [0., 0., -1.],
        };
        assert_eq!(evaluate(None, f64::MAX, &[0.], [1., 2.]), Ok(flat));
        assert_eq!(evaluate(Some(-0.005), 3., &[f64::MAX], [0.; 2]), Ok(flat));
        for r in [0.005_f64, -0.005] {
            for [x, y] in [[0.003, 0.004], [r.abs().next_down(), 0.], [-0.001, 0.002]] {
                let (z, q) = cap_profile(r, radial_distance(x, y));
                let n = unit([x / r, y / r, -q]).unwrap();
                let p = evaluate(Some(r), 0., &[0., -0.], [x, y]).unwrap();
                assert_eq!(p.sag_m.to_bits(), z.to_bits());
                assert_eq!(p.normal.map(f64::to_bits), n.map(f64::to_bits));
            }
            assert_eq!(
                evaluate(Some(r), 0., &[], [r.abs().next_up(), 0.]),
                Err(OutsideDomain)
            );
        }
    }

    #[test]
    fn inclusively_classifies_the_rim_before_evaluating_polynomials() {
        let h = 2_f64.powi(-7);
        for s in [-1., 1.] {
            let at = |k| evaluate(Some(s * h), k, &[], [h, 0.]);
            assert_eq!(at(2_f64.powi(-54)), Err(OutsideDomain));
            let q = 2_f64.powi(-27);
            point(
                at(-2_f64.powi(-54)).unwrap(),
                s * h / (1. + q),
                unit([s, 0., -q]).unwrap(),
            );
            let tiny = f64::from_bits(1);
            assert_eq!(at(tiny), Err(OutsideDomain));
            assert_eq!(at(-tiny).unwrap().normal[2], -2_f64.powi(-537));
            let rim = |x| evaluate(Some(s * 2. * h), 3., &[1.], [x, 0.]);
            assert!(rim(h.next_down()).unwrap().normal[2] < 0.);
            point(rim(h).unwrap(), s * h / 2. + h.powi(4), [s, 0., 0.]);
            assert_eq!(rim(h.next_up()), Err(OutsideDomain));
        }
        // The residual after subtracting rounded squares matters at this rim.
        let inside = evaluate(Some(0.01), 3., &[], [0.005_f64.next_down(), 0.]).unwrap();
        assert!((inside.sag_m - 0.0024999999534338715).abs() < 2e-18);
        assert!((inside.normal[2] + 3.725290298461912e-8).abs() < 1e-22);
        // The tiny y leaves the rounded height at h, but survives in N.
        let y = h * 2_f64.powi(-80);
        assert_eq!(
            evaluate(Some(2. * h), 3., &[], [h, y]).unwrap().normal,
            [1., y / h, 0.]
        );
        // (1+K)h² is larger than R² by exactly 1, lost by forming 1+K.
        assert_eq!(
            evaluate(Some(2_f64.powi(500)), 2_f64.powi(1000), &[], [1., 0.]),
            Err(OutsideDomain)
        );
    }

    #[test]
    fn high_powers_and_hyperboloids_keep_intermediate_range() {
        for e in [-300, 300] {
            let h = 2_f64.powi(e);
            let a = 2_f64.powi(-3 * e);
            let p = evaluate(None, 0., &[a], [0., h]).unwrap();
            assert_eq!(p.sag_m, h);
            point(p, h, unit([0., 4., -1.]).unwrap());
        }
        // h²/R would overflow. The hyperboloid tends to a unit radial slope.
        point(
            evaluate(Some(1e-250), -2., &[], [1e200, 0.]).unwrap(),
            1e200,
            unit([1., 0., -1.]).unwrap(),
        );
        let p = evaluate(Some(1e-300), -1., &[], [1e-200, 0.]).unwrap();
        assert!((p.sag_m / 5e-101 - 1.).abs() < 1e-14);
        assert!((p.normal[2] / -1e-100 - 1.).abs() < 1e-14);
        let p = evaluate(None, 0., &[0., 0., 0., 0.125], [1., 0.]).unwrap();
        point(p, 0.125, unit([1.25, 0., -1.]).unwrap());
    }

    #[test]
    fn opposing_fourth_order_sag_rescales_with_the_aperture() {
        // W09. Direct powers and the alternate conic root agree at
        // 190 and 350 decimal digits for the exact binary64 inputs.
        for exponent in [0, -100, 80] {
            let scale = power(exponent);
            let x = -7.648238549872457e28 * scale;
            for sign in [1., -1.] {
                let r = sign * 1.1704325305809515e29 * scale;
                let a4 = -sign * 5.912570111536066e-88 * power(-3 * exponent);
                let p = evaluate(Some(r), -3.720973920347427, &[a4], [x, 0.]).unwrap();
                let expected = -sign * 54_730_034_217.028_87 * scale;
                assert!(p.sag_m.to_bits().abs_diff(expected.to_bits()) <= 4);
                assert!((p.normal[0] - sign * 0.5230292271774611).abs() < 1e-15);
                assert_eq!(p.normal[1], 0.);
                assert!((p.normal[2] + 0.8523147467445038).abs() < 1e-15);
            }
        }
    }

    #[test]
    fn cancellation_and_invalid_inputs_are_not_flat_fallbacks() {
        point(
            evaluate(None, 0., &[1., -2., 1.], [1., 0.]).unwrap(),
            0.,
            [0., 0., -1.],
        );
        point(
            evaluate(None, 0., &[1e20, 1., -1e20], [1., 0.]).unwrap(),
            1.,
            unit([-4e20, 0., -1.]).unwrap(),
        );
        let big = 2_f64.powi(53);
        let a = [1. - big, 0.5, big];
        assert_eq!(evaluate(None, 0., &a, [1., 0.]).unwrap().sag_m, 1.5);
        // At h = R = 1, K = −2, the base sag is √2−1. Cancel the
        // first two binary64 terms, leaving only unresolved low bits.
        let a = [-0.41421356237309503, -1.4349369327986523e-17];
        assert_eq!(evaluate(Some(1.), -2., &a, [1., 0.]), Err(Numerical));
        // More widely separated powers than fit the expansion. The
        // exact remainder of one cannot be certified from the lost tail.
        let powers = (0..11).map(|i| 2_f64.powi(100 * i));
        let a: Vec<_> = powers
            .clone()
            .skip(1)
            .rev()
            .map(|v| -v)
            .chain(powers)
            .collect();
        assert_eq!(evaluate(None, 0., &a, [1., 0.]), Err(Numerical));
        assert_eq!(evaluate(Some(0.), 0., &[], [0.; 2]), Err(InvalidInput));
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(evaluate(Some(bad), 0., &[], [0.; 2]), Err(InvalidInput));
            assert_eq!(evaluate(None, bad, &[], [0.; 2]), Err(InvalidInput));
            assert_eq!(evaluate(None, 0., &[bad], [0.; 2]), Err(InvalidInput));
            assert_eq!(evaluate(None, 0., &[], [0., bad]), Err(InvalidInput));
        }
        assert_eq!(evaluate(None, 0., &[1.], [1e-200, 0.]), Err(Numerical));
        assert_eq!(evaluate(None, 0., &[f64::MAX], [2., 0.]), Err(Numerical));
    }
}
