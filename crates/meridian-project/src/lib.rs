//! Parse an editable prescription, then freeze its identity and SI tables together.
pub mod comparison;
pub mod editor;
mod export;
pub mod focus;
mod imaging_export;
pub mod job;
pub mod optimize;
pub mod quality;
#[cfg(unix)]
pub mod recovery;
pub mod saved_study;
pub mod schema;
mod spectrum;
#[cfg(unix)]
pub mod storage;
pub mod studio;
mod study_copy;
pub mod tolerance;
pub mod worker;

use meridian_core::{Surface, System, spot::MAX_SAMPLES};
use schema::{Imaging, Prescription, Shape, Wavelength};
use std::{collections::HashSet, fmt};

// U108. Spawning a child can briefly duplicate other tests' open file
// descriptions and keep their advisory locks alive past the final local
// close. Take exclusive access for process-exit tests. The other
// storage and recovery tests can still run together and race their writers.
#[cfg(all(test, unix))]
static FILE_TESTS: std::sync::RwLock<()> = std::sync::RwLock::new(());

/// Bound the quadratic geometry check and deserialization of untrusted files.
pub const MAX_SURFACES: usize = 4096;
pub const MAX_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesignError(String);

impl fmt::Display for DesignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DesignError {}

fn invalid(field: &str, reason: &str) -> DesignError {
    DesignError(format!("{field}: {reason}"))
}

fn row(i: usize, field: &str, reason: &str) -> DesignError {
    invalid(&format!("row {}, {field}", i + 1), reason)
}

// Serde can also decode positional tuples as structs and singleton maps as
// enum variants. Require named objects and string tags in a portable file.
// Keep the typed parser on the original text so duplicate keys remain errors.
fn check_shape(root: &serde_json::Value) -> Result<(), DesignError> {
    if !root.is_object() {
        return Err(invalid("file", "expected a named prescription object"));
    }
    for field in ["schema", "units", "object", "sensor", "analysis"] {
        if !root[field].is_object() {
            return Err(invalid(field, "expected an object"));
        }
    }
    for key in [
        "/coordinates",
        "/units/length",
        "/units/wavelength",
        "/object/kind",
        "/sensor/kind",
        "/analysis/sampling",
    ] {
        if !root.pointer(key).is_some_and(serde_json::Value::is_string) {
            return Err(invalid(&key[1..].replace('/', "."), "expected a string"));
        }
    }
    if let Some(lines) = root["wavelengths"].as_array() {
        for (i, line) in lines.iter().enumerate() {
            if !line.is_object() {
                return Err(invalid(&format!("wavelengths[{i}]"), "expected an object"));
            }
        }
    }
    if let Some(imaging) = root.get("imaging")
        && (!imaging.is_object()
            || !imaging["fields"]
                .as_array()
                .is_some_and(|f| f.iter().all(serde_json::Value::is_object)))
    {
        return Err(invalid(
            "imaging.fields",
            "expected a list of named field objects",
        ));
    }
    if let Some(rows) = root["surfaces"].as_array() {
        for (i, s) in rows.iter().enumerate() {
            if !s.is_object() {
                return Err(row(i, "surface", "expected a named interface object"));
            }
            for field in ["shape", "medium"] {
                if !s[field]["kind"].is_string() {
                    return Err(row(i, field, "expected an object with a string kind"));
                }
            }
            if s["shape"]["kind"] == "sphere" && !s["shape"]["radius"].is_number() {
                return Err(row(i, "shape.radius", "expected a number"));
            }
            if s["medium"]["kind"] == "constant" && !s["medium"]["index"].is_number() {
                return Err(row(i, "medium.index", "expected a number"));
            }
        }
    }
    Ok(())
}

fn parse(text: &str) -> Result<Prescription, DesignError> {
    if text.len() > MAX_BYTES {
        return Err(invalid("file", "prescription exceeds 8 MiB"));
    }
    let raw = serde_json::from_str(text).map_err(|e| invalid("file", &e.to_string()))?;
    check_shape(&raw)?;
    drop(raw);
    let mut reader = serde_json::Deserializer::from_str(text);
    let input = serde_path_to_error::deserialize(&mut reader).map_err(|e| {
        let path = e.path().to_string();
        let reason = e.inner().to_string();
        if let Some((index, tail)) = path
            .strip_prefix("surfaces[")
            .and_then(|s| s.split_once(']'))
            && let Ok(i) = index.parse::<usize>()
        {
            return row(i, tail.strip_prefix('.').unwrap_or("surface"), &reason);
        }
        invalid(&path, &reason)
    })?;
    reader.end().map_err(|e| invalid("file", &e.to_string()))?;
    Ok(input)
}

