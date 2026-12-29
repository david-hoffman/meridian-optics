//! Compile each trial from the original, solve (if requested), then
//! retrace at the actual stored detector. Never optimize by losing rays.
use super::{Error, Focus, Metric, Plan, State, check};
use crate::{Design, comparison::probe_warning, job::JobError};
use meridian_core::first_order::FocalData;
use std::sync::atomic::AtomicBool;

struct Reading {
    rms_m: f64,
    fields_m: Vec<f64>,
    focal: Option<FocalData>,
    axial_color_m: Option<f64>,
    rms_gap_m: Option<f64>,
    rays: usize,
}

fn read(design: &Design, cancel: &AtomicBool) -> Result<Reading, JobError> {
    if let Some(config) = design.imaging() {
        let r = design.compare(cancel)?;
        let mut fields_m = Vec::with_capacity(r.fields.len());
        let mut rays = 0;
        for (i, f) in r.fields.iter().enumerate() {
            for (j, l) in f.lines.iter().enumerate() {
                if l.valid_flux != 1. || l.chief.sensor_m.is_none() {
                    return Err(format!("field {i} line {j} has a lost or unresolved ray").into());
                }
                rays += l.samples.len();
            }
            if let Some(warning) = probe_warning(&f.lines) {
                return Err(format!("field {i}: {warning}").into());
            }
            fields_m.push(
                f.combined
                    .and_then(|a| a.spot.current)
                    .ok_or("missing field spot")?
                    .rms_radius_m,
            );
        }
        Ok(Reading {
            rms_m: r.rms_radius_m.ok_or("missing weighted RMS")?,
            fields_m,
            focal: r.first_order[config.reference_line].focal,
            axial_color_m: r.axial_color_m,
            rms_gap_m: r.common_gap_m.ok().flatten(),
            rays,
        })
    } else {
        let r = design.analyze(&[], cancel)?.report;
        r.require_resolved()?;
        let grid = design.prescription().analysis;
        let rays = grid.rings * grid.azimuths;
        if r.spot.transmitted != rays {
            return Err("optimization requires every launch ray to transmit".into());
        }
        let rms_m = r.spot.current.ok_or("missing RMS radius")?.rms_radius_m;
        Ok(Reading {
            rms_m,
            fields_m: vec![rms_m],
            focal: r.first_order.focal,
            axial_color_m: None,
            rms_gap_m: r.spot.best.map(|s| s.gap_m),
            rays,
        })
    }
}

pub(super) struct Evaluation {
    pub design: Design,
    pub state: State,
    pub residuals: Vec<f64>,
}

pub(super) struct Search<'a> {
    pub plan: &'a Plan,
    pub source: &'a Design,
    pub order: Vec<usize>,
    pub cancel: &'a AtomicBool,
    pub evaluations: usize,
}

impl Search<'_> {
    pub fn evaluate(&mut self, coords: Option<&[f64]>) -> Result<Evaluation, Error> {
        check(self.cancel)?;
        self.evaluations += 1;
        let mut design = match coords {
            None => self.source.clone(),
            Some(mm) => {
                let revision = self
                    .source
                    .revision()
                    .checked_add(self.evaluations as u64 - 1)
                    .ok_or_else(|| Error::Invalid("revision overflow".into()))?;
                self.plan.apply(self.source, &self.order, mm, revision)?
            }
        };
        let trace = |d: &Design| {
            let result = read(d, self.cancel);
            check(self.cancel)?;
            result.map_err(|e| Error::Invalid(e.to_string()))
        };
        let mut r = trace(&design)?;
        if let Some(solve) = self.plan.solve.filter(|_| coords.is_some()) {
            let gap = match solve.kind {
                Focus::Rms => r.rms_gap_m,
                Focus::Paraxial => r.focal.map(|f| f.bfl_m),
            }
            .ok_or_else(|| Error::Invalid("no unique forward detector solve".into()))?;
            if !(solve.min_mm..=solve.max_mm).contains(&(gap * 1e3)) {
                return Err(Error::Invalid(
                    "detector solve outside specified gap bounds".into(),
                ));
            }
            design = design
                .trial_detector(gap, design.revision())
                .map_err(|e| Error::Invalid(e.to_string()))?;
            r = trace(&design)?;
        }
        let mut state = State {
            revision: design.revision(),
            gap_mm: design.gap_m() * 1e3,
            rms_um: r.rms_m * 1e6,
            fields_um: r.fields_m.into_iter().map(|x| x * 1e6).collect(),
            efl_mm: r.focal.map(|f| f.efl_m * 1e3),
            axial_color_um: r.axial_color_m.map(|x| x * 1e6),
            values_mm: self.plan.coords(&design)?,
            operands: Vec::new(),
            merit: 0.,
            rays: r.rays,
        };
        if !state.gap_mm.is_finite()
            || !state.rms_um.is_finite()
            || state
                .fields_um
                .iter()
                .chain(state.efl_mm.iter())
                .chain(state.axial_color_um.iter())
                .any(|n| !n.is_finite())
        {
            return Err(Error::Invalid(
                "optical result outside supported range".into(),
            ));
        }
        let mut residuals = Vec::with_capacity(self.plan.operands.len());
        for op in &self.plan.operands {
            let value = match op.metric {
                Metric::RmsUm => Some(state.rms_um),
                Metric::FieldRmsUm => Some(state.fields_um[op.field.unwrap()]),
                Metric::EflMm => state.efl_mm,
                Metric::AxialColorUm => state.axial_color_um,
            }
            .ok_or_else(|| Error::Invalid(format!("unavailable operand {:?}", op.metric)))?;
            let residual = (value - op.target) * (op.weight.sqrt() / op.scale);
            state.merit = residual.mul_add(residual, state.merit);
            state.operands.push(value);
            residuals.push(residual);
        }
        if !state.merit.is_finite() {
            return Err(Error::Invalid(
                "merit overflow, check operand scales".into(),
            ));
        }
        Ok(Evaluation {
            design,
            state,
            residuals,
        })
    }
}
