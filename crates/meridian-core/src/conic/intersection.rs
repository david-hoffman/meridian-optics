//! Reference intersections with a conic or asphere in vertex-local coordinates.
//! The segment parameter is dimensionless. See docs/conics.md for the proof.

use super::{Error, Term};
use std::cmp::Ordering::{self, Equal, Greater, Less};

pub mod asphere;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contact {
    /// Inclusive lower bound, possibly zero for an extremely small positive root.
    pub lower: f64,
    /// Equal to lower for an exact binary64 root, otherwise its next larger value.
    pub upper: f64,
    /// True for a repeated root, independent of whether the normal is horizontal.
    pub grazing: bool,
}

// Grow an exact expansion from least to most significant. Unlike the bounded
// profile accumulator, retain every residual, including for sign tests near
// cancellation. Term keeps the exponent outside the binary64 significand.
#[derive(Clone, Default)]
struct Exact(Vec<Term>);

impl Exact {
    fn number(x: f64) -> Self {
        let mut out = Self::default();
        out.push(Term::new(x, 0));
        out
    }

    fn push(&mut self, mut x: Term) {
        let mut n = 0;
        for i in 0..self.0.len() {
            let (hi, lo) = self.0[i].sum(x);
            if lo.m != 0. {
                self.0[n] = lo;
                n += 1;
            }
            x = hi;
        }
        self.0.truncate(n);
        if x.m != 0. {
            self.0.push(x);
        }
    }

    fn plus(mut self, other: &Self) -> Self {
        for &x in &other.0 {
            self.push(x);
        }
        self
    }

    fn times(&self, other: &Self) -> Self {
        let mut out = Self::default();
        for &x in &self.0 {
            for &y in &other.0 {
                let (hi, lo) = x.product(y);
                out.push(lo);
                out.push(hi);
            }
        }
        out
    }

    fn scaled(&self, factor: f64) -> Self {
        self.times(&Self::number(factor))
    }

    fn sign(&self) -> Ordering {
        match self.0.last() {
            None => Equal,
            Some(x) if x.m > 0. => Greater,
            Some(_) => Less,
        }
    }
}

struct Equation {
    a: Exact,
    b: Exact,
    c: Exact,
    grazing: bool,
}

impl Equation {
    // Compare the descending root (or double root) with n/d, with d > 0.
    // The derivative is proportional to L = A*n+B*d. On the descending
    // branch the sign of the polynomial gives the answer directly.
    fn compare(&self, n: &Exact, d: &Exact) -> Ordering {
        let bd = self.b.times(d);
        let l = self.a.times(n).plus(&bd);
        match l.sign() {
            Less => l.plus(&bd).times(n).plus(&self.c.times(d).times(d)).sign(),
            Equal if self.grazing => Equal,
            _ => self.a.sign().reverse(),
        }
    }

