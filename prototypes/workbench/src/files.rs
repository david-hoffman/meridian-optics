//! Keep ProjectFile and all filesystem calls on one background thread.
//! The shell must collect the pending result before closing or resetting.

use eframe::egui::Context;
use meridian_project::{
    Design,
    storage::{DirectorySyncError, ProjectFile},
};
use std::{
    io,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
    thread,
};

#[derive(Debug)]
#[allow(clippy::large_enum_variant)] // A single event transfers ownership of the opened design.
pub enum FileEvent {
    Opened(Design),
    /// The precise revision written, even if the editor has advanced.
    Saved(String),
    Recovery(PathBuf),
}

type Job = Box<dyn FnOnce(&mut Option<ProjectFile>) + Send>;
// Local text may contain user data. Only these two closed sets can
// cross into a support report, never the error, path, panic or design.
#[derive(Clone, Copy)]
enum Operation {
    Open,
    SaveAs,
    Save,
    Recover,
}

impl Operation {
    fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::SaveAs => "Save As",
            Self::Save => "Save",
            Self::Recover => "Recovery copy",
        }
    }
}

#[derive(Clone, Copy)]
enum Fault {
    Io(io::ErrorKind),
    BackupSync,
    ReplacementSync,
    NewFileSync,
    Start,
    Stopped,
    Interrupted,
}

impl Fault {
    fn code(self) -> &'static str {
        use io::ErrorKind::*;
        match self {
            Self::Start => "worker-start",
            Self::Stopped => "worker-stopped",
            Self::Interrupted => "interrupted",
            Self::BackupSync => "backup-sync",
            Self::ReplacementSync => "replacement-sync",
            Self::NewFileSync => "new-file-sync",
            Self::Io(kind) => match kind {
                NotFound => "not-found",
                PermissionDenied => "denied",
                AlreadyExists => "exists",
                InvalidData => "invalid-data",
                InvalidInput => "invalid-input",
                WouldBlock => "busy",
                StorageFull => "disk-full",
                ReadOnlyFilesystem => "read-only",
                _ => "file-error",
            },
        }
    }
}

type Reply = Result<(FileEvent, PathBuf), (Fault, String)>;

#[derive(Default)]
pub struct Files {
    path: Option<PathBuf>,
    worker: Option<Sender<Job>>,
    pending: Option<(Operation, Receiver<Reply>)>,
    last_failure: Option<(Operation, Fault)>,
}

impl Files {
    /// One in-memory failure, replaced or cleared on the next completion.
    pub fn report(&self) -> Option<String> {
        let (op, fault) = self.last_failure?;
        Some(format!(
            "Meridian {}\n{} / {}\n{} · {}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            op.label(),
            fault.code()
        ))
    }

