//! P02. Sequential tracing in cumulative local frames. See docs/studio-geometry.md.
//! Positions and optical path are in mm. Directions and normals are world unit vectors.
use super::{Lens, Row};
use meridian_core::conic::clearance;
use std::fmt;

mod shape;
use shape::Shape;
#[cfg(test)]
mod tests;

type V = [f64; 3];

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn add(a: V, b: V, t: f64) -> V {
    std::array::from_fn(|i| b[i].mul_add(t, a[i]))
}

fn unit(v: V) -> Result<V, Reason> {
    let len = dot(v, v).sqrt();
    if !len.is_finite() || len == 0.0 {
        return Err(Reason::Numerical);
    }
    Ok(v.map(|x| x / len))
}

fn reflect(d: V, n: V) -> V {
    add(d, n, -2.0 * dot(d, n))
}

#[derive(Debug, Clone, Copy)]
struct Frame {
    origin: V,
    x: V,
    y: V,
    z: V,
}

impl Frame {
    const WORLD: Self = Self {
        origin: [0.; 3],
        x: [1., 0., 0.],
        y: [0., 1., 0.],
        z: [0., 0., 1.],
    };

    fn local(self, v: V) -> V {
        [dot(v, self.x), dot(v, self.y), dot(v, self.z)]
    }

    fn world(self, [x, y, z]: V) -> V {
        add(add(self.x.map(|v| v * x), self.y, y), self.z, z)
    }

    fn point(self, v: V) -> V {
        add(self.origin, self.world(v), 1.)
    }

    // Decenter in the preceding transverse plane, then turn about X and the new Y.
    fn transform(self, row: &Row) -> Self {
        let (sx, cx) = row.tilt[0].to_radians().sin_cos();
        let (sy, cy) = row.tilt[1].to_radians().sin_cos();
        Self {
            origin: self.point([row.shift[0], row.shift[1], 0.]),
            x: self.world([cy, sx * sy, -cx * sy]),
            y: self.world([0., cx, sx]),
            z: self.world([sy, -sx * cy, cx * cy]),
        }
    }

