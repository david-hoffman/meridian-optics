//! Read-only imaging jobs, separate from the editable file and its recovery state.
//! One loader owns one comparison worker. Keep this pair for the application
//! lifetime and cancel the current request when leaving the study screen.
use crate::spectral_plot::{self, Spots};
use meridian_core::glass::Glass;
use meridian_project::{
    Design, DesignError,
    focus::FocusCriterion,
    job::JobError,
    saved_study::StudyView,
    schema::{FieldSpec, Prescription},
    storage::StudyInput,
    worker::{ComparisonWorker, ImagingSnapshot},
};
use std::{
    fmt, io,
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError},
    },
    thread,
};

#[derive(Clone)]
pub(crate) enum Source {
    Example(&'static str),
    File(PathBuf),
    /// Frozen, committed 1.0 design. Only an explicit editor command sets this.
    Lens(Arc<Design>),
    /// Replace the full ordered list together. The editor is never involved.
    Fields {
        base: Arc<Design>,
        fields: Vec<FieldSpec>,
    },
    /// The weights correspond to the original line order in the project.
    Spectrum {
        base: Arc<Design>,
        weights: Vec<f64>,
        reference: usize,
    },
    /// Keep only the design and scalar proposal, never an old ray report.
    Focus {
        base: Arc<Design>,
        criterion: FocusCriterion,
        gap_m: f64,
    },
    /// Frozen base and zero-based surface index. Retrying never reopens a file.
    Trial {
        base: Arc<Design>,
        surface: usize,
        glass: &'static Glass,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Phase {
    Loading,
    Comparing,
}

pub(crate) struct Study {
    snapshot: ImagingSnapshot,
    pub spots: Spots,
}

impl Study {
    pub fn prepare(
        snapshot: ImagingSnapshot,
        check: &dyn Fn() -> Result<(), JobError>,
    ) -> Result<Self, JobError> {
        let spots = spectral_plot::prepare(snapshot.report().clone(), check)?;
        Ok(Self { snapshot, spots })
    }

    pub fn design(&self) -> &Design {
        self.snapshot.design()
    }

    pub fn snapshot(&self) -> ImagingSnapshot {
        self.snapshot.clone()
    }
}

/// A plain project leaves the caller's pin policy intact. A saved record
/// replaces both roles and the selection, even when it contains no reference.
pub(crate) struct LoadedStudy {
    pub current: Study,
    pub saved: Option<Restored>,
}

pub(crate) struct Restored {
    pub reference: Option<Study>,
    pub view: StudyView,
}

#[derive(Debug)]
pub(crate) enum StudyError {
    Open(io::Error),
    Example(DesignError),
    Trial(JobError),
    Fields(JobError),
    Spectrum(JobError),
    Focus(JobError),
    WrongVersion,
    Reference(JobError),
    Comparison(JobError),
    Interrupted,
    Stopped,
}

impl fmt::Display for StudyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open(e) => write!(f, "Could not open the study. {e}"),
            Self::Example(e) => write!(f, "Could not load the example. {e}"),
            Self::Focus(e) => write!(f, "Could not focus the copy. {e}"),
            Self::Spectrum(e) => write!(f, "Could not trace this spectrum. {e}"),
            Self::Fields(e) => write!(f, "Could not trace these fields. {e}"),
            Self::Trial(e) => write!(f, "Could not prepare the glass trial. {e}"),
            Self::WrongVersion => f.write_str("Choose a version 1.1 imaging project. Open version 1.0 in the prescription editor."),
            Self::Reference(e) => write!(f, "Could not trace the saved reference. {e}"),
            Self::Comparison(e) => write!(f, "Comparison failed. {e}"),
            Self::Interrupted => f.write_str("Study loading was interrupted. Try again."),
            Self::Stopped => f.write_str("The study worker stopped. Restart the workbench to reopen studies."),
        }
    }
}

impl std::error::Error for StudyError {}

// Use the same comparison worker for both roles. The loader holds the
// reference privately until the current design has also succeeded.
enum Trace {
    Reference {
        current: Arc<Design>,
        selection: Restored,
    },
    Current(Option<Restored>),
    Focus,
}

// Use the same catalog check as the compiler. Converting an entered
// wavelength to metres and back can add spurious decimal digits.
fn trial_error(base: &Design, surface: usize, glass: &Glass, error: DesignError) -> StudyError {
    use meridian_core::glass::GlassError;
    use meridian_project::schema::WavelengthUnit;

    let input = base.prescription();
    for (i, line) in base.wavelengths().iter().enumerate() {
        if let Err(GlassError::OutOfRange { name, min_m, max_m }) = glass.index(line.value) {
            let unit = match input.units.wavelength {
                WavelengthUnit::M => "m",
                WavelengthUnit::Um => "µm",
                WavelengthUnit::Nm => "nm",
            };
            return StudyError::Trial(
                format!(
                    "S{} {name} supports {}–{} nm. Line {} is {} {unit}.",
                    surface + 1,
                    min_m * 1e9,
                    max_m * 1e9,
                    i + 1,
                    input.wavelengths[i].value
                )
                .into(),
            );
        }
    }
    StudyError::Trial(error.into())
}

