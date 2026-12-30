//! P04. Run the same immutable 1.1 jobs as the CLI, with a separate
//! receiver per run. Only an explicit Apply changes the studio lens.
mod panels;
mod report;
#[cfg(test)]
mod tests;

use eframe::egui::{self, Ui};
use meridian_project::{
    optimize as opt,
    studio::{Document, Lens},
    tolerance as tol,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Optimize,
    Tolerance,
}

#[derive(Clone, Copy, PartialEq)]
enum Detector {
    Manual,
    Rms,
    Paraxial,
}

#[derive(Clone, PartialEq)]
struct Parameter {
    surface: String,
    kind: tol::Kind,
    detector: bool,
    base: f64,
    vary: bool,
    bounds: [f64; 2],
    perturb: bool,
    half_width: f64,
}

impl Parameter {
    fn variable(&self, detector: Detector) -> Option<opt::Variable> {
        if !self.vary || (self.detector && detector != Detector::Manual) {
            return None;
        }
        let kind = match self.kind {
            tol::Kind::Index => return None,
            tol::Kind::RadiusMm => opt::Kind::Radius,
            tol::Kind::ThicknessMm => opt::Kind::Gap,
        };
        Some(opt::Variable {
            parameter: opt::Parameter {
                surface: self.surface.clone(),
                kind,
            },
            min_mm: self.bounds[0],
            max_mm: self.bounds[1],
            scale_mm: (self.bounds[1] - self.bounds[0]) / 4.,
        })
    }

    fn label(&self) -> String {
        let kind = match self.kind {
            tol::Kind::Index => "index",
            tol::Kind::RadiusMm => "radius",
            tol::Kind::ThicknessMm if self.detector => "detector",
            tol::Kind::ThicknessMm => "gap",
        };
        format!("{} {kind}", self.surface)
    }
}

#[derive(Clone, PartialEq)]
struct Goal {
    enabled: bool,
    metric: opt::Metric,
    target: f64,
    scale: f64,
    weight: f64,
}

#[derive(Clone, PartialEq)]
struct Settings {
    mode: Mode,
    parameters: Vec<Parameter>,
    detector: Detector,
    focus: [f64; 2],
    goals: [Goal; 4],
    iterations: usize,
    trials: usize,
    seed: u32,
    limit_um: f64,
    travel_mm: f64,
}

impl Settings {
    fn new(doc: &Document) -> Self {
        let rows = &doc.lens.rows;
        let mut parameters = Vec::new();
        let mut first = true;
        for (i, row) in rows.iter().enumerate() {
            let mut add = |kind, base: f64, vary, perturb, half_width| {
                let margin = base.abs() / 5.;
                parameters.push(Parameter {
                    surface: format!("s{}", i + 1),
                    kind,
                    detector: kind == tol::Kind::ThicknessMm && i + 1 == rows.len(),
                    base,
                    vary,
                    bounds: [base - margin, base + margin],
                    perturb,
                    half_width,
                });
            };
            if row.radius != 0. {
                add(tol::Kind::RadiusMm, row.radius, first, first, 0.05);
                first = false;
            }
            let glass = row
                .index(doc.lens.lines[doc.line][0])
                .ok()
                .filter(|n| *n > 1.);
            add(
                tol::Kind::ThicknessMm,
                row.gap,
                false,
                glass.is_some() && i + 1 < rows.len(),
                0.02,
            );
            if let Some(n) = glass {
                add(tol::Kind::Index, n, false, true, 0.0002);
            }
        }
        let gap = rows.last().unwrap().gap;
        let goal = |metric, target, scale| Goal {
            enabled: metric == opt::Metric::RmsUm,
            metric,
            target,
            scale,
            weight: 1.,
        };
        Self {
            mode: Mode::Optimize,
            parameters,
            detector: Detector::Rms,
            focus: [gap * 0.1, gap * 3.],
            goals: [
                goal(opt::Metric::RmsUm, 0., 20.),
                goal(opt::Metric::FieldRmsUm, 0., 20.),
                goal(opt::Metric::EflMm, 100., 1.),
                goal(opt::Metric::AxialColorUm, 0., 100.),
            ],
            iterations: 8,
            trials: 32,
            seed: 20261229,
            limit_um: 5.,
            travel_mm: 0.15,
        }
    }

