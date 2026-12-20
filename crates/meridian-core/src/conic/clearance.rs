//! Strict axial separation for centered vertex sheets. See docs/conics.md.

use super::{Error, Sum, Term, root};
use std::ops::{Add, Mul, Neg, Sub};

/// A local geometry check, independent of the saved prescription and ray tracer.
#[derive(Clone, Copy, Debug)]
pub struct Sheet<'a> {
    /// Axial vertex coordinate, in metres.
    pub vertex_m: f64,
    /// Positive clear semi-diameter, in metres.
    pub semi_diameter_m: f64,
    /// Signed vertex radius in metres, or None for a plane base.
    pub radius_m: Option<f64>,
    /// Dimensionless conic constant.
    pub k: f64,
    /// A4, A6, … in m⁻³, m⁻⁵, …, as in [super::evaluate].
    pub even: &'a [f64],
}

/// Sheet indices are zero-based. A conflict includes a witness height.
/// An unresolved interval cannot be used as evidence of either sign.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Issue {
    Invalid {
        index: usize,
        reason: Error,
    },
    Conflict {
        first: usize,
        second: usize,
        height_m: f64,
    },
    Unresolved {
        first: usize,
        second: usize,
        heights_m: [f64; 2],
    },
}

// Closed real intervals. Expand each elementary result by one step on
// either side of the rounded endpoints. On overflow lose the bound.
// No subsequent comparison can turn an unbounded gap into a pass.
#[derive(Clone, Copy)]
struct Span(f64, f64);

impl Span {
    const ZERO: Self = Self(0., 0.);
    const ALL: Self = Self(f64::NEG_INFINITY, f64::INFINITY);

    fn point(value: f64) -> Self {
        Self(value, value)
    }

    fn outward(lo: f64, hi: f64) -> Self {
        if lo.is_finite() && hi.is_finite() {
            Self(lo.next_down(), hi.next_up())
        } else {
            Self::ALL
        }
    }

    fn difference(a: f64, b: f64) -> Self {
        if a == b {
            Self::ZERO
        } else {
            Self::outward(a - b, a - b)
        }
    }

    // Only for nonnegative operands. Loss of a positive divisor bound
    // at the conic rim precludes a finite derivative there.
    fn ratio(self, divisor: Self) -> Self {
        if self.0 < 0. || divisor.0 <= 0. || !divisor.1.is_finite() {
            return Self::ALL;
        }
        Self::outward(self.0 / divisor.1, self.1 / divisor.0)
    }

    fn squared_heights(lo: f64, hi: f64) -> Self {
        Self((lo * lo).next_down().max(0.), (hi * hi).next_up())
    }
}

impl Add for Span {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self::outward(self.0 + other.0, self.1 + other.1)
    }
}

impl Neg for Span {
    type Output = Self;
    fn neg(self) -> Self {
        Self(-self.1, -self.0)
    }
}

impl Sub for Span {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        self + -other
    }
}

impl Mul for Span {
    type Output = Self;
    fn mul(self, other: Self) -> Self {
        let corners = [
            self.0 * other.0,
            self.0 * other.1,
            self.1 * other.0,
            self.1 * other.1,
        ];
        if corners.iter().any(|x| !x.is_finite()) {
            return Self::ALL;
        }
        let lo = corners.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = corners.into_iter().fold(f64::NEG_INFINITY, f64::max);
        Self::outward(lo, hi)
    }
}

impl Sheet<'_> {
    fn validate(self) -> Result<(), Error> {
        let h = self.semi_diameter_m;
        if !self.vertex_m.is_finite()
            || !h.is_finite()
            || h <= 0.
            || !self.k.is_finite()
            || self.even.iter().any(|a| !a.is_finite())
        {
            return Err(Error::InvalidInput);
        }
        if let Some(r) = self.radius_m {
            if !r.is_finite() || r == 0. {
                return Err(Error::InvalidInput);
            }
            // Use the existing scaled sign test at the actual clear rim.
            // The radicand is affine in u, and strictly positive at u=0.
            root(Term::new(r.abs(), 0), &Sum::square(Term::new(h, 0)), self.k)?;
        }
        Ok(())
    }

    // Base sag and derivative with respect to u = h².
    fn base(self, u: Span) -> (Span, Span) {
        let Some(r) = self.radius_m else {
            return (Span::ZERO, Span::ZERO);
        };
        let radius = Span::point(r.abs());
        let d = radius * radius - (Span::point(1.) + Span::point(self.k)) * u;
        // Domain already established for all physical heights in this interval.
        let w = Span::outward(d.0.max(0.).sqrt(), d.1.max(0.).sqrt());
        let sag = u.ratio(radius + w);
        let slope = Span::point(0.5).ratio(w);
        if r < 0. { (-sag, -slope) } else { (sag, slope) }
    }
}

