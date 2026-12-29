use super::{Error, Kind, Metric, Parameter, Plan, Solve};
use crate::{
    Design,
    schema::{Prescription, Shape},
};

fn invalid(reason: impl Into<String>) -> Error {
    Error::Invalid(reason.into())
}

fn bounds(kind: Kind, lo: f64, hi: f64) -> Result<(), Error> {
    if lo >= hi || !(hi - lo).is_normal() || !(lo > 0. || (kind == Kind::Radius && hi < 0.)) {
        return Err(invalid(
            "bounds must increase, preserve radius sign and keep gaps positive",
        ));
    }
    Ok(())
}

impl Parameter {
    fn row(&self, p: &Prescription) -> Result<usize, Error> {
        p.surfaces
            .iter()
            .position(|s| s.id == self.surface)
            .ok_or_else(|| invalid(format!("unknown surface {}", self.surface)))
    }

    pub(super) fn get(&self, p: &Prescription) -> Result<f64, Error> {
        let s = &p.surfaces[self.row(p)?];
        let x = match self.kind {
            Kind::Gap => s.gap,
            Kind::Radius => match s.shape {
                Shape::Sphere { radius } => radius,
                Shape::Plane {} => {
                    return Err(invalid(format!("{} has no finite radius", self.surface)));
                }
            },
        };
        let mm = x * (p.units.length.metres() * 1e3);
        if !mm.is_normal() {
            return Err(invalid("unresolved length in mm"));
        }
        Ok(mm)
    }

    fn set(&self, p: &mut Prescription, mm: f64) -> Result<(), Error> {
        let i = self.row(p)?;
        let x = mm / (p.units.length.metres() * 1e3);
        match self.kind {
            Kind::Gap => p.surfaces[i].gap = x,
            Kind::Radius => p.surfaces[i].shape = Shape::Sphere { radius: x },
        }
        Ok(())
    }

    fn within(&self, mm: f64, lo: f64, hi: f64) -> Result<(), Error> {
        if !(lo..=hi).contains(&mm) {
            return Err(invalid(format!(
                "{} {:?} must be within [{lo}, {hi}] mm",
                self.surface, self.kind
            )));
        }
        Ok(())
    }
}

impl Plan {
    /// Load named objects only. Deserialize the original text separately so
    /// a duplicate property cannot be hidden by JSON map construction.
    pub fn load(text: &str) -> Result<Self, Error> {
        if text.len() > crate::MAX_BYTES {
            return Err(invalid("plan exceeds 8 MiB"));
        }
        let json: serde_json::Value =
            serde_json::from_str(text).map_err(|e| invalid(e.to_string()))?;
        if !json.is_object() || !(json["solve"].is_null() || json["solve"]["kind"].is_string()) {
            return Err(invalid("expected a named plan and detector solve"));
        }
        for key in ["variables", "pickups", "operands"] {
            if let Some(items) = json[key].as_array() {
                for item in items {
                    if !item.is_object()
                        || (key == "operands" && !item["metric"].is_string())
                        || (key != "operands" && !item["parameter"]["kind"].is_string())
                        || (key == "pickups" && !item["source"]["kind"].is_string())
                    {
                        return Err(invalid(format!("expected named objects in {key}")));
                    }
                }
            }
        }
        serde_json::from_str(text).map_err(|e| invalid(e.to_string()))
    }