// Revalidate totals, sampling limits and serialization on the loader.
fn compile_trial(base: &Design, trial: Prescription) -> Result<StudyInput, JobError> {
    let revision = base
        .revision()
        .checked_add(1)
        .ok_or("The design revision limit was reached.")?;
    Ok(StudyInput::Project(Arc::new(Design::compile(
        trial, revision,
    )?)))
}

fn load(source: Source) -> Result<(Arc<Design>, Trace), StudyError> {
    let input = match source {
        // Opening a 1.0 file still fails below. Only an in-memory lens
        // from the editor opts in to a checked copy on the CPU worker.
        Source::Lens(design) => return Ok((design, Trace::Current(None))),
        Source::Example(text) => StudyInput::Project(Arc::new(
            Design::load(text, 1).map_err(StudyError::Example)?,
        )),
        Source::Trial {
            base,
            surface,
            glass,
        } => {
            let row = base
                .prescription()
                .surfaces
                .get(surface)
                .ok_or_else(|| StudyError::Trial("Select a surface in this design.".into()))?;
            let revision = base.revision().checked_add(1).ok_or_else(|| {
                StudyError::Trial("The design revision limit was reached.".into())
            })?;
            let trial = base
                .trial_glass(&row.id, glass.name, glass.source_sha256, revision)
                .map_err(|e| trial_error(&base, surface, glass, e))?;
            StudyInput::Project(Arc::new(trial))
        }
        Source::Focus { base, gap_m, .. } => {
            if base.imaging().is_none() {
                return Err(StudyError::WrongVersion);
            }
            let revision = base.revision().checked_add(1).ok_or_else(|| {
                StudyError::Focus("The design revision limit was reached.".into())
            })?;
            let trial = base
                .trial_detector(gap_m, revision)
                .map_err(StudyError::Focus)?;
            return Ok((Arc::new(trial), Trace::Focus));
        }
        Source::Fields { base, fields } => {
            let mut trial = base.prescription().clone();
            trial
                .imaging
                .as_mut()
                .ok_or(StudyError::WrongVersion)?
                .fields = fields;
            compile_trial(&base, trial).map_err(StudyError::Fields)?
        }
        Source::Spectrum {
            base,
            weights,
            reference,
        } => {
            let mut trial = base.prescription().clone();
            if weights.len() != trial.wavelengths.len() {
                return Err(StudyError::Spectrum("Provide one weight per line.".into()));
            }
            for (line, weight) in trial.wavelengths.iter_mut().zip(weights) {
                line.weight = weight;
            }
            trial
                .imaging
                .as_mut()
                .ok_or(StudyError::WrongVersion)?
                .reference_line = reference;
            compile_trial(&base, trial).map_err(StudyError::Spectrum)?
        }
        Source::File(path) => StudyInput::open(path).map_err(StudyError::Open)?,
    };
    match input {
        StudyInput::Project(design) => {
            let version = design.prescription().schema;
            if (version.major, version.minor) != (1, 1) || design.imaging().is_none() {
                return Err(StudyError::WrongVersion);
            }
            Ok((design, Trace::Current(None)))
        }
        StudyInput::Saved(saved) => {
            let selection = Restored {
                reference: None,
                view: StudyView {
                    field: saved.field,
                    line: saved.line,
                    diagram: saved.diagram,
                },
            };
            Ok(match saved.reference {
                Some(reference) => (
                    reference,
                    Trace::Reference {
                        current: saved.current,
                        selection,
                    },
                ),
                None => (saved.current, Trace::Current(Some(selection))),
            })
        }
    }
}

enum Event {
    Comparing,
    Finished(Result<LoadedStudy, StudyError>),
}

enum Command {
    Open(Source, SyncSender<Event>),
    Cancel,
    Stop,
}

pub(crate) struct StudyJob {
    // A single coalescing signal covers both commands and CPU completions.
    next: Arc<Mutex<Option<Command>>>,
    signal: SyncSender<()>,
    // Every start owns a fresh channel, even on retries of the same file.
    active: Option<(Phase, Receiver<Event>)>,
}

impl StudyJob {
    pub fn new(wake: impl Fn() + Send + 'static) -> io::Result<Self> {
        Self::with_workers(wake, load, Study::prepare)
    }

