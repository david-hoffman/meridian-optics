//! Double-precision, sequential, centered optics. Lengths are metres.
//! All positions and unit directions use right-handed [x, y, z] coordinates.

mod batch;
pub mod conic;
pub mod diffraction;
pub mod field;
pub mod first_order;
pub mod glass;
pub mod imaging;
pub mod optical_path;
mod span;
pub mod spot;
pub mod wavefront;
pub use batch::{Backend, Cancelled, Cpu, Interaction, Paths, Ray, RayResult};

/// Initial z for the collimated bundle in [`trace`].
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
    /// Exact axial contact or an unresolved oblique discriminant.
    /// An oblique endpoint is diagnostic only, even outside the aperture.
    Grazing,
    /// Snell's transmitted normal component is unresolved near the
    /// transition to total internal reflection. The hit itself is known.
    CriticalAngle,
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

/// A validated, immutable table of interfaces. Launch coordinates belong to
/// each batch and do not restrict the geometry of this system.
#[derive(Clone, Debug, PartialEq)]
pub struct System {
    surfaces: Box<[Surface]>,
}

impl System {
    /// Reject crossed, touching or invalid surfaces before tracing any rays.
    pub fn new(surfaces: Vec<Surface>) -> Result<Self, InvalidSurface> {
        validate(&surfaces)?;
        Ok(Self {
            surfaces: surfaces.into_boxed_slice(),
        })
    }

    /// Reuse validated geometry for a different spectral line. Only medium
    /// indices change, so the O(N²) cap overlap check need not be repeated.
    pub fn with_indices(&self, indices: &[f64]) -> Result<Self, InvalidSurface> {
        if indices.len() != self.surfaces.len() {
            return Err(InvalidSurface {
                surface: indices.len().min(self.surfaces.len()),
                reason: "expected one index per surface",
            });
        }
        let mut next = self.clone();
        for (i, (surface, &n)) in next.surfaces.iter_mut().zip(indices).enumerate() {
            if !n.is_finite() || n <= 0.0 {
                return Err(InvalidSurface {
                    surface: i,
                    reason: "expected positive finite refractive index",
                });
            }
            surface.n_after = n;
        }
        Ok(next)
    }

    pub fn surfaces(&self) -> &[Surface] {
        &self.surfaces
    }
}

impl Surface {
    /// Axial position on the vertex cap, in metres. For a validated surface
    /// use heights within its clear aperture. Outside the sphere returns NaN.
    pub fn z_at(self, height: f64) -> f64 {
        let Some(r) = self.radius else {
            return self.vertex_z;
        };
        self.vertex_z + cap_profile(r, height.abs()).0
    }
}

