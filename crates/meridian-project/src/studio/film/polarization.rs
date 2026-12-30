//! Jones transfer on one traced path. The shared geometrical phase cancels
//! from Stokes observables, but relative coating phase must be retained.
use super::{Complex, Response, response};
use crate::studio::{Lens, geometry::Train};

type Vector = [f64; 3];
type Frame = [Vector; 2];

/// Matrix acting on an electric vector normalized to carry unit ray power.
pub type Jones = [[Complex; 2]; 2];

/// Fractional mixture of one pure elliptical state and unpolarized light.
/// 0° azimuth is launch X. Ellipticity is in [−45°,45°].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Source {
    pub polarized: f64,
    pub azimuth_deg: f64,
    pub ellipticity_deg: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Interface {
    pub incidence_deg: f64,
    pub before: f64,
    pub after: f64,
    pub response: Response,
    /// [I,Q,U,V] in local (s,p) coordinates after the interaction. Absolute
    /// power relative to incident input on the *entire* trace.
    pub stokes: [f64; 4],
}

#[derive(Clone, Debug)]
pub struct Analysis {
    pub surfaces: Vec<Interface>,
    /// Mapping from launch X,Y to the outgoing transverse detector basis.
    pub jones: Jones,
    /// [I,Q,U,V] in the outgoing transverse detector basis.
    pub stokes: [f64; 4],
}

impl Analysis {
    /// Ideal linear polarizer at angle from projected detector X towards Y.
    pub fn analyzer(&self, angle_deg: f64) -> f64 {
        let (s, c) = (2. * angle_deg.to_radians()).sin_cos();
        let [i, q, u, _] = self.stokes;
        0.5 * (i + q * c + u * s).max(0.)
    }
}

fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vector, b: Vector) -> Vector {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn transverse(x: Vector, d: Vector) -> Result<Frame, String> {
    let y = cross(d, x);
    let len = dot(y, y).sqrt();
    if len < 1e-10 || !len.is_finite() {
        return Err("Unresolved transverse basis".into());
    }
    let y = y.map(|v| v / len);
    Ok([cross(y, d), y])
}

fn rotate(m: Jones, old: Frame, new: Frame) -> Jones {
    new.map(|axis| {
        std::array::from_fn(|j| m[0][j] * dot(axis, old[0]) + m[1][j] * dot(axis, old[1]))
    })
}

impl Source {
    fn stokes(self, jones: Jones) -> [f64; 4] {
        let (sa, ca) = self.azimuth_deg.to_radians().sin_cos();
        let (sb, cb) = self.ellipticity_deg.to_radians().sin_cos();
        let pure =
            jones.map(|[x, y]| x * Complex(ca * cb, -sa * sb) + y * Complex(sa * cb, ca * sb));
        let mut total = [0.; 4];
        let mixed = 0.5 * (1. - self.polarized);
        for (weight, [x, y]) in [
            (mixed, [jones[0][0], jones[1][0]]),
            (mixed, [jones[0][1], jones[1][1]]),
            (self.polarized, pure),
        ] {
            let c = x.conj() * y;
            total[0] += weight * (x.power() + y.power());
            total[1] += weight * (x.power() - y.power());
            total[2] += 2. * weight * c.0;
            total[3] += 2. * weight * c.1;
        }
        total
    }
}

/// Follow only the selected forward path (specular reflection at each
/// ideal mirror). Clipping, total internal reflection and misses return the
/// corresponding row diagnostic. No light is invented at a failed hit.
pub fn analyze(
    lens: &Lens,
    field_deg: f64,
    nm: f64,
    pupil: [f64; 2],
    source: Source,
) -> Result<Analysis, String> {
    if !(0.0..=1.0).contains(&source.polarized)
        || !(-180.0..=180.0).contains(&source.azimuth_deg)
        || !(-45.0..=45.0).contains(&source.ellipticity_deg)
    {
        return Err("Invalid input polarization".into());
    }
    let path = Train::new(lens, nm)?
        .trace(field_deg, pupil)
        .map_err(|e| e.to_string())?;
    let mut basis = transverse([1., 0., 0.], path.hits[0].incoming)?;
    let unit = Complex(1., 0.);
    let zero = Complex(0., 0.);
    let mut matrix = [[unit, zero], [zero, unit]];
    let mut surfaces = Vec::with_capacity(path.hits.len());
    for (i, (row, hit)) in lens.rows.iter().zip(&path.hits).enumerate() {
        let cos_i = (-dot(hit.incoming, hit.normal)).min(1.);
        let stack = if row.mirror {
            Response::MIRROR
        } else {
            response(hit.n_before, hit.n_after, cos_i, nm, &row.layers)
                .map_err(|e| format!("Row {} · {e}", i + 1))?
        };
        // Use the same s vector on both sides. Normal incidence has no
        // preferred incidence plane, so carry forward the previous X.
        let mut s = cross(hit.incoming, hit.normal);
        if dot(s, s) < 1e-20 {
            s = basis[0];
        }
        let local = transverse(s, hit.incoming)?;
        matrix = rotate(matrix, basis, local);
        for (output, channel) in matrix.iter_mut().zip([stack.s, stack.p]) {
            let gain = if row.mirror {
                channel.reflection
            } else {
                channel.transmission
            };
            for z in output {
                *z = *z * gain;
            }
        }
        basis = transverse(s, hit.outgoing)?;
        surfaces.push(Interface {
            incidence_deg: cos_i.acos().to_degrees(),
            before: hit.n_before,
            after: hit.n_after,
            response: stack,
            stokes: source.stokes(matrix),
        });
    }
    let axes = transverse(path.detector_axes[0], path.hits.last().unwrap().outgoing)?;
    let jones = rotate(matrix, basis, axes);
    let stokes = source.stokes(jones);
    Ok(Analysis {
        surfaces,
        jones,
        stokes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::{Row, film::Layer};

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 2e-12, "{a} vs {b}")
    }
    fn pure(azimuth_deg: f64, ellipticity_deg: f64) -> Source {
        Source {
            polarized: 1.,
            azimuth_deg,
            ellipticity_deg,
        }
    }

    #[test]
    fn circular_beam_flips_helicity_at_a_fold() {
        let mut lens = Lens::default();
        lens.rows[0].mirror = true;
        lens.rows[0].gap = 12.; // Keep the detector clear of the tilted 10 mm rim.
        lens.rows[0].tilt = [45., 0.];
        let reflected = analyze(&lens, 0., 550., [0., 0.], pure(0., 45.)).unwrap();
        near(reflected.stokes[3], -1.);
        near(reflected.analyzer(35.), 0.5);
    }

    #[test]
    fn brewster_plate_two_surfaces_with_partial_polarization() {
        let lens = Lens {
            rows: vec![
                Row {
                    material: "1.5".into(),
                    gap: 2.,
                    ..Row::default()
                },
                Row::default(),
            ],
            ..Lens::default()
        };
        let probe =
            |source| analyze(&lens, 1.5_f64.atan().to_degrees(), 550., [0., 0.], source).unwrap();
        // No reflected ghost paths. At Brewster, sin(theta_i)=n cos(theta_i).
        // Ts = 1−[(1−n²)/(1+n²)]² per surface, Tp = 1 exactly.
        let ss = (1. - (5_f64 / 13.).powi(2)).powi(2);
        near(probe(pure(0., 0.)).stokes[0], ss);
        near(probe(pure(90., 0.)).stokes[0], 1.);
        let mixed = probe(Source {
            polarized: 0.5,
            ..pure(90., 0.)
        });
        near(mixed.stokes[0], 0.75 + 0.25 * ss);
        near(mixed.stokes[1], 0.25 * ss - 0.75);
        near(mixed.analyzer(90.), 0.75);
    }

    #[test]
    fn two_orthogonal_incidence_planes_cannot_use_one_fixed_sp_basis() {
        let mut lens = Lens::default();
        // Both tilt rows delimit an air gap, each with a quarter-wave layer.
        // With equal tilt but orthogonal incidence planes, the first s
        // becomes the second p, and vice versa.
        let mut first = Row {
            tilt: [30., 0.],
            gap: 35.,
            semi: 30.,
            ..Row::default()
        };
        first.layers.push(Layer::default());
        let mut second = first.clone();
        second.tilt = [-30., 30.];
        let a = response(1., 1., 30_f64.to_radians().cos(), 550., &first.layers).unwrap();
        lens.rows = vec![first, second];
        let out = analyze(&lens, 0., 550., [0., 0.], pure(45., 0.)).unwrap();
        near(
            out.stokes[0],
            a.s.transmission.power() * a.p.transmission.power(),
        );
        near(out.stokes[2], out.stokes[0]);
    }

    #[test]
    fn failed_pupil_is_reported() {
        assert!(analyze(&Lens::default(), 0., 550., [1., 1.], Source::default()).is_err());
    }
}
