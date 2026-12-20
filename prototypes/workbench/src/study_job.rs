//! Read-only imaging jobs, separate from the editable file and its recovery state.
//! One loader owns one comparison worker. Keep this pair for the application
//! lifetime and cancel the current request when leaving the study screen.
use crate::spectral_plot::{self, Spots};
use meridian_project::{
    Design, DesignError,
    job::JobError,
    storage::ProjectFile,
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

#[derive(Debug)]
pub(crate) enum StudyError {
    Open(io::Error),
    Example(DesignError),
    WrongVersion,
    Comparison(JobError),
    Interrupted,
    Stopped,
}

impl fmt::Display for StudyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open(e) => write!(f, "Could not open the study. {e}"),
            Self::Example(e) => write!(f, "Could not load the example. {e}"),
            Self::WrongVersion => f.write_str("Choose a version 1.1 imaging project. Open version 1.0 in the prescription editor."),
            Self::Comparison(e) => write!(f, "Comparison failed. {e}"),
            Self::Interrupted => f.write_str("Study loading was interrupted. Try again."),
            Self::Stopped => f.write_str("The study worker stopped. Restart the workbench to reopen studies."),
        }
    }
}

impl std::error::Error for StudyError {}

fn load(source: Source) -> Result<Arc<Design>, StudyError> {
    let design = match source {
        Source::Example(text) => Design::load(text, 1).map_err(StudyError::Example)?,
        // The storage reader checks regular files, rejects symbolic links
        // and bounds the read. Drop the private handle on this thread.
        Source::File(path) => ProjectFile::open(path, 1).map_err(StudyError::Open)?.1,
    };
    let version = design.prescription().schema;
    if (version.major, version.minor) != (1, 1) || design.imaging().is_none() {
        return Err(StudyError::WrongVersion);
    }
    Ok(Arc::new(design))
}

enum Event {
    Comparing,
    Finished(Result<Study, StudyError>),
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
        Self::with_loader(wake, load)
    }

    fn with_loader(
        wake: impl Fn() + Send + 'static,
        mut open: impl FnMut(Source) -> Result<Arc<Design>, StudyError> + Send + 'static,
    ) -> io::Result<Self> {
        let (signal, notifications) = mpsc::sync_channel(1);
        let ping = signal.clone();
        let mut worker = ComparisonWorker::with_snapshot(
            move || {
                let _ = ping.try_send(());
            },
            Study::prepare,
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
                                    Ok(design) => {
                                        if reply.send(Event::Comparing).is_err() {
                                            continue;
                                        }
                                        worker.submit_shared(design);
                                        active = Some(reply);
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
                        && let Some(reply) = active.take()
                    {
                        let result = done.result.map_err(StudyError::Comparison);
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

    pub fn poll(&mut self) -> Option<Result<Study, StudyError>> {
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

    fn finish(job: &mut StudyJob, wakes: &Receiver<()>) -> Result<Study, StudyError> {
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

    #[test]
    fn studies_are_read_only_and_invalid_files_do_not_prevent_retry() {
        struct Folder(PathBuf);
        impl Drop for Folder {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let root = std::env::temp_dir().join(format!("meridian-study-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let dir = Folder(root);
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
            let study = open(source).unwrap();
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
        let mut job = StudyJob::with_loader(
            move || wake.send(()).unwrap(),
            move |source| {
                count += 1;
                enter.send(count).unwrap();
                if count <= 2 {
                    gate.recv_timeout(WAIT).unwrap();
                }
                load(source)
            },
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
        let current = finish(&mut job, &wakes).unwrap();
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
        let current = finish(&mut job, &wakes).unwrap();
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
        let mut job = StudyJob::with_loader(
            || {},
            move |source| {
                let _keep_alive = &finished;
                enter.send(()).unwrap();
                gate.recv_timeout(2 * WAIT).unwrap();
                load(source)
            },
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
}
