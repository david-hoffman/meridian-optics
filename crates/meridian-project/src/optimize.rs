//! O01–02. Bounded damped least squares on immutable prescriptions.
//! Parameter data are in mm regardless of the file's declared units.
//! The actual evaluations use the ordinary SI geometric jobs.
mod evaluate;
mod plan;
mod solver;
use crate::Design;
use serde::{Deserialize, Serialize};
use std::{
    fmt,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Radius,
    /// Vertex gap after the named surface, including the detector gap.
    Gap,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parameter {
    pub surface: String,
    pub kind: Kind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Variable {
    pub parameter: Parameter,
    pub min_mm: f64,
    pub max_mm: f64,
    pub scale_mm: f64,
}

/// Affine relation applied in topological order before each trace.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pickup {
    pub parameter: Parameter,
    pub source: Parameter,
    pub factor: f64,
    pub offset_mm: f64,
    pub min_mm: f64,
    pub max_mm: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Focus {
    Rms,
    Paraxial,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Solve {
    pub kind: Focus,
    pub min_mm: f64,
    pub max_mm: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Metric {
    RmsUm,
    FieldRmsUm,
    EflMm,
    AxialColorUm,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Operand {
    pub metric: Metric,
    /// Zero-based field in saved order. Required only for field_rms_um.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<usize>,
    pub target: f64,
    pub scale: f64,
    pub weight: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub variables: Vec<Variable>,
    #[serde(default)]
    pub pickups: Vec<Pickup>,
    #[serde(default)]
    pub solve: Option<Solve>,
    pub operands: Vec<Operand>,
    pub iterations: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct State {
    pub revision: u64,
    pub gap_mm: f64,
    pub rms_um: f64,
    pub fields_um: Vec<f64>,
    pub efl_mm: Option<f64>,
    pub axial_color_um: Option<f64>,
    /// Physical coordinates in variable order.
    pub values_mm: Vec<f64>,
    /// Actual optical measurements in operand order.
    pub operands: Vec<f64>,
    /// Sum of squared scaled residuals times their weights.
    pub merit: f64,
    /// Number of contributing area rays. Any loss invalidates a trial.
    pub rays: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Step {
    pub iteration: usize,
    /// Merit and parameters retained after this attempt.
    pub merit: f64,
    pub values_mm: Vec<f64>,
    pub damping: f64,
    pub accepted: bool,
    pub reason: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub original: State,
    /// The starting point after applying pickups and detector solve.
    pub initial: State,
    pub best: State,
    pub history: Vec<Step>,
    pub status: String,
    pub evaluations: usize,
}

#[derive(Debug)]
pub struct Outcome {
    pub candidate: Design,
    pub report: Report,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Cancelled,
    Invalid(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => f.write_str("optimization cancelled"),
            Self::Invalid(reason) => f.write_str(reason),
        }
    }
}
impl std::error::Error for Error {}

fn check(cancel: &AtomicBool) -> Result<(), Error> {
    if cancel.load(Ordering::Relaxed) {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}

/// Evaluate the saved design, then search a separate feasible copy.
/// A cancelled request returns no partial result. If even the best feasible
/// trial does not improve the original merit, return the original unchanged.
pub fn run(design: &Design, plan: &Plan, cancel: &AtomicBool) -> Result<Outcome, Error> {
    check(cancel)?;
    let mut search = evaluate::Search {
        plan,
        source: design,
        cancel,
        order: plan.validate(design)?,
        evaluations: 0,
    };
    let original = search.evaluate(None)?.state;
    let first = search.evaluate(Some(&original.values_mm))?;
    let initial = first.state.clone();
    let (best, history, status) = search.minimize(first)?;
    check(cancel)?;
    let (candidate, best, status) = if best.state.merit < original.merit {
        (best.design, best.state, status)
    } else {
        (design.clone(), original.clone(), "original retained".into())
    };
    Ok(Outcome {
        candidate,
        report: Report {
            original,
            initial,
            best,
            history,
            status,
            evaluations: search.evaluations,
        },
    })
}
