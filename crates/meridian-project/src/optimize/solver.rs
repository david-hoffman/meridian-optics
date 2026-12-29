//! Work in coordinates scaled by the user's physical perturbation lengths.
//! Solve the augmented damped least-squares system by Givens rotations
//! without squaring the condition number in normal equations.
use super::{
    Error, Plan, Step, check,
    evaluate::{Evaluation, Search},
};

type Matrix = Vec<Vec<f64>>;

impl Search<'_> {
    // Each row holds an operand, each column a scaled free parameter.
    // Use a centered secant, or the valid side at a constraint boundary.
    fn jacobian(&mut self, at: &Evaluation, refinement: f64) -> Result<Matrix, Error> {
        let mut x = at.state.values_mm.clone();
        let mut rows = vec![vec![0.; x.len()]; at.residuals.len()];
        for (j, v) in self.plan.variables.iter().enumerate() {
            let center = x[j];
            let h = v.step_mm() * refinement;
            let mut diff = |step| -> Result<Option<Evaluation>, Error> {
                x[j] = center + step;
                if !(v.min_mm..=v.max_mm).contains(&x[j]) || x[j] == center {
                    return Ok(None);
                }
                match self.evaluate(Some(&x)) {
                    Ok(e) => Ok(Some(e)),
                    Err(Error::Cancelled) => Err(Error::Cancelled),
                    Err(Error::Invalid(_)) => Ok(None),
                }
            };
            let lower = diff(-h)?;
            let upper = diff(h)?;
            x[j] = center;
            let lo = lower.as_ref().unwrap_or(at);
            let hi = upper.as_ref().unwrap_or(at);
            let span = (hi.state.values_mm[j] - lo.state.values_mm[j]) / v.scale_mm;
            if !span.is_normal() || span <= 0. {
                return Err(Error::Invalid(format!(
                    "no feasible difference for {} {:?}",
                    v.parameter.surface, v.parameter.kind
                )));
            }
            for (i, row) in rows.iter_mut().enumerate() {
                row[j] = (hi.residuals[i] - lo.residuals[i]) / span;
                if !row[j].is_finite() {
                    return Err(Error::Invalid("derivative overflow".into()));
                }
            }
        }
        Ok(rows)
    }

    pub fn minimize(
        &mut self,
        mut best: Evaluation,
    ) -> Result<(Evaluation, Vec<Step>, String), Error> {
        let mut history = vec![];
        let mut damping: f64 = 0.01;
        let mut status = "iteration limit";
        let mut cached = None;
        for iteration in 1..=self.plan.iterations {
            check(self.cancel)?;
            let jac = match cached.take() {
                Some(j) => j,
                None => self.jacobian(&best, 1.)?,
            };
            let next = bounded_step(self.plan, &best, &jac, damping)?;
            let x = &best.state.values_mm;
            let step: Vec<_> = next
                .iter()
                .zip(x)
                .zip(&self.plan.variables)
                .map(|((a, b), v)| (a - b) / v.scale_mm)
                .collect();
            if step.iter().all(|dx| dx.abs() <= 1e-9) {
                status = "scaled step limit";
                break;
            }
            let predicted = best.state.merit
                - jac
                    .iter()
                    .zip(&best.residuals)
                    .map(|(row, r)| {
                        let new_r = r + row.iter().zip(&step).map(|(g, s)| g * s).sum::<f64>();
                        new_r.powi(2)
                    })
                    .sum::<f64>();
            let previous = best.state.merit;
            let reason = match self.evaluate(Some(&next)) {
                Ok(candidate) if candidate.state.merit < previous => {
                    best = candidate;
                    None
                }
                Ok(_) => Some("no decrease".into()),
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                Err(Error::Invalid(reason)) => Some(reason),
            };
            let accepted = reason.is_none();
            history.push(Step {
                iteration,
                merit: best.state.merit,
                values_mm: best.state.values_mm.clone(),
                damping,
                accepted,
                reason,
            });
            if accepted {
                let improvement = previous - best.state.merit;
                if improvement <= previous * 1e-13 || best.state.merit == 0. {
                    status = "merit limit";
                    break;
                }
                if improvement > 0.75 * predicted {
                    damping = (damping / 3.).max(1e-15);
                } else if improvement < 0.25 * predicted {
                    damping *= 2.;
                }
            } else {
                cached = Some(jac);
                damping *= 4.;
            }
        }
        Ok((best, history, status.into()))
    }
}

