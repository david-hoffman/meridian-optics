//! Vertex-local sag, active sheet selection and safeguarded intersections.
//! The origin for z is the vertex. Expressing a ray as (x0 + z hx,
//! y0 + z hy, z) removes long gaps from the root equation.
use super::{Reason, Row, V, add, unit};

#[derive(Debug, Clone, Copy)]
pub(super) struct Shape {
    c: f64,
    beta: f64,
    even: [f64; 3],
    pub semi: f64,
    pub range: [f64; 2],
    slope_limit: f64,
}

impl Shape {
    pub fn new(row: &Row) -> Result<Self, &'static str> {
        let c = if row.radius == 0. {
            0.
        } else {
            row.radius.recip()
        };
        let beta = 1. + row.conic;
        let u = row.semi.powi(2);
        let q2 = 1. - beta * c * c * u;
        if q2 <= 64. * f64::EPSILON {
            return Err("Aperture reaches or exceeds the conic domain limit");
        }
        let base = c * u / (1. + q2.sqrt());
        // Each power and the magnitude of the conic slope are monotone
        // with radius, even when the sum of terms is not.
        let mut range = [base.min(0.), base.max(0.)];
        let mut slope_limit = c.abs() * row.semi / q2.sqrt();
        for (i, a) in row.even.into_iter().enumerate() {
            let power = 4 + (i as i32) * 2;
            let edge = a * row.semi.powi(power);
            range[0] += edge.min(0.);
            range[1] += edge.max(0.);
            slope_limit += (power as f64) * edge.abs() / row.semi;
        }
        Ok(Self {
            c,
            beta,
            even: row.even,
            semi: row.semi,
            range,
            slope_limit,
        })
    }

    // Return sag and (1/r) d(sag)/dr. The latter has a finite axial limit.
    fn profile(self, u: f64) -> (f64, f64) {
        let [a, b, e] = self.even;
        let q = (1. - self.beta * self.c * self.c * u).sqrt();
        let sag = u * (self.c / (1. + q) + u * (a + u * (b + u * e)));
        let slope = self.c / q + u * (4. * a + u * (6. * b + u * 8. * e));
        (sag, slope)
    }

    pub fn sag(self, x: f64, y: f64) -> Result<f64, &'static str> {
        let h = x.hypot(y);
        // A rim mesh built with sin/cos may round just outside its radius.
        if !h.is_finite() || h > self.semi * (1. + 8. * f64::EPSILON) {
            return Err("Point outside the clear aperture");
        }
        Ok(self.profile(h.min(self.semi).powi(2)).0)
    }

    /// Input and output positions are relative to the same surface vertex.
    pub fn intersect(self, p: V, v: V, from_anchor: bool) -> Result<(V, V, f64), Reason> {
        if v[2] <= 0. {
            return Err(Reason::NonForward);
        }
        let h = [v[0] / v[2], v[1] / v[2], 1.];
        let q = add(p, h, -p[2]);
        let z = if self.even == [0.; 3] {
            self.conic_root(q, h)?
        } else {
            self.asphere_root(q, h)?
        };
        let t = (z - p[2]) / v[2];
        if !t.is_finite() {
            return Err(Reason::Numerical);
        }
        if !from_anchor && t <= 0. {
            return Err(Reason::NonForward);
        }
        let [x, y, _] = add(q, h, z);
        if x.hypot(y) > self.semi {
            return Err(Reason::Clipped);
        }
        let (_, slope) = self.profile(x * x + y * y);
        let normal = unit([x * slope, y * slope, -1.])?;
        Ok(([x, y, z], normal, t))
    }

    // c*(r² + beta*z²) - 2*z = 0, with derivative negative at an incident hit.
    fn conic_root(self, [x, y, _]: V, [dx, dy, _]: V) -> Result<f64, Reason> {
        if self.c == 0. {
            return Ok(0.);
        }
        let a = self.c * (dx * dx + dy * dy + self.beta);
        let b = 1. - self.c * (x * dx + y * dy);
        let k = self.c * (x * x + y * y);
        let disc = b.mul_add(b, -a * k);
        if disc.abs() <= 64. * f64::EPSILON * (b * b + (a * k).abs()) {
            return Err(Reason::Grazing);
        }
        if disc < 0. {
            return Err(Reason::Miss);
        }
        let z = if b > 0. {
            k / (b + disc.sqrt())
        } else if a != 0. {
            (b - disc.sqrt()) / a
        } else {
            return Err(Reason::Miss);
        };
        if 1. - self.beta * self.c * z <= 0. {
            return Err(Reason::Miss);
        }
        Ok(z)
    }

    fn asphere_root(self, q: V, h: V) -> Result<f64, Reason> {
        // Positive derivative over the entire illuminated aperture proves
        // uniqueness. Never continue from an arbitrary later Newton root.
        let m = h[0].hypot(h[1]);
        if self.slope_limit * m >= 1. - 64. * f64::EPSILON {
            return Err(Reason::Numerical);
        }
        let mut lo = self.range[0];
        let mut hi = self.range[1];
        // Restrict the sag interval to the cylinder enclosing the clear aperture.
        // Points outside the disk may lie beyond the real conic domain.
        let inside = |z| {
            let [x, y, _] = add(q, h, z);
            x.hypot(y) <= self.semi
        };
        if !inside(lo) || !inside(hi) {
            if m == 0. {
                return Err(Reason::Clipped);
            }
            let (a, b) = (h[0] / m, h[1] / m);
            let perpendicular = (q[0] * b - q[1] * a).abs();
            if perpendicular > self.semi {
                return Err(Reason::Clipped);
            }
            let half = ((self.semi - perpendicular) * (self.semi + perpendicular)).sqrt();
            let along = q[0] * a + q[1] * b;
            lo = lo.max((-half - along) / m);
            hi = hi.min((half - along) / m);
            if lo > hi {
                return Err(Reason::Clipped);
            }
            // The mathematical crossing can be outside the clear disk
            // even if the ray passes through the bounding cylinder.
            for (z, sign) in [(lo, 1.), (hi, -1.)] {
                let [x, y, _] = add(q, h, z);
                let (sag, _) = self.profile((x * x + y * y).min(self.semi * self.semi));
                if sign * (z - sag) > 16. * f64::EPSILON * z.abs().max(1.) {
                    return Err(Reason::Clipped);
                }
            }
        }
        let mut z = 0_f64.clamp(lo, hi);
        for _ in 0..60 {
            let [x, y, _] = add(q, h, z);
            let (sag, slope) = self.profile((x * x + y * y).min(self.semi * self.semi));
            let f = z - sag;
            let derivative = 1. - slope * (x * h[0] + y * h[1]);
            let step = f / derivative;
            if step.abs() <= 16. * f64::EPSILON * z.abs().max(1.) {
                return Ok(z);
            }
            if f < 0. {
                lo = z;
            } else {
                hi = z;
            }
            if lo >= hi {
                return Err(Reason::Clipped);
            }
            let candidate = z - step;
            z = if candidate > lo && candidate < hi {
                candidate
            } else {
                lo.midpoint(hi)
            };
        }
        Err(Reason::Numerical)
    }
}
