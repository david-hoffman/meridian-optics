//! GUI-independent prescription transactions. See docs/editing.md.
//! Row arguments are zero-based. A row carries its following gap and medium.

mod placement;

use crate::{
    Design, DesignError, MAX_BYTES, MAX_SURFACES,
    schema::{Interface, LengthUnit, Medium, Prescription, Shape},
};
use meridian_core::{glass, spot::MAX_SAMPLES};
use std::{collections::VecDeque, fmt};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Radius,
    Gap,
    Medium,
    SemiDiameter,
}

impl Column {
    /// TSV order. Surface IDs, the stop and the detector are outside this grid.
    pub const ALL: [Self; 4] = [Self::Radius, Self::Gap, Self::Medium, Self::SemiDiameter];

    pub fn label(self) -> &'static str {
        match self {
            Self::Radius => "Radius",
            Self::Gap => "Gap",
            Self::Medium => "Medium",
            Self::SemiDiameter => "Clear semi-diameter",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub row: Option<usize>,
    pub column: Option<Column>,
    pub message: String,
}

impl Diagnostic {
    fn model(message: &str) -> Self {
        Self {
            row: None,
            column: None,
            message: message.into(),
        }
    }

    fn cell(row: usize, column: Column, message: &str) -> Self {
        Self {
            row: Some(row),
            column: Some(column),
            message: message.into(),
        }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(row) = self.row {
            write!(f, "row {}, ", row + 1)?;
        }
        if let Some(column) = self.column {
            write!(f, "{} — ", column.label())?;
        }
        f.write_str(&self.message)
    }
}

impl std::error::Error for Diagnostic {}

impl From<DesignError> for Diagnostic {
    fn from(error: DesignError) -> Self {
        // The file compiler exposes its row and field in its public message.
        // Preserve the full diagnostic when it describes a non-grid field.
        let text = error.to_string();
        if let Some((address, reason)) = text.split_once(": ")
            && let Some((index, field)) = address
                .strip_prefix("row ")
                .and_then(|s| s.split_once(", "))
            && let Some(row) = index.parse::<usize>().ok().and_then(|i| i.checked_sub(1))
        {
            let column = match field {
                "shape.radius" => Column::Radius,
                "gap" => Column::Gap,
                "medium" | "medium.index" => Column::Medium,
                "semi_diameter" => Column::SemiDiameter,
                _ => return Self::model(&text),
            };
            return Self::cell(row, column, reason);
        }
        Self::model(&text)
    }
}

#[derive(Debug)]
pub struct Draft {
    pub row: usize,
    pub column: Column,
    /// Verbatim input, including a rectangular paste and any invalid cells.
    pub text: String,
    /// Populated by preview or commit. Staging a correction clears old errors.
    pub diagnostics: Vec<Diagnostic>,
}

// Adjust the decimal exponent before the sole binary64 rounding. Parsing
// 0.0051 m and then multiplying by 1000 makes it differ from 5.1 mm.
fn number(text: &str, shift: i32) -> Option<f64> {
    let normalized = text.trim().replace('−', "-");
    let (mantissa, exponent) = match normalized.split_once(['e', 'E']) {
        Some((digits, e)) => (digits, e.parse::<i32>().ok()?),
        None => (normalized.as_str(), 0),
    };
    let power = exponent.checked_add(shift)?;
    let value = format!("{mantissa}e{power}").parse::<f64>().ok()?;
    let underflow = value == 0.0 && mantissa.bytes().any(|b| matches!(b, b'1'..=b'9'));
    (value.is_finite() && !underflow).then_some(value)
}

/// Parse a decimal in its stated units, using the same exponent and
/// Unicode minus rules as the prescription grid. Never round an entry
/// that is too small to represent down to the on-axis field.
pub fn scalar(text: &str) -> Option<f64> {
    number(text, 0)
}

fn length(text: &str, unit: LengthUnit) -> Result<f64, &'static str> {
    let lengths = [
        ("mm", LengthUnit::Mm),
        ("um", LengthUnit::Um),
        ("µm", LengthUnit::Um),
        ("μm", LengthUnit::Um),
        ("m", LengthUnit::M),
    ];
    let (digits, from) = lengths
        .into_iter()
        .find_map(|(suffix, u)| text.strip_suffix(suffix).map(|n| (n, u)))
        .unwrap_or((text, unit));
    let exponent = |u| match u {
        LengthUnit::M => 6,
        LengthUnit::Mm => 3,
        LengthUnit::Um => 0,
    };
    number(digits, exponent(from) - exponent(unit)).ok_or("expected a finite length in m, mm or µm")
}

fn change(
    row: &mut Interface,
    col: Column,
    raw: &str,
    unit: LengthUnit,
) -> Result<(), &'static str> {
    let text = raw.trim();
    match col {
        // These are shape names. Never pass infinity to a numeric parser.
        Column::Radius
            if ["Plane", "Inf", "Infinity", "∞"]
                .iter()
                .any(|name| text.eq_ignore_ascii_case(name)) =>
        {
            row.shape = Shape::Plane {}
        }
        Column::Radius => {
            let radius = length(text, unit)?;
            if radius == 0.0 {
                return Err("use Plane for a flat surface");
            }
            row.shape = Shape::Sphere { radius };
        }
        Column::Gap | Column::SemiDiameter => {
            let value = length(text, unit)?;
            if value <= 0.0 {
                return Err("expected a positive length");
            }
            if col == Column::Gap {
                row.gap = value;
            } else {
                row.semi_diameter = value;
            }
        }
        Column::Medium => {
            row.medium = if text.eq_ignore_ascii_case("air") {
                Medium::Constant { index: 1.0 }
            } else if let Some(g) = glass::lookup(text) {
                Medium::Glass {
                    name: g.name.into(),
                    source_sha256: g.source_sha256.into(),
                }
            } else {
                let index = number(text, 0)
                    .filter(|&n| n > 0.0)
                    .ok_or("use Air, a positive index or a catalog name")?;
                Medium::Constant { index }
            }
        }
    }
    Ok(())
}

