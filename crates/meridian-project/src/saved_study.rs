//! Reopen only the selected study record. Its embedded prescriptions are
//! authoritative. Output names are format markers and never filesystem inputs.
use crate::{
    Design, DesignError, check_shape, comparison::check_sampling, invalid, schema::Prescription,
};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

/// Two compact prescriptions plus the fixed envelope. Readers should limit
/// the file read to this many bytes plus one to detect overlong input.
pub const MAX_STUDY_BYTES: usize = 2 * crate::MAX_BYTES + 4096;

const LEGACY: &str = "meridian-study-1";
const WITH_DIAGRAM: &str = "meridian-study-2";
const CURRENT: &str = "current/summary.json";
const METRICS: &str = "metrics.csv";
const SELECTION_SCOPE: &str = "display only, all fields and wavelengths exported";
const DISTORTION_PERCENT: &str =
    "centroid distortion in metrics.csv, reference chief in summary fields";
const COUNTS: &str = "unweighted area samples, excluding chief and fan rays";
const DELTA_Y_M: &str = "line centroid y minus combined centroid y in the same field and project";
const REFERENCE: &str = "reference/summary.json";

/// Only the initial plot changes. Both exports contain the same optical data.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Diagram {
    #[default]
    Spot,
    RayFan,
}

/// Zero-based selection frozen with the snapshots. None selects all lines.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct StudyView {
    pub field: usize,
    pub line: Option<usize>,
    pub diagram: Diagram,
}

pub(crate) fn encode(
    current: &Prescription,
    reference: Option<&Prescription>,
    view: StudyView,
) -> serde_json::Result<Vec<u8>> {
    let mut manifest = json!({
        "format": LEGACY,
        "current": CURRENT,
        "reference": reference.map(|_| REFERENCE),
        "metrics": METRICS,
        "inputs": {
            "current": current,
            "reference": reference,
        },
        "field": view.field,
        "line": view.line,
        "index_base": 0,
        "selection_scope": SELECTION_SCOPE,
        "distortion_percent": DISTORTION_PERCENT,
        "counts": COUNTS,
        "delta_y_m": DELTA_Y_M
    });
    // Keep Spot reports byte-compatible with the original strict reader.
    if view.diagram == Diagram::RayFan {
        manifest["format"] = json!(WITH_DIAGRAM);
        manifest["diagram"] = json!("ray_fan");
    }
    let mut bytes = serde_json::to_vec(&manifest)?;
    bytes.push(b'\n');
    Ok(bytes)
}

/// Ready for fresh CPU comparisons. Field and wavelength are zero-based.
/// `line: None` means all wavelengths.
#[derive(Clone, Debug)]
pub struct SavedStudy {
    pub current: Arc<Design>,
    pub reference: Option<Arc<Design>>,
    pub diagram: Diagram,
    pub field: usize,
    pub line: Option<usize>,
}

// Require nullable keys to be present. A missing role or line must not
// silently turn a damaged pair into a single study or an all-line view.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Inputs {
    current: Prescription,
    #[serde(deserialize_with = "Option::deserialize")]
    reference: Option<Prescription>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    format: String,
    #[serde(default)]
    diagram: Diagram,
    index_base: usize,
    field: usize,
    #[serde(deserialize_with = "Option::deserialize")]
    line: Option<usize>,
    current: String,
    #[serde(deserialize_with = "Option::deserialize")]
    reference: Option<String>,
    inputs: Inputs,
    metrics: String,
    selection_scope: String,
    distortion_percent: String,
    counts: String,
    delta_y_m: String,
}

impl Record {
    fn validate(&self) -> Result<(), DesignError> {
        if !matches!(self.format.as_str(), LEGACY | WITH_DIAGRAM) {
            return Err(invalid(
                "format",
                "expected meridian-study-1 or meridian-study-2",
            ));
        }
        if self.index_base != 0 {
            return Err(invalid("index_base", "expected zero-based indices"));
        }
        let reference = self.inputs.reference.as_ref().map(|_| REFERENCE);
        if self.current != CURRENT
            || self.reference.as_deref() != reference
            || self.metrics != METRICS
        {
            return Err(invalid(
                "study",
                "output names do not match the embedded roles",
            ));
        }
        if self.selection_scope != SELECTION_SCOPE
            || self.distortion_percent != DISTORTION_PERCENT
            || self.counts != COUNTS
            || self.delta_y_m != DELTA_Y_M
        {
            return Err(invalid(
                "study",
                "unexpected metric or selection description",
            ));
        }
        Ok(())
    }
}

