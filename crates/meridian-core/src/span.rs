use std::ops::{Add, Mul, Neg, Sub};

// Closed real intervals. Expand each elementary result by one step on
// either side of the rounded endpoints. On overflow lose the bound.
// No subsequent comparison can turn an unbounded result into a pass.
#[derive(Clone, Copy)]
pub(crate) struct Span(pub(crate) f64, pub(crate) f64);

impl Span {
    pub(crate) const ZERO: Self = Self(0., 0.);
    pub(crate) const ALL: Self = Self(f64::NEG_INFINITY, f64::INFINITY);

    pub(crate) fn point(value: f64) -> Self {
        Self(value, value)
    }

    pub(crate) fn outward(lo: f64, hi: f64) -> Self {
        if lo.is_finite() && hi.is_finite() {
            Self(lo.next_down(), hi.next_up())
        } else {
            Self::ALL
        }
    }

    pub(crate) fn difference(a: f64, b: f64) -> Self {
        if a == b {
            Self::ZERO
        } else {
            Self::outward(a - b, a - b)
        }
    }

    /// Divide a signed interval by a finite nonzero scalar.
    pub(crate) fn over(self, divisor: f64) -> Self {
        if !divisor.is_finite() || divisor == 0. {
            return Self::ALL;
        }
        if divisor < 0. {
            Self::outward(self.1 / divisor, self.0 / divisor)
        } else {
            Self::outward(self.0 / divisor, self.1 / divisor)
        }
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