// Differentiate Horner's recurrence and subtract coefficients before
// evaluating. A common polynomial then cancels even at large translations.
fn gap(a: Sheet<'_>, b: Sheet<'_>, u: Span) -> (Span, Span) {
    let mut p = Span::ZERO;
    let mut derivative = Span::ZERO;
    for i in (0..a.even.len().max(b.even.len())).rev() {
        let coefficient = Span::difference(
            b.even.get(i).copied().unwrap_or(0.),
            a.even.get(i).copied().unwrap_or(0.),
        );
        derivative = derivative * u + p;
        p = p * u + coefficient;
    }
    // The first polynomial term is A4 u².
    for _ in 0..2 {
        derivative = derivative * u + p;
        p = p * u;
    }
    let mut value = Span::difference(b.vertex_m, a.vertex_m) + p;
    if a.radius_m != b.radius_m || a.k != b.k {
        let (front, df) = a.base(u);
        let (rear, dr) = b.base(u);
        value = value + (rear - front);
        derivative = derivative + (dr - df);
    }
    (value, derivative)
}

/// Prove positive axial separation for every pair over its full overlap.
/// The shared budget counts interval splits, in addition to one initial
/// interval per pair. Zero is valid. Retry unresolved cases with a larger
/// budget or higher precision. Only success certifies the submitted stack.
pub fn check(sheets: &[Sheet<'_>], mut splits: usize) -> Result<(), Issue> {
    for (index, sheet) in sheets.iter().enumerate() {
        sheet
            .validate()
            .map_err(|reason| Issue::Invalid { index, reason })?;
    }
    let mut pending = Vec::new();
    for (second, &b) in sheets.iter().enumerate() {
        for (first, &a) in sheets[..second].iter().enumerate() {
            let conflict = |height_m| Issue::Conflict {
                first,
                second,
                height_m,
            };
            if b.vertex_m <= a.vertex_m {
                return Err(conflict(0.));
            }
            let rim = a.semi_diameter_m.min(b.semi_diameter_m);
            let (edge, _) = gap(a, b, Span::squared_heights(rim, rim));
            if edge.1 <= 0. {
                return Err(conflict(rim));
            }
            pending.push([0., rim]);
            let mut unresolved = None;
            while let Some([lo, hi]) = pending.pop() {
                let u = Span::squared_heights(lo, hi);
                let (range, slope) = gap(a, b, u);
                if range.0 > 0. {
                    continue;
                }
                let mid = lo.midpoint(hi);
                let center = Span::squared_heights(mid, mid);
                let (point, _) = gap(a, b, center);
                if point.1 <= 0. {
                    return Err(conflict(mid));
                }
                // The mean-value enclosure tightens near a stationary gap.
                if (point + (u - center) * slope).0 > 0. {
                    continue;
                }
                if splits == 0 || mid == lo || mid == hi {
                    unresolved.get_or_insert(Issue::Unresolved {
                        first,
                        second,
                        heights_m: [lo, hi],
                    });
                    continue;
                }
                splits -= 1;
                pending.push([mid, hi]);
                pending.push([lo, mid]);
            }
            if let Some(issue) = unresolved {
                return Err(issue);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLAT: Sheet<'static> = Sheet {
        vertex_m: 0.,
        semi_diameter_m: 0.002,
        radius_m: None,
        k: 0.,
        even: &[],
    };
    const HUMP: Sheet<'static> = Sheet {
        even: &[0.25e9, -0.0625e15],
        ..FLAT
    };

    #[test]
    fn an_intermediate_stop_cannot_hide_the_first_and_third_sheets_crossing() {
        let stop = Sheet {
            vertex_m: 0.00025,
            semi_diameter_m: 0.00075,
            ..FLAT
        };
        let end = Sheet {
            vertex_m: 0.0005,
            ..FLAT
        };
        check(&[HUMP, stop], 64).unwrap();
        check(&[stop, end], 64).unwrap();
        let Err(Issue::Conflict {
            first: 0,
            second: 2,
            height_m,
        }) = check(&[HUMP, stop, end], 64)
        else {
            panic!("missed interior crossing");
        };
        let u = (height_m * 1000.).powi(2);
        assert!(u > 2. && u < 1. + 5_f64.sqrt());
    }

    #[test]
    fn conic_rim_with_interior_peak_and_a_polynomial_of_opposite_sign() {
        let p = Sheet {
            radius_m: Some(2.),
            k: 3.,
            semi_diameter_m: 1.,
            even: &[-0.5],
            ..FLAT
        };
        let plane = |vertex_m| Sheet {
            vertex_m,
            semi_diameter_m: 1.,
            ..FLAT
        };
        // Zeros at both ends. At h=1/2 the sag exceeds 1/32.
        assert_eq!(
            check(&[p, plane(1. / 32.)], 0),
            Err(Issue::Conflict {
                first: 0,
                second: 1,
                height_m: 0.5
            })
        );
        // At every interior u, the sag is strictly below u(1-u)/2.
        check(&[p, plane(1. / 8.)], 128).unwrap();
        let reflected = Sheet {
            radius_m: Some(-2.),
            even: &[0.5],
            ..p
        };
        check(&[plane(-1. / 8.), reflected], 128).unwrap();
        assert!(matches!(
            check(&[plane(-1. / 32.), reflected], 0),
            Err(Issue::Conflict { .. })
        ));
    }

    #[test]
    fn the_smaller_aperture_controls_spherical_and_hyperbolic_overlap() {
        for k in [0., -2.] {
            let p = Sheet {
                radius_m: Some(1.),
                k,
                semi_diameter_m: 1.,
                ..FLAT
            };
            let far = Sheet {
                vertex_m: 0.3,
                semi_diameter_m: 1.,
                ..FLAT
            };
            assert!(matches!(
                check(&[p, far], 32),
                Err(Issue::Conflict { height_m: 1., .. })
            ));
            check(
                &[
                    p,
                    Sheet {
                        semi_diameter_m: 0.5,
                        ..far
                    },
                ],
                32,
            )
            .unwrap();
            check(
                &[
                    Sheet {
                        semi_diameter_m: 0.5,
                        ..p
                    },
                    far,
                ],
                32,
            )
            .unwrap();
        }
    }

    #[test]
    fn honor_work_limit_and_never_admit_tangency() {
        let end = |vertex_m| Sheet { vertex_m, ..FLAT };
        assert!(matches!(
            check(&[HUMP, end(0.0006)], 0),
            Err(Issue::Unresolved { .. })
        ));
        check(&[HUMP, end(0.0006)], 128).unwrap();
        let p = Sheet {
            semi_diameter_m: 2.,
            even: &[3., -2.],
            ..FLAT
        };
        let q = Sheet {
            vertex_m: 1.,
            semi_diameter_m: 2.,
            ..FLAT
        };
        // P has its maximum 1 at h = 1, exactly touching q.
        assert!(matches!(check(&[p, q], 256), Err(Issue::Unresolved { .. })));
        assert!(matches!(
            check(&[q, p], 1),
            Err(Issue::Conflict { height_m: 0., .. })
        ));
    }

    #[test]
    fn check_full_domain_before_narrowing_to_overlap() {
        let rim = Sheet {
            radius_m: Some(-0.010),
            k: 3.,
            semi_diameter_m: 0.005,
            ..FLAT
        };
        check(
            &[
                rim,
                Sheet {
                    vertex_m: 0.001,
                    ..FLAT
                },
            ],
            16,
        )
        .unwrap();
        let outside = Sheet {
            semi_diameter_m: 0.005_f64.next_up(),
            ..rim
        };
        assert_eq!(
            check(&[outside, FLAT], 0),
            Err(Issue::Invalid {
                index: 0,
                reason: Error::OutsideDomain
            })
        );
        assert_eq!(
            check(
                &[Sheet {
                    even: &[f64::NAN],
                    ..rim
                }],
                0
            ),
            Err(Issue::Invalid {
                index: 0,
                reason: Error::InvalidInput
            })
        );
        assert!(matches!(
            check(
                &[
                    Sheet {
                        even: &[f64::MAX],
                        semi_diameter_m: 3.,
                        ..FLAT
                    },
                    Sheet {
                        vertex_m: 1.,
                        semi_diameter_m: 3.,
                        ..FLAT
                    }
                ],
                0
            ),
            Err(Issue::Unresolved { .. })
        ));
    }
}
