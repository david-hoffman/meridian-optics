//! Double-precision, sequential, centered optics. Lengths are metres.
//! All positions and unit directions use right-handed [x, y, z] coordinates.

/// The input bundle travels parallel to +z in air (n = 1).
pub const LAUNCH_Z: f64 = -0.001;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub vertex_z: f64,
    /// Signed radius. Positive places the center toward +z. None means plane.
    pub radius: Option<f64>,
    pub semi_diameter: f64,
    /// Absolute refractive index of the medium on the outgoing side.
    pub n_after: f64,
}

/// Synthetic symmetric, constant-index lens used by the worked example.
pub fn singlet() -> [Surface; 2] {
    [
        Surface {
            vertex_z: 0.0,
            radius: Some(0.050),
            semi_diameter: 0.010,
            n_after: 1.5,
        },
        Surface {
            vertex_z: 0.005,
            radius: Some(-0.050),
            semi_diameter: 0.010,
            n_after: 1.0,
        },
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidSurface {
    /// Zero-based surface index.
    pub surface: usize,
    pub reason: &'static str,
}

impl std::fmt::Display for InvalidSurface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "surface {}: {}", self.surface, self.reason)
    }
}

impl std::error::Error for InvalidSurface {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    InvalidInput,
    /// No forward intersection with the incident side of the vertex cap.
    Miss,
    /// The intersection is outside the clear aperture.
    Clipped,
    Grazing,
    TotalInternalReflection,
    /// This kernel only follows forward-going transmitted rays.
    NonForward,
    Numerical,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    /// At the last interface, or at launch if there are no surfaces.
    Transmitted {
        position: [f64; 3],
        direction: [f64; 3],
    },
    /// First failure, with zero-based surface index. Invalid input uses index 0.
    Failed { surface: usize, reason: Failure },
}

impl Surface {
    fn z_at(self, height: f64) -> f64 {
        let Some(r) = self.radius else {
            return self.vertex_z;
        };
        let u = height / r;
        self.vertex_z + height * u / (1.0 + (1.0 - u * u).sqrt())
    }
}

fn validate(surfaces: &[Surface]) -> Result<(), InvalidSurface> {
    for (i, s) in surfaces.iter().enumerate() {
        let error = |reason| InvalidSurface { surface: i, reason };
        if !s.n_after.is_finite() || s.n_after <= 0.0 {
            return Err(error("expected positive finite refractive index"));
        }
        if !s.semi_diameter.is_finite()
            || s.semi_diameter <= 0.0
            || s.radius
                .is_some_and(|r| !r.is_finite() || r.abs() < s.semi_diameter)
        {
            return Err(error("invalid aperture or radius"));
        }
        let edge_z = s.z_at(s.semi_diameter);
        if !s.vertex_z.is_finite() || !edge_z.is_finite() {
            return Err(error("non-finite surface position"));
        }
        if s.vertex_z.min(edge_z) <= LAUNCH_Z {
            return Err(error("surface must lie after launch"));
        }
        // The gap between centered spherical caps is monotone in height.
        // A narrow intermediate stop can hide crossing edges, so check
        // every overlapping pair once before tracing the batch.
        for prev in &surfaces[..i] {
            let h = prev.semi_diameter.min(s.semi_diameter);
            if s.vertex_z <= prev.vertex_z || s.z_at(h) <= prev.z_at(h) {
                return Err(error("surfaces touch, cross or are out of order"));
            }
        }
    }
    Ok(())
}

type Vector = [f64; 3];

fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn advance(p: Vector, d: Vector, t: f64) -> Vector {
    std::array::from_fn(|i| d[i].mul_add(t, p[i]))
}

fn unit(v: Vector) -> Result<Vector, Failure> {
    let len = dot(v, v).sqrt();
    if !len.is_finite() || len == 0.0 {
        return Err(Failure::Numerical);
    }
    Ok(v.map(|x| x / len))
}

