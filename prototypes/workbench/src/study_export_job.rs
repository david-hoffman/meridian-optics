//! A single active, immutable study export. Keep this job alive across frames
//! and poll it through cancellation so the caller can report a late success.
use meridian_project::{job::JobError, saved_study::StudyView, worker::ImagingSnapshot};
use std::{
    io,
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
};

pub(crate) struct ExportRequest {
    pub current: ImagingSnapshot,
    pub reference: Option<ImagingSnapshot>,
    pub view: StudyView,
    pub destination: PathBuf,
}

type Outcome = Result<PathBuf, JobError>;

struct Active {
    cancel: Arc<AtomicBool>,
    result: Receiver<Outcome>,
}

#[derive(Default)]
pub(crate) struct StudyExportJob {
    active: Option<Active>,
}

impl StudyExportJob {
    pub fn start(
        &mut self,
        request: ExportRequest,
        wake: impl FnOnce() + Send + 'static,
    ) -> io::Result<()> {
        self.launch(
            move |cancel| {
                request.current.export_study_view(
                    &request.destination,
                    request.reference.as_ref(),
                    request.view,
                    cancel,
                )?;
                Ok(request.destination)
            },
            wake,
        )
    }

    fn launch(
        &mut self,
        write: impl FnOnce(&AtomicBool) -> Outcome + Send + 'static,
        wake: impl FnOnce() + Send + 'static,
    ) -> io::Result<()> {
        if self.is_busy() {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "An export is already in progress.",
            ));
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let (send, result) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("meridian-study-export".into())
            .spawn(move || {
                let outcome = catch_unwind(AssertUnwindSafe(|| write(&flag)))
                    .unwrap_or_else(|_| Err("Study export was interrupted.".into()));
                // This channel belongs to one attempt. All writes and cleanup
                // finish before the repaint callback can take the UI lock.
                if send.send(outcome).is_ok() {
                    let _ = catch_unwind(AssertUnwindSafe(wake));
                }
            })?;
        self.active = Some(Active { cancel, result });
        Ok(())
    }

    pub fn is_busy(&self) -> bool {
        self.active.is_some()
    }

    pub fn cancel(&self) {
        if let Some(active) = &self.active {
            active.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub fn is_cancelling(&self) -> bool {
        self.active
            .as_ref()
            .is_some_and(|a| a.cancel.load(Ordering::Relaxed))
    }

    /// Only the writer knows whether cancellation preceded the commit.
    pub fn poll(&mut self) -> Option<Outcome> {
        let outcome = match self.active.as_ref()?.result.try_recv() {
            Ok(outcome) => outcome,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err("The export worker stopped.".into()),
        };
        self.active = None;
        Some(outcome)
    }
}

impl Drop for StudyExportJob {
    fn drop(&mut self) {
        // Last resort on teardown. Never wait for the repaint callback.
        if let Some(active) = self.active.take() {
            active.cancel.store(true, Ordering::Relaxed);
            let _ = active.result.recv();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use meridian_project::Design;
    use std::{
        fs,
        time::{Duration, Instant},
    };

    const WAIT: Duration = Duration::from_secs(5);

    fn snapshot(source: &str) -> ImagingSnapshot {
        let design = Arc::new(Design::load(source, 7).unwrap());
        ImagingSnapshot::compute(design, &AtomicBool::new(false)).unwrap()
    }

    #[test]
    fn frozen_pair_survives_an_occupied_destination_and_late_cancel() {
        let current = snapshot(include_str!("../../../examples/achromat.json"));
        let reference = snapshot(include_str!("../../../examples/crown.json"));
        let root =
            std::env::temp_dir().join(format!("meridian-study-export-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let mut job = StudyExportJob::default();
        let request = |destination| ExportRequest {
            current: current.clone(),
            reference: Some(reference.clone()),
            view: StudyView {
                field: 2,
                line: Some(1),
                diagram: meridian_project::saved_study::Diagram::RayFan,
            },
            destination,
        };
        let (wake, ready) = mpsc::channel();
        job.start(request(root.clone()), move || wake.send(()).unwrap())
            .unwrap();
        ready.recv_timeout(WAIT).unwrap();
        assert!(job.poll().unwrap().is_err());
        assert_eq!(fs::read_dir(&root).unwrap().count(), 0);

        let path = root.join("Two studies");
        let (wake, ready) = mpsc::channel();
        job.start(request(path.clone()), move || wake.send(()).unwrap())
            .unwrap();
        ready.recv_timeout(WAIT).unwrap();
        assert!(job.is_busy());
        job.cancel();
        assert_eq!(job.poll().unwrap().unwrap(), path);
        assert!(job.poll().is_none() && !job.is_busy());
        for (role, snap) in [("current", current), ("reference", reference)] {
            let saved = fs::read_to_string(path.join(role).join("prescription.json")).unwrap();
            assert_eq!(saved.trim(), snap.design().to_json().trim());
        }
        let record = fs::read_to_string(path.join("study.json")).unwrap();
        let saved = meridian_project::saved_study::SavedStudy::parse(&record).unwrap();
        assert_eq!((saved.field, saved.line), (2, Some(1)));
        assert_eq!(
            saved.diagram,
            meridian_project::saved_study::Diagram::RayFan
        );
        assert!(saved.reference.is_some());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cancellation_keeps_the_slot_until_cleanup_and_a_delayed_wake_cannot_replace_a_retry() {
        let mut job = StudyExportJob::default();
        let (resume, gate) = mpsc::channel();
        let (sent, ready) = mpsc::channel();
        let (release, blocked) = mpsc::channel();
        let (old, done) = mpsc::channel();
        job.launch(
            move |cancel| {
                gate.recv_timeout(WAIT).unwrap();
                assert!(cancel.load(Ordering::Relaxed));
                Err("cancel observed".into())
            },
            move || {
                sent.send(()).unwrap();
                blocked.recv_timeout(WAIT).unwrap();
                old.send(()).unwrap();
            },
        )
        .unwrap();
        job.cancel();
        assert!(job.is_busy() && job.is_cancelling() && job.poll().is_none());
        assert_eq!(
            job.launch(|_| unreachable!(), || {}).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        resume.send(()).unwrap();
        ready.recv_timeout(WAIT).unwrap();
        assert_eq!(
            job.poll().unwrap().unwrap_err().to_string(),
            "cancel observed"
        );

        // Wake can still be waiting on the UI lock when poll releases the slot.
        let (finish, wait) = mpsc::channel();
        let (wake, ready) = mpsc::channel();
        job.launch(
            move |cancel| {
                wait.recv_timeout(WAIT).unwrap();
                assert!(!cancel.load(Ordering::Relaxed));
                Ok("retry".into())
            },
            move || wake.send(()).unwrap(),
        )
        .unwrap();
        release.send(()).unwrap();
        done.recv_timeout(WAIT).unwrap();
        assert!(job.poll().is_none() && !job.is_cancelling());
        finish.send(()).unwrap();
        ready.recv_timeout(WAIT).unwrap();
        assert_eq!(job.poll().unwrap().unwrap(), PathBuf::from("retry"));
    }

    #[test]
    fn a_panicking_export_reports_failure_and_shutdown_waits_for_cleanup() {
        let mut job = StudyExportJob::default();
        let (wake, ready) = mpsc::channel();
        job.launch(|_| panic!("test export"), move || wake.send(()).unwrap())
            .unwrap();
        ready.recv_timeout(WAIT).unwrap();
        assert!(job.poll().unwrap().is_err());
        let (cleaned, check) = mpsc::channel();
        job.launch(
            move |cancel| {
                let deadline = Instant::now() + WAIT;
                while !cancel.load(Ordering::Relaxed) && Instant::now() < deadline {
                    std::thread::yield_now();
                }
                cleaned.send(cancel.load(Ordering::Relaxed)).unwrap();
                Err("stopping".into())
            },
            || {},
        )
        .unwrap();
        drop(job);
        assert!(check.try_recv().unwrap());
    }
}
