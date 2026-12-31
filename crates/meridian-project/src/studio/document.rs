//! Explicit, versioned studio interchange. Opening a legacy file always makes a copy.
use super::{Lens, Row, geometry::Train};
use crate::{Design, schema::*};
use meridian_core::glass;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

const FORMAT: &str = "meridian-studio-1-mm-deg-nm";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Document {
    pub lens: Lens,
    pub field: usize,
    pub line: usize,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    format: String,
    glasses: BTreeMap<String, String>,
    document: Document,
}

impl Document {
    pub fn new(lens: Lens) -> Self {
        let line = lens
            .lines
            .iter()
            .position(|w| (w[0] - 587.5618).abs() < 0.01)
            .unwrap_or(0);
        let field = lens.fields.iter().position(|f| f[0] == 0.).unwrap_or(0);
        Self { lens, field, line }
    }
    fn check(&self) -> Result<BTreeMap<String, String>, String> {
        let l = &self.lens;
        l.validate()?;
        if self.field >= l.fields.len() || self.line >= l.lines.len() {
            return Err("Selected field or wavelength is missing".into());
        }
        for &[nm, _] in &l.lines {
            Train::new(l, nm)?;
        }
        Ok(l.rows
            .iter()
            .filter_map(|r| glass::lookup(&r.material))
            .map(|g| (g.name.to_owned(), g.source_sha256.to_owned()))
            .collect())
    }
    pub fn json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(&Saved {
            format: FORMAT.into(),
            glasses: self.check()?,
            document: self.clone(),
        })
        .map_err(|e| e.to_string())
    }
    pub fn parse(s: &str) -> Result<Self, String> {
        if s.len() > crate::MAX_BYTES {
            return Err("File exceeds 8 MiB".into());
        }
        let root: serde_json::Value = serde_json::from_str(s).map_err(|e| e.to_string())?;
        if root.get("schema").is_some() {
            return Self::from_design(&Design::load(s, 1).map_err(|e| e.to_string())?);
        }
        if root["format"] != FORMAT {
            return Err("Expected a Meridian Studio 1 or legacy 1.x prescription".into());
        }
        let saved: Saved = serde_json::from_str(s).map_err(|e| e.to_string())?;
        if saved.document.check()? != saved.glasses {
            return Err("Glass record or source digest differs from the project".into());
        }
        Ok(saved.document)
    }
    /// A centered input with an internal stop needs a separate ray aimer.
    /// Refuse to silently move it to the incident pupil.
    pub fn from_design(d: &Design) -> Result<Self, String> {
        if d.stop() != 0 {
            return Err("Use a first-surface stop for studio import".into());
        }
        let p = d.prescription();
        if p.imaging.is_some()
            && !matches!(p.surfaces[0].shape, Shape::Plane {})
            && p.imaging
                .as_ref()
                .is_some_and(|a| a.fields.iter().any(|v| v.angle_deg != 0.))
        {
            return Err(
                "An off-axis 1.1 study needs a planar front stop for exact studio import".into(),
            );
        }
        let scale = p.units.length.metres() * 1e3;
        let rows = p
            .surfaces
            .iter()
            .map(|s| Row {
                semi: s.semi_diameter * scale,
                gap: s.gap * scale,
                radius: match s.shape {
                    Shape::Plane {} => 0.,
                    Shape::Sphere { radius } => radius * scale,
                },
                material: match &s.medium {
                    Medium::Constant { index: 1. } => "AIR".into(),
                    Medium::Constant { index } => index.to_string(),
                    Medium::Glass { name, .. } => name.clone(),
                },
                ..Default::default()
            })
            .collect();
        let fields = p.imaging.as_ref().map_or_else(
            || vec![[0., 1.]],
            |a| a.fields.iter().map(|f| [f.angle_deg, f.weight]).collect(),
        );
        let lines = p
            .wavelengths
            .iter()
            .map(|w| [w.value * p.units.wavelength.metres() * 1e9, w.weight])
            .collect();
        let mut doc = Document::new(Lens {
            name: p.name.clone(),
            diameter: p.object.beam_diameter * scale,
            fields,
            lines,
            rows,
        });
        doc.line = p.imaging.as_ref().map_or(0, |a| a.reference_line);
        doc.check()?;
        Ok(doc)
    }
    /// Emit a standalone 1.1 prescription for the existing analysis and optimizer.
    pub fn design(&self) -> Result<Design, String> {
        let l = &self.lens;
        l.validate()?;
        if l.rows.iter().any(|r| {
            r.conic != 0.
                || r.even != [0.; 3]
                || r.shift != [0.; 2]
                || r.tilt != [0.; 2]
                || r.mirror
                || !r.layers.is_empty()
        }) {
            return Err("1.1 requires centered planes and spheres without films".into());
        }
        if l.rows[0].radius != 0. && l.fields.iter().any(|v| v[0] != 0.) {
            return Err("Use a planar entrance stop for off-axis 1.1 export".into());
        }
        let surfaces = l
            .rows
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let medium = match glass::lookup(&r.material) {
                    Some(g) => Medium::Glass {
                        name: g.name.to_string(),
                        source_sha256: g.source_sha256.to_string(),
                    },
                    None => Medium::Constant {
                        index: r.index(l.lines[0][0])?,
                    },
                };
                Ok::<_, String>(Interface {
                    id: format!("s{}", i + 1),
                    semi_diameter: r.semi,
                    gap: r.gap,
                    medium,
                    shape: if r.radius == 0. {
                        Shape::Plane {}
                    } else {
                        Shape::Sphere { radius: r.radius }
                    },
                })
            })
            .collect::<Result<_, _>>()?;
        Design::compile(
            Prescription {
                schema: Version { major: 1, minor: 1 },
                name: l.name.clone(),
                source: "Meridian design studio".into(),
                coordinates: Coordinates::RightHandedPositiveZ,
                units: Units {
                    length: LengthUnit::Mm,
                    wavelength: WavelengthUnit::Nm,
                },
                object: Object {
                    kind: ObjectKind::InfiniteFields,
                    beam_diameter: l.diameter,
                    launch_z: -1. - l.rows.iter().map(|r| r.semi).fold(0., f64::max),
                },
                wavelengths: l
                    .lines
                    .iter()
                    .map(|&[value, weight]| Wavelength { value, weight })
                    .collect(),
                stop: "s1".into(),
                surfaces,
                sensor: Sensor {
                    kind: SensorKind::Plane,
                    id: "sensor".into(),
                },
                analysis: Sampling {
                    sampling: Rule::EqualArea,
                    rings: 32,
                    azimuths: 16,
                },
                imaging: Some(Imaging {
                    fields: l
                        .fields
                        .iter()
                        .map(|&[angle_deg, weight]| FieldSpec { angle_deg, weight })
                        .collect(),
                    reference_line: self.line,
                }),
            },
            1,
        )
        .map_err(|e| e.to_string())
    }
    #[cfg(unix)]
    pub fn open(path: &Path) -> Result<Self, String> {
        let zmx = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("zmx"));
        let text = crate::storage::read_studio(path, zmx).map_err(|e| e.to_string())?;
        if zmx {
            Self::from_zmx(text.trim_start_matches(char::from_u32(0xfeff).unwrap()))
        } else {
            Self::parse(&text)
        }
    }
    #[cfg(unix)]
    pub fn save_as(&self, path: &Path) -> Result<(), String> {
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("zmx"))
        {
            return Err("Choose a JSON filename for a studio project".into());
        }
        let text = self.json()?;
        if Self::parse(&text)? != *self {
            return Err("Studio project failed readback".into());
        }
        write_new(path, &text)
    }
}