    fn enclose(&self) -> Option<Contact> {
        let one = Exact::number(1.);
        let compare = |x| self.compare(&Exact::number(x), &one);
        if compare(0.) != Greater || compare(1.) == Greater {
            return None;
        }
        // Positive binary64 bit patterns are ordered. This also covers a
        // root between zero and the least subnormal in at most 62 steps.
        let (mut lo, mut hi) = (0, 1.0_f64.to_bits());
        while hi - lo > 1 {
            let mid = lo + (hi - lo) / 2;
            if compare(f64::from_bits(mid)) == Greater {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let upper = f64::from_bits(hi);
        let lower = if compare(upper) == Equal {
            upper
        } else {
            f64::from_bits(lo)
        };
        Some(Contact {
            lower,
            upper,
            grazing: self.grazing,
        })
    }
}

/// Enclose the incident or grazing contact of p + t delta, 0 < t <= 1,
/// with the vertex sheet of a pure conic. Coordinates and displacement
/// are in metres relative to the vertex. The z displacement must be positive.
/// Uses the exact values of the binary64 inputs without normalizing delta.
/// None excludes such a contact on this segment. No aperture or refraction
/// is applied. This reference is separate from the production sphere tracer.
pub fn segment(
    radius_m: f64,
    k: f64,
    p: [f64; 3],
    delta: [f64; 3],
) -> Result<Option<Contact>, Error> {
    if radius_m == 0.
        || delta[2] <= 0.
        || ![radius_m, k]
            .into_iter()
            .chain(p)
            .chain(delta)
            .all(f64::is_finite)
    {
        return Err(Error::InvalidInput);
    }
    // Use 2 |R| F, so the required incidence always has negative derivative.
    let s = radius_m.signum();
    let radius = Exact::number(radius_m.abs());
    let beta = Exact::number(1.).plus(&Exact::number(k));
    let dot = |x: [f64; 3], y: [f64; 3]| {
        Exact::number(x[0])
            .scaled(y[0])
            .plus(&Exact::number(x[1]).scaled(y[1]))
            .plus(&beta.scaled(x[2]).scaled(y[2]))
            .scaled(s)
    };
    let a = dot(delta, delta);
    let b = dot(p, delta).plus(&radius.scaled(-delta[2]));
    let c = dot(p, p).plus(&radius.scaled(p[2]).scaled(-2.));
    let grazing = if a.sign() == Equal {
        match b.sign() {
            Equal if c.sign() == Equal => return Err(Error::Numerical),
            Equal | Greater => return Ok(None),
            Less => false,
        }
    } else {
        match b.times(&b).plus(&a.times(&c).scaled(-1.)).sign() {
            Less => return Ok(None),
            Equal => true,
            Greater => false,
        }
    };
    let equation = Equation { a, b, c, grazing };
    // The vertex sheet has w = |R| - sign(R) (1+K) z >= 0.
    // Compare t with the zero of w exactly, preserving equality at the rim.
    let slope = beta.scaled(-s).scaled(delta[2]);
    let intercept = radius.plus(&beta.scaled(-s).scaled(p[2]));
    let wrong_sheet = match slope.sign() {
        Greater => equation.compare(&intercept.scaled(-1.), &slope) == Less,
        Less => equation.compare(&intercept, &slope.scaled(-1.)) == Greater,
        Equal => false,
    };
    Ok(if wrong_sheet {
        None
    } else {
        equation.enclose()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(t: f64, grazing: bool) -> Result<Option<Contact>, Error> {
        Ok(Some(Contact {
            lower: t,
            upper: t,
            grazing,
        }))
    }

    #[test]
    fn negative_radius_discards_the_nearer_sheet() {
        // z = -9 and -1 are forward. Only the latter is on the vertex sheet.
        let start = [3., 0., -12.];
        assert_eq!(
            segment(-5., 0., start, [0., 0., 16.]),
            hit(11. / 16., false)
        );
        assert_eq!(segment(-5., 0., start, [0., 0., 9.]), Ok(None));
        assert_eq!(segment(5., 0., start, [0., 0., 16.]), hit(13. / 16., false));
    }

    #[test]
    fn rim_incidence_depends_on_direction() {
        assert_eq!(
            segment(10., 3., [8., 0., -0.5], [-3., 0., 3.]),
            hit(1., false)
        );
        let axial = |x| segment(10., 3., [x, 0., -0.5], [0., 0., 4.]);
        assert_eq!(axial(5.), hit(0.75, true));
        assert_eq!(axial(5.0_f64.next_up()), Ok(None));
        assert!(!axial(5.0_f64.next_down()).unwrap().unwrap().grazing);
    }

    #[test]
    fn a_rounded_parameter_cannot_resolve_the_sheet_at_one_third() {
        let ray = |z| segment(10., 3., [8., 0., z], [-9., 0., 9.]);
        let lower = 1.0_f64 / 3.;
        let expected = Ok(Some(Contact {
            lower,
            upper: lower.next_up(),
            grazing: false,
        }));
        assert_eq!(ray(-0.5), expected);
        assert_eq!(ray((-0.5_f64).next_down()), expected);
        assert_eq!(ray((-0.5_f64).next_up()), Ok(None));
    }

    #[test]
    fn rounding_one_plus_k_would_turn_hit_and_miss_into_tangencies() {
        let ray = |k| segment(1., k, [1., 0., 0.], [0., 0., 2.]);
        let tiny = 2.0_f64.powi(-100);
        assert!(!ray(-tiny).unwrap().unwrap().grazing);
        assert_eq!(ray(0.), hit(0.5, true));
        assert_eq!(ray(tiny), Ok(None));
    }

    #[test]
    fn two_crossings_tangency_and_open_start() {
        let parabola = |z| segment(1., -1., [0., 0., z], [0., 2., 2.]);
        assert_eq!(parabola(-0.375), hit(0.25, false));
        assert_eq!(parabola(-0.5), hit(0.5, true));
        assert_eq!(parabola(-0.625), Ok(None));
        // Initial contact is excluded. The other root is exiting.
        assert_eq!(parabola(0.), Ok(None));
    }

    #[test]
    fn degenerate_restrictions() {
        assert_eq!(segment(1., -2., [0., 0., -1.], [1., 0., 1.]), Ok(None));
        assert_eq!(
            segment(1., -2., [0., 0., -0.5], [1., 0., 1.]),
            hit(0.75, false)
        );
        assert_eq!(
            segment(1., -1., [0., 0., -1.], [0., 0., 1.]),
            hit(1., false)
        );
    }

    #[test]
    fn a_positive_hit_can_lie_below_the_first_representable_parameter() {
        let small = f64::from_bits(1);
        let c = segment(1., -1., [0., 0., -small], [0., 0., 2.])
            .unwrap()
            .unwrap();
        assert_eq!((c.lower, c.upper, c.grazing), (0., small, false));
    }

    #[test]
    fn malformed_parameters_do_not_count_as_a_miss() {
        for (r, k, p, dz) in [
            (0., 0., 0., 1.),
            (1., f64::NAN, 0., 1.),
            (1., 0., f64::INFINITY, 1.),
            (1., 0., 0., 0.),
            (1., 0., 0., -1.),
            (1., 0., 0., f64::INFINITY),
        ] {
            assert_eq!(
                segment(r, k, [p, 0., 0.], [0., 0., dz]),
                Err(Error::InvalidInput)
            );
        }
    }
}