fn design(role: &str, input: Prescription) -> Result<Arc<Design>, DesignError> {
    if (input.schema.major, input.schema.minor) != (1, 1) || input.imaging.is_none() {
        return Err(invalid(role, "expected a version 1.1 imaging project"));
    }
    Design::compile(input, 1)
        .map(Arc::new)
        .map_err(|e| DesignError(format!("{role}.{e}")))
}

impl SavedStudy {
    /// Validate the complete record without reading other files. Each design
    /// starts at revision 1. Recompute both results before displaying a pair.
    pub fn parse(text: &str) -> Result<Self, DesignError> {
        if text.len() > MAX_STUDY_BYTES {
            return Err(invalid("study", "saved study exceeds the size limit"));
        }
        // Decode the original bytes so duplicate keys remain errors.
        let mut reader = serde_json::Deserializer::from_str(text);
        let record: Record = serde_path_to_error::deserialize(&mut reader)
            .map_err(|e| invalid("study", &e.to_string()))?;
        reader.end().map_err(|e| invalid("study", &e.to_string()))?;
        record.validate()?;
        let current = design("inputs.current", record.inputs.current)?;
        let reference = record
            .inputs
            .reference
            .map(|p| design("inputs.reference", p))
            .transpose()?;
        if let Some(other) = &reference {
            check_sampling(other, &current).map_err(|e| invalid("inputs", &e.to_string()))?;
        }
        if record.field >= current.imaging().unwrap().fields.len() {
            return Err(invalid("field", "selected field is outside the study"));
        }
        if record
            .line
            .is_some_and(|j| j >= current.wavelengths().len())
        {
            return Err(invalid("line", "selected wavelength is outside the study"));
        }

        // As in Design::load, reject positional structs and non-string tags.
        // Check the typed data limits first, before building a JSON tree.
        let raw: serde_json::Value =
            serde_json::from_str(text).map_err(|e| invalid("study", &e.to_string()))?;
        // Serde also accepts externally tagged enum objects. Only a literal
        // string in v2 or an absent key in v1 is a portable selection.
        match (record.format.as_str(), raw.get("diagram")) {
            (LEGACY, None) => {}
            (WITH_DIAGRAM, Some(value)) if value.is_string() => {}
            _ => return Err(invalid("diagram", "unexpected or missing study diagram")),
        }
        if !raw["inputs"].is_object() {
            return Err(invalid("inputs", "expected a named object"));
        }
        for role in ["current", "reference"] {
            let input = &raw["inputs"][role];
            if !input.is_null() {
                check_shape(input).map_err(|e| DesignError(format!("inputs.{role}.{e}")))?;
            }
        }
        Ok(Self {
            current,
            reference,
            diagram: record.diagram,
            field: record.field,
            line: record.line,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worker::ImagingSnapshot;
    use serde_json::Value;
    use std::{
        fs,
        sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    };

    const ACHROMAT: &str = include_str!("../../../examples/achromat.json");
    const CROWN: &str = include_str!("../../../examples/crown.json");

    // Only the manifest survives. No adjacent report, CSV or project file
    // exists when this text reaches the reader.
    fn exported(pair: bool) -> String {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "meridian-reopen-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let cancel = AtomicBool::new(false);
        let snapshot = |text| {
            let design = Arc::new(Design::load(text, 47).unwrap());
            ImagingSnapshot::compute(design, &cancel).unwrap()
        };
        let reference = pair.then(|| snapshot(CROWN));
        snapshot(ACHROMAT)
            .export_study(&dir, reference.as_ref(), 3, pair.then_some(2), &cancel)
            .unwrap();
        let text = fs::read_to_string(dir.join("study.json")).unwrap();
        fs::remove_dir_all(dir).unwrap();
        text
    }

    #[test]
    fn exported_selection_and_designs_travel_without_sibling_files() {
        for pair in [false, true] {
            let saved = SavedStudy::parse(&exported(pair)).unwrap();
            assert_eq!(saved.diagram, Diagram::Spot);
            assert_eq!(saved.field, 3);
            assert_eq!(saved.line, pair.then_some(2));
            assert_eq!(saved.reference.is_some(), pair);
            for (design, input) in [(Some(saved.current), ACHROMAT), (saved.reference, CROWN)] {
                if let Some(design) = design {
                    assert_eq!(design.revision(), 1);
                    assert_eq!(design.to_json(), Design::load(input, 47).unwrap().to_json());
                }
            }
        }
    }

    #[test]
    fn the_record_version_and_diagram_must_agree() {
        let mut record: Value = serde_json::from_str(&exported(true)).unwrap();
        for version in ["meridian-study-1", "meridian-study-2"] {
            record["format"] = json!(version);
            for bad in [
                Value::Null,
                json!(true),
                json!("other"),
                json!({"ray_fan": null}),
            ] {
                record["diagram"] = bad;
                assert!(SavedStudy::parse(&record.to_string()).is_err());
            }
            record["diagram"] = json!("ray_fan");
            let parsed = SavedStudy::parse(&record.to_string());
            if version == "meridian-study-1" {
                assert!(parsed.is_err());
            } else {
                assert_eq!(parsed.unwrap().diagram, Diagram::RayFan);
            }
        }
        let repeated = format!(r#"{{"diagram":"ray_fan",{}"#, &record.to_string()[1..]);
        assert!(SavedStudy::parse(&repeated).is_err());
    }

    #[test]
    fn require_an_exact_manifest_and_explicit_nulls() {
        let text = exported(false);
        let single: Value = serde_json::from_str(&text).unwrap();
        for key in single.as_object().unwrap().keys() {
            let mut v = single.clone();
            v.as_object_mut().unwrap().remove(key);
            assert!(SavedStudy::parse(&v.to_string()).is_err(), "{key}");
        }
        let mut v = single.clone();
        v["inputs"].as_object_mut().unwrap().remove("reference");
        assert!(SavedStudy::parse(&v.to_string()).is_err());
        for broken in [
            format!("{text} null"),
            format!(r#"{{"field":0,{}"#, &text[1..]),
            text.replacen(r#""major":"#, r#""major":1,"major":"#, 1),
        ] {
            assert!(SavedStudy::parse(&broken).is_err());
        }
        let oversized = text.clone() + &" ".repeat(MAX_STUDY_BYTES + 1 - text.len());
        assert!(
            SavedStudy::parse(&oversized)
                .unwrap_err()
                .to_string()
                .contains("size limit")
        );
        for (key, bad) in [
            ("inputs", json!([single["inputs"]["current"], null])),
            ("format", json!("meridian-study-2")),
            ("index_base", json!(1)),
            ("field", json!(4)),
            ("line", json!(3)),
            ("field", json!(-1)),
            ("line", json!(1.0)),
            ("field", json!(u64::MAX)),
            ("current", json!("../summary.json")),
            ("metrics", json!("/elsewhere/metrics.csv")),
            ("reference", json!(REFERENCE)),
            ("extra", json!(false)),
            ("counts", json!("including probes")),
        ] {
            let mut v = single.clone();
            v[key] = bad;
            assert!(SavedStudy::parse(&v.to_string()).is_err(), "{key}");
        }
    }

    #[test]
    fn reject_changed_roles_bad_prescriptions_and_sampling_mismatch() {
        let pair: Value = serde_json::from_str(&exported(true)).unwrap();
        let old: Value =
            serde_json::from_str(include_str!("../../../examples/singlet.json")).unwrap();
        for (path, bad) in [
            ("/reference", Value::Null),
            ("/reference", json!(CURRENT)),
            ("/inputs/current", old),
            ("/inputs/reference/schema/minor", json!(2)),
            ("/inputs/reference", Value::Null),
            ("/inputs/reference/schema", json!([1, 1])),
            ("/inputs/current/units/length", json!({"mm":null})),
            (
                "/inputs/reference/wavelengths/1/weight",
                json!(2f64.next_up()),
            ),
            ("/inputs/current/imaging/reference_line", json!(0)),
            ("/inputs/current/analysis/azimuths", json!(17)),
        ] {
            let mut v = pair.clone();
            *v.pointer_mut(path).unwrap() = bad;
            assert!(SavedStudy::parse(&v.to_string()).is_err(), "{path}");
        }
        for bad in [json!("bad"), json!(-1.0)] {
            let mut v = pair.clone();
            v["inputs"]["reference"]["wavelengths"][1]["weight"] = bad;
            let message = SavedStudy::parse(&v.to_string()).unwrap_err().to_string();
            assert!(
                message.contains("inputs.reference.wavelengths[1].weight"),
                "{message}"
            );
        }
    }
}