    fn after(self, surface: Self, row: &Row) -> Self {
        if row.mirror {
            // Reflect the *preceding* axes about the vertex normal, not the
            // tilted mirror axes. Negate reflected Y to restore handedness.
            let z = reflect(self.z, surface.z);
            Self {
                origin: add(surface.origin, z, row.gap),
                x: reflect(self.x, surface.z),
                y: reflect(self.y, surface.z).map(|v| -v),
                z,
            }
        } else {
            Self {
                origin: add(surface.origin, surface.z, row.gap),
                ..surface
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Face {
    frame: Frame,
    gap_axis: V,
    shape: Shape,
    n_before: f64,
    n_after: f64,
    mirror: bool,
}

#[derive(Debug, Clone)]
pub struct Train {
    faces: Vec<Face>,
    sensor: Frame,
    radius: f64,
    launch_z: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct Hit {
    pub point: V,
    pub incoming: V,
    pub outgoing: V,
    pub normal: V,
    pub n_before: f64,
    pub n_after: f64,
}

#[derive(Debug, Clone)]
pub struct Trace {
    /// Detector coordinates and derivatives with respect to its last gap.
    pub xy: [f64; 2],
    pub slope: [f64; 2],
    /// Phase length from the incoming plane wave through the global origin.
    pub opl: f64,
    pub launch: V,
    pub hits: Vec<Hit>,
    pub end: V,
    pub detector_axes: [V; 2],
}

impl Trace {
    pub fn path(&self) -> Vec<V> {
        std::iter::once(self.launch)
            .chain(self.hits.iter().map(|h| h.point))
            .chain(std::iter::once(self.end))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Miss,
    Clipped,
    Grazing,
    Tir,
    NonForward,
    Numerical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Loss {
    /// Zero-based. The index one past the final interface denotes the sensor.
    pub row: usize,
    pub reason: Reason,
}

impl fmt::Display for Loss {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Row {} · {:?}", self.row + 1, self.reason)
    }
}

impl std::error::Error for Loss {}

impl Train {
    /// Compile the lens at a single vacuum wavelength in nm.
    pub fn new(lens: &Lens, nm: f64) -> Result<Self, String> {
        lens.validate()?;
        if !nm.is_finite() || nm <= 0. || lens.rows.is_empty() {
            return Err("Specify at least one surface and a positive wavelength".into());
        }
        let mut frame = Frame::WORLD;
        let mut faces = Vec::with_capacity(lens.rows.len());
        let mut n = 1.;
        for (i, row) in lens.rows.iter().enumerate() {
            let next = frame.transform(row);
            let n_after = if row.mirror { n } else { row.index(nm)? };
            let shape = Shape::new(row).map_err(|e| format!("Row {} · {e}", i + 1))?;
            frame = frame.after(next, row);
            faces.push(Face {
                frame: next,
                gap_axis: frame.z,
                shape,
                n_before: n,
                n_after,
                mirror: row.mirror,
            });
            n = n_after;
        }
        check_clearance(&faces, lens, frame)?;
        let launch_z = faces[0].extent(Frame::WORLD.z)[0] - 1.;
        Ok(Self {
            faces,
            sensor: frame,
            radius: lens.diameter / 2.,
            launch_z,
        })
    }

    /// World point on a face given local coordinates inside its clear aperture.
    pub fn point(&self, row: usize, x: f64, y: f64) -> Result<V, String> {
        let face = self.faces.get(row).ok_or("Surface index outside lens")?;
        let z = face.shape.sag(x, y)?;
        Ok(face.frame.point([x, y, z]))
    }

    pub fn sensor(&self, x: f64, y: f64) -> V {
        self.sensor.point([x, y, 0.])
    }

    /// Trace a collimated launch. Unit pupil coordinates specify the line's
    /// intercept on the original global z=0 plane, before any coordinate break.
    pub fn trace(&self, field_deg: f64, pupil: [f64; 2]) -> Result<Trace, Loss> {
        let (sin, cos) = field_deg.to_radians().sin_cos();
        if !field_deg.is_finite() || field_deg.abs() >= 90. || !pupil.iter().all(|v| v.is_finite())
        {
            return Err(Loss {
                row: 0,
                reason: Reason::Numerical,
            });
        }
        if pupil[0].hypot(pupil[1]) > 1. + 8. * f64::EPSILON {
            return Err(Loss {
                row: 0,
                reason: Reason::Clipped,
            });
        }
        let launch = [
            pupil[0] * self.radius,
            (sin / cos).mul_add(self.launch_z, pupil[1] * self.radius),
            self.launch_z,
        ];
        // Use the specified front-plane anchor directly even for negative sag.
        // Advancing from the display launch plane would lose the last bit
        // of a pupil coordinate on an exactly filled stop at oblique fields.
        let mut position = [pupil[0] * self.radius, pupil[1] * self.radius, 0.];
        let mut d = [0., sin, cos];
        let mut opl = 0.;
        let mut hits = Vec::with_capacity(self.faces.len());
        for (row, face) in self.faces.iter().enumerate() {
            let loss = |reason| Loss { row, reason };
            let p = face.frame.local(add(position, face.frame.origin, -1.));
            let v = face.frame.local(d);
            let (surface, normal, distance) = face.shape.intersect(p, v, row == 0).map_err(loss)?;
            let normal = unit(face.frame.world(normal)).map_err(loss)?;
            let point = face.frame.point(surface);
            // Propagate the incident plane wave to the *actual* first hit.
            // Using a common z launch without its transverse phase gives
            // spurious linear wavefront tilt at every nonzero field.
            opl += if row == 0 {
                dot(d, point)
            } else {
                face.n_before * distance
            };
            let outgoing = face.bend(d, normal).map_err(loss)?;
            hits.push(Hit {
                point,
                incoming: d,
                outgoing,
                normal,
                n_before: face.n_before,
                n_after: face.n_after,
            });
            d = outgoing;
            position = point;
        }
        let row = hits.len();
        let p = self.sensor.local(add(position, self.sensor.origin, -1.));
        let v = self.sensor.local(d);
        if v[2] <= 0. || p[2] >= 0. {
            return Err(Loss {
                row,
                reason: Reason::NonForward,
            });
        }
        let distance = -p[2] / v[2];
        let [x, y, _] = add(p, v, distance);
        let slope = [v[0] / v[2], v[1] / v[2]];
        opl += self.faces[row - 1].n_after * distance;
        if ![x, y, slope[0], slope[1], opl]
            .iter()
            .all(|v| v.is_finite())
        {
            return Err(Loss {
                row,
                reason: Reason::Numerical,
            });
        }
        Ok(Trace {
            xy: [x, y],
            slope,
            opl,
            launch,
            hits,
            end: self.sensor(x, y),
            detector_axes: [self.sensor.x, self.sensor.y],
        })
    }
}

impl Face {
    fn bend(self, d: V, n: V) -> Result<V, Reason> {
        let cos = -dot(d, n);
        if cos <= 64. * f64::EPSILON {
            return Err(Reason::Grazing);
        }
        if self.mirror {
            return unit(reflect(d, n));
        }
        if self.n_before == self.n_after {
            return Ok(d);
        }
        let eta = self.n_before / self.n_after;
        let tangent = add(d, n, cos).map(|x| x * eta);
        let cos_squared = 1. - dot(tangent, tangent);
        if cos_squared.abs() <= 64. * f64::EPSILON {
            return Err(Reason::Numerical);
        }
        if cos_squared < 0. {
            return Err(Reason::Tir);
        }
        unit(add(tangent, n, -cos_squared.sqrt()))
    }

    // Signed support interval of a conservative cylinder along a chosen axis.
    fn extent(self, axis: V) -> [f64; 2] {
        let [x, y, z] = self.frame.local(axis);
        let half = self.shape.semi * x.hypot(y);
        let [a, b] = self.shape.range.map(|d| d * z);
        [a.min(b) - half, a.max(b) + half]
    }
}

// Use the centered interval test over each coaxial run. Across a break
// the facing clear surfaces must separate along the intervening gap axis.
fn check_clearance(faces: &[Face], lens: &Lens, sensor: Frame) -> Result<(), String> {
    let mut run = Vec::new();
    let mut vertex = 0.;
    let coefficients: Vec<_> = lens
        .rows
        .iter()
        .map(|r| [r.even[0] * 1e9, r.even[1] * 1e15, r.even[2] * 1e21])
        .collect();
    for (i, (&face, row)) in faces.iter().zip(&lens.rows).enumerate() {
        run.push(clearance::Sheet {
            vertex_m: vertex * 1e-3,
            semi_diameter_m: row.semi * 1e-3,
            radius_m: (row.radius != 0.).then_some(row.radius * 1e-3),
            k: row.conic,
            even: &coefficients[i],
        });
        vertex += row.gap;
        let next = lens.rows.get(i + 1);
        let boundary = row.mirror || next.is_some_and(|r| r.shift != [0.; 2] || r.tilt != [0.; 2]);
        if boundary {
            let axis = face.gap_axis;
            let top = face.extent(axis)[1];
            let bottom = faces.get(i + 1).map_or(0., |f| f.extent(axis)[0]);
            if top >= row.gap + bottom {
                return Err(format!(
                    "Row {} · cannot verify clearance across the coordinate break",
                    i + 1
                ));
            }
        }
        if next.is_none() && !row.mirror {
            run.push(clearance::Sheet {
                vertex_m: vertex * 1e-3,
                semi_diameter_m: run.iter().map(|s| s.semi_diameter_m).fold(0., f64::max),
                radius_m: None,
                k: 0.,
                even: &[],
            });
        }
        if boundary || next.is_none() {
            clearance::check(&run, 256).map_err(|_| {
                format!(
                    "Check surface separation and conic domains through row {}",
                    i + 1
                )
            })?;
            run.clear();
            vertex = 0.;
        }
    }
    if !sensor.origin.iter().all(|v| v.is_finite()) {
        return Err("Detector must be finite".into());
    }
    Ok(())
}

/// Biconvex aspheric singlet and a 90° plane fold, all lengths in mm.
pub fn folded() -> Lens {
    Lens {
        name: "Folded asphere".into(),
        diameter: 8.,
        fields: vec![[0., 1.], [3., 1.]],
        lines: vec![[486.1327, 1.], [587.5618, 2.], [656.2725, 1.]],
        rows: vec![
            Row {
                radius: 50.,
                semi: 7.,
                material: "N-BK7".into(),
                gap: 4.,
                conic: -0.8,
                even: [1e-6, 0., 0.],
                ..Default::default()
            },
            Row {
                radius: -50.,
                semi: 7.,
                material: "AIR".into(),
                gap: 12.,
                ..Default::default()
            },
            Row {
                radius: 0.,
                semi: 10.,
                mirror: true,
                tilt: [45., 0.],
                gap: 35.,
                ..Default::default()
            },
        ],
    }
}