impl Draft {
    /// Work only on a disposable copy. Parsing every cell gives one list of
    /// errors while deferring cross-cell geometry checks until all edits land.
    fn apply(&mut self, p: &mut Prescription) {
        self.diagnostics.clear();
        let columns = &Column::ALL[self.column as usize..];
        if self.text.is_empty() {
            self.diagnostics
                .push(Diagnostic::cell(self.row, self.column, "empty cell"));
            return;
        }
        let mut width = None;
        for (i, line) in self.text.lines().enumerate() {
            let row = self.row + i;
            let Some(surface) = p.surfaces.get_mut(row) else {
                self.diagnostics.push(Diagnostic::cell(
                    row,
                    self.column,
                    "paste extends beyond the last interface",
                ));
                break;
            };
            let cells = line.split('\t');
            let n = cells.clone().count();
            if n > columns.len() || n != *width.get_or_insert(n) {
                self.diagnostics.push(Diagnostic::cell(
                    row,
                    self.column,
                    if n > columns.len() {
                        "paste extends beyond the last column"
                    } else {
                        "all pasted rows must have the same width"
                    },
                ));
                continue;
            }
            for (&column, text) in columns.iter().zip(cells) {
                if let Err(message) = change(surface, column, text, p.units.length) {
                    self.diagnostics
                        .push(Diagnostic::cell(row, column, message));
                }
            }
        }
    }
}

// Keep canonical source snapshots, never spectral tables or cached jobs.
// Each direction is bounded by both count and total serialized size.
#[derive(Default)]
struct History(VecDeque<String>);

impl History {
    fn push(&mut self, design: &Design) {
        self.0.push_back(design.to_json().to_owned());
        let mut bytes: usize = self.0.iter().map(String::len).sum();
        while self.0.len() > 128 || bytes > 4 * MAX_BYTES {
            bytes -= self.0.pop_front().unwrap().len();
        }
    }
}

pub struct Editor {
    current: Design,
    issued: u64,
    draft: Option<Draft>,
    undo: History,
    redo: History,
}

impl Editor {
    pub fn new(design: Design) -> Self {
        Self {
            issued: design.revision(),
            current: design,
            draft: None,
            undo: History::default(),
            redo: History::default(),
        }
    }

    pub fn load(text: &str, revision: u64) -> Result<Self, DesignError> {
        Design::load(text, revision).map(Self::new)
    }

    /// Last validated, committed model. Check has_draft before saving.
    pub fn design(&self) -> &Design {
        &self.current
    }
    pub fn draft(&self) -> Option<&Draft> {
        self.draft.as_ref()
    }
    pub fn has_draft(&self) -> bool {
        self.draft.is_some()
    }
    pub fn can_undo(&self) -> bool {
        !self.has_draft() && !self.undo.0.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.has_draft() && !self.redo.0.is_empty()
    }

    /// Editable cell text in file units, preserving round-trip f64 precision.
    pub fn text(&self, row: usize, column: Column) -> Option<String> {
        let s = self.current.prescription().surfaces.get(row)?;
        Some(match column {
            Column::Radius => match s.shape {
                Shape::Plane {} => "Plane".into(),
                Shape::Sphere { radius } => radius.to_string(),
            },
            Column::Gap => s.gap.to_string(),
            Column::Medium => match &s.medium {
                Medium::Constant { index } => index.to_string(),
                Medium::Glass { name, .. } => name.clone(),
            },
            Column::SemiDiameter => s.semi_diameter.to_string(),
        })
    }

    /// Exact editable diameter in the file's length unit.
    pub fn beam_diameter_text(&self) -> String {
        self.current.prescription().object.beam_diameter.to_string()
    }

    // A version 1.0 incident beam has no aperture constraint. Changing just
    // this scalar leaves the validated interface geometry and units intact.
    fn beam_candidate(&self, raw: &str) -> Result<Option<f64>, Diagnostic> {
        self.ready()?;
        let source = self.current.prescription();
        if source.schema.major != 1 || source.schema.minor != 0 {
            return Err(Diagnostic::model(
                "incident beam diameter editing requires a version 1.0 design",
            ));
        }
        if raw.len() > MAX_BYTES {
            return Err(Diagnostic::model("draft exceeds 8 MiB"));
        }
        let diameter = length(raw.trim(), source.units.length).map_err(Diagnostic::model)?;
        if diameter <= 0.0 {
            return Err(Diagnostic::model("beam diameter must be positive"));
        }
        let current = source.object.beam_diameter;
        if diameter == current {
            return Ok(None);
        }
        self.next_revision()?;
        crate::checked_beam_diameter(diameter, source.units.length.metres())?;
        // Only this one JSON number changes. The cached length includes the
        // final newline. Rust's Display spelling can differ from serde_json's.
        let width = |value: f64| {
            serde_json::to_string(&value)
                .map(|s| s.len())
                .map_err(|e| crate::invalid("file", &e.to_string()))
        };
        if self.current.to_json().len() - width(current)? + width(diameter)? > MAX_BYTES {
            return Err(crate::invalid("file", "formatted prescription exceeds 8 MiB").into());
        }
        Ok(Some(diameter))
    }

    /// Check a caller-owned text field without consuming a revision or history.
    /// Returns false for an unchanged value, including equivalent mixed units.
    pub fn validate_beam_diameter(&self, text: &str) -> Result<bool, Diagnostic> {
        Ok(self.beam_candidate(text)?.is_some())
    }

