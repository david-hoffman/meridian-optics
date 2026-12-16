//! Experimental G01 path, limited to the benchmark corpus. Keep the first
//! surface scalar. Advance groups of four through well-separated spheres,
//! replaying ambiguous groups on the public reference kernel.
use super::{Outcome, Ray, RayResult, Run, Surface, System};

const WIDTH: usize = 4;
type Lanes = [f64; WIDTH];
type Vector = [Lanes; 3];

#[inline(always)]
fn lanes(f: impl Fn(usize) -> f64) -> Lanes {
    std::array::from_fn(f)
}

#[inline(always)]
fn dot(a: Vector, b: Vector) -> Lanes {
    lanes(|i| a[0][i] * b[0][i] + a[1][i] * b[1][i] + a[2][i] * b[2][i])
}

#[inline(always)]
fn advance(p: Vector, d: Vector, t: Lanes) -> Vector {
    std::array::from_fn(|k| lanes(|i| d[k][i].mul_add(t[i], p[k][i])))
}

#[inline(always)]
fn unit(v: Vector) -> Vector {
    let length = dot(v, v).map(f64::sqrt);
    v.map(|axis| lanes(|i| axis[i] / length[i]))
}

// Separate symbol for inspecting whether LLVM emitted packed arithmetic.
// Preserve scalar evaluation order including explicitly fused operations.
#[inline(never)]
fn step(p: &mut Vector, d: &mut Vector, s: &Surface, index: f64) -> bool {
    let Some(r) = s.radius else { return false };
    let ratio = index / s.n_after;
    if ratio == 1.0 || !ratio.is_finite() || ratio == 0.0 {
        return false;
    }
    let local = [p[0], p[1], p[2].map(|z| z - s.vertex_z)];
    let d2 = dot(*d, *d);
    let projection = dot(local, *d);
    let shift = lanes(|i| -projection[i] / d2[i]);
    let q = advance(local, *d, shift);
    let a = d2.map(|dd| dd / r);
    let qd = dot(q, *d);
    let b = lanes(|i| qd[i] / r - d[2][i]);
    let qq = dot(q, q);
    let c = lanes(|i| qq[i] / r - 2.0 * q[2][i]);
    let disc = lanes(|i| b[i].mul_add(b[i], -a[i] * c[i]));
    // Only the b<0, non-axial, resolved branch is accelerated. Invalid
    // intermediates cannot pass these positive guards.
    if !(0..WIDTH).all(|i| (d[0][i] != 0.0 || d[1][i] != 0.0) && b[i] < 0.0 && disc[i] > 1e-6) {
        return false;
    }
    let t = lanes(|i| c[i] / (disc[i].sqrt() - b[i]));
    let [x, y, z] = advance(q, *d, t);
    let aperture_sq = (0.999999 * s.semi_diameter).powi(2);
    if !(0..WIDTH).all(|i| {
        shift[i] + t[i] > 1e-9 && z[i] / r < 0.99 && x[i] * x[i] + y[i] * y[i] < aperture_sq
    }) {
        return false;
    }
    let normal = unit([x.map(|v| v / r), y.map(|v| v / r), z.map(|v| v / r - 1.0)]);
    let tan = advance(*d, normal, dot(*d, normal).map(|u| -u)).map(|axis| axis.map(|v| v * ratio));
    let cos_sq = dot(tan, tan).map(|v| 1.0 - v);
    if !cos_sq.iter().all(|&v| v > 1e-6) {
        return false;
    }
    *d = unit(advance(tan, normal, cos_sq.map(|v| -v.sqrt())));
    *p = [x, y, z.map(|v| v + s.vertex_z)];
    d[2].iter().all(|&z| z > 0.1)
}

fn packet(records: &mut [RayResult], surfaces: &[Surface]) -> bool {
    if records.len() != WIDTH {
        return false;
    }
    let mut p = [[0.0; WIDTH]; 3];
    let mut d = p;
    for (i, result) in records.iter().enumerate() {
        let Outcome::Transmitted {
            position,
            direction,
        } = result.outcome
        else {
            return false;
        };
        for k in 0..3 {
            p[k][i] = position[k];
            d[k][i] = direction[k];
        }
    }
    let mut index = surfaces[0].n_after;
    for surface in &surfaces[1..] {
        if !step(&mut p, &mut d, surface, index) {
            return false;
        }
        index = surface.n_after;
    }
    for (i, result) in records.iter_mut().enumerate() {
        result.outcome = Outcome::Transmitted {
            position: p.map(|axis| axis[i]),
            direction: d.map(|axis| axis[i]),
        };
    }
    true
}

pub(super) fn trace(system: &System, first: &System, rays: &[Ray]) -> Run {
    let mut results = first.trace(rays);
    let mut retries = 0;
    for (input, records) in rays.chunks(WIDTH).zip(results.chunks_mut(WIDTH)) {
        if !packet(records, system.surfaces()) {
            retries += records.len();
            for (slot, actual) in records.iter_mut().zip(system.trace(input)) {
                *slot = actual;
            }
        }
    }
    Run { results, retries }
}
