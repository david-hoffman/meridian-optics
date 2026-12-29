//! O03. Independent uniform fabrication errors on centered studies.
//! Compare at the same rear-vertex gap and after bounded detector refocus.
//! A failed trial remains in the yield denominator with its drawn offsets.
mod statistics;

use crate::{Design, MAX_BYTES, comparison::probe_warning, positive, schema::Shape};
use serde::{Deserialize, Serialize};
use statistics::Stream;
use std::{
    collections::HashSet,
    fmt,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub seed: u32,
    pub trials: usize,
    /// Largest accepted all-field RMS radius about the field centroids.
    pub limit_um: f64,
    /// Permitted detector movement, in either direction from the saved gap.
    pub travel_mm: f64,
    pub errors: Vec<Perturbation>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Perturbation {
    pub surface: String,
    pub kind: Kind,
    /// Magnitude of each endpoint of a centered uniform distribution.
    pub half_width: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    RadiusMm,
    ThicknessMm,
    /// Additive index change to the medium after this surface at every line.
    Index,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Report {
    pub nominal: Trial,
    /// One sensitivity per error, in input order.
    pub sensitivities: Vec<Sensitivity>,
    pub trials: Vec<Trial>,
    pub fixed: Summary,
    pub compensated: Summary,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Trial {
    /// Signed perturbations in the same order and units as the plan.
    pub offsets: Vec<f64>,
    pub fixed: Reading,
    pub compensated: Reading,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Reading {
    pub rms_um: Option<f64>,
    pub gap_mm: Option<f64>,
    pub failure: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Sensitivity {
    /// Symmetric coarse displacement. The fine step is half this value.
    pub step: f64,
    pub fixed: Slope,
    pub compensated: Slope,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Slope {
    /// Change in RMS radius (µm) per unit of the input error.
    pub coarse: Option<f64>,
    pub fine: Option<f64>,
    pub failure: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Summary {
    pub passed: usize,
    /// Invalid trials only. A valid, out-of-spec reading is a miss.
    pub failed: usize,
    pub yield_fraction: f64,
    pub wilson95: [f64; 2],
    /// Mean of valid readings. Yield always includes *all* trials.
    pub mean_um: Option<f64>,
    /// Sample standard deviation of valid readings (at least two).
    pub sigma_um: Option<f64>,
    pub linear_sigma_um: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Cancelled,
    Invalid(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => f.write_str("tolerancing cancelled"),
            Self::Invalid(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for Error {}

impl Plan {
    /// Read named JSON objects. Deserialize from the original text so
    /// duplicate properties remain errors even after checking tag shapes.
    pub fn load(text: &str) -> Result<Self, Error> {
        if text.len() > MAX_BYTES {
            return Err(Error::Invalid("tolerance plan exceeds 8 MiB".into()));
        }
        let parse = |e: serde_json::Error| Error::Invalid(format!("tolerance plan: {e}"));
        let raw: serde_json::Value = serde_json::from_str(text).map_err(parse)?;
        if !raw["errors"]
            .as_array()
            .is_some_and(|rows| rows.iter().all(|p| p["kind"].is_string()))
        {
            return Err(Error::Invalid(
                "expected named tolerance inputs and string error kinds".into(),
            ));
        }
        serde_json::from_str(text).map_err(parse)
    }

    fn resolve(&self, design: &Design) -> Result<Vec<usize>, Error> {
        if design.imaging().is_none() {
            return Err(Error::Invalid(
                "tolerancing requires a 1.1 imaging project".into(),
            ));
        }
        if design.prescription().analysis.rings < 2 {
            return Err(Error::Invalid(
                "use at least two pupil rings for tolerancing".into(),
            ));
        }
        if !(1..=10_000).contains(&self.trials) || !(1..=64).contains(&self.errors.len()) {
            return Err(Error::Invalid(
                "expected 1 to 10000 trials and 1 to 64 errors".into(),
            ));
        }
        let travel = self.travel_mm * 1e-3;
        if !positive(self.limit_um)
            || !travel.is_finite()
            || self.travel_mm < 0.
            || (self.travel_mm > 0. && !resolved(design.gap_m(), travel))
        {
            return Err(Error::Invalid(
                "expected a positive finite RMS limit and nonnegative resolvable detector travel"
                    .into(),
            ));
        }

        let source = design.prescription();
        let mut seen = HashSet::new();
        self.errors
            .iter()
            .map(|p| {
                let invalid =
                    |reason: &str| Error::Invalid(format!("{} {:?}: {reason}", p.surface, p.kind));
                let i = source
                    .surfaces
                    .iter()
                    .position(|r| r.id == p.surface)
                    .ok_or_else(|| invalid("unknown surface"))?;
                if !seen.insert((i, p.kind)) {
                    return Err(invalid("duplicate fabrication parameter"));
                }
                if !positive(p.half_width) {
                    return Err(invalid("expected a positive finite half-width"));
                }
                let row = &source.surfaces[i];
                let half_step = p.half_width / 16.;
                let d = half_step / (source.units.length.metres() * 1e3);
                let ok = match p.kind {
                    Kind::RadiusMm => {
                        let Shape::Sphere { radius } = row.shape else {
                            return Err(invalid("a plane has no radius"));
                        };
                        resolved(radius, d)
                    }
                    Kind::ThicknessMm => {
                        if i + 1 == source.surfaces.len() {
                            return Err(invalid("the final gap is the detector compensator"));
                        }
                        resolved(row.gap, d)
                    }
                    Kind::Index => design
                        .systems
                        .iter()
                        .all(|s| resolved(s.surfaces()[i].n_after, half_step)),
                };
                if !ok {
                    return Err(invalid("unresolvable finite-difference step"));
                }
                Ok(i)
            })
            .collect()
    }
}

fn resolved(base: f64, delta: f64) -> bool {
    let a = base - delta;
    let b = base + delta;
    a < base && b > base && a.is_finite() && b.is_finite()
}

struct Evaluation<'a> {
    base: &'a Design,
    plan: &'a Plan,
    rows: Vec<usize>,
    cancel: &'a AtomicBool,
}

impl Reading {
    fn failed(reason: String) -> Self {
        Self {
            rms_um: None,
            gap_mm: None,
            failure: Some(reason),
        }
    }

    /// Keep a failed focus solve distinct from a failed fixed-gap reading.
    fn trace(design: &Design, cancel: &AtomicBool) -> Result<(Self, Result<f64, String>), String> {
        let report = design.compare(cancel).map_err(|e| e.to_string())?;
        for (i, field) in report.fields.iter().enumerate() {
            for (j, line) in field.lines.iter().enumerate() {
                if line.valid_flux != 1. {
                    return Err(format!(
                        "field {}, line {}: blocked or unresolved area rays",
                        i + 1,
                        j + 1
                    ));
                }
            }
            if let Some(warning) = probe_warning(&field.lines) {
                return Err(format!("field {}: {warning}", i + 1));
            }
        }
        let rms_um = report.rms_radius_m.ok_or("unresolved RMS")? * 1e6;
        let gap_mm = design.gap_m() * 1e3;
        if !rms_um.is_finite() || !gap_mm.is_finite() {
            return Err("unresolved RMS or gap scale".into());
        }
        let focus = report
            .common_gap_m
            .map_err(|e| e.to_string())
            .and_then(|gap| {
                gap.ok_or_else(|| "no unique forward RMS minimum clear of the optics".to_owned())
            });
        Ok((
            Self {
                rms_um: Some(rms_um),
                gap_mm: Some(gap_mm),
                failure: None,
            },
            focus,
        ))
    }
}

impl Evaluation<'_> {
    // Confine the compiled tables carrying synthetic index offsets to this
    // trace. No fabricated glass is stored in or exported as a pinned record.
    fn perturb(&self, offsets: &[f64]) -> Result<Design, String> {
        let mut p = self.base.prescription().clone();
        let mut shifts = vec![0.; p.surfaces.len()];
        for ((error, &i), &x) in self.plan.errors.iter().zip(&self.rows).zip(offsets) {
            let row = &mut p.surfaces[i];
            let delta = x / (p.units.length.metres() * 1e3);
            match error.kind {
                Kind::RadiusMm => {
                    let Shape::Sphere { radius } = &mut row.shape else {
                        unreachable!()
                    };
                    if radius.is_sign_positive() != (*radius + delta).is_sign_positive() {
                        return Err(format!("{}: radius changed sign", row.id));
                    }
                    *radius += delta;
                }
                Kind::ThicknessMm => row.gap += delta,
                Kind::Index => shifts[i] = x,
            }
        }
        let mut d = Design::compile(p, self.base.revision()).map_err(|e| e.to_string())?;
        for system in &mut d.systems {
            let indices: Vec<_> = system
                .surfaces()
                .iter()
                .zip(&shifts)
                .map(|(s, x)| s.n_after + x)
                .collect();
            *system = system
                .with_indices(&indices)
                .map_err(|e| format!("surface {}: {}", e.surface + 1, e.reason))?;
        }
        Ok(d)
    }

    fn measure(&self, offsets: &[f64]) -> Result<(Reading, Reading), String> {
        let d = self.perturb(offsets)?;
        let (fixed, focus) = Reading::trace(&d, self.cancel)?;
        let travel = self.plan.travel_mm * 1e-3;
        if travel == 0. {
            return Ok((fixed.clone(), fixed));
        }
        let compensated = focus
            .and_then(|best| {
                let gap = best.clamp(d.gap_m() - travel, d.gap_m() + travel);
                let mut moved = d
                    .trial_detector(gap, d.revision())
                    .map_err(|e| e.to_string())?;
                // Compiling the moved detector re-resolves nominal glass. Carry
                // over the perturbed indices on the unchanged optical geometry.
                moved.systems = d.systems;
                Reading::trace(&moved, self.cancel).map(|(r, _)| r)
            })
            .unwrap_or_else(Reading::failed);
        Ok((fixed, compensated))
    }

    fn trial(&self, offsets: Vec<f64>) -> Result<Trial, Error> {
        check(self.cancel)?;
        let (fixed, compensated) = self.measure(&offsets).unwrap_or_else(|e| {
            let failure = Reading::failed(e);
            (failure.clone(), failure)
        });
        check(self.cancel)?;
        Ok(Trial {
            offsets,
            fixed,
            compensated,
        })
    }

    fn sensitivity(&self, index: usize) -> Result<Sensitivity, Error> {
        let step = self.plan.errors[index].half_width / 8.;
        let sample = |x| {
            let mut offsets = vec![0.; self.rows.len()];
            offsets[index] = x;
            self.trial(offsets)
        };
        let points = [
            sample(-step)?,
            sample(step)?,
            sample(-step / 2.)?,
            sample(step / 2.)?,
        ];
        Ok(Sensitivity {
            step,
            fixed: Slope::estimate(&points, step, |t| &t.fixed),
            compensated: Slope::estimate(&points, step, |t| &t.compensated),
        })
    }
}

fn check(cancel: &AtomicBool) -> Result<(), Error> {
    if cancel.load(Ordering::Relaxed) {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}

/// Trace one nominal design, two central-difference steps per tolerance,
/// and the complete seeded sequence. Trial failures are never redrawn.
/// Cancellation or an invalid nominal configuration returns no report.
pub fn run(design: &Design, plan: &Plan, cancel: &AtomicBool) -> Result<Report, Error> {
    check(cancel)?;
    let eval = Evaluation {
        base: design,
        plan,
        rows: plan.resolve(design)?,
        cancel,
    };
    let nominal = eval.trial(vec![0.; plan.errors.len()])?;
    if let Some(reason) = nominal
        .fixed
        .failure
        .as_ref()
        .or(nominal.compensated.failure.as_ref())
    {
        return Err(Error::Invalid(format!("nominal design: {reason}")));
    }
    let sensitivities = (0..plan.errors.len())
        .map(|i| eval.sensitivity(i))
        .collect::<Result<Vec<_>, _>>()?;
    let mut rng = Stream(u64::from(plan.seed));
    let mut trials = Vec::with_capacity(plan.trials);
    for _ in 0..plan.trials {
        let offsets = plan.errors.iter().map(|p| rng.draw(p)).collect();
        trials.push(eval.trial(offsets)?);
    }
    let fixed = Summary::measure(plan, &trials, &sensitivities, |t| &t.fixed, |s| &s.fixed);
    let compensated = Summary::measure(
        plan,
        &trials,
        &sensitivities,
        |t| &t.compensated,
        |s| &s.compensated,
    );
    check(cancel)?;
    Ok(Report {
        nominal,
        sensitivities,
        trials,
        fixed,
        compensated,
    })
}