    /// Commit one incident beam edit in file units or with an explicit length
    /// suffix. Overfilling a clear aperture is allowed. Returns true on change.
    pub fn set_beam_diameter(&mut self, text: &str) -> Result<bool, Diagnostic> {
        let Some(diameter) = self.beam_candidate(text)? else {
            return Ok(false);
        };
        let mut p = self.current.prescription().clone();
        p.object.beam_diameter = diameter;
        self.publish(p)
    }

    /// Double the radial grid of a collimated 1.0 design in one revision.
    /// Keep the same detector, optical parameters and azimuth count.
    pub fn double_rings(&mut self) -> Result<bool, Diagnostic> {
        self.structural(|p| {
            if p.schema.minor != 0 {
                return Err(Diagnostic::model(
                    "Only a version 1.0 design supports doubling pupil rings",
                ));
            }
            // The input is already validated. Check the prospective launch
            // count before multiplying. Compilation also checks the file size.
            if p.analysis.rings > MAX_SAMPLES / p.analysis.azimuths / 2 {
                return Err(Diagnostic::model(
                    "Doubling the rings would exceed the sample limit of 1,048,576 rays",
                ));
            }
            p.analysis.rings *= 2;
            Ok(())
        })
    }

    fn ready(&self) -> Result<(), Diagnostic> {
        if self.has_draft() {
            return Err(Diagnostic::model(
                "commit or cancel the current draft first",
            ));
        }
        Ok(())
    }

    fn next_revision(&self) -> Result<u64, Diagnostic> {
        self.issued
            .checked_add(1)
            .ok_or_else(|| Diagnostic::model("document revision limit reached"))
    }

    /// Retain the raw cell or TSV rectangle. Input at the same anchor revises
    /// the pending transaction. A different anchor requires commit or cancel.
    pub fn stage(&mut self, row: usize, column: Column, text: &str) -> Result<(), Diagnostic> {
        if row >= self.current.prescription().surfaces.len() {
            return Err(Diagnostic::model("address outside the prescription"));
        }
        if text.len() > MAX_BYTES {
            return Err(Diagnostic::model("draft exceeds 8 MiB"));
        }
        if self
            .draft
            .as_ref()
            .is_some_and(|d| (d.row, d.column) != (row, column))
        {
            return Err(Diagnostic::model(
                "commit or cancel the current draft first",
            ));
        }
        self.draft = Some(Draft {
            row,
            column,
            text: text.into(),
            diagnostics: vec![],
        });
        Ok(())
    }

    pub fn cancel(&mut self) {
        self.draft = None;
    }

    fn prepare(&mut self) -> Result<Prescription, Diagnostic> {
        let mut p = self.current.prescription().clone();
        let draft = self
            .draft
            .as_mut()
            .ok_or_else(|| Diagnostic::model("no draft to validate"))?;
        draft.apply(&mut p);
        if let Some(first) = draft.diagnostics.first() {
            return Err(first.clone());
        }
        Ok(p)
    }

    fn compile(&mut self, p: Prescription) -> Result<Design, Diagnostic> {
        let result = self
            .next_revision()
            .and_then(|revision| Design::compile(p, revision).map_err(Diagnostic::from));
        match result {
            Ok(next) => {
                self.issued = next.revision();
                Ok(next)
            }
            Err(error) => {
                if let Some(draft) = self.draft.as_mut() {
                    draft.diagnostics.push(error.clone());
                }
                Err(error)
            }
        }
    }

    /// Each preview can be handed to a worker. It has a unique revision and
    /// leaves the committed design and its history unchanged.
    pub fn preview(&mut self) -> Result<Design, Diagnostic> {
        let p = self.prepare()?;
        self.compile(p)
    }

    fn publish(&mut self, p: Prescription) -> Result<bool, Diagnostic> {
        if p == *self.current.prescription() {
            return Ok(false);
        }
        let next = self.compile(p)?;
        self.undo.push(&self.current);
        self.redo.0.clear();
        self.current = next;
        Ok(true)
    }

    /// Validate and publish once. A no-op returns false. Failure retains the draft.
    pub fn commit(&mut self) -> Result<bool, Diagnostic> {
        let p = self.prepare()?;
        let changed = self.publish(p)?;
        self.cancel();
        Ok(changed)
    }

    fn structural(
        &mut self,
        edit: impl FnOnce(&mut Prescription) -> Result<(), Diagnostic>,
    ) -> Result<bool, Diagnostic> {
        self.ready()?;
        let mut p = self.current.prescription().clone();
        edit(&mut p)?;
        self.publish(p)
    }

    /// The caller supplies an ID. Existing rows keep their IDs and parameters.
    pub fn insert(&mut self, row: usize, s: Interface) -> Result<bool, Diagnostic> {
        self.structural(|p| {
            if row > p.surfaces.len() || p.surfaces.len() >= MAX_SURFACES {
                return Err(Diagnostic::model(
                    "invalid insertion position or surface limit reached",
                ));
            }
            p.surfaces.insert(row, s);
            Ok(())
        })
    }

    pub fn delete(&mut self, row: usize) -> Result<bool, Diagnostic> {
        self.structural(|p| {
            let s = p
                .surfaces
                .get(row)
                .ok_or_else(|| Diagnostic::model("no such interface"))?;
            if s.id == p.stop {
                return Err(Diagnostic::model(
                    "select a different stop before deleting this interface",
                ));
            }
            p.surfaces.remove(row);
            Ok(())
        })
    }

    /// Move a complete interface to its final zero-based row.
    pub fn reorder(&mut self, from: usize, to: usize) -> Result<bool, Diagnostic> {
        self.structural(|p| {
            if from.max(to) >= p.surfaces.len() {
                return Err(Diagnostic::model("invalid move position"));
            }
            let s = p.surfaces.remove(from);
            p.surfaces.insert(to, s);
            Ok(())
        })
    }

