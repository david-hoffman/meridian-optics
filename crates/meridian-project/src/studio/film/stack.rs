//! Tangential electric and magnetic fields, with the magnetic field scaled by the
//! vacuum impedance. Characteristic matrices traverse the films back to front.
use super::{Layer, validate};
use std::{
    f64::consts::TAU,
    ops::{Add, Mul, Sub},
};

/// Real and imaginary parts in the exp(−iωt) convention.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Complex(pub f64, pub f64);

impl Complex {
    pub fn power(self) -> f64 {
        self.0.mul_add(self.0, self.1 * self.1)
    }
    pub fn phase_deg(self) -> f64 {
        self.1.atan2(self.0).to_degrees()
    }

    pub(super) fn conj(self) -> Self {
        Self(self.0, -self.1)
    }

    fn ratio(self, denominator: Self) -> Self {
        let d = denominator.power();
        let z = self * denominator.conj();
        Self(z.0 / d, z.1 / d)
    }
}

impl Add for Complex {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        Self(self.0 + b.0, self.1 + b.1)
    }
}

impl Sub for Complex {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        Self(self.0 - b.0, self.1 - b.1)
    }
}

impl Mul<f64> for Complex {
    type Output = Self;
    fn mul(self, b: f64) -> Self {
        Self(self.0 * b, self.1 * b)
    }
}

impl Mul for Complex {
    type Output = Self;
    fn mul(self, b: Self) -> Self {
        Self(
            self.0.mul_add(b.0, -self.1 * b.1),
            self.0.mul_add(b.1, self.1 * b.0),
        )
    }
}

/// Power-normalized coefficients of one electric-field polarization.
/// At an evanescent exit the outgoing propagating mode has zero amplitude.
#[derive(Clone, Copy, Debug)]
pub struct Channel {
    pub reflection: Complex,
    pub transmission: Complex,
}

#[derive(Clone, Copy, Debug)]
pub struct Response {
    pub s: Channel,
    pub p: Channel,
}

impl Response {
    /// Geometric s is unchanged on reflection, p = direction × s reverses
    /// its tangential projection. This gives E_tangent = 0 for an ideal mirror.
    pub const MIRROR: Self = Self {
        s: Channel {
            reflection: Complex(-1., 0.),
            transmission: Complex(0., 0.),
        },
        p: Channel {
            reflection: Complex(1., 0.),
            transmission: Complex(0., 0.),
        },
    };
}

