//! Piecewise-linear transport from an equal-area disk mesh onto a regular
//! grid of transverse spatial frequencies. The amplitude follows energy.
use super::{AtomicBool, Sample, poll};
use std::f64::consts::FRAC_PI_4;

type Pair = [f64; 2];

/// Concentric equal-area square-to-disk map. Every edge maps to the rim.
pub(super) fn pupil(i: usize, j: usize, n: usize) -> Pair {
    let scaled = |v| 2. * v as f64 / n as f64 - 1.;
    let (x, y) = (scaled(i), scaled(j));
    if x == 0. && y == 0. {
        return [0., 0.];
    }
    let (r, t) = if x.abs() > y.abs() {
        (x, FRAC_PI_4 * (y / x))
    } else {
        (y, FRAC_PI_4 * (2. - x / y))
    };
    // Keep rim points on the inside after trig and mm conversion. This
    // prevents spurious holes when the first stop exactly fills the beam.
    let r = if r.abs() == 1. {
        r * (1. - 8. * f64::EPSILON)
    } else {
        r
    };
    [r * t.cos(), r * t.sin()]
}

#[derive(Clone, Copy)]
pub(super) struct Node {
    pub q: Pair,
    pub waves: f64,
}

pub(super) struct Mesh {
    n: usize,
    pub nm: f64,
    pub weight: f64,
    pub index: f64,
    p: Vec<Pair>,
    nodes: Vec<Option<Node>>,
    low: Pair,
    high: Pair,
}

fn cross([x, y]: Pair, [u, v]: Pair) -> f64 {
    x * v - y * u
}
fn delta(a: Pair, b: Pair) -> Pair {
    [a[0] - b[0], a[1] - b[1]]
}
impl Mesh {
    pub fn new(n: usize, nm: f64, weight: f64, index: f64) -> Self {
        let count = (n + 1).pow(2);
        Self {
            n,
            nm,
            weight,
            index,
            p: Vec::with_capacity(count),
            nodes: Vec::with_capacity(count),
            low: [f64::INFINITY; 2],
            high: [f64::NEG_INFINITY; 2],
        }
    }
    pub fn push(&mut self, point: Pair, node: Option<Node>) {
        if let Some(node) = node {
            for k in 0..2 {
                self.low[k] = self.low[k].min(node.q[k]);
                self.high[k] = self.high[k].max(node.q[k]);
            }
        }
        self.p.push(point);
        self.nodes.push(node);
    }
    pub fn step(&self) -> Result<f64, String> {
        let [x, y] = delta(self.high, self.low);
        if x <= 0. || y <= 0. {
            return Err("No resolved clear pupil".into());
        }
        Ok(x.max(y) / self.n as f64)
    }

    pub fn raster(&self, dq: f64, cancel: &AtomicBool) -> Result<(Vec<Sample>, f64, bool), String> {
        let n = self.n;
        let mut samples = vec![
            Sample {
                amplitude: 0.,
                waves: 0.
            };
            n * n
        ];
        let mut admitted = 0.;
        let mut total = 0.;
        let mut orientation = 0.;
        let mut alias = false;
        let pixel = |q: Pair| -> Pair {
            std::array::from_fn(|k| {
                (q[k] - (self.low[k] + self.high[k]) * 0.5) / dq + (n - 1) as f64 * 0.5
            })
        };
        // A nearly singular map must not cause an unbounded rasterization.
        let mut budget = 128 * n * n;
        for y in 0..n {
            poll(cancel)?;
            for x in 0..n {
                let a = y * (n + 1) + x;
                let b = a + 1;
                let c = a + n + 1;
                let d = c + 1;
                let triangles = if (x < n / 2) == (y < n / 2) {
                    [[a, b, d], [a, d, c]]
                } else {
                    [[a, b, c], [b, d, c]]
                };
                for indices in triangles {
                    let [pa, pb, pc] = indices.map(|i| self.p[i]);
                    let area = cross(delta(pb, pa), delta(pc, pa));
                    total += area;
                    // Conservative geometric clipping at partially lit cells.
                    let [Some(u), Some(v), Some(w)] = indices.map(|i| self.nodes[i]) else {
                        continue;
                    };
                    let [a, b, c] = [u.q, v.q, w.q].map(pixel);
                    let ab = delta(b, a);
                    let ac = delta(c, a);
                    let det = cross(ab, ac);
                    if area <= 0. || det.abs() < 1e-10 || det * orientation < 0. {
                        return Err(
                            "Exit pupil folded or unresolved. Check stop, gap and geometry.".into(),
                        );
                    }
                    orientation = det.signum();
                    admitted += area;
                    let amplitude = (area / det.abs()).sqrt();
                    let db = v.waves - u.waves;
                    let dc = w.waves - u.waves;
                    alias |= db.abs().max(dc.abs()).max((db - dc).abs()) >= 0.5;
                    let bounds = |i: usize| {
                        let lo = a[i].min(b[i]).min(c[i]).ceil().max(0.) as usize;
                        let hi = (a[i].max(b[i]).max(c[i]).floor() + 1.).min(n as f64) as usize;
                        lo..hi
                    };
                    let columns = bounds(0);
                    let rows = bounds(1);
                    budget = budget
                        .checked_sub(columns.len() * rows.len())
                        .ok_or("Exit pupil severely distorted")?;
                    for j in rows {
                        for i in columns.clone() {
                            let offset = delta([i as f64, j as f64], a);
                            let r = cross(offset, ac) / det;
                            let s = cross(ab, offset) / det;
                            if r.min(s).min(1. - r - s) < -1e-10 {
                                continue;
                            }
                            let dst = &mut samples[j * n + i];
                            if dst.amplitude != 0. && r.min(s).min(1. - r - s) > 1e-9 {
                                return Err("Overlapping exit pupils".into());
                            }
                            *dst = Sample {
                                amplitude,
                                waves: u.waves + r * db + s * dc,
                            };
                        }
                    }
                }
            }
        }
        if samples.iter().filter(|s| s.amplitude > 0.).count() < 32 {
            return Err(format!(
                "Too few samples at {} nm. Increase resolution.",
                self.nm
            ));
        }
        Ok((samples, admitted / total, alias))
    }
}