fn solve(mut a: Matrix, mut rhs: Vec<f64>, damping: f64) -> Result<Vec<f64>, Error> {
    let n = a[0].len();
    for i in 0..n {
        let mut row = vec![0.; n];
        row[i] = damping.sqrt();
        a.push(row);
        rhs.push(0.);
    }
    for i in 0..n {
        for j in i + 1..a.len() {
            let (u, v) = (a[i][i], a[j][i]);
            if v == 0. {
                continue;
            }
            let norm = u.hypot(v);
            let (c, s) = (u / norm, v / norm);
            for k in i..n {
                let (p, q) = (a[i][k], a[j][k]);
                a[i][k] = c * p + s * q;
                a[j][k] = c * q - s * p;
            }
            let (p, q) = (rhs[i], rhs[j]);
            rhs[i] = c * p + s * q;
            rhs[j] = c * q - s * p;
        }
    }
    let mut step = vec![0.; n];
    for i in (0..n).rev() {
        let offset = (i + 1..n).map(|k| a[i][k] * step[k]).sum::<f64>();
        step[i] = (rhs[i] - offset) / a[i][i];
        if !step[i].is_finite() {
            return Err(Error::Invalid(
                "unresolved least-squares system, check scales".into(),
            ));
        }
    }
    Ok(step)
}

// Freeze the first bound encountered along a step and refit the remaining
// coordinates. Reset the active set at every new nonlinear iteration.
fn bounded_step(
    plan: &Plan,
    at: &Evaluation,
    jac: &Matrix,
    damping: f64,
) -> Result<Vec<f64>, Error> {
    let x = &at.state.values_mm;
    let mut target = x.clone();
    let mut free: Vec<_> = (0..x.len()).collect();
    while !free.is_empty() {
        let mut rhs = vec![];
        let mut rows = vec![];
        for (row, &r) in jac.iter().zip(&at.residuals) {
            rows.push(free.iter().map(|&j| row[j]).collect());
            rhs.push(
                -r - row
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| !free.contains(j))
                    .map(|(j, g)| g * ((target[j] - x[j]) / plan.variables[j].scale_mm))
                    .sum::<f64>(),
            );
        }
        let step = solve(rows, rhs, damping)?;
        let mut first = None;
        let mut fraction = 1.;
        for (&j, s) in free.iter().zip(step) {
            let v = &plan.variables[j];
            let dx = s * v.scale_mm;
            let trial = x[j] + dx;
            target[j] = trial.clamp(v.min_mm, v.max_mm);
            if trial != target[j] {
                let rel = (target[j] - x[j]) / dx;
                if rel <= fraction {
                    fraction = rel;
                    first = Some(j);
                }
            }
        }
        let Some(hit) = first else {
            break;
        };
        free.retain(|&j| j != hit);
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Design;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn damped_step_remains_finite_for_dependent_variables() {
        // min (x + 2y - 3)^2 + (2x + 4y - 6)^2 + x² + y².
        // The minimum lies along (1,2), with coefficient 15/(25+1).
        let s = solve(vec![vec![1., 2.], vec![2., 4.]], vec![3., 6.], 1.).unwrap();
        assert!((s[0] - 15. / 26.).abs() < 1e-14);
        assert!((s[1] - 30. / 26.).abs() < 1e-14);
    }

    #[test]
    fn singlet_derivative_converges_to_the_analytic_focus_slope() {
        let d = Design::load(include_str!("../../../../examples/singlet.json"), 4).unwrap();
        let plan = Plan::load(include_str!("../../../../examples/design/focus.json")).unwrap();
        let cancel = AtomicBool::new(false);
        let mut search = Search {
            source: &d,
            plan: &plan,
            order: vec![],
            evaluations: 0,
            cancel: &cancel,
        };
        let initial = search.evaluate(None).unwrap();
        let best = d.analyze(&[], &cancel).unwrap().report.spot.best.unwrap();
        // R(g)² = R(g*)² + A (g-g*)², hence
        // dR/dg = (R(g)²-R(g*)²)/(R(g)(g-g*)). Convert to the
        // derivative of the residual with respect to scaled coordinates.
        let rms = initial.state.rms_um;
        let exact = (rms.powi(2) - (best.rms_radius_m * 1e6).powi(2))
            / (rms * (initial.state.gap_mm - best.gap_m * 1e3))
            * (plan.variables[0].scale_mm / plan.operands[0].scale);
        let mut error = |factor| (search.jacobian(&initial, factor).unwrap()[0][0] - exact).abs();
        // Halving the baseline centered step quarters its leading O(h²)
        // truncation error. The 1e-8 absolute limit leaves room for
        // subtraction roundoff in this dimensionless derivative.
        let coarse = error(1.);
        let fine = error(0.5);
        assert!(coarse < 1e-8 && fine < 0.4 * coarse, "{coarse} {fine}");
        cancel.store(true, Ordering::Relaxed);
        assert_eq!(search.jacobian(&initial, 1.).unwrap_err(), Error::Cancelled);
    }
}