/// Coherent response of a dielectric stack, in order from the incident medium.
/// All media are isotropic, homogeneous and lossless at this wavelength.
/// `cos_incident` is the positive cosine against the incident-side normal.
pub fn response(
    before: f64,
    after: f64,
    cos_incident: f64,
    nm: f64,
    layers: &[Layer],
) -> Result<Response, String> {
    validate(layers)?;
    if ![before, after].iter().all(|n| (1e-4..=100.).contains(n))
        || !(1e-9..=1.).contains(&cos_incident)
        || !(1.0..=1.0e7).contains(&nm)
    {
        return Err(
            "Need positive indices, a resolved incidence cosine and wavelength in nm".into(),
        );
    }
    // Conserved tangential wave number in units of 2π/λ. For the substrate
    // choose the root carrying power or decaying into the outgoing medium.
    let tangential2 = before * before * (1. - cos_incident) * (1. + cos_incident);
    let axis2 = after.mul_add(after, -tangential2);
    let axis = if axis2 >= 0. {
        Complex(axis2.sqrt(), 0.)
    } else {
        Complex(0., (-axis2).sqrt())
    };
    let incident = before * cos_incident;
    let channel = |p: bool| {
        // Tangential fields due to unit outgoing E. For p, tangential E
        // vanishes at criticality. This formulation avoids division by cos θ.
        let (mut e, mut h) = if p {
            (axis * (1. / after), Complex(after, 0.))
        } else {
            (Complex(1., 0.), axis)
        };
        let mut transmission_scale = 1.;
        for layer in layers.iter().rev() {
            let n2 = layer.index * layer.index;
            let q = layer.index.mul_add(layer.index, -tangential2);
            let l = TAU * layer.thickness_nm / nm;
            let x = q.abs().sqrt() * l;
            // Evaluate sin(δ)/δ continuously across q=0. For evanescent
            // waves divide the matrix by exp(x) to keep large gaps finite.
            let (c, sinc) = if q < 0. {
                transmission_scale *= (-x).exp();
                (0.5 * (1. + (-2. * x).exp()), -(-2. * x).exp_m1() / (2. * x))
            } else if x == 0. {
                (1., 1.)
            } else {
                let (s, c) = x.sin_cos();
                (c, s / x)
            };
            let (u, v) = if p { (q / n2, n2) } else { (1., q) };
            let phase = Complex(0., -l * sinc);
            (e, h) = (e * c + h * phase * u, h * c + e * phase * v);
            let norm = e.0.abs().max(e.1.abs()).max(h.0.abs()).max(h.1.abs());
            if !norm.is_normal() {
                return Err("Singular thin-film transfer".to_string());
            }
            let scale = 1. / norm;
            transmission_scale *= scale;
            e = e * scale;
            h = h * scale;
        }
        let (a, b) = if p {
            (e * before, h * cos_incident)
        } else {
            (e * incident, h)
        };
        let den = a + b;
        let reflection = (if p { b - a } else { a - b }).ratio(den);
        let transmission =
            Complex(2. * (incident * axis.0).sqrt() * transmission_scale, 0.).ratio(den);
        let power = reflection.power() + transmission.power();
        if !power.is_finite() || (power - 1.).abs() > 1e-9 {
            return Err("Thin-film flux balance is unresolved".to_string());
        }
        Ok(Channel {
            reflection,
            transmission,
        })
    };
    Ok(Response {
        s: channel(false)?,
        p: channel(true)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 4e-13, "{a:e} vs {b:e}");
    }

    #[test]
    fn bare_plate_and_brewster_zero() {
        let glass = response(1., 1.5, 1., 550., &[]).unwrap();
        near(glass.s.reflection.0, -0.2);
        near(glass.p.reflection.0, 0.2);
        near(glass.s.transmission.power(), 0.96);
        let brewster = response(1., 1.5, 1.5_f64.atan().cos(), 550., &[]).unwrap();
        near(brewster.p.reflection.power(), 0.);
        near(brewster.s.reflection.0, (1. - 2.25) / (1. + 2.25));
    }

    #[test]
    fn normal_incidence_analytical_quarter_wave_and_two_layer_order() {
        let coat = |index: f64| Layer {
            index,
            thickness_nm: 550. / (4. * index),
        };
        let ar = response(1., 1.5, 1., 550., &[coat(1.5_f64.sqrt())]).unwrap();
        near(ar.s.reflection.power(), 0.);
        near(ar.p.transmission.1, 1.);
        let layers = [coat(2.3), coat(1.4)];
        let pair = response(1., 1.5, 1., 550., &layers).unwrap();
        let admittance = 1.5 * (2.3_f64 / 1.4).powi(2);
        near(pair.s.reflection.0, (1. - admittance) / (1. + admittance));
        near(pair.p.reflection.0, -pair.s.reflection.0);
        assert!(pair.s.transmission.0 < 0.);
    }

    #[test]
    fn oblique_film_agrees_with_multiple_reflection_series() {
        // Symmetric cavity with incident and exit index 1. At cos(theta)=0.8,
        // k_parallel/k0=0.6 and sqrt(1.5²-0.6²) determines the phase.
        let layer = Layer {
            index: 1.5,
            thickness_nm: 150.,
        };
        let out = response(1., 1., 0.8, 510., &[layer]).unwrap();
        let kz = (1.5_f64 * 1.5 - 0.36).sqrt();
        let (s, c) = (TAU * kz * 150. / 510.).sin_cos();
        let phase = Complex(c, s);
        for (channel, r) in [
            (out.s, (0.8 - kz) / (0.8 + kz)),
            (out.p, (1.8 - kz) / (1.8 + kz)),
        ] {
            let mut t = Complex(0., 0.);
            let mut term = phase * (1. - r * r);
            for _ in 0..24 {
                t = t + term;
                term = term * phase * phase * (r * r);
            }
            near(channel.transmission.0, t.0);
            near(channel.transmission.1, t.1);
            near(channel.reflection.power(), 1. - t.power());
        }
    }

    #[test]
    fn tir_and_frustrated_tir_include_complex_phase() {
        let closed = response(1.5, 1., 0.6, 500., &[]).unwrap();
        near(closed.s.reflection.power(), 1.);
        near(closed.p.transmission.power(), 0.);
        assert!(closed.s.reflection.1 < 0.);
        let gap = |thickness_nm| {
            response(
                1.5,
                1.5,
                0.6,
                500.,
                &[Layer {
                    index: 1.,
                    thickness_nm,
                }],
            )
            .unwrap()
        };
        let thin = gap(50.);
        assert!((0.1..0.99).contains(&thin.p.transmission.power()));
        near(gap(100_000.).p.transmission.power(), 0.);
        let x = TAU * 0.1 * (0.44_f64).sqrt();
        let t = 1. / (1. + (0.81 + 0.44_f64).powi(2) * x.sinh().powi(2) / (4. * 0.81 * 0.44));
        near(thin.s.transmission.power(), t);
    }

    #[test]
    fn a_critical_layer_has_a_finite_limit() {
        // n0=1.25, sin(theta)=0.8, internal index=1.
        let near_limit = |cos| {
            response(
                1.25,
                1.25,
                cos,
                520.,
                &[Layer {
                    index: 1.,
                    thickness_nm: 510.,
                }],
            )
            .unwrap()
        };
        let plane = near_limit(0.6);
        for side in [0.6 + 1e-10, 0.6 - 1e-10] {
            let change = near_limit(side);
            assert!((change.s.transmission.power() - plane.s.transmission.power()).abs() < 1e-8);
            assert!((change.p.transmission.power() - plane.p.transmission.power()).abs() < 1e-8);
        }
        assert!(response(1., 1., 0., 550., &[]).is_err());
    }
}