    // Do not send an arbitrary IO error, filename or design text to a live region.
    pub fn failure_announcement(&self) -> &'static str {
        match self.last_failure {
            Some((Operation::Save, Fault::ReplacementSync)) => "Save unconfirmed",
            Some((Operation::Open, _)) => "Open failed",
            Some((Operation::Save, _)) => "Save failed",
            Some((Operation::SaveAs, _)) => "Save As failed",
            Some((Operation::Recover, _)) => "Recovery copy failed",
            None => "File operation failed",
        }
    }

    /// A replacement reached the project path, but syncing its parent failed.
    /// The UI must keep this state dirty until a later Save is confirmed.
    pub fn replacement_unconfirmed(&self) -> bool {
        matches!(
            self.last_failure,
            Some((Operation::Save, Fault::ReplacementSync))
        )
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// True through collection. The shell disables conflicting commands.
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    pub fn open(&mut self, ctx: &Context, path: PathBuf) {
        self.submit(ctx, Operation::Open, move |active| {
            let (file, design) = ProjectFile::open(path, 1)?;
            if design.imaging().is_some() {
                return Err(io::Error::other(
                    "Use File → Crown and achromat examples → Open for multi-field projects.",
                ));
            }
            *active = Some(file);
            Ok(FileEvent::Opened(design))
        });
    }

    pub fn save_as(&mut self, ctx: &Context, path: PathBuf, design: &Design) {
        let snapshot = design.clone();
        self.submit(ctx, Operation::SaveAs, move |active| {
            let file = ProjectFile::create(path, &snapshot)?;
            *active = Some(file);
            Ok(FileEvent::Saved(snapshot.to_json().to_owned()))
        });
    }

    pub fn save(&mut self, ctx: &Context, design: &Design) {
        let snapshot = design.clone();
        self.submit(ctx, Operation::Save, move |active| {
            named(active)?.save(&snapshot)?;
            Ok(FileEvent::Saved(snapshot.to_json().to_owned()))
        });
    }

    pub fn recover(&mut self, ctx: &Context, design: &Design) {
        let snapshot = design.clone();
        self.submit(ctx, Operation::Recover, move |active| {
            named(active)?
                .recoverable_copy(&snapshot)
                .map(FileEvent::Recovery)
        });
    }

    #[cfg(test)]
    pub(super) fn simulate_save_sync_error(&mut self, ctx: &Context, replaced: bool) {
        self.submit(ctx, Operation::Save, move |_| {
            let cause = io::Error::other("synthetic folder sync failure");
            let error = if replaced {
                DirectorySyncError::Replacement(cause)
            } else {
                DirectorySyncError::Backup(cause)
            };
            Err(io::Error::other(error))
        });
    }

    fn send(&mut self, job: Job) -> io::Result<()> {
        if self.worker.is_none() {
            let (tx, rx) = mpsc::channel::<Job>();
            // The worker owns no sender. Dropping Files closes the channel
            // and releases its ProjectFile after any accepted job finishes.
            thread::Builder::new()
                .name("meridian-files".into())
                .spawn(move || {
                    let mut active = None;
                    for job in rx {
                        job(&mut active);
                    }
                })?;
            self.worker = Some(tx);
        }
        self.worker.as_ref().unwrap().send(job).map_err(|_| {
            io::Error::other("File worker stopped. Reopen the project before retrying.")
        })
    }

    fn submit(
        &mut self,
        ctx: &Context,
        operation: Operation,
        run: impl FnOnce(&mut Option<ProjectFile>) -> io::Result<FileEvent> + Send + 'static,
    ) {
        if self.busy() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.pending = Some((operation, rx));
        let action = operation.label();
        let wake = ctx.clone();
        let reply = tx.clone();
        let job = Box::new(move |active: &mut Option<ProjectFile>| {
            let result = match catch_unwind(AssertUnwindSafe(|| -> io::Result<_> {
                let event = run(active)?;
                Ok((event, named(active)?.path().to_owned()))
            })) {
                Ok(Ok(value)) => Ok(value),
                Ok(Err(e)) => {
                    let fault = e
                        .get_ref()
                        .and_then(|source| source.downcast_ref::<DirectorySyncError>())
                        .map_or(Fault::Io(e.kind()), |sync| match sync {
                            DirectorySyncError::Backup(_) => Fault::BackupSync,
                            DirectorySyncError::Replacement(_) => Fault::ReplacementSync,
                            DirectorySyncError::NewFile(_) => Fault::NewFileSync,
                        });
                    let text = if matches!(fault, Fault::ReplacementSync) {
                        "Project replaced. Folder sync failed. Retry Save or use Save As."
                            .to_owned()
                    } else {
                        format!("{action} failed. {e}")
                    };
                    Err((fault, text))
                }
                Err(_) => Err((
                    Fault::Interrupted,
                    format!(
                        "{action} failed. File operation interrupted. Verify the file before retrying."
                    ),
                )),
            };
            // Publish first so the next frame can collect the event even
            // if the event loop sleeps immediately after the repaint.
            if reply.send(result).is_ok() {
                wake.request_repaint();
            }
        });
        if let Err(e) = self.send(job) {
            // A later Open or Save As can establish a fresh session.
            self.worker = None;
            let _ = tx.send(Err((
                Fault::Start,
                format!("{action} could not start. {e}"),
            )));
            ctx.request_repaint();
        }
    }

    pub fn poll(&mut self) -> Option<Result<FileEvent, String>> {
        let &(operation, ref rx) = self.pending.as_ref()?;
        let result = match rx.try_recv() {
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => {
                self.worker = None;
                Err((
                    Fault::Stopped,
                    "File worker stopped unexpectedly. Verify the file before retrying.".into(),
                ))
            }
            Ok(result) => result,
        };
        self.pending = None;
        self.last_failure = result.as_ref().err().map(|(fault, _)| (operation, *fault));
        Some(result.map_err(|(_, text)| text).map(|(event, path)| {
            self.path = Some(path);
            event
        }))
    }
}

