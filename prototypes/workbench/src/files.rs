//! Keep ProjectFile and all filesystem calls on one background thread.
//! The shell must collect the pending result before closing or resetting.

use eframe::egui::Context;
use meridian_project::{Design, storage::ProjectFile};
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
type Reply = Result<(FileEvent, PathBuf), String>;

#[derive(Default)]
pub struct Files {
    path: Option<PathBuf>,
    worker: Option<Sender<Job>>,
    pending: Option<Receiver<Reply>>,
}

impl Files {
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// True through collection. The shell disables conflicting commands.
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    pub fn open(&mut self, ctx: &Context, path: PathBuf) {
        self.submit(ctx, "Open", move |active| {
            let (file, design) = ProjectFile::open(path, 1)?;
            if design.imaging().is_some() {
                return Err(io::Error::other(
                    "This workbench supports on-axis designs. Use the CLI for multi-field projects.",
                ));
            }
            *active = Some(file);
            Ok(FileEvent::Opened(design))
        });
    }

    pub fn save_as(&mut self, ctx: &Context, path: PathBuf, design: &Design) {
        let snapshot = design.clone();
        self.submit(ctx, "Save As", move |active| {
            let file = ProjectFile::create(path, &snapshot)?;
            *active = Some(file);
            Ok(FileEvent::Saved(snapshot.to_json().to_owned()))
        });
    }

    pub fn save(&mut self, ctx: &Context, design: &Design) {
        let snapshot = design.clone();
        self.submit(ctx, "Save", move |active| {
            named(active)?.save(&snapshot)?;
            Ok(FileEvent::Saved(snapshot.to_json().to_owned()))
        });
    }

    pub fn recover(&mut self, ctx: &Context, design: &Design) {
        let snapshot = design.clone();
        self.submit(ctx, "Recovery copy", move |active| {
            named(active)?
                .recoverable_copy(&snapshot)
                .map(FileEvent::Recovery)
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
        action: &'static str,
        run: impl FnOnce(&mut Option<ProjectFile>) -> io::Result<FileEvent> + Send + 'static,
    ) {
        if self.busy() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        let wake = ctx.clone();
        let reply = tx.clone();
        let job = Box::new(move |active: &mut Option<ProjectFile>| {
            let result = catch_unwind(AssertUnwindSafe(|| {
                let event = run(active)?;
                Ok((event, named(active)?.path().to_owned()))
            }))
            .unwrap_or_else(|_| {
                Err(io::Error::other(
                    "File operation interrupted. Verify the file before retrying.",
                ))
            })
            .map_err(|e| format!("{action} failed. {e}"));
            // Publish first so the next frame can collect the event even
            // if the event loop sleeps immediately after the repaint.
            if reply.send(result).is_ok() {
                wake.request_repaint();
            }
        });
        if let Err(e) = self.send(job) {
            // A later Open or Save As can establish a fresh session.
            self.worker = None;
            let _ = tx.send(Err(format!("{action} could not start. {e}")));
            ctx.request_repaint();
        }
    }

    pub fn poll(&mut self) -> Option<Result<FileEvent, String>> {
        let result = match self.pending.as_ref()?.try_recv() {
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => {
                self.worker = None;
                Err("File worker stopped unexpectedly. Verify the file before retrying.".into())
            }
            Ok(result) => result,
        };
        self.pending = None;
        Some(result.map(|(event, path)| {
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
        files.submit(&ctx, "Open", move |_| {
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
}