    fn with_workers(
        wake: impl Fn() + Send + 'static,
        mut open: impl FnMut(Source) -> Result<(Arc<Design>, Trace), StudyError> + Send + 'static,
        prepare: impl FnMut(
            ImagingSnapshot,
            &dyn Fn() -> Result<(), JobError>,
        ) -> Result<Study, JobError>
        + Send
        + 'static,
    ) -> io::Result<Self> {
        let (signal, notifications) = mpsc::sync_channel(1);
        let ping = signal.clone();
        let mut worker = ComparisonWorker::with_study_copies(
            move || {
                let _ = ping.try_send(());
            },
            prepare,
        )?;
        let next = Arc::new(Mutex::new(None));
        let commands = next.clone();
        thread::Builder::new()
            .name("meridian-study".into())
            .spawn(move || {
                let mut active = None;
                for () in notifications {
                    // Always process replacements before looking for a completion.
                    let command = commands.lock().unwrap().take();
                    if let Some(command) = command {
                        worker.cancel();
                        active = None;
                        match command {
                            Command::Stop => break,
                            Command::Cancel => continue,
                            Command::Open(source, reply) => {
                                let result = catch_unwind(AssertUnwindSafe(|| open(source)))
                                    .unwrap_or(Err(StudyError::Interrupted));
                                match result {
                                    Ok((design, trace)) => {
                                        if reply.send(Event::Comparing).is_err() {
                                            continue;
                                        }
                                        worker.submit_shared(design);
                                        active = Some((reply, trace));
                                    }
                                    Err(error) => {
                                        if reply.send(Event::Finished(Err(error))).is_err() {
                                            continue;
                                        }
                                    }
                                }
                            }
                        }
                    } else if let Some(done) = worker.poll()
                        && let Some((reply, trace)) = active.take()
                    {
                        let result = match (trace, done.result) {
                            (
                                Trace::Reference {
                                    current,
                                    mut selection,
                                },
                                Ok(reference),
                            ) => {
                                selection.reference = Some(reference);
                                worker.submit_shared(current);
                                active = Some((reply, Trace::Current(Some(selection))));
                                continue; // No partial result or second phase transition.
                            }
                            (Trace::Reference { .. }, Err(e)) => Err(StudyError::Reference(e)),
                            // Recheck the rounded, stored gap before replacing a valid study.
                            (Trace::Focus, result) => result
                                .and_then(|current| {
                                    current.snapshot.resolved_rms_m()?;
                                    Ok(LoadedStudy {
                                        current,
                                        saved: None,
                                    })
                                })
                                .map_err(StudyError::Focus),
                            (Trace::Current(saved), result) => result
                                .map(|current| LoadedStudy { current, saved })
                                .map_err(StudyError::Comparison),
                        };
                        if reply.send(Event::Finished(result)).is_err() {
                            continue;
                        }
                    } else {
                        continue;
                    }
                    let _ = catch_unwind(AssertUnwindSafe(&wake));
                }
                // Dropping the CPU worker joins it here, never in a UI callback.
            })?;
        Ok(Self {
            next,
            signal,
            active: None,
        })
    }

    fn post(&self, command: Command) {
        *self.next.lock().unwrap() = Some(command);
        // A full channel already guarantees another look at the latest slot.
        if let Err(TrySendError::Disconnected(())) = self.signal.try_send(()) {
            self.next.lock().unwrap().take();
        }
    }

    pub fn start(&mut self, source: Source) {
        // At most one phase transition and one result, even if the UI sleeps.
        let (reply, events) = mpsc::sync_channel(2);
        self.active = Some((Phase::Loading, events));
        self.post(Command::Open(source, reply));
    }

    pub fn phase(&self) -> Option<Phase> {
        self.active.as_ref().map(|(phase, _)| *phase)
    }

    pub fn cancel(&mut self) {
        self.active = None;
        self.post(Command::Cancel);
    }

    pub fn poll(&mut self) -> Option<Result<LoadedStudy, StudyError>> {
        let (phase, events) = self.active.as_mut()?;
        let result = loop {
            match events.try_recv() {
                Ok(Event::Comparing) => *phase = Phase::Comparing,
                Ok(Event::Finished(result)) => break result,
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => break Err(StudyError::Stopped),
            }
        };
        self.active = None;
        Some(result)
    }
}

impl Drop for StudyJob {
    fn drop(&mut self) {
        self.active = None;
        self.post(Command::Stop);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        time::{Duration, Instant},
    };

    const CROWN: &str = include_str!("../../../examples/crown.json");
    const ACHROMAT: &str = include_str!("../../../examples/achromat.json");
    const SINGLET: &str = include_str!("../../../examples/singlet.json");
    const WAIT: Duration = Duration::from_secs(5);