fn valid_id(s: &str) -> bool {
    s.len() <= 64
        && s.starts_with(|c: char| c.is_ascii_alphabetic())
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
}

fn positive(n: f64) -> bool {
    n > 0.0 && n.is_finite()
}

fn spectrum(p: &Prescription) -> Result<Vec<Wavelength>, DesignError> {
    if p.wavelengths.is_empty() {
        return Err(invalid("wavelengths", "provide at least one wavelength"));
    }
    let mut wavelengths = p.wavelengths.clone();
    let mut sum = 0.0;
    for (i, line) in wavelengths.iter_mut().enumerate() {
        line.value *= p.units.wavelength.metres();
        if !positive(line.value) {
            return Err(invalid(
                &format!("wavelengths[{i}].value"),
                "expected a positive wavelength",
            ));
        }
        // Version 1.0 uses an ordinary sum. Imaging checks its compensated
        // totals once both axes and the sample count are known.
        if p.imaging.is_none() {
            sum += line.weight;
        }
        if !positive(line.weight) || !sum.is_finite() {
            return Err(invalid(
                &format!("wavelengths[{i}].weight"),
                "expected positive weights with a finite sum",
            ));
        }
    }
    Ok(wavelengths)
}

// Validate the radius in SI. Even a positive diameter can halve to zero.
fn checked_beam_diameter(diameter: f64, scale: f64) -> Result<f64, DesignError> {
    let beam_diameter_m = diameter * scale;
    if !positive(beam_diameter_m * 0.5) {
        return Err(invalid(
            "object.beam_diameter",
            "expected a positive finite beam radius",
        ));
    }
    Ok(beam_diameter_m)
}

/// An immutable snapshot. Revision is assigned by the caller within one document.
#[derive(Clone, Debug)]
pub struct Design {
    source: Prescription,
    encoded: String,
    revision: u64,
    systems: Vec<System>,
    stop: usize,
    wavelengths: Vec<Wavelength>,
    beam_diameter_m: f64,
    launch_z_m: f64,
    gap_m: f64,
    clearance_z_m: f64,
}

impl Design {
    pub fn load(text: &str, revision: u64) -> Result<Self, DesignError> {
        Self::compile(parse(text)?, revision)
    }