    /// A target has exactly one writer. A solve depends on the complete
    /// lens, so a pickup using the solved detector would close a cycle.
    pub(super) fn validate(&self, design: &Design) -> Result<Vec<usize>, Error> {
        let p = design.prescription();
        if !(1..=16).contains(&self.variables.len())
            || self.pickups.len() > 64
            || !(1..=64).contains(&self.operands.len())
            || !(1..=100).contains(&self.iterations)
        {
            return Err(invalid(
                "expected 1–16 variables, 0–64 pickups, 1–64 operands and 1–100 attempts",
            ));
        }
        if p.analysis.rings < 2 {
            return Err(invalid("use at least two pupil rings for optimization"));
        }
        let solved = |param: &Parameter| {
            self.solve.is_some()
                && param.kind == Kind::Gap
                && param.surface == p.surfaces.last().unwrap().id
        };
        let mut assigned = vec![];
        for param in self
            .variables
            .iter()
            .map(|v| &v.parameter)
            .chain(self.pickups.iter().map(|k| &k.parameter))
        {
            if solved(param) || assigned.contains(&param) {
                return Err(invalid(format!(
                    "duplicate assignment to {} {:?}",
                    param.surface, param.kind
                )));
            }
            param.get(p)?;
            assigned.push(param);
        }
        if let Some(Solve { min_mm, max_mm, .. }) = self.solve {
            bounds(Kind::Gap, min_mm, max_mm)?;
        }
        for v in &self.variables {
            bounds(v.parameter.kind, v.min_mm, v.max_mm)?;
            let x = v.parameter.get(p)?;
            v.parameter.within(x, v.min_mm, v.max_mm)?;
            // The normalized interval and a small finite difference must
            // be resolvable in both mm and the scaled coordinates.
            let span = (v.max_mm - v.min_mm) / v.scale_mm;
            if !(1e-6..=1e6).contains(&span)
                || !(v.scale_mm * 1e-4).is_normal()
                || x + v.step_mm() == x
                || x - v.step_mm() == x
            {
                return Err(invalid(format!(
                    "invalid or unresolved scale for {}",
                    v.parameter.surface
                )));
            }
        }
        for op in &self.operands {
            let fields = design.imaging().map_or(1, |s| s.fields.len());
            let valid_field = match (op.metric, op.field) {
                (Metric::FieldRmsUm, Some(index)) => index < fields,
                (Metric::FieldRmsUm, None) | (_, Some(_)) => false,
                _ => true,
            };
            if !valid_field {
                return Err(invalid(
                    "only field_rms_um requires a valid zero-based field",
                ));
            }
            if !op.target.is_finite()
                || op.scale <= 0.
                || !op.scale.is_normal()
                || op.weight <= 0.
                || !op.weight.is_normal()
                || !(op.weight.sqrt() / op.scale).powi(2).is_normal()
            {
                return Err(invalid(
                    "expected a finite target and resolvable, positive operand scale and weight",
                ));
            }
        }
        for link in &self.pickups {
            link.source.get(p)?;
            if solved(&link.source) {
                return Err(invalid("pickup cycle through detector solve"));
            }
            bounds(link.parameter.kind, link.min_mm, link.max_mm)?;
            if !link.factor.is_finite() || !link.offset_mm.is_finite() {
                return Err(invalid("non-finite pickup factor or offset"));
            }
        }
        let mut order = Vec::new();
        while order.len() < self.pickups.len() {
            let next =
                self.pickups.iter().enumerate().position(|(i, link)| {
                    !order.contains(&i)
                        && self.pickups.iter().enumerate().all(|(j, source)| {
                            source.parameter != link.source || order.contains(&j)
                        })
                });
            order.push(next.ok_or_else(|| invalid("pickup cycle"))?);
        }
        Ok(order)
    }

    pub(super) fn coords(&self, d: &Design) -> Result<Vec<f64>, Error> {
        self.variables
            .iter()
            .map(|var| var.parameter.get(d.prescription()))
            .collect()
    }

    pub(super) fn apply(
        &self,
        d: &Design,
        order: &[usize],
        mm: &[f64],
        revision: u64,
    ) -> Result<Design, Error> {
        let mut p = d.prescription().clone();
        for (var, &x) in self.variables.iter().zip(mm) {
            var.parameter.within(x, var.min_mm, var.max_mm)?;
            var.parameter.set(&mut p, x)?;
        }
        for &i in order {
            let link = &self.pickups[i];
            let x = link.source.get(&p)?.mul_add(link.factor, link.offset_mm);
            link.parameter.within(x, link.min_mm, link.max_mm)?;
            link.parameter.set(&mut p, x)?;
        }
        Design::compile(p, revision).map_err(|e| invalid(e.to_string()))
    }
}

impl super::Variable {
    pub(super) fn step_mm(&self) -> f64 {
        (self.scale_mm * 1e-4).min((self.max_mm - self.min_mm) * 0.1)
    }
}