    fn finish(job: &mut StudyJob, wakes: &Receiver<()>) -> Result<LoadedStudy, StudyError> {
        let deadline = Instant::now() + WAIT;
        loop {
            if let Some(result) = job.poll() {
                assert!(job.phase().is_none() && job.poll().is_none());
                return result;
            }
            assert!(job.phase().is_some());
            wakes
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .unwrap();
        }
    }

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("meridian-study-{name}-{}", std::process::id()));
            fs::create_dir(&root).unwrap();
            Self(root)
        }

        fn manifest(&self, paired: bool) -> Source {
            let cancel = std::sync::atomic::AtomicBool::new(false);
            let snapshot = |text| {
                ImagingSnapshot::compute(Arc::new(Design::load(text, 7).unwrap()), &cancel).unwrap()
            };
            let current = snapshot(ACHROMAT);
            let reference = paired.then(|| snapshot(CROWN));
            let output = self.0.join("Study export");
            current
                .export_study(&output, reference.as_ref(), 3, paired.then_some(0), &cancel)
                .unwrap();
            // Only the selected record may be needed by the loader.
            let file = self
                .0
                .join(if paired { "Pinned.json" } else { "Single.json" });
            fs::rename(output.join("study.json"), &file).unwrap();
            fs::remove_dir_all(output).unwrap();
            Source::File(file)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn field_trial_uses_mixed_spectrum_and_only_the_replacement_off_axis_fields() {
        let mut input = Design::load(ACHROMAT, 17).unwrap().prescription().clone();
        for (line, weight) in input.wavelengths.iter_mut().zip([2.0, 1.0, 3.0]) {
            line.weight = weight;
        }
        input.imaging.as_mut().unwrap().reference_line = 0;
        let base = Arc::new(Design::compile(input, 17).unwrap());
        let before = base.to_json().to_owned();
        let fields = vec![
            FieldSpec {
                angle_deg: -3.0,
                weight: 1.0,
            },
            FieldSpec {
                angle_deg: 6.0,
                weight: 3.0,
            },
        ];

        let mut expected_input = base.prescription().clone();
        expected_input.imaging.as_mut().unwrap().fields = fields.clone();

        let (wake, wakes) = mpsc::channel();
        let mut job = StudyJob::new(move || wake.send(()).unwrap()).unwrap();
        job.start(Source::Fields {
            base: base.clone(),
            fields,
        });
        let loaded = finish(&mut job, &wakes).unwrap();
        assert!(loaded.saved.is_none());
        let trial = loaded.current.design();
        let report = &loaded.current.spots.report;
        assert_eq!(
            (base.revision(), trial.revision(), report.revision),
            (17, 18, 18)
        );
        assert_eq!(trial.prescription(), &expected_input);
        assert_eq!(report.fields.len(), 2);
        assert_eq!(report.unresolved_flux, 0.);
        assert_eq!(report.valid_flux, 1.);
        // Independent skew traces in docs/imaging-study.md. Check signed
        // centroids and the F-line reference separately from the RMS radii.
        assert!((report.rms_radius_m.unwrap() * 1e6 - 50.35654914117).abs() < 1e-8);
        for (field, (um, y_mm)) in report.fields.iter().zip([
            (14.50691436727, -5.235142511198),
            (57.54035569688, 10.496334378688),
        ]) {
            assert_eq!(field.valid_flux, 1.);
            let spot = field.combined.unwrap().spot.current.unwrap();
            assert!((spot.rms_radius_m * 1e6 - um).abs() < 1e-8);
            assert!((spot.centroid_m[1] * 1e3 - y_mm).abs() < 1e-9);
        }
        assert!((report.fields[1].ideal_y_m.unwrap() * 1e3 - 10.516395345).abs() < 1e-9);
        assert_eq!(base.to_json(), before);
    }

    #[test]
    fn field_trials_reject_invalid_values_and_sampling_or_revision_overflow() {
        let base = Arc::new(Design::load(ACHROMAT, 11).unwrap());
        let field = |angle_deg, weight| FieldSpec { angle_deg, weight };
        for fields in [
            vec![],
            vec![field(90., 1.)],
            vec![field(0., 0.)],
            vec![field(0., f64::MAX); 2],
            vec![field(0., 1e-290), field(1., 1e100)],
            vec![field(0., 1.); 683], // 683 × 3 × 512 exceeds the area sample budget.
            vec![field(0., 1.); 1366], // At most 4096 field/line combinations.
        ] {
            assert!(matches!(
                load(Source::Fields {
                    base: base.clone(),
                    fields
                }),
                Err(StudyError::Fields(_))
            ));
        }
        let latest = Arc::new(Design::load(ACHROMAT, u64::MAX).unwrap());
        assert!(matches!(
            load(Source::Fields {
                base: latest,
                fields: vec![field(0., 1.)]
            }),
            Err(StudyError::Fields(_))
        ));
        assert_eq!(base.imaging().unwrap().fields.len(), 4);
    }

    #[test]
    fn spectral_trials_report_reference_ideal_and_weighted_centroid_distortion() {
        let base = Arc::new(Design::load(ACHROMAT, 31).unwrap());
        let before = base.to_json().to_owned();
        let (wake, wakes) = mpsc::channel();
        let mut job = StudyJob::new(move || wake.send(()).unwrap()).unwrap();

        for (reference, ideal_mm, distortion_pct, chief_pct) in [
            (0, 10.516395344671, -0.190758956146, -0.061792215436),
            (1, 10.510423487019, -0.134048912005, -0.012498911899),
        ] {
            job.start(Source::Spectrum {
                base: base.clone(),
                weights: vec![2., 1., 3.],
                reference,
            });
            let loaded = finish(&mut job, &wakes).unwrap();
            let report = &loaded.current.spots.report;
            let mut expected = base.prescription().clone();
            for (w, weight) in expected.wavelengths.iter_mut().zip([2., 1., 3.]) {
                w.weight = weight;
            }
            expected.imaging.as_mut().unwrap().reference_line = reference;
            assert_eq!(loaded.current.design().prescription(), &expected);
            assert_eq!(report.revision, 32);
            assert_eq!(report.fields[1].combined.unwrap().distortion_percent, None);
            assert!(loaded.saved.is_none());
            let edge = &report.fields[3];
            let combined = edge.combined.unwrap();
            let spot = combined.spot.current.unwrap();
            assert!((spot.centroid_m[1] * 1e3 - 10.496334378688).abs() < 1e-9);
            assert!((edge.ideal_y_m.unwrap() * 1e3 - ideal_mm).abs() < 1e-9);
            assert!((combined.distortion_percent.unwrap() - distortion_pct).abs() < 1e-9);
            assert!((edge.distortion_percent.unwrap() - chief_pct).abs() < 1e-9);
            assert!((report.axial_color_m.unwrap() * 1e3 + 2.05779532324e-8).abs() < 1e-12);
            assert!((spot.rms_radius_m * 1e6 - 57.540355696877).abs() < 1e-8);
            assert!((report.rms_radius_m.unwrap() * 1e6 - 27.328197059995).abs() < 1e-8);
        }
        assert_eq!(base.to_json(), before);
    }

    #[test]
    fn spectral_trials_reject_bad_reference_and_weight_vectors() {
        let base = Arc::new(Design::load(ACHROMAT, 41).unwrap());
        let (wake, wakes) = mpsc::channel();
        let mut job = StudyJob::new(move || wake.send(()).unwrap()).unwrap();
        for (weights, reference) in [
            (vec![2., 1.], 0),
            (vec![2., 1., 3., 4.], 0),
            (vec![2., -1., 3.], 0),
            (vec![2., f64::NAN, 3.], 0),
            (vec![0., 0., 0.], 0),
            (vec![f64::MAX, f64::MAX, 1.], 0),
            (vec![1e-300, 1e50, 1.], 0),
            (vec![2., 1., 3.], 3),
        ] {
            job.start(Source::Spectrum {
                base: base.clone(),
                weights,
                reference,
            });
            assert!(matches!(
                finish(&mut job, &wakes),
                Err(StudyError::Spectrum(_))
            ));
        }
        assert_eq!(base.prescription().wavelengths.len(), 3);
    }

    #[test]
    fn proportional_weights_keep_the_pin_and_every_spectral_ray() {
        let base = Arc::new(Design::load(ACHROMAT, 13).unwrap());
        let (wake, wakes) = mpsc::channel();
        let mut job = StudyJob::new(move || wake.send(()).unwrap()).unwrap();
        let mut trace = |weights| {
            job.start(Source::Spectrum {
                base: base.clone(),
                weights,
                reference: 0,
            });
            finish(&mut job, &wakes).unwrap().current
        };
        let a = trace(vec![2., 1., 3.]);
        let b = trace(vec![4., 2., 6.]);
        assert_eq!(
            meridian_project::comparison::check_sampling(a.design(), b.design()),
            Ok(())
        );
        assert_eq!(a.spots.report.rms_radius_m, b.spots.report.rms_radius_m);
        for (l, r) in a.spots.report.fields.iter().zip(&b.spots.report.fields) {
            for (line, other) in l.lines.iter().zip(&r.lines) {
                assert_eq!(line.samples.len(), 512);
                assert!(
                    line.samples
                        .iter()
                        .zip(&other.samples)
                        .all(|(x, y)| x.sensor_m == y.sensor_m)
                );
            }
        }
    }

    #[test]
    fn focus_worker_rejects_invalid_revisions_gaps_and_dark_trials_then_recovers() {
        let (wake, wakes) = mpsc::channel();
        let mut job = StudyJob::new(move || wake.send(()).unwrap()).unwrap();
        let focus = |base, gap_m| Source::Focus {
            base: Arc::new(base),
            criterion: FocusCriterion::Rms,
            gap_m,
        };
        let dark = || {
            let mut project = Design::load(CROWN, 1).unwrap().prescription().clone();
            project.imaging.as_mut().unwrap().fields.truncate(1);
            project.surfaces[1].semi_diameter = 0.01;
            Design::compile(project, 2).unwrap()
        };
        for (base, gap, error) in [
            (
                Design::load(CROWN, u64::MAX).unwrap(),
                0.1,
                "revision limit",
            ),
            (Design::load(CROWN, 1).unwrap(), -0.1, "rear vertex"),
            (dark(), 0.1, "No transmitted area rays"),
        ] {
            job.start(focus(base, gap));
            let Err(StudyError::Focus(e)) = finish(&mut job, &wakes) else {
                panic!("Expected focus error for {error}");
            };
            assert!(e.to_string().contains(error), "{e}");
        }
        job.start(focus(Design::load(CROWN, 1).unwrap(), 0.1));
        let copy = finish(&mut job, &wakes).unwrap().current;
        assert_eq!(copy.design().revision(), 2);
        assert_eq!(copy.design().gap_m(), 0.1);
        assert!(copy.snapshot().resolved_rms_m().is_ok());
    }

    #[test]
    fn glass_trials_trace_the_selected_medium_at_the_unchanged_detector() {
        use meridian_core::glass::{N_BK7, N_F2};
        let (wake, wakes) = mpsc::channel();
        let mut job = StudyJob::new(move || wake.send(()).unwrap()).unwrap();
        // Independent Decimal traces. Compare RMS and signed F−C BFL within 1 pm.
        for (text, surface, glass, rms_um, color_mm) in [
            (CROWN, 1, &N_F2, 731.698682762078, -2.241087882697115),
            (ACHROMAT, 2, &N_BK7, 801.952480740363, -1.243707638919382),
        ] {
            let base = Arc::new(Design::load(text, 7).unwrap());
            job.start(Source::Trial {
                base: base.clone(),
                surface,
                glass,
            });
            let result = finish(&mut job, &wakes).unwrap();
            assert!(result.saved.is_none());
            let trial = result.current.design();
            let report = &result.current.spots.report;
            assert_eq!(
                (base.revision(), trial.revision(), report.revision),
                (7, 8, 8)
            );
            assert_eq!(trial.gap_m(), base.gap_m());
            assert_eq!(trial.rear_z_m(), base.rear_z_m());
            assert_eq!(report.unresolved_flux, 0.);
            assert!((report.rms_radius_m.unwrap() - rms_um * 1e-6).abs() < 1e-12);
            assert!((report.axial_color_m.unwrap() - color_mm * 1e-3).abs() < 1e-12);
        }
    }

    #[test]
    fn glass_trial_range_error_identifies_the_input_line_in_its_original_units() {
        use meridian_project::schema::WavelengthUnit;
        for (unit, factor, value, shown) in [
            (WavelengthUnit::Nm, 1., 350., "350 nm"),
            (WavelengthUnit::Um, 1e-3, 0.35, "0.35 µm"),
            (WavelengthUnit::M, 1e-9, 350e-9, "0.00000035 m"),
        ] {
            let mut input = Design::load(CROWN, 1).unwrap().prescription().clone();
            input.units.wavelength = unit;
            for line in &mut input.wavelengths {
                line.value *= factor;
            }
            // Use the exact declared text, including after a unit change.
            input.wavelengths[2].value = value;
            let Err(StudyError::Trial(error)) = load(Source::Trial {
                base: Arc::new(Design::compile(input, 1).unwrap()),
                surface: 1,
                glass: &meridian_core::glass::N_F2,
            }) else {
                panic!("expected a glass range error");
            };
            assert_eq!(
                error.to_string(),
                format!("S2 N-F2 supports 365–2500 nm. Line 3 is {shown}.")
            );
        }
    }

    #[test]
    fn glass_trial_load_errors_are_targeted_and_recoverable() {
        use meridian_core::glass::{N_BK7, N_F2};
        let (wake, wakes) = mpsc::channel();
        let mut job = StudyJob::new(move || wake.send(()).unwrap()).unwrap();
        for (revision, surface, glass, expected) in [
            (7, usize::MAX, &N_F2, "surface"),
            (u64::MAX, 1, &N_F2, "revision"),
            (7, 1, &N_BK7, "already"),
            (7, 2, &N_F2, "row 3, medium"),
        ] {
            let base = Arc::new(Design::load(CROWN, revision).unwrap());
            job.start(Source::Trial {
                base,
                surface,
                glass,
            });
            let Err(StudyError::Trial(error)) = finish(&mut job, &wakes) else {
                panic!("expected a glass trial error for {expected}");
            };
            assert!(error.to_string().contains(expected), "{error}");
        }
        let base = Arc::new(Design::load(CROWN, u64::MAX - 1).unwrap());
        job.start(Source::Trial {
            base,
            surface: 1,
            glass: &N_F2,
        });
        assert_eq!(
            finish(&mut job, &wakes)
                .unwrap()
                .current
                .design()
                .revision(),
            u64::MAX
        );
    }

    #[test]
    fn cancelling_a_glass_trial_discards_the_first_copy_even_on_identical_retry() {
        let (wake, wakes) = mpsc::channel();
        let (enter, entered) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let mut first = true;
        let mut job = StudyJob::with_workers(
            move || wake.send(()).unwrap(),
            move |source| {
                let (design, trace) = load(source)?;
                if std::mem::take(&mut first) {
                    enter.send(design.clone()).unwrap();
                    gate.recv_timeout(WAIT).unwrap();
                }
                Ok((design, trace))
            },
            Study::prepare,
        )
        .unwrap();
        let source = Source::Trial {
            base: Arc::new(Design::load(CROWN, 3).unwrap()),
            surface: 1,
            glass: &meridian_core::glass::N_F2,
        };
        job.start(source.clone());
        let old = entered.recv_timeout(WAIT).unwrap();
        job.cancel();
        assert!(job.phase().is_none() && job.poll().is_none());
        job.start(source);
        release.send(()).unwrap();
        let retried = finish(&mut job, &wakes).unwrap().current.snapshot();
        assert_eq!(retried.design().to_json(), old.to_json());
        assert!(!Arc::ptr_eq(retried.design(), &old));
    }

    #[test]
    fn retrying_a_lens_study_cancels_the_old_copy_before_plot_publication() {
        let (wake, wakes) = mpsc::channel();
        let (enter, entered) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let (cancel, cancelled) = mpsc::channel();
        let mut first = true;
        let mut job = StudyJob::with_workers(
            move || wake.send(()).unwrap(),
            load,
            move |snapshot, check| {
                if std::mem::take(&mut first) {
                    enter.send(snapshot.design().clone()).unwrap();
                    gate.recv_timeout(WAIT).unwrap();
                    cancel.send(check().is_err()).unwrap();
                }
                Study::prepare(snapshot, check)
            },
        )
        .unwrap();
        let lens = Arc::new(Design::load(SINGLET, 17).unwrap());
        let source = Source::Lens(lens.clone());
        job.start(source.clone());
        let old = entered.recv_timeout(WAIT).unwrap();
        wakes.recv_timeout(WAIT).unwrap();
        assert!(job.poll().is_none());
        assert_eq!(job.phase(), Some(Phase::Comparing));
        job.cancel();
        assert!(job.poll().is_none() && job.phase().is_none());
        job.start(source);
        // The loader has submitted the replacement while the first plot is held.
        wakes.recv_timeout(WAIT).unwrap();
        release.send(()).unwrap();
        assert!(cancelled.recv_timeout(WAIT).unwrap());
        let retried = finish(&mut job, &wakes).unwrap();
        assert!(retried.saved.is_none());
        let current = retried.current.snapshot();
        assert!(!Arc::ptr_eq(current.design(), &old));
        assert_eq!(current.design().to_json(), old.to_json());
        assert_eq!(current.report().revision, 17);
        assert_eq!(current.design().prescription().schema.minor, 1);
        assert_eq!(lens.prescription().schema.minor, 0);
    }

    #[test]
    fn studies_are_read_only_and_invalid_files_do_not_prevent_retry() {
        let dir = Folder::new("project");
        let path = dir.0.join("Cemented doublet.json");
        let (wake, wakes) = mpsc::channel();
        let mut job = StudyJob::new(move || wake.send(()).unwrap()).unwrap();
        let mut open = |source| {
            job.start(source);
            assert_eq!(job.phase(), Some(Phase::Loading));
            finish(&mut job, &wakes)
        };
        fs::write(&path, "{").unwrap();
        let file = Source::File(path.clone());
        assert!(matches!(open(file.clone()), Err(StudyError::Open(_))));
        assert!(matches!(
            open(Source::Example("{")),
            Err(StudyError::Example(_))
        ));
        fs::write(&path, SINGLET).unwrap();
        assert!(matches!(open(file.clone()), Err(StudyError::WrongVersion)));
        let fifo = dir.0.join("pipe");
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&fifo)
                .status()
                .unwrap()
                .success()
        );
        assert!(matches!(open(Source::File(fifo)), Err(StudyError::Open(_))));
        fs::write(&path, ACHROMAT).unwrap();
        let original = fs::metadata(&path).unwrap().modified().unwrap();
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/crown.json");
        let root = std::env::current_dir().unwrap();
        let crown = Source::File(fixture.strip_prefix(root).unwrap_or(&fixture).to_owned());
        for (source, expected) in [(crown, 35.1025530551294), (file, 27.67230833962997)] {
            let loaded = open(source).unwrap();
            assert!(loaded.saved.is_none());
            let study = loaded.current;
            assert_eq!(study.design().revision(), study.spots.report.revision);
            assert!((study.spots.report.rms_radius_m.unwrap() * 1e6 - expected).abs() < 1e-8);
        }
        assert_eq!(fs::read_to_string(&path).unwrap(), ACHROMAT);
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), original);
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 2);
    }

    #[test]
    fn a_blocked_load_coalesces_replacements_and_suppresses_old_errors() {
        let (wake, wakes) = mpsc::channel();
        let (enter, entered) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let mut count = 0;
        let mut job = StudyJob::with_workers(
            move || wake.send(()).unwrap(),
            move |source| {
                count += 1;
                enter.send(count).unwrap();
                if count <= 2 {
                    gate.recv_timeout(WAIT).unwrap();
                }
                load(source)
            },
            Study::prepare,
        )
        .unwrap();
        job.start(Source::Example(CROWN));
        assert_eq!(entered.recv_timeout(WAIT).unwrap(), 1);
        for _ in 0..100 {
            job.start(Source::Example(CROWN));
        }
        job.start(Source::Example("{"));
        release.send(()).unwrap();
        assert_eq!(entered.recv_timeout(WAIT).unwrap(), 2);
        assert!(job.poll().is_none());
        job.start(Source::Example(ACHROMAT));
        release.send(()).unwrap();
        let current = finish(&mut job, &wakes).unwrap().current;
        assert_eq!(
            current.design().to_json(),
            Design::load(ACHROMAT, 1).unwrap().to_json()
        );
        assert_eq!(entered.recv_timeout(WAIT).unwrap(), 3);
        assert!(entered.try_recv().is_err());
    }

    #[test]
    fn cancel_during_comparison_and_after_publication_then_retry() {
        let (wake, wakes) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let first = std::sync::atomic::AtomicBool::new(true);
        let mut job = StudyJob::new(move || {
            wake.send(()).unwrap();
            if first.swap(false, std::sync::atomic::Ordering::Relaxed) {
                gate.recv_timeout(WAIT).unwrap();
            }
        })
        .unwrap();
        job.start(Source::Example(CROWN));
        wakes.recv_timeout(WAIT).unwrap();
        assert!(job.poll().is_none());
        assert_eq!(job.phase(), Some(Phase::Comparing));
        job.cancel();
        assert!(job.phase().is_none());
        job.start(Source::Example(ACHROMAT));
        release.send(()).unwrap();
        wakes.recv_timeout(WAIT).unwrap();
        wakes.recv_timeout(WAIT).unwrap();
        job.cancel();
        assert!(job.poll().is_none() && job.phase().is_none());
        job.start(Source::Example(CROWN));
        let current = finish(&mut job, &wakes).unwrap().current;
        assert_eq!(
            current.design().to_json(),
            Design::load(CROWN, 1).unwrap().to_json()
        );
    }

    #[test]
    fn closing_does_not_wait_for_a_blocked_reader() {
        let (enter, entered) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let (closed, returned) = mpsc::channel();
        let (finished, stopped) = mpsc::channel::<()>();
        let mut job = StudyJob::with_workers(
            || {},
            move |source| {
                let _keep_alive = &finished;
                enter.send(()).unwrap();
                gate.recv_timeout(2 * WAIT).unwrap();
                load(source)
            },
            Study::prepare,
        )
        .unwrap();
        job.start(Source::Example(CROWN));
        entered.recv_timeout(WAIT).unwrap();
        let owner = thread::spawn(move || {
            drop(job);
            closed.send(()).unwrap();
        });
        returned.recv_timeout(WAIT).unwrap();
        release.send(()).unwrap();
        owner.join().unwrap();
        assert_eq!(
            stopped.recv_timeout(WAIT),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
    }

    #[test]
    fn closed_worker_reports_a_typed_error_instead_of_staying_busy() {
        let (signal, rx) = mpsc::sync_channel(1);
        drop(rx);
        let mut job = StudyJob {
            next: Arc::new(Mutex::new(None)),
            signal,
            active: None,
        };
        job.start(Source::Example(CROWN));
        assert!(matches!(job.poll(), Some(Err(StudyError::Stopped))));
        assert!(job.phase().is_none());
    }

    #[test]
    fn reopening_a_record_retraces_the_embedded_designs_and_restores_the_selection() {
        let dir = Folder::new("restore");
        let (wake, wakes) = mpsc::channel();
        let mut job = StudyJob::new(move || wake.send(()).unwrap()).unwrap();
        for paired in [true, false] {
            job.start(dir.manifest(paired));
            let loaded = finish(&mut job, &wakes).unwrap();
            let saved = loaded.saved.unwrap();
            assert_eq!(
                saved.view,
                StudyView {
                    field: 3,
                    line: paired.then_some(0),
                    ..Default::default()
                }
            );
            let verify = |study: &Study, text, expected_um: f64| {
                assert_eq!(study.design().revision(), 1);
                assert_eq!(
                    study.design().to_json(),
                    Design::load(text, 1).unwrap().to_json()
                );
                assert!(Arc::ptr_eq(&study.spots.report, study.snapshot().report()));
                let spot = study.spots.report.fields[3].lines[0].metrics.unwrap().spot;
                assert_eq!(spot.transmitted, 512);
                assert!((spot.current.unwrap().rms_radius_m * 1e6 - expected_um).abs() < 0.0005);
            };
            verify(&loaded.current, ACHROMAT, 56.981);
            assert_eq!(saved.reference.is_some(), paired);
            if let Some(reference) = saved.reference {
                verify(&reference, CROWN, 89.363);
            }
        }
    }

    #[test]
    fn cancelling_or_replacing_either_trace_discards_the_whole_pair() {
        let dir = Folder::new("cancel-pair");
        let pair = dir.manifest(true);
        for blocked in 1..=2 {
            for replace in [false, true] {
                let (wake, wakes) = mpsc::channel();
                let (enter, entered) = mpsc::channel();
                let (discard, dropped) = mpsc::channel();
                let mut call = 0;
                let mut job = StudyJob::with_workers(
                    move || wake.send(()).unwrap(),
                    load,
                    move |snapshot, check| {
                        call += 1;
                        let study = Study::prepare(snapshot, check)?;
                        if call == blocked {
                            enter.send(study.design().to_json().to_owned()).unwrap();
                            let deadline = Instant::now() + WAIT;
                            while check().is_ok() {
                                assert!(Instant::now() < deadline, "worker missed cancellation");
                                thread::sleep(Duration::from_millis(1));
                            }
                            discard.send(()).unwrap();
                            // Neither a late error nor a late success should reach the UI.
                            if replace {
                                return Err("superseded failure".into());
                            }
                        }
                        Ok(study)
                    },
                )
                .unwrap();
                job.start(pair.clone());
                let expected = if blocked == 1 { CROWN } else { ACHROMAT };
                assert_eq!(
                    entered.recv_timeout(WAIT).unwrap(),
                    Design::load(expected, 1).unwrap().to_json()
                );
                assert!(job.poll().is_none());
                assert_eq!(job.phase(), Some(Phase::Comparing));
                if replace {
                    job.start(Source::Example(CROWN));
                } else {
                    job.cancel();
                    assert!(job.phase().is_none());
                }
                dropped.recv_timeout(WAIT).unwrap();
                if !replace {
                    assert!(job.poll().is_none());
                    job.start(Source::Example(CROWN));
                }
                let loaded = finish(&mut job, &wakes).unwrap();
                assert!(loaded.saved.is_none());
                assert_eq!(
                    loaded.current.design().to_json(),
                    Design::load(CROWN, 1).unwrap().to_json()
                );
            }
        }
    }

    #[test]
    fn either_failure_is_terminal_and_the_whole_pair_can_be_retried() {
        let dir = Folder::new("retry-pair");
        let pair = dir.manifest(true);
        for fail in 1..=2 {
            let (wake, wakes) = mpsc::channel();
            let mut call = 0;
            let mut job = StudyJob::with_workers(
                move || wake.send(()).unwrap(),
                load,
                move |snapshot, check| {
                    call += 1;
                    if call == fail {
                        return Err("forced failure".into());
                    }
                    Study::prepare(snapshot, check)
                },
            )
            .unwrap();
            job.start(pair.clone());
            assert!(matches!(
                (fail, finish(&mut job, &wakes)),
                (1, Err(StudyError::Reference(_))) | (2, Err(StudyError::Comparison(_)))
            ));
            job.start(pair.clone());
            let loaded = finish(&mut job, &wakes).unwrap();
            assert!(loaded.saved.unwrap().reference.is_some());
        }
    }
}