/// Signed sag and unsigned axial normal component. Factor 1 - (h/r)² to
/// preserve the distance to the rim, rationalize sag for nearly flat caps.
fn cap_profile(r: f64, h: f64) -> (f64, f64) {
    let u = h / r;
    let cosine = (((r.abs() - h) / r.abs()) * (1.0 + u.abs())).sqrt();
    (h * u / (1.0 + cosine), cosine)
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

// Shared by the sampler, aperture test and axial cap intersection.
// Round the exact radius to nearest, with ties to even.
pub(crate) fn radial_distance(x: f64, y: f64) -> f64 {
    if x == 0.0 || y == 0.0 || !x.is_finite() || !y.is_finite() {
        return x.abs() + y.abs();
    }
    let (a, b) = (x.abs().max(y.abs()), x.abs().min(y.abs()));
    if !(1e-120..=1e120).contains(&a) {
        return exact_radius(a, b);
    }
    if b < a * (1. / 134_217_728.) {
        return a; // b/a < 2^-27 cannot increase a by half a step.
    }
    // In this range products and their residuals stay normal or zero.
    // Correct sqrt using the rounding errors in both squares and the sum.
    let (aa, bb) = (a * a, b * b);
    let sum = aa + bb;
    let lost = (aa - sum) + bb; // FastTwoSum, aa >= bb
    let tail = lost + (a.mul_add(a, -aa) + b.mul_add(b, -bb));
    let h = sum.sqrt();
    let correction = ((-h).mul_add(h, sum) + tail) / (2. * h);
    let rounded = h + correction;
    // Retain the residual of this last addition. Near a midpoint even
    // a tiny error in the correction can change which ray clears a stop.
    // The step below is the smaller of the two at a power of two.
    let remainder = (h - rounded) + correction;
    let step = rounded - rounded.next_down();
    if remainder.abs() < (0.5 - 4096. * f64::EPSILON) * step {
        rounded
    } else {
        exact_radius(a, b)
    }
}

// Exact rounding path. Positive finite a >= b. Measure both coordinates
// in half-steps of a's binary64 spacing, so both possible midpoint grids
// are integers. Keep track of any discarded part of the smaller square.
fn exact_radius(a: f64, b: f64) -> f64 {
    const HIDDEN: u64 = 1 << 52;
    let parts = |x: f64| {
        let bits = x.to_bits();
        let exp = bits >> 52;
        let fraction = bits & (HIDDEN - 1);
        (
            exp.max(1),
            if exp == 0 {
                fraction
            } else {
                fraction | HIDDEN
            },
        )
    };
    let (e, ma) = parts(a);
    let (f, mb) = parts(b);
    // At this separation b/a < 2^-27, hence the increase is below
    // a * 2^-55, less than half a step even at the top of a binade.
    if e - f >= 28 {
        return a;
    }
    let shift = 2 * (e - f);
    let square_b = u128::from(mb * 2).pow(2);
    let low = square_b & ((1_u128 << shift) - 1);
    // At most 109 bits. The floor of the square root depends only on
    // the integer part. A fractional tail breaks an otherwise exact tie.
    let sum = u128::from(ma * 2).pow(2) + (square_b >> shift);
    let root = sum.isqrt() as u64;
    let wider = u64::from(root >= 4 * HIDDEN);
    if e + wider > 2046 {
        return f64::INFINITY;
    }
    let mut significand = root >> (1 + wider);
    let midpoint = (2 * significand + 1) << wider;
    let threshold = u128::from(midpoint).pow(2);
    if sum > threshold || sum == threshold && (low != 0 || significand & 1 != 0) {
        significand += 1;
    }
    // Addition handles a carry into the next exponent, including
    // subnormal to normal and the largest finite value to infinity.
    f64::from_bits(((e + wider - 1) << 52) + significand)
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

struct Hit {
    position: Vector,
    normal: Vector,
    grazing: bool,
}

// For axis-parallel rays compare radii directly. Rounding the quadratic
// discriminant can turn an exact tangent into a miss or a transmitted ray.
fn axial_hit(
    vertex_z: f64,
    r: f64,
    [x, y, z]: Vector,
    measure: impl FnOnce(f64),
) -> Result<Hit, Failure> {
    let h = radial_distance(x, y);
    if h > r.abs() {
        return Err(Failure::Miss);
    }
    let (sag, cosine) = cap_profile(r, h);
    let hit_z = vertex_z + sag;
    if !hit_z.is_finite() {
        return Err(Failure::Numerical);
    }
    if hit_z <= z {
        return Err(Failure::Miss);
    }
    measure(hit_z - z);
    Ok(Hit {
        position: [x, y, hit_z],
        normal: unit([x / r, y / r, -cosine])?,
        grazing: h == r.abs(),
    })
}

fn intersect(s: Surface, p: Vector, d: Vector) -> Result<Hit, Failure> {
    intersect_segment(s, p, d, |_| {})
}

// Report the parameter along the incident unit vector directly. Recovering
// it from rounded z coordinates loses precision on near-transverse rays.
fn intersect_segment(
    s: Surface,
    p: Vector,
    d: Vector,
    measure: impl FnOnce(f64),
) -> Result<Hit, Failure> {
    let (position, normal, grazing, distance) = if let Some(r) = s.radius {
        if d[0] == 0.0 && d[1] == 0.0 {
            return axial_hit(s.vertex_z, r, p, measure);
        }
        // Work relative to the vertex and shift the origin along the ray to
        // closest approach to the vertex. This keeps long gaps out of the
        // discriminant. Solve |q + t*d|² / r - 2(q.z + t*d.z) = 0.
        let local = [p[0], p[1], p[2] - s.vertex_z];
        let d2 = dot(d, d);
        let shift = -dot(local, d) / d2;
        let q = advance(local, d, shift);
        let a = d2 / r;
        let b = dot(q, d) / r - d[2];
        let radial = dot(q, q) / r;
        let c = radial - 2.0 * q[2];
        let disc = b.mul_add(b, -a * c);
        // D07: the sign of an oblique tangent's discriminant can flip due
        // to rounding. Guard relative to the magnitudes before cancellation,
        // so even small discriminants remain resolvable for nearly flat caps.
        let axial_scale = local[2].abs() + (shift * d[2]).abs();
        let scale = b * b + a.abs() * (radial.abs() + 2.0 * axial_scale);
        if !disc.is_finite() || !scale.is_finite() {
            return Err(Failure::Numerical);
        }
        let grazing = disc.abs() <= 32.0 * f64::EPSILON * scale;
        if disc < 0.0 && !grazing {
            return Err(Failure::Miss);
        }
        // Only the root with negative derivative enters from the incident
        // side. Use its conjugate form when subtraction would lose precision.
        let t = if grazing {
            -b / a
        } else if b < 0.0 {
            c / (disc.sqrt() - b)
        } else {
            (-b - disc.sqrt()) / a
        };
        let [x, y, z] = advance(q, d, t);
        if shift + t <= 0.0 || z / r > 1.0 {
            // The approximate double root can cross the launch or
            // the equator while the incident root is still valid.
            return Err(if grazing {
                Failure::Numerical
            } else {
                Failure::Miss
            });
        }
        (
            [x, y, s.vertex_z + z],
            unit([x / r, y / r, z / r - 1.0])?,
            grazing,
            shift + t,
        )
    } else {
        let t = (s.vertex_z - p[2]) / d[2];
        if t <= 0.0 {
            return Err(Failure::Miss);
        }
        let [x, y, _] = advance(p, d, t);
        ([x, y, s.vertex_z], [0.0, 0.0, -1.0], false, t)
    };
    if !position.iter().all(|x| x.is_finite()) {
        return Err(Failure::Numerical);
    }
    measure(distance);
    Ok(Hit {
        position,
        normal,
        grazing,
    })
}

fn refract(d: Vector, normal: Vector, ratio: f64) -> Result<Vector, Failure> {
    if !ratio.is_finite() || ratio <= 0.0 {
        return Err(Failure::Numerical);
    }
    if ratio == 1.0 {
        return Ok(d);
    }
    // Vector Snell law. Scale the component in the tangent plane and
    // reconstruct the component normal to it on the transmitted side.
    let tangent = advance(d, normal, -dot(d, normal)).map(|x| x * ratio);
    let cos_sq = 1.0 - dot(tangent, tangent);
    if !cos_sq.is_finite() {
        return Err(Failure::Numerical);
    }
    // A local O(eps) error in the projected unit direction is
    // amplified by the index ratio. Compare |T| with 1 ± delta
    // using its squared norm. Even identical rounded directions
    // can conceal an oblique contact at extreme index contrast.
    let delta = 16.0 * f64::EPSILON * ratio.max(1.0);
    let uncertain = if cos_sq < 0. {
        -cos_sq <= delta * (2.0 + delta)
    } else {
        delta >= 1.0 || cos_sq <= delta * (2.0 - delta)
    };
    if uncertain {
        // Extreme magnification of the input uncertainty can obscure
        // even a small angle. A lower-to-higher index has no TIR.
        return Err(if ratio < 1.0 || delta >= 1.0 {
            Failure::Numerical
        } else {
            Failure::CriticalAngle
        });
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
    for (surface, s) in surfaces.iter().enumerate() {
        if s.vertex_z.min(s.z_at(s.semi_diameter)) <= LAUNCH_Z {
            return Err(InvalidSurface {
                surface,
                reason: "surface must lie after launch",
            });
        }
    }
    Ok(input_xy
        .iter()
        .map(|&[x, y]| {
            let ray = Ray {
                id: 0,
                position: [x, y, LAUNCH_Z],
                direction: [0.0, 0.0, 1.0],
            };
            batch::trace_one(surfaces, ray, None)
        })
        .collect())
}

#[cfg(test)]
mod tests;
