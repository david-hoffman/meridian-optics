//! Native design studio. Public lengths in mm, angles in degrees and wavelengths in nm.
//! A studio document is separate from the v1 editor, so unsupported geometry can never
//! silently disappear in a v1 save.
mod document;
mod report;
pub mod spots;
pub use document::Document;
#[cfg(unix)]
use document::write_new;
pub mod exchange;
pub mod field_quality;
pub mod film;
pub mod geometry;
use meridian_core::glass;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Row {
    /// Signed vertex radius, zero for a plane.
    pub radius: f64,
    pub gap: f64,
    pub semi: f64,
    pub material: String,
    pub conic: f64,
    /// Coefficients multiplying r^4, r^6, r^8 respectively.
    pub even: [f64; 3],
    pub tilt: [f64; 2],
    pub shift: [f64; 2],
    pub mirror: bool,
    pub layers: Vec<film::Layer>,
}
impl Default for Row {
    fn default() -> Self {
        Self {
            radius: 0.,
            gap: 5.,
            semi: 10.,
            material: "AIR".into(),
            conic: 0.,
            even: [0.; 3],
            tilt: [0.; 2],
            shift: [0.; 2],
            mirror: false,
            layers: vec![],
        }
    }
}
impl Row {
    pub fn index(&self, nm: f64) -> Result<f64, String> {
        if self.material == "AIR" {
            return Ok(1.);
        }
        if let Some(g) = glass::lookup(&self.material) {
            return g
                .index(nm * 1e-9)
                .map_err(|e| format!("{} at {nm} nm: {e}", g.name));
        }
        if let Ok(n) = self.material.parse::<f64>()
            && (1.0..=10.0).contains(&n)
        {
            return Ok(n);
        }
        Err(format!("Unknown glass or invalid index: {}", self.material))
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Lens {
    pub name: String,
    pub diameter: f64,
    /// [angle in degrees, relative weight].
    pub fields: Vec<[f64; 2]>,
    /// [wavelength in nm, relative weight].
    pub lines: Vec<[f64; 2]>,
    pub rows: Vec<Row>,
}
impl Default for Lens {
    fn default() -> Self {
        Self {
            name: "Untitled".into(),
            diameter: 10.,
            fields: vec![[0., 1.]],
            lines: vec![[587.5618, 1.]],
            rows: vec![Row::default()],
        }
    }
}
impl Lens {
    pub fn triplet() -> Self {
        let rows = [
            (0., 1., 5., "AIR"),
            (22.394, 4., 8., "N-BK7"),
            (-217.812, 10.463, 8., "AIR"),
            (-31.175, 2., 8., "N-F2"),
            (20.858, 15., 8., "AIR"),
            (87.881, 4., 11., "N-BK7"),
            (-30.832, 79., 11., "AIR"),
        ]
        .into_iter()
        .map(|(radius, gap, semi, m)| Row {
            radius,
            gap,
            semi,
            material: m.into(),
            ..Default::default()
        })
        .collect();
        Self {
            name: "Cooke triplet".into(),
            diameter: 10.,
            fields: vec![[0., 1.], [4., 1.], [8., 1.]],
            lines: vec![[486.1327, 1.], [587.5618, 2.], [656.2725, 1.]],
            rows,
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty()
            || self.name.len() > 256
            || self.name.chars().any(char::is_control)
        {
            return Err("Enter a project name of 1–256 bytes without control characters".into());
        }
        if !(0.001..=10000.).contains(&self.diameter) || !(1..=64).contains(&self.rows.len()) {
            return Err("Use a beam diameter of 0.001–10000 mm and 1–64 rows".into());
        }
        for (items, kind, lo, hi) in [
            (&self.fields, "field angle", -85., 85.),
            (&self.lines, "wavelength", 100., 10000.),
        ] {
            if !(1..=16).contains(&items.len())
                || items
                    .iter()
                    .any(|[v, w]| !(lo..=hi).contains(v) || !(1e-9..=1e9).contains(w))
            {
                return Err(format!(
                    "Check {kind} ({lo} to {hi}, positive weight, 1–16 entries)"
                ));
            }
        }
        for (i, r) in self.rows.iter().enumerate() {
            if !(0.000001..=1e6).contains(&r.gap)
                || !(0.000001..=1e5).contains(&r.semi)
                || !(0.0..=1e9).contains(&r.radius.abs())
                || (r.radius != 0. && r.radius.abs() < 1e-6)
                || !(-1e6..=1e6).contains(&r.conic)
                || r.even.iter().any(|c| !(0.0..=1e4).contains(&c.abs()))
                || r.shift.iter().any(|x| !(0.0..=1e6).contains(&x.abs()))
                || r.tilt.iter().any(|x| !(0.0..=89.99).contains(&x.abs()))
                || r.material.len() > 64
            {
                return Err(format!("Row {}: invalid surface, gap or aperture", i + 1));
            }
            if r.mirror && !r.layers.is_empty() {
                return Err(format!(
                    "Row {}: remove films before choosing ideal reflection",
                    i + 1
                ));
            }
            film::validate(&r.layers).map_err(|e| format!("Row {}: {e}", i + 1))?;
            for &[nm, _] in &self.lines {
                r.index(nm).map_err(|e| format!("Row {}: {e}", i + 1))?;
            }
        }
        Ok(())
    }
}