    fn optimization(&self, field: usize) -> opt::Plan {
        let solve = match self.detector {
            Detector::Manual => None,
            Detector::Rms => Some(opt::Focus::Rms),
            Detector::Paraxial => Some(opt::Focus::Paraxial),
        }
        .map(|kind| opt::Solve {
            kind,
            min_mm: self.focus[0],
            max_mm: self.focus[1],
        });
        opt::Plan {
            variables: self
                .parameters
                .iter()
                .filter_map(|p| p.variable(self.detector))
                .collect(),
            pickups: vec![],
            solve,
            operands: self
                .goals
                .iter()
                .filter(|g| g.enabled)
                .map(|g| opt::Operand {
                    metric: g.metric,
                    field: (g.metric == opt::Metric::FieldRmsUm).then_some(field),
                    target: g.target,
                    scale: g.scale,
                    weight: g.weight,
                })
                .collect(),
            iterations: self.iterations,
        }
    }

    fn tolerance(&self) -> tol::Plan {
        tol::Plan {
            seed: self.seed,
            trials: self.trials,
            limit_um: self.limit_um,
            travel_mm: self.travel_mm,
            errors: self
                .parameters
                .iter()
                .filter(|p| p.perturb && !p.detector)
                .map(|p| tol::Perturbation {
                    surface: p.surface.clone(),
                    kind: p.kind,
                    half_width: p.half_width,
                })
                .collect(),
        }
    }

    fn run(&self, doc: &Document, cancel: &AtomicBool) -> Result<Output, String> {
        let design = doc.design()?;
        match self.mode {
            Mode::Optimize => {
                let out = opt::run(&design, &self.optimization(doc.field), cancel)
                    .map_err(|e| e.to_string())?;
                // Preserve original names, weights, glass labels and wavelengths exactly.
                let mut candidate = doc.lens.clone();
                let updated = Document::from_design(&out.candidate)?;
                for (target, row) in candidate.rows.iter_mut().zip(updated.lens.rows) {
                    target.radius = row.radius;
                    target.gap = row.gap;
                }
                Ok(Output::Optimization(Box::new(out.report), candidate))
            }
            Mode::Tolerance => tol::run(&design, &self.tolerance(), cancel)
                .map(|r| Output::Tolerance(Box::new(r)))
                .map_err(|e| e.to_string()),
        }
    }
}

enum Output {
    Optimization(Box<opt::Report>, Lens),
    Tolerance(Box<tol::Report>),
}

struct Job {
    cancel: Arc<AtomicBool>,
    rx: mpsc::Receiver<Result<Output, String>>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

struct Session {
    doc: Document,
    settings: Settings,
    job: Option<Job>,
    result: Option<Result<Output, String>>,
}

impl Session {
    fn start(&mut self, ctx: egui::Context) {
        self.result = None;
        let doc = self.doc.clone();
        let settings = self.settings.clone();
        let (tx, rx) = mpsc::sync_channel(1);
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        match std::thread::Builder::new()
            .name("design-controls".into())
            .spawn(move || {
                let _ = tx.send(settings.run(&doc, &flag));
                ctx.request_repaint();
            }) {
            Ok(_) => self.job = Some(Job { cancel, rx }),
            Err(e) => self.result = Some(Err(e.to_string())),
        }
    }

    fn poll(&mut self) {
        if let Some(job) = &self.job {
            self.result = Some(match job.rx.try_recv() {
                Ok(result) => result,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => Err("Design worker stopped".into()),
            });
            self.job = None;
        }
    }

    fn clear(&mut self) {
        self.job = None;
        self.result = None;
    }

    fn apply(&mut self, lens: &mut Lens) {
        if let Some(Ok(Output::Optimization(report, candidate))) = &self.result
            && *lens == self.doc.lens
            && report.best.merit < report.original.merit
        {
            *lens = candidate.clone();
        }
        self.clear();
    }
}

#[derive(Default)]
pub(super) struct State(Option<Session>);

impl State {
    fn session(&mut self, lens: &Lens, field: usize, line: usize) -> Result<&mut Session, String> {
        if self
            .0
            .as_ref()
            .is_some_and(|s| s.doc.field != field || s.doc.line != line || s.doc.lens != *lens)
        {
            self.0 = None;
        }
        if self.0.is_none() {
            let doc = Document {
                lens: lens.clone(),
                field,
                line,
            };
            doc.design()?;
            if field >= lens.fields.len() || line >= lens.lines.len() {
                return Err("Select a field and a line".into());
            }
            self.0 = Some(Session {
                settings: Settings::new(&doc),
                doc,
                job: None,
                result: None,
            });
        }
        Ok(self.0.as_mut().unwrap())
    }
}

pub(super) fn show(ui: &mut Ui, lens: &mut Lens, field: usize, line: usize, state: &mut State) {
    ui.heading("Design controls");
    let session = match state.session(lens, field, line) {
        Ok(s) => s,
        Err(e) => {
            ui.label(
                "Use an uncoated centered 1.1 lens with a planar front stop for off-axis fields.",
            );
            ui.colored_label(ui.visuals().error_fg_color, e);
            return;
        }
    };
    session.poll();
    panels::show(ui, session, lens);
}