fn named(active: &mut Option<ProjectFile>) -> io::Result<&mut ProjectFile> {
    active
        .as_mut()
        .ok_or_else(|| io::Error::other("Choose Save As to name the project first."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        sync::atomic::{AtomicUsize, Ordering},
        time::{Duration, Instant},
    };

    const TIMEOUT: Duration = Duration::from_secs(10);
    const EXAMPLE: &str = include_str!("../../../examples/singlet.json");

    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "meridian-files-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path.canonicalize().unwrap())
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn finish(files: &mut Files) -> Result<FileEvent, String> {
        let start = Instant::now();
        assert!(files.busy());
        loop {
            if let Some(done) = files.poll() {
                assert!(!files.busy());
                assert!(files.poll().is_none());
                return done;
            }
            assert!(start.elapsed() < TIMEOUT);
            thread::sleep(Duration::from_millis(1));
        }
    }

    fn edited() -> Design {
        let mut p = Design::load(EXAMPLE, 1).unwrap().prescription().clone();
        p.surfaces.last_mut().unwrap().gap = 48.625;
        Design::compile(p, 2).unwrap()
    }

    #[test]
    fn save_reports_its_own_snapshot_and_recovery_keeps_the_original() {
        let dir = Folder::new();
        let path = dir.0.join("lens.json");
        let mut files = Files::default();
        let ctx = Context::default();
        let original = Design::load(EXAMPLE, 1).unwrap();
        files.save(&ctx, &original);
        assert!(finish(&mut files).unwrap_err().contains("Save As"));
        files.recover(&ctx, &original);
        assert!(finish(&mut files).is_err());
        files.save_as(&ctx, path.clone(), &original);
        assert!(files.path().is_none());
        let draft = edited();
        assert!(
            matches!(finish(&mut files), Ok(FileEvent::Saved(text)) if text == original.to_json())
        );
        assert_eq!(files.path(), Some(path.as_path()));

        files.recover(&ctx, &draft);
        let FileEvent::Recovery(copy) = finish(&mut files).unwrap() else {
            panic!()
        };
        assert_ne!(copy, path);
        assert_eq!(files.path(), Some(path.as_path()));
        assert_eq!(fs::read_to_string(&path).unwrap(), original.to_json());
        assert_eq!(fs::read_to_string(copy).unwrap(), draft.to_json());

        files.save(&ctx, &draft);
        assert!(
            matches!(finish(&mut files), Ok(FileEvent::Saved(text)) if text == draft.to_json())
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), draft.to_json());
    }

    #[test]
    fn published_sync_errors_have_closed_private_classifications() {
        let ctx = Context::default();
        let mut files = Files::default();

        files.simulate_save_sync_error(&ctx, true);
        let notice = finish(&mut files).unwrap_err();
        assert_eq!(
            notice,
            "Project replaced. Folder sync failed. Retry Save or use Save As."
        );
        assert!(files.replacement_unconfirmed());
        assert_eq!(files.failure_announcement(), "Save unconfirmed");
        assert!(files.report().unwrap().ends_with("Save · replacement-sync"));

        files.simulate_save_sync_error(&ctx, false);
        assert!(finish(&mut files).is_err());
        assert!(!files.replacement_unconfirmed());
        assert_eq!(files.failure_announcement(), "Save failed");
        assert!(files.report().unwrap().ends_with("Save · backup-sync"));
    }

    #[test]
    fn new_file_sync_error_keeps_operation_label_and_sanitized_report() {
        let ctx = Context::default();
        let mut files = Files::default();
        files.submit(&ctx, Operation::SaveAs, |_| {
            Err(io::Error::other(DirectorySyncError::NewFile(
                io::Error::other("/private/user/project.json sync detail"),
            )))
        });
        assert!(finish(&mut files).is_err());
        assert_eq!(files.failure_announcement(), "Save As failed");
        assert!(files.report().unwrap().ends_with("Save As · new-file-sync"));
        assert!(!files.report().unwrap().contains("private"));
    }

    #[test]
    fn failed_commands_keep_the_file_bound_to_the_editor() {
        let dir = Folder::new();
        let active = dir.0.join("active.json");
        let multi = dir.0.join("comparison.json");
        let invalid = dir.0.join("invalid.json");
        let comparison = include_str!("../../../examples/crown.json");
        fs::write(&multi, comparison).unwrap();
        fs::write(&active, EXAMPLE).unwrap();
        fs::write(&invalid, "{").unwrap();
        let mut files = Files::default();
        let ctx = Context::default();
        files.open(&ctx, active.clone());
        assert!(matches!(finish(&mut files), Ok(FileEvent::Opened(d)) if d.revision() == 1));
        files.open(&ctx, multi.clone());
        assert!(finish(&mut files).unwrap_err().contains("multi-field"));
        files.open(&ctx, invalid);
        assert!(finish(&mut files).is_err());
        files.save_as(&ctx, multi.clone(), &edited());
        assert!(finish(&mut files).is_err());
        assert_eq!(files.path(), Some(active.as_path()));
        files.save(&ctx, &edited());
        assert!(finish(&mut files).is_ok());
        assert_eq!(fs::read_to_string(&active).unwrap(), edited().to_json());
        assert_eq!(fs::read_to_string(multi).unwrap(), comparison);

        fs::write(&active, "external edits").unwrap();
        files.save(&ctx, &edited());
        assert!(finish(&mut files).is_err());
        assert_eq!(files.path(), Some(active.as_path()));
        let fresh = dir.0.join("copy.json");
        files.save_as(&ctx, fresh.clone(), &edited());
        assert!(finish(&mut files).is_ok());
        assert_eq!(files.path(), Some(fresh.as_path()));
        assert_eq!(fs::read_to_string(active).unwrap(), "external edits");
    }

    #[test]
    fn a_dead_worker_reports_an_error_then_allows_reopening() {
        let dir = Folder::new();
        let path = dir.0.join("lens.json");
        fs::write(&path, EXAMPLE).unwrap();
        let (tx, rx) = mpsc::channel();
        drop(rx);
        let mut files = Files {
            worker: Some(tx),
            ..Files::default()
        };
        let ctx = Context::default();
        files.open(&ctx, path.clone());
        assert!(finish(&mut files).unwrap_err().contains("stopped"));
        assert!(files.report().unwrap().ends_with("Open · worker-start"));
        assert!(files.path().is_none());
        files.open(&ctx, path.clone());
        assert!(matches!(finish(&mut files), Ok(FileEvent::Opened(_))));
        assert_eq!(files.path(), Some(path.as_path()));
    }

    #[test]
    fn pending_job_is_nonblocking_and_wakes_after_publication() {
        let (unblock, gate) = mpsc::channel();
        let (started, entered) = mpsc::channel();
        let (repaint, painted) = mpsc::channel();
        let ctx = Context::default();
        ctx.set_request_repaint_callback(move |_| {
            let _ = repaint.send(());
        });
        let mut files = Files::default();
        files.submit(&ctx, Operation::Open, move |_| {
            started.send(thread::current().id()).unwrap();
            gate.recv_timeout(TIMEOUT).unwrap();
            Err(io::Error::other("synthetic failure"))
        });
        assert_ne!(
            entered.recv_timeout(TIMEOUT).unwrap(),
            thread::current().id()
        );
        files.open(&ctx, "overlap.json".into());
        assert!(files.poll().is_none());
        assert!(files.busy());
        unblock.send(()).unwrap();
        painted.recv_timeout(TIMEOUT).unwrap();
        assert!(
            files
                .poll()
                .unwrap()
                .unwrap_err()
                .contains("synthetic failure")
        );
        assert!(!files.busy());
        assert!(files.path().is_none());
    }
    #[test]
    fn reports_do_not_include_paths_prescriptions_or_worker_messages() {
        let ctx = Context::default();
        let mut files = Files::default();
        let directory = Folder::new();
        let path = directory.0.join("private-prescription-7845.json");
        assert!(files.report().is_none());
        files.open(&ctx, path.clone());
        assert!(finish(&mut files).is_err());
        let expected = format!(
            "Meridian {}\n{} / {}\nOpen · not-found",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH
        );
        assert_eq!(files.report().unwrap(), expected);

        fs::write(&path, "PRIVATE INPUT 33.12345").unwrap();
        files.open(&ctx, path.clone());
        assert!(finish(&mut files).is_err());
        assert!(files.report().unwrap().ends_with("Open · invalid-data"));
        files.save_as(&ctx, path.clone(), &edited());
        assert!(finish(&mut files).is_err());
        let report = files.report().unwrap();
        assert!(report.ends_with("Save As · exists"), "{report}");
        assert!(!report.contains("7845") && !report.contains("48.625"));
        assert_eq!(fs::read_to_string(&path).unwrap(), "PRIVATE INPUT 33.12345");

        files.submit(&ctx, Operation::Save, |_| {
            Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "secret path /customer/33.12345",
            ))
        });
        assert!(finish(&mut files).unwrap_err().contains("secret path"));
        assert_eq!(
            files.report().unwrap(),
            expected.replace("Open · not-found", "Save · denied")
        );

        files.submit(&ctx, Operation::Recover, |_| panic!("PRIVATE PANIC"));
        assert!(finish(&mut files).unwrap_err().contains("interrupted"));
        assert_eq!(
            files.report().unwrap(),
            expected.replace("Open · not-found", "Recovery copy · interrupted")
        );
        files.save_as(&ctx, directory.0.join("ok.json"), &edited());
        finish(&mut files).unwrap();
        assert!(files.report().is_none());
    }
}