    /// Consume a draft. Edits to a new draft cannot mutate a running job.
    pub fn compile(p: Prescription, revision: u64) -> Result<Self, DesignError> {
        if p.schema.major != 1 {
            return Err(invalid("schema.major", "only version 1 is supported"));
        }

        for (key, value) in [("name", &p.name), ("source", &p.source)] {
            if value.trim().is_empty() {
                return Err(invalid(key, "expected non-empty text"));
            }
        }
        let sampling = p.analysis;
        if sampling.azimuths < 3 {
            return Err(invalid("analysis.azimuths", "expected at least 3"));
        }
        if sampling.rings == 0 || sampling.rings > MAX_SAMPLES / sampling.azimuths {
            return Err(invalid(
                "analysis.rings",
                "expected at least 1 ring and at most 1048576 rays",
            ));
        }
        let wavelengths = spectrum(&p)?;
        spectrum::validate(&p, &wavelengths)?;
        let scale = p.units.length.metres();
        let beam_diameter_m = checked_beam_diameter(p.object.beam_diameter, scale)?;
        let launch_z_m = p.object.launch_z * scale;
        if !positive(-launch_z_m) {
            return Err(invalid(
                "object.launch_z",
                "launch before the first vertex at z = 0",
            ));
        }
        if !(1..=MAX_SURFACES).contains(&p.surfaces.len()) {
            return Err(invalid("surfaces", "expected 1 to 4096 interfaces"));
        }

        let mut ids = HashSet::new();
        let mut surfaces = Vec::with_capacity(p.surfaces.len());
        let mut vertex_z = 0.0;
        let mut clearance_z_m = 0.0;
        let mut gap_m = 0.0;
        for (i, s) in p.surfaces.iter().enumerate() {
            if !valid_id(&s.id) || !ids.insert(&s.id) {
                return Err(row(
                    i,
                    "id",
                    "use a unique identifier starting with a letter",
                ));
            }
            let semi_diameter = s.semi_diameter * scale;
            if !positive(semi_diameter) {
                return Err(row(i, "semi_diameter", "expected a positive clear radius"));
            }
            let radius = match s.shape {
                Shape::Plane {} => None,
                Shape::Sphere { radius } => {
                    let r = radius * scale;
                    if !r.is_finite() || r.abs() < semi_diameter {
                        return Err(row(
                            i,
                            "shape.radius",
                            "magnitude must cover the clear semi-diameter. Use plane for a flat surface",
                        ));
                    }
                    Some(r)
                }
            };
            let index = spectrum::index(&s.medium, i, wavelengths[0].value, p.imaging.is_some())?;
            let surface = Surface {
                vertex_z,
                radius,
                semi_diameter,
                n_after: index,
            };
            let edge = surface.z_at(semi_diameter);
            if !edge.is_finite() {
                return Err(row(
                    i,
                    "shape.radius",
                    "surface edge outside numerical range",
                ));
            }
            if edge <= launch_z_m {
                return Err(invalid(
                    "object.launch_z",
                    &format!("launch before the clear edge of row {}", i + 1),
                ));
            }
            clearance_z_m = vertex_z.max(edge).max(clearance_z_m);
            surfaces.push(surface);
            gap_m = s.gap * scale;
            let next_z = vertex_z + gap_m;
            if !next_z.is_finite() || next_z <= vertex_z {
                return Err(row(
                    i,
                    "gap",
                    "expected a positive, resolvable vertex separation",
                ));
            }
            vertex_z = next_z;
        }
        let system = System::new(surfaces).map_err(|e| {
            row(
                e.surface.saturating_sub(1),
                "gap",
                &format!("{} at row {}", e.reason, e.surface + 1),
            )
        })?;
        let stop = p
            .surfaces
            .iter()
            .position(|s| s.id == p.stop)
            .ok_or_else(|| invalid("stop", "expected the ID of an optical interface"))?;
        if p.imaging.is_some() && beam_diameter_m * 0.5 > system.surfaces()[stop].semi_diameter {
            return Err(invalid(
                "object.beam_diameter",
                "illuminated disk exceeds the stop aperture",
            ));
        }
        let systems = spectrum::tables(&p, &wavelengths, system)?;
        if !valid_id(&p.sensor.id) || ids.contains(&p.sensor.id) {
            return Err(invalid(
                "sensor.id",
                "use a unique identifier starting with a letter",
            ));
        }
        if vertex_z <= clearance_z_m {
            return Err(row(
                p.surfaces.len() - 1,
                "gap",
                "detector must clear every optical surface",
            ));
        }
        let encoded =
            serde_json::to_string_pretty(&p).map_err(|e| invalid("file", &e.to_string()))?;
        if encoded.len() >= MAX_BYTES {
            return Err(invalid("file", "formatted prescription exceeds 8 MiB"));
        }
        Ok(Self {
            source: p,
            encoded: encoded + "\n",
            revision,
            systems,
            stop,
            wavelengths,
            beam_diameter_m,
            launch_z_m,
            gap_m,
            clearance_z_m,
        })
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn prescription(&self) -> &Prescription {
        &self.source
    }
    pub fn system(&self) -> &System {
        self.system_at(self.imaging().map_or(0, |imaging| imaging.reference_line))
    }
    pub fn imaging(&self) -> Option<&Imaging> {
        self.source.imaging.as_ref()
    }
    /// Use a zero-based index in wavelengths(). Constant designs share one table.
    pub fn system_at(&self, line: usize) -> &System {
        assert!(
            line < self.wavelengths.len(),
            "spectral line outside this design"
        );
        &self.systems[if self.systems.len() == 1 { 0 } else { line }]
    }
    pub fn surface_id(&self, index: usize) -> &str {
        &self.source.surfaces[index].id
    }
    pub fn stop(&self) -> usize {
        self.stop
    }
    /// Wavelength values in metres. Unnormalized positive weights.
    pub fn wavelengths(&self) -> &[Wavelength] {
        &self.wavelengths
    }
    pub fn beam_diameter_m(&self) -> f64 {
        self.beam_diameter_m
    }
    pub fn launch_z_m(&self) -> f64 {
        self.launch_z_m
    }
    pub fn gap_m(&self) -> f64 {
        self.gap_m
    }
    pub fn rear_z_m(&self) -> f64 {
        self.system().surfaces().last().unwrap().vertex_z
    }
    pub fn clears_optics(&self, gap_m: f64) -> bool {
        let z = self.rear_z_m() + gap_m;
        z.is_finite() && z > self.clearance_z_m
    }

    pub fn to_json(&self) -> &str {
        &self.encoded
    }
}