    pub fn set_stop(&mut self, row: usize) -> Result<bool, Diagnostic> {
        self.structural(|p| {
            p.stop = p
                .surfaces
                .get(row)
                .ok_or_else(|| Diagnostic::model("no such interface"))?
                .id
                .clone();
            Ok(())
        })
    }

    fn restore(&mut self, undo: bool) -> Result<bool, Diagnostic> {
        self.ready()?;
        let history = if undo { &self.undo } else { &self.redo };
        let Some(snapshot) = history.0.back() else {
            return Ok(false);
        };
        let revision = self.next_revision()?;
        let restored = Design::load(snapshot, revision)?;
        let (from, to) = if undo {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        from.0.pop_back();
        to.push(&self.current);
        self.current = restored;
        self.issued = revision;
        Ok(true)
    }

    pub fn undo(&mut self) -> Result<bool, Diagnostic> {
        self.restore(true)
    }
    pub fn redo(&mut self) -> Result<bool, Diagnostic> {
        self.restore(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    const SINGLET: &str = include_str!("../../../examples/singlet.json");

    fn editor() -> Editor {
        Editor::load(SINGLET, 40).unwrap()
    }

    #[test]
    fn double_rings_preserves_the_model_and_is_one_repeatable_history_step() {
        let mut e = editor();
        let original = e.design().prescription().clone();
        let mut doubled = original.clone();
        doubled.analysis.rings *= 2;

        assert!(e.double_rings().unwrap());
        assert_eq!(e.design().prescription(), &doubled);
        assert_eq!(e.design().revision(), 41);
        assert!(e.can_undo());
        assert!(e.undo().unwrap());
        assert_eq!(e.design().prescription(), &original);
        assert!(e.redo().unwrap());
        assert_eq!(e.design().prescription(), &doubled);
        assert_eq!(e.design().revision(), 43);

        // The operation remains available after a previous refinement.
        assert!(e.double_rings().unwrap());
        assert_eq!(
            e.design().prescription().analysis.rings,
            original.analysis.rings * 4
        );
        assert_eq!(e.design().revision(), 44);
    }

    #[test]
    fn double_rings_accepts_the_sample_limit_and_rejects_the_next_doubling() {
        let mut p = Design::load(SINGLET, 1).unwrap().prescription().clone();
        let azimuths = p.analysis.azimuths;
        p.analysis.rings = MAX_SAMPLES / azimuths / 2;
        let mut e = Editor::new(Design::compile(p, 40).unwrap());
        assert!(e.double_rings().unwrap());
        assert_eq!(
            e.design().prescription().analysis.rings * azimuths,
            MAX_SAMPLES
        );
        assert!(e.can_undo());

        let before = e.design().to_json().to_owned();
        let error = e.double_rings().unwrap_err();
        assert!(error.to_string().contains("sample limit"));
        assert_eq!(e.design().to_json(), before);
        assert_eq!(e.design().revision(), 41);
        assert!(e.undo().unwrap());
        assert_eq!(
            e.design().prescription().analysis.rings * azimuths,
            MAX_SAMPLES / 2
        );
    }

    #[test]
    fn extra_ring_digit_cannot_make_the_file_unsavable() {
        let mut p = editor().design().prescription().clone();
        p.analysis.rings = 8;
        let used = Design::compile(p.clone(), 1).unwrap().to_json().len();
        p.name.extend(std::iter::repeat_n('x', MAX_BYTES - used));
        let mut e = Editor::new(Design::compile(p, 40).unwrap());
        assert_eq!(e.design().to_json().len(), MAX_BYTES);
        assert!(e.double_rings().unwrap_err().to_string().contains("8 MiB"));
        assert_eq!(e.design().revision(), 40);
        assert_eq!(e.design().prescription().analysis.rings, 8);
        assert!(!e.can_undo());
    }

    #[test]
    fn double_rings_is_blocked_by_a_draft_and_by_version_11_without_edits() {
        let mut e = editor();
        let original = e.design().to_json().to_owned();
        e.stage(0, Column::Radius, "51").unwrap();
        let error = e.double_rings().unwrap_err();
        assert!(
            error
                .to_string()
                .contains("commit or cancel the current draft first")
        );
        assert_eq!(e.draft().unwrap().text, "51");
        assert_eq!(e.design().to_json(), original);
        assert_eq!(e.design().revision(), 40);
        assert!(!e.can_undo() && !e.can_redo());

        let mut p = Design::load(SINGLET, 1).unwrap().prescription().clone();
        p.schema.minor = 1;
        p.object.kind = crate::schema::ObjectKind::InfiniteFields;
        p.imaging = Some(crate::schema::Imaging {
            reference_line: 0,
            fields: vec![crate::schema::FieldSpec {
                angle_deg: 0.0,
                weight: 1.0,
            }],
        });
        let mut study = Editor::new(Design::compile(p, 55).unwrap());
        let before = study.design().to_json().to_owned();
        let error = study.double_rings().unwrap_err();
        assert!(error.to_string().contains("version 1.0"));
        assert_eq!(study.design().to_json(), before);
        assert_eq!(study.design().revision(), 55);
        assert!(!study.can_undo() && !study.can_redo());
    }

    #[test]
    fn singlet_workflow_keeps_an_invalid_edit_out_of_the_solver() {
        let mut e = editor();
        let before = e.design().to_json().to_owned();
        let cancel = AtomicBool::new(false);
        e.stage(0, Column::Radius, "+8 mm").unwrap();
        let error = e.commit().unwrap_err();
        assert_eq!((error.row, error.column), (Some(0), Some(Column::Radius)));
        assert!(error.to_string().contains("row 1"));
        assert_eq!(e.draft().unwrap().text, "+8 mm");
        assert_eq!(e.design().to_json(), before);
        assert_eq!(e.design().revision(), 40);
        assert!(e.stage(1, Column::Gap, "3").is_err());
        assert!(e.delete(1).is_err());
        assert!(e.undo().is_err());
        assert_eq!(e.draft().unwrap().text, "+8 mm");
        e.cancel();
        assert!(!e.has_draft());
        e.stage(0, Column::SemiDiameter, "4000 µm").unwrap();
        assert!(e.commit().unwrap());
        let trace = e.design().analyze(&[], &cancel).unwrap();
        assert!((trace.report.spot.valid_flux - 0.64).abs() < 0.004);
        assert!(e.undo().unwrap());
        assert_eq!(e.design().to_json(), before);
        assert_eq!(e.design().revision(), 42);
        assert!(e.redo().unwrap());
        assert_eq!(e.design().revision(), 43);
    }

    #[test]
    fn one_detector_drag_is_one_undoable_command_even_after_cancelled_previews() {
        let mut e = editor();
        let before = e.design().to_json().to_owned();
        let cancel = AtomicBool::new(false);
        for (i, text) in ["48.9", "48.7", "0.048625 m"].iter().enumerate() {
            e.stage(1, Column::Gap, text).unwrap();
            let preview = e.preview().unwrap();
            assert_eq!(preview.revision(), 41 + i as u64);
            assert_eq!(e.design().revision(), 40);
            assert!(!e.can_undo());
        }
        e.cancel();
        assert_eq!(e.design().to_json(), before);
        e.stage(1, Column::Gap, "−1").unwrap();
        assert!(e.preview().is_err());
        e.stage(1, Column::Gap, "48.65").unwrap();
        assert_eq!(e.preview().unwrap().revision(), 44);
        e.stage(1, Column::Gap, "48.625").unwrap();
        e.commit().unwrap();
        assert_eq!(e.design().revision(), 45);
        let spot = e.design().analyze(&[], &cancel).unwrap().report.spot;
        assert!((spot.current.unwrap().rms_radius_m - 13.1084e-6).abs() < 2e-9);
        assert!(e.undo().unwrap());
        assert!(!e.can_undo());
        assert!(!e.undo().unwrap());
        assert_eq!(e.design().to_json(), before);
        assert!(e.can_redo());
        e.stage(1, Column::Gap, "48.8").unwrap();
        e.commit().unwrap();
        assert!(!e.can_redo());
        assert_eq!(e.design().revision(), 47);
    }

    #[test]
    fn infinity_is_a_plane_alias_only_in_radius_cells() {
        for alias in ["Inf", " iNfIniTy ", "∞", "Plane"] {
            let mut e = editor();
            let original = e.design().to_json().to_owned();
            e.stage(0, Column::Radius, alias).unwrap();
            assert!(e.commit().unwrap(), "{alias}");
            assert_eq!(e.text(0, Column::Radius).unwrap(), "Plane");
            let saved = e.design().to_json().to_owned();
            let reopened = Editor::load(&saved, 1).unwrap();
            assert!(matches!(
                reopened.design().prescription().surfaces[0].shape,
                Shape::Plane {}
            ));
            assert!(e.undo().unwrap());
            assert_eq!(e.design().to_json(), original);
            assert!(e.redo().unwrap());
            assert_eq!(e.design().to_json(), saved);
            e.stage(0, Column::Radius, "∞").unwrap();
            assert!(!e.commit().unwrap());
            assert!(e.undo().unwrap());
            assert_eq!(e.design().to_json(), original);
            for col in [Column::Gap, Column::Medium, Column::SemiDiameter] {
                e.stage(0, col, alias).unwrap();
                assert!(e.commit().is_err(), "{alias} in {col:?}");
                assert_eq!(e.draft().unwrap().text, alias);
                e.cancel();
            }
            assert_eq!(e.design().to_json(), original);
            assert!(e.can_redo());
        }
    }

    #[test]
    fn a_plane_shorthand_cannot_partially_apply_a_paste() {
        let mut e = editor();
        let original = e.design().to_json().to_owned();
        for invalid in ["Inf mm", "∞m", "Infinite", "infinity1", "NaN", "1e309", "0"] {
            e.stage(0, Column::Radius, invalid).unwrap();
            assert!(e.commit().is_err(), "{invalid}");
            e.cancel();
        }
        let paste = "∞\t5.2\r\nInf\t1e";
        e.stage(0, Column::Radius, paste).unwrap();
        let error = e.commit().unwrap_err();
        assert_eq!((error.row, error.column), (Some(1), Some(Column::Gap)));
        assert_eq!(e.draft().unwrap().text, paste);
        assert_eq!(e.design().to_json(), original);
        assert!(!e.can_undo());
        e.stage(0, Column::Radius, "∞\t5.2\r\nInf\t48").unwrap();
        assert!(e.commit().unwrap());
        for row in 0..2 {
            assert_eq!(e.text(row, Column::Radius).unwrap(), "Plane");
        }
        assert_eq!(e.text(0, Column::Gap).unwrap(), "5.2");
        assert_eq!(e.text(1, Column::Gap).unwrap(), "48");
        assert!(e.undo().unwrap());
        assert_eq!(e.design().to_json(), original);
        assert!(!e.can_undo());
    }

    #[test]
    fn a_paste_retains_all_cell_errors_then_corrects_in_one_transaction() {
        let mut e = editor();
        let before = e.design().to_json().to_owned();
        let tsv = "0\t-2 m\tbad glass\t10\r\n−50\tNaN\t1\t0\r\n";
        e.stage(0, Column::Radius, tsv).unwrap();
        assert!(e.commit().is_err());
        let bad = e.draft().unwrap();
        assert_eq!(bad.text, tsv);
        let locations: Vec<_> = bad
            .diagnostics
            .iter()
            .map(|e| (e.row.unwrap(), e.column.unwrap()))
            .collect();
        assert_eq!(
            locations,
            [
                (0, Column::Radius),
                (0, Column::Gap),
                (0, Column::Medium),
                (1, Column::Gap),
                (1, Column::SemiDiameter)
            ]
        );
        assert_eq!(e.design().to_json(), before);
        e.stage(
            0,
            Column::Radius,
            "plane\t0.005m\t1.5\t10000 um\r\n−50\t48.625\tAir\t10000 μm\r\n",
        )
        .unwrap();
        assert!(e.commit().unwrap());
        assert_eq!(e.text(0, Column::Radius).unwrap(), "Plane");
        assert_eq!(e.text(1, Column::Radius).unwrap(), "-50");
        assert_eq!(e.text(0, Column::Gap).unwrap(), "5");
        assert_eq!(e.text(1, Column::SemiDiameter).unwrap(), "10");
        assert!(e.undo().unwrap());
        assert_eq!(e.design().to_json(), before);
        assert!(!e.can_undo());
    }

    #[test]
    fn malformed_pastes_and_unphysical_geometry_are_atomic() {
        let mut e = editor();
        let before = e.design().to_json().to_owned();
        for tsv in [
            "",
            "5\t1.5\n42",
            "5\n\n9",
            "5\t1.5\t10\t?",
            "5\n10\n15",
            "1\t1.5\t10",
            "200 cm",
            "1e310",
            "1e-321 μm",
            "5\t1.5\t",
        ] {
            e.stage(0, Column::Gap, tsv).unwrap();
            assert!(e.commit().is_err(), "{tsv}");
            assert_eq!(e.draft().unwrap().text, tsv);
            assert_eq!(e.design().to_json(), before);
        }
        e.cancel();
        assert!(!e.can_undo());
        assert!(e.stage(usize::MAX, Column::Radius, "1").is_err());
        assert!(!e.has_draft());
    }

    #[test]
    fn lossless_cell_text_and_no_ops_preserve_history() {
        let mut e = editor();
        let value = e.text(1, Column::Gap).unwrap();
        let baseline = e.design().prescription().surfaces[1].gap;
        assert_eq!(value.parse::<f64>().unwrap().to_bits(), baseline.to_bits());
        e.stage(1, Column::Gap, &value).unwrap();
        assert!(!e.commit().unwrap());
        e.stage(0, Column::Gap, "0.005 m").unwrap();
        assert!(!e.commit().unwrap());
        assert!(!e.can_undo());
        assert_eq!(e.design().revision(), 40);
        e.stage(0, Column::Gap, "5100μm").unwrap();
        e.commit().unwrap();
        assert_eq!(e.design().prescription().surfaces[0].gap, 5.1);
        assert_eq!(
            e.design().prescription().surfaces[1].gap.to_bits(),
            baseline.to_bits()
        );
    }

    #[test]
    fn equivalent_decimals_keep_exact_geometry_and_redo() {
        let mut e = editor();
        for value in ["5.1 mm", "5.4 mm"] {
            e.stage(0, Column::Gap, value).unwrap();
            e.commit().unwrap();
        }
        e.undo().unwrap();
        for value in ["0.0051 m", "0.51E−2m", "5100µm", "5.1e3 um"] {
            e.stage(0, Column::Gap, value).unwrap();
            assert!(!e.commit().unwrap(), "{value}");
            assert!(e.can_redo());
        }
        // The next binary64 value is still a real edit.
        let adjacent = 5.1_f64.next_up().to_string();
        e.stage(0, Column::Gap, &adjacent).unwrap();
        assert!(e.commit().unwrap());
        assert!(!e.can_redo());
    }

    #[test]
    fn mixed_units_agree_at_the_exact_spherical_limit() {
        let mut e = editor();
        e.stage(1, Column::Radius, "0.0113 m\t30\tAir\t11.3 mm")
            .unwrap();
        assert!(e.commit().unwrap());
        let row = &e.design().prescription().surfaces[1];
        assert_eq!(
            row.shape,
            Shape::Sphere {
                radius: row.semi_diameter
            }
        );
        e.stage(1, Column::Radius, "11.299999999999999 mm").unwrap();
        assert!(e.commit().is_err());
    }

    #[test]
    fn row_operations_follow_stable_ids_and_enforce_stop_integrity() {
        let mut e = editor();
        let before = e.design().to_json().to_owned();
        let mut middle = e.design().prescription().surfaces[0].clone();
        assert!(e.insert(1, middle.clone()).is_err());
        assert!(e.delete(0).is_err());
        assert!(e.reorder(0, usize::MAX).is_err());
        assert!(e.set_stop(2).is_err());
        assert_eq!(e.design().to_json(), before);
        assert!(!e.can_undo());
        middle.id = "aux".into();
        middle.shape = Shape::Plane {};
        middle.semi_diameter = 3.0;
        e.insert(1, middle.clone()).unwrap();
        e.set_stop(1).unwrap();
        e.reorder(1, 0).unwrap();
        assert_eq!(e.design().surface_id(0), "aux");
        assert_eq!(e.design().stop(), 0);
        assert_eq!(&e.design().prescription().surfaces[0], &middle);
        assert!(e.delete(0).is_err());
        e.set_stop(1).unwrap();
        e.delete(0).unwrap();
        assert_eq!(e.design().to_json(), before);
        assert_eq!(e.design().revision(), 45);
        e.undo().unwrap();
        assert_eq!(e.design().surface_id(0), "aux");
        e.redo().unwrap();
        assert_eq!(e.design().to_json(), before);
    }

    #[test]
    fn glass_edits_pin_provenance_and_enforce_schema() {
        let mut e = editor();
        e.stage(0, Column::Medium, "N-F2").unwrap();
        assert!(e.commit().is_err());
        let mut e = Editor::load(include_str!("../../../examples/crown.json"), 0).unwrap();
        e.stage(1, Column::Medium, "N-F2").unwrap();
        e.commit().unwrap();
        assert_eq!(e.text(1, Column::Medium).unwrap(), "N-F2");
        assert!(e.design().to_json().contains(glass::N_F2.source_sha256));
        e.undo().unwrap();
        assert_eq!(e.text(1, Column::Medium).unwrap(), "N-BK7");
    }

    #[test]
    fn validate_an_entire_rectangle_before_checking_geometry() {
        let mut e = editor();
        // A tight radius requires reducing the aperture in the same paste.
        e.stage(0, Column::Radius, "8 mm\t5 mm\t1.5\t4 mm").unwrap();
        e.commit().unwrap();
        let valid = e.design().to_json().to_owned();
        // Both rows parse independently but the new vertex separation
        // would put the rear surface through the front cap.
        e.stage(0, Column::Gap, "0.5\n48.625").unwrap();
        let err = e.commit().unwrap_err();
        assert_eq!((err.row, err.column), (Some(0), Some(Column::Gap)));
        assert_eq!(e.design().to_json(), valid);
        assert_eq!(e.draft().unwrap().text, "0.5\n48.625");
        e.cancel();
        assert!(e.undo().unwrap());
        assert_eq!(e.text(0, Column::Radius).unwrap(), "50");
        assert_eq!(e.text(0, Column::SemiDiameter).unwrap(), "10");
        assert!(!e.can_undo());
    }

    #[test]
    fn bounded_history_drops_oldest_and_preserves_redo_after_no_op() {
        let mut e = editor();
        for i in 1..=129 {
            e.stage(1, Column::Gap, &i.to_string()).unwrap();
            assert!(e.commit().unwrap());
        }
        for _ in 0..128 {
            assert!(e.undo().unwrap());
        }
        assert!(!e.can_undo());
        assert_eq!(e.text(1, Column::Gap).unwrap(), "1");
        e.stage(1, Column::Gap, "1000 um").unwrap();
        assert!(!e.commit().unwrap());
        assert!(e.can_redo());
        e.stage(1, Column::Gap, "0").unwrap();
        assert!(e.commit().is_err());
        assert!(e.redo().is_err());
        e.cancel();
        assert!(e.redo().unwrap());
        assert_eq!(e.text(1, Column::Gap).unwrap(), "2");
    }

    #[test]
    fn malformed_documents_and_revision_exhaustion_never_publish_changes() {
        for invalid in [
            "{".to_owned(),
            SINGLET.replace("\"radius\": 50", "\"radius\": 0"),
            SINGLET.replace("\"stop\": \"front\"", "\"stop\": \"missing\""),
        ] {
            assert!(Editor::load(&invalid, 0).is_err());
        }
        let mut e = Editor::load(SINGLET, u64::MAX - 1).unwrap();
        e.stage(1, Column::Gap, "47").unwrap();
        e.commit().unwrap();
        assert!(e.undo().is_err());
        assert_eq!(e.design().revision(), u64::MAX);
        assert_eq!(e.text(1, Column::Gap).unwrap(), "47");
        e.stage(1, Column::Gap, "45").unwrap();
        assert!(e.commit().is_err());
        assert_eq!(e.draft().unwrap().text, "45");
        assert_eq!(e.text(1, Column::Gap).unwrap(), "47");
    }

    #[test]
    fn beam_validation_is_read_only_and_one_edit_is_one_history_step() {
        for (unit, wanted) in [
            (LengthUnit::M, 0.0051_f64),
            (LengthUnit::Mm, 5.1),
            (LengthUnit::Um, 5100.0),
        ] {
            let mut p = editor().design().prescription().clone();
            p.units.length = unit;
            let mut e = Editor::new(Design::compile(p.clone(), 40).unwrap());
            let before = e.design().to_json().to_owned();
            assert_eq!(e.beam_diameter_text(), "10");
            for raw in [
                "0.0051 m",
                "0.51E−2m",
                " 5.1 mm ",
                "5100µm",
                "5100 μm",
                "5.1e3 um",
            ] {
                assert!(e.validate_beam_diameter(raw).unwrap());
            }
            assert_eq!(e.design().to_json(), before);
            assert!(!e.has_draft() && !e.can_undo());
            assert!(e.set_beam_diameter("0.0051 m").unwrap());
            assert_eq!(e.design().revision(), 41);
            p.object.beam_diameter = wanted;
            assert_eq!(e.design().prescription(), &p);
            assert_eq!(e.beam_diameter_text(), wanted.to_string());
            assert!(!e.validate_beam_diameter("5100 µm").unwrap());
            assert!(!e.set_beam_diameter("5.1 mm").unwrap());
            assert!(e.undo().unwrap());
            assert_eq!(e.design().to_json(), before);
            assert_eq!(e.design().revision(), 42);
            assert!(!e.can_undo());
            assert!(!e.set_beam_diameter("10").unwrap());
            assert!(e.set_beam_diameter("bad").is_err());
            assert!(e.redo().unwrap());
            assert_eq!(e.design().revision(), 43);
            assert_eq!(e.design().prescription(), &p);
            let adjacent = wanted.next_up().to_string();
            assert!(e.set_beam_diameter(&adjacent).unwrap());
            assert_eq!(e.beam_diameter_text(), adjacent);
            let restored = Editor::load(e.design().to_json(), 1).unwrap();
            assert_eq!(restored.design().prescription(), e.design().prescription());
        }
    }

    #[test]
    fn beam_errors_leave_history_and_grid_diagnostics_untouched() {
        let mut e = editor();
        let before = e.design().to_json().to_owned();
        for text in [
            "", "-0", "−1", "1 cm", "NaN", "inf", "5\t6", "1e309", "1e-400", "5e-324",
        ] {
            let error = e.validate_beam_diameter(text).unwrap_err();
            assert_eq!(e.set_beam_diameter(text).unwrap_err(), error);
            assert_eq!((error.row, error.column), (None, None));
        }
        assert!(!e.has_draft() && !e.can_undo() && !e.can_redo());
        e.stage(0, Column::Radius, "+8 mm").unwrap();
        let invalid = e.commit().unwrap_err();
        assert!(e.validate_beam_diameter("6").is_err());
        assert!(e.set_beam_diameter("6").is_err());
        assert_eq!(e.draft().unwrap().text, "+8 mm");
        assert_eq!(e.draft().unwrap().diagnostics, [invalid]);
        assert_eq!(e.design().to_json(), before);
        assert_eq!(e.design().revision(), 40);

        let mut imaging = Editor::load(include_str!("../../../examples/crown.json"), 7).unwrap();
        let before = imaging.design().to_json().to_owned();
        for text in ["5", "10"] {
            assert!(imaging.validate_beam_diameter(text).is_err());
            assert!(imaging.set_beam_diameter(text).is_err());
        }
        assert_eq!(imaging.design().to_json(), before);
        assert!(!imaging.can_undo());

        let mut exhausted = Editor::load(SINGLET, u64::MAX).unwrap();
        assert!(exhausted.validate_beam_diameter("5").is_err());
        assert!(exhausted.set_beam_diameter("5").is_err());
        assert!(!exhausted.set_beam_diameter("0.01 m").unwrap());
    }

    #[test]
    fn beam_change_retraces_the_pupil_and_leaves_clear_apertures_fixed() {
        use crate::worker::SpotWorker;
        use std::{
            sync::{Arc, mpsc},
            time::Duration,
        };
        let mut e = editor();
        let (wake, ready) = mpsc::channel();
        let mut worker = SpotWorker::new(move || wake.send(()).unwrap()).unwrap();
        let mut run = |d: &Design| {
            let ticket = worker.submit(d, &[]);
            ready.recv_timeout(Duration::from_secs(5)).unwrap();
            let complete = worker.poll().unwrap();
            assert_eq!(complete.ticket, ticket);
            complete.result.unwrap()
        };
        let original = run(e.design());
        assert_eq!(original.report.spot.transmitted, 2048);
        let mut expected = e.design().prescription().clone();
        expected.object.beam_diameter = 25.;
        assert!(e.set_beam_diameter("25 mm").unwrap());
        assert_eq!(e.design().prescription(), &expected);
        let clipped = run(e.design());
        assert!(!clipped.reprojected && !Arc::ptr_eq(&original.exits, &clipped.exits));
        // The unchanged front aperture passes 82 equal-area ring midpoints
        // out of 128 because (10 / 12.5)^2 = 0.64.
        assert_eq!(clipped.report.spot.transmitted, 82 * 16);
        assert!(e.undo().unwrap());
        let restored = run(e.design());
        assert_eq!(restored.report.spot.current, original.report.spot.current);
    }

    #[cfg(unix)]
    #[test]
    fn beam_save_as_preserves_the_exact_prescription_on_reopen() {
        use crate::storage::ProjectFile;
        use std::time::{SystemTime, UNIX_EPOCH};

        let mut e = editor();
        let diameter = 5.1_f64.next_up();
        assert!(e.set_beam_diameter(&diameter.to_string()).unwrap());
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("meridian-beam-{}-{stamp}.json", std::process::id()));
        ProjectFile::create(&path, e.design()).unwrap();
        let reopened = ProjectFile::open(&path, 42);
        std::fs::remove_file(path).unwrap();
        let (_, restored) = reopened.unwrap();
        assert_eq!(restored.prescription().object.beam_diameter, diameter);
        assert_eq!(restored.to_json(), e.design().to_json());
    }

    #[test]
    fn beam_validation_matches_full_compile_at_si_radius_limits() {
        for unit in [LengthUnit::M, LengthUnit::Mm, LengthUnit::Um] {
            let mut p = editor().design().prescription().clone();
            p.units.length = unit;
            let e = Editor::new(Design::compile(p.clone(), 40).unwrap());
            for raw in [
                "5e-324",
                "1e-323",
                "1e-320",
                "1e-317",
                "1.7976931348623157e308",
            ] {
                p.object.beam_diameter = raw.parse().unwrap();
                let expected = Design::compile(p.clone(), 41)
                    .map(|_| true)
                    .map_err(Diagnostic::from);
                assert_eq!(e.validate_beam_diameter(raw), expected, "{raw} {unit:?}");
            }
        }
    }

    #[test]
    fn beam_validation_counts_the_exact_json_number_width_at_the_file_limit() {
        let mut p = editor().design().prescription().clone();
        p.name.extend(std::iter::repeat_n(
            'x',
            MAX_BYTES - editor().design().to_json().len(),
        ));
        let mut e = Editor::new(Design::compile(p, 40).unwrap());
        assert_eq!(e.design().to_json().len(), MAX_BYTES);
        // JSON uses 10.0 for the original diameter. 10.1 fits, 100.0 does not.
        let mut oversized = e.design().prescription().clone();
        oversized.object.beam_diameter = 100.;
        let error = Diagnostic::from(Design::compile(oversized, 41).unwrap_err());
        assert_eq!(e.validate_beam_diameter("100").unwrap_err(), error);
        assert_eq!(e.set_beam_diameter("100").unwrap_err(), error);
        assert!(e.validate_beam_diameter("10.1").unwrap());
        assert!(e.set_beam_diameter("10.1").unwrap());
        assert_eq!(e.design().to_json().len(), MAX_BYTES);
        assert_eq!(e.design().revision(), 41);
    }
}