fn intersect(s: Surface, p: Vector, d: Vector) -> Result<(Vector, Vector), Failure> {
    let (hit, normal) = if let Some(r) = s.radius {
        // Work relative to the vertex and shift the origin along the ray to
        // closest approach to the vertex. This keeps long gaps out of the
        // discriminant. Solve |q + t*d|² / r - 2(q.z + t*d.z) = 0.
        let local = [p[0], p[1], p[2] - s.vertex_z];
        let d2 = dot(d, d);
        let shift = -dot(local, d) / d2;
        let q = advance(local, d, shift);
        let a = d2 / r;
        let b = dot(q, d) / r - d[2];
        let c = dot(q, q) / r - 2.0 * q[2];
        let disc = b.mul_add(b, -a * c);
        if !disc.is_finite() {
            return Err(Failure::Numerical);
        }
        if disc < 0.0 {
            return Err(Failure::Miss);
        }
        if disc == 0.0 {
            return Err(Failure::Grazing);
        }
        // Only the root with negative derivative enters from the incident
        // side. Use its conjugate form when subtraction would lose precision.
        let t = if b < 0.0 {
            c / (disc.sqrt() - b)
        } else {
            (-b - disc.sqrt()) / a
        };
        let [x, y, z] = advance(q, d, t);
        if shift + t <= 0.0 || z / r > 1.0 {
            return Err(Failure::Miss);
        }
        ([x, y, s.vertex_z + z], unit([x / r, y / r, z / r - 1.0])?)
    } else {
        let t = (s.vertex_z - p[2]) / d[2];
        if t <= 0.0 {
            return Err(Failure::Miss);
        }
        let [x, y, _] = advance(p, d, t);
        ([x, y, s.vertex_z], [0.0, 0.0, -1.0])
    };
    if !hit.iter().all(|x| x.is_finite()) {
        return Err(Failure::Numerical);
    }
    if hit[0].hypot(hit[1]) > s.semi_diameter {
        return Err(Failure::Clipped);
    }
    Ok((hit, normal))
}

fn refract(d: Vector, normal: Vector, ratio: f64) -> Result<Vector, Failure> {
    if ratio == 1.0 {
        return Ok(d);
    }
    // Vector Snell law. Scale the component in the tangent plane and
    // reconstruct the component normal to it on the transmitted side.
    let tangent = advance(d, normal, -dot(d, normal)).map(|x| x * ratio);
    let cos_sq = 1.0 - dot(tangent, tangent);
    if !cos_sq.is_finite() || ratio == 0.0 {
        return Err(Failure::Numerical);
    }
    if cos_sq < 0.0 {
        return Err(Failure::TotalInternalReflection);
    }
    let out = unit(advance(tangent, normal, -cos_sq.sqrt()))?;
    if out[2] <= 0.0 {
        return Err(Failure::NonForward);
    }
    Ok(out)
}

/// Validate the entire prescription once, then trace one ray per input in order.
/// A rejected ray keeps its output slot. Interfaces must have strictly positive
/// gaps across their common clear apertures, and all must follow launch.
pub fn trace(surfaces: &[Surface], input_xy: &[[f64; 2]]) -> Result<Vec<Outcome>, InvalidSurface> {
    validate(surfaces)?;
    Ok(input_xy
        .iter()
        .map(|&[x, y]| {
            if !x.is_finite() || !y.is_finite() {
                return Outcome::Failed {
                    surface: 0,
                    reason: Failure::InvalidInput,
                };
            }
            let mut position = [x, y, LAUNCH_Z];
            let mut direction = [0.0, 0.0, 1.0];
            let mut index = 1.0;
            for (surface, &s) in surfaces.iter().enumerate() {
                let (hit, normal) = match intersect(s, position, direction) {
                    Ok(pair) => pair,
                    Err(reason) => return Outcome::Failed { surface, reason },
                };
                direction = match refract(direction, normal, index / s.n_after) {
                    Ok(d) => d,
                    Err(reason) => return Outcome::Failed { surface, reason },
                };
                position = hit;
                index = s.n_after;
            }
            Outcome::Transmitted {
                position,
                direction,
            }
        })
        .collect())
}

#[cfg(test)]
mod tests;