#[cfg(unix)]
pub(super) fn write_new(path: &Path, text: &str) -> Result<(), String> {
    crate::storage::publish_text(path, text).map_err(|e| format!("Choose a new file. {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_and_protect_catalog() {
        let d = Document::new(Lens::triplet());
        let s = d.json().unwrap();
        assert_eq!(Document::parse(&s).unwrap(), d);
        assert!(Document::parse(&s.replace(FORMAT, "meridian-studio-9")).is_err());
        assert!(Document::parse(&s.replace(glass::N_BK7.source_sha256, "wrong")).is_err());
        let legacy = d.design().unwrap();
        let copy = Document::from_design(&legacy).unwrap();
        assert_eq!(copy.lens.rows, d.lens.rows);
        assert_eq!(copy.lens.fields, d.lens.fields);
        assert_eq!(copy.line, d.line);
        let mut altered = d.clone();
        altered.lens.rows[1].shift[0] = 1.;
        assert!(altered.design().is_err());
    }
    #[cfg(unix)]
    #[test]
    fn never_overwrite() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let path = std::env::temp_dir().join(format!("Meridian P01 {}.json", std::process::id()));
        let doc = Document::new(Lens::triplet());
        assert!(doc.save_as(&path.with_extension("ZmX")).is_err());
        doc.save_as(&path).unwrap();
        assert!(Document::new(Lens::default()).save_as(&path).is_err());
        let saved = Document::open(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(doc, saved);
    }
}
