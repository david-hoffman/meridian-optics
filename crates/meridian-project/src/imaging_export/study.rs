//! New-directory exports of immutable CPU snapshots. The last valid
//! study.json is the completion record for the whole set, including the
//! selected field and spectrum. Every configured area sample is exported.
use super::{table, write_comparison};
use crate::{
    comparison::check_sampling, job::JobError, saved_study::StudyView, worker::ImagingSnapshot,
};
use meridian_core::Cancelled;
use std::{
    fs::{self, File},
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

// Use fixed relative names, never a project title or surface ID. On the
// supported desktop targets keep the created inodes alive until commit.
// A failed write must not remove a new occupant of the same path.
#[derive(Default)]
struct Output {
    files: Vec<(PathBuf, File)>,
    dirs: Vec<Folder>,
}

struct Folder {
    path: PathBuf,
    #[cfg(unix)]
    handle: File,
}

impl Folder {
    fn unchanged(&self) -> bool {
        #[cfg(unix)]
        {
            original(&self.path, &self.handle)
        }
        #[cfg(not(unix))]
        {
            self.path.is_dir()
        }
    }
}

#[cfg(unix)]
fn sync_folder(handle: &File) -> io::Result<()> {
    #[cfg(test)]
    tests::before_directory_sync()?;
    handle.sync_all().map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("Folder sync failed. Check the destination before retrying. ({error})"),
        )
    })
}

impl Output {
    fn directory(&mut self, path: &Path) -> io::Result<()> {
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(path)?;
        #[cfg(unix)]
        let handle = {
            // Opening a handle can fail even after mkdir succeeds, e.g.
            // if the process has just exhausted its file descriptors.
            let created = path.symlink_metadata()?;
            File::open(path).inspect_err(|_| {
                if created.is_dir() && same_entry(path, &created) {
                    let _ = fs::remove_dir(path);
                }
            })?
        };
        self.dirs.push(Folder {
            path: path.to_owned(),
            #[cfg(unix)]
            handle,
        });
        Ok(())
    }

    fn file(&mut self, path: PathBuf) -> io::Result<File> {
        let file = File::create_new(&path)?;
        self.files.push((path, file));
        self.files.last().unwrap().1.try_clone()
    }

    fn check(&self) -> io::Result<()> {
        if self.dirs.iter().any(|d| !d.unchanged()) {
            return Err(io::Error::other("An output folder changed during export"));
        }
        for (path, file) in &self.files {
            if !original(path, file) {
                return Err(io::Error::other("An output file changed during export"));
            }
            file.sync_all()?;
        }
        // Persist the names of the reports before writing the completion
        // record. The export root was created first, so sync it last.
        #[cfg(unix)]
        for dir in self.dirs.iter().rev() {
            sync_folder(&dir.handle)?;
        }
        Ok(())
    }

    fn finish(mut self, record: &File) -> io::Result<()> {
        record.sync_all()?;
        #[cfg(unix)]
        {
            let root = &self.dirs[0];
            if !root.unchanged() {
                return Err(io::Error::other("The export folder changed during export"));
            }
            // Persist study.json itself, then the new export folder name.
            sync_folder(&root.handle)?;
            let parent = root
                .path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."));
            sync_folder(&File::open(parent)?)?;
            if !root.unchanged() || !original(&root.path.join("study.json"), record) {
                return Err(io::Error::other(
                    "The completion record changed during export",
                ));
            }
        }
        // Until the last sync succeeds, keep identity-checked cleanup armed.
        self.files.clear();
        self.dirs.clear();
        Ok(())
    }
}

#[cfg(unix)]
fn same_entry(path: &Path, created: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    path.symlink_metadata()
        .is_ok_and(|now| now.dev() == created.dev() && now.ino() == created.ino())
}

#[cfg(unix)]
fn original(path: &Path, file: &File) -> bool {
    file.metadata()
        .is_ok_and(|created| same_entry(path, &created))
}

#[cfg(not(unix))]
fn original(path: &Path, _file: &File) -> bool {
    path.symlink_metadata().is_ok_and(|m| m.is_file())
}

impl Drop for Output {
    fn drop(&mut self) {
        for (path, file) in self.files.iter().rev() {
            if original(path, file) {
                let _ = fs::remove_file(path);
            }
        }
        // A non-empty directory may contain a file we never created.
        for dir in self.dirs.iter().rev() {
            if dir.unchanged() {
                let _ = fs::remove_dir(&dir.path);
            }
        }
    }
}

impl ImagingSnapshot {
    /// Export this result and optionally its compatible reference. Use a new
    /// directory under a trusted parent, with no concurrent changes. Field
    /// and line are zero-based. None selects the combined spectrum.
    /// The selection is metadata only. No original path is read or recorded.
    /// Only a complete, valid study.json marks success. Cleanup after errors
    /// is best effort. An interruption can leave an incomplete folder.
    pub fn export_study(
        &self,
        destination: &Path,
        reference: Option<&Self>,
        field: usize,
        line: Option<usize>,
        cancel: &AtomicBool,
    ) -> Result<(), JobError> {
        self.export_study_view(
            destination,
            reference,
            StudyView {
                field,
                line,
                ..Default::default()
            },
            cancel,
        )
    }

    /// Like [Self::export_study], with an explicit initial diagram.
    pub fn export_study_view(
        &self,
        destination: &Path,
        reference: Option<&Self>,
        view: StudyView,
        cancel: &AtomicBool,
    ) -> Result<(), JobError> {
        let check = || -> Result<(), JobError> {
            if cancel.load(Ordering::Relaxed) {
                return Err(Cancelled.into());
            }
            Ok(())
        };
        check()?;
        if view.field >= self.report().fields.len()
            || view
                .line
                .is_some_and(|i| i >= self.design().wavelengths().len())
        {
            return Err("Selected field or wavelength outside the study".into());
        }
        if let Some(other) = reference {
            check_sampling(other.design(), self.design())?;
        }

        let mut output = Output::default();
        output.directory(destination)?;
        for (role, snapshot) in [("reference", reference), ("current", Some(self))] {
            let Some(snapshot) = snapshot else { continue };
            check()?;
            let dir = destination.join(role);
            output.directory(&dir)?;
            write_comparison(snapshot.design(), snapshot.report(), cancel, &mut |name| {
                output.file(dir.join(name))
            })?;
        }
        let mut csv = BufWriter::new(output.file(destination.join("metrics.csv"))?);
        table::write(
            &mut csv,
            reference.map(|r| (r.design().as_ref(), r.report().as_ref())),
            (self.design(), self.report()),
            cancel,
        )?;
        csv.flush()?;
        drop(csv);
        output.check()?;

        check()?;
        // The selected file is sufficient for a fresh CPU calculation.
        // A viewer need not follow links or import previously traced data.
        let bytes = crate::saved_study::encode(
            self.design().prescription(),
            reference.map(|s| s.design().prescription()),
            view,
        )?;
        check()?;
        let mut record = output.file(destination.join("study.json"))?;
        record.write_all(&bytes)?;
        output.finish(&record)?;
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::Design;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Arc;

    // Inject one failure in the current export only. Other threads still
    // sync their real directories, including concurrent workspace tests.
    thread_local! {
        static FAIL_AT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    pub(super) fn before_directory_sync() -> io::Result<()> {
        let remaining = FAIL_AT.get();
        FAIL_AT.set(remaining.saturating_sub(1));
        if remaining == 1 {
            return Err(io::Error::other("simulated directory writeback error"));
        }
        Ok(())
    }

    #[test]
    fn folder_sync_errors_abort_export_and_allow_retry() {
        let parent =
            std::env::temp_dir().join(format!("meridian-study-sync-{}", std::process::id()));
        fs::create_dir(&parent).unwrap();
        let destination = parent.join("Standalone · λ");
        let other = parent.join("untouched");
        fs::write(&other, "unrelated").unwrap();
        let cancel = AtomicBool::new(false);
        let load = |source| {
            let design = Design::load(source, 1).unwrap();
            ImagingSnapshot::compute(Arc::new(design), &cancel).unwrap()
        };
        let crown = load(include_str!("../../../../examples/crown.json"));
        let achromat = load(include_str!("../../../../examples/achromat.json"));
        for (reference, count) in [(None, 4), (Some(&crown), 5)] {
            let export = || achromat.export_study(&destination, reference, 3, Some(0), &cancel);
            // Role(s), destination before study.json, destination after
            // study.json, parent of the new export directory.
            for stage in 1..=count {
                FAIL_AT.set(stage);
                let err = export().unwrap_err();
                assert!(
                    err.to_string()
                        .contains("simulated directory writeback error")
                );
                assert_eq!(FAIL_AT.get(), 0);
                assert!(!destination.exists());
                assert_eq!(fs::read_to_string(&other).unwrap(), "unrelated");
            }
            export().unwrap();
            assert!(destination.join("study.json").is_file());
            assert_eq!(destination.join("reference").is_dir(), reference.is_some());
            fs::remove_dir_all(&destination).unwrap();
        }
        fs::remove_file(other).unwrap();
        fs::remove_dir(parent).unwrap();
    }

    #[test]
    fn completion_record_must_still_belong_to_the_export() {
        let dir = std::env::temp_dir().join(format!("meridian-record-{}", std::process::id()));
        let path = dir.join("study.json");
        let moved = dir.join("moved");
        let mut output = Output::default();
        output.directory(&dir).unwrap();
        let record = output.file(path.clone()).unwrap();
        fs::rename(&path, &moved).unwrap();
        fs::write(&path, "other").unwrap();
        let error = output.finish(&record).unwrap_err();
        assert!(error.to_string().contains("completion record changed"));
        assert_eq!(fs::read_to_string(&path).unwrap(), "other");
        fs::remove_file(path).unwrap();
        fs::remove_file(moved).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn cancellation_after_rays_removes_the_incomplete_bundle() {
        let dir = std::env::temp_dir().join(format!("meridian-cleanup-{}", std::process::id()));
        let cancel = AtomicBool::new(false);
        let d = Design::load(include_str!("../../../../examples/crown.json"), 1).unwrap();
        let snapshot = ImagingSnapshot::compute(Arc::new(d), &cancel).unwrap();
        {
            let mut output = Output::default();
            output.directory(&dir).unwrap();
            assert_eq!(dir.metadata().unwrap().permissions().mode() & 0o077, 0);
            let role = dir.join("current");
            output.directory(&role).unwrap();
            let result =
                write_comparison(snapshot.design(), snapshot.report(), &cancel, &mut |name| {
                    if name == "prescription.json" {
                        assert!(role.join("rays.csv").metadata()?.len() > 1000);
                        cancel.store(true, Ordering::Relaxed);
                    }
                    output.file(role.join(name))
                });
            assert!(result.unwrap_err().is::<Cancelled>());
        }
        assert!(!dir.exists());
    }

    #[test]
    fn cleanup_skips_replaced_files_and_empty_folders() {
        let dir = std::env::temp_dir().join(format!("meridian-replacement-{}", std::process::id()));
        let role = dir.join("reference");
        let metrics = dir.join("metrics.csv");
        let moved = dir.join("moved");
        {
            let mut output = Output::default();
            output.directory(&dir).unwrap();
            output.directory(&role).unwrap();
            output.file(metrics.clone()).unwrap();
            fs::remove_file(&metrics).unwrap();
            fs::write(&metrics, "other").unwrap();
            assert!(output.check().is_err());
            fs::rename(&role, &moved).unwrap();
            fs::create_dir(&role).unwrap();
            assert!(!output.dirs.last().unwrap().unchanged());
        }
        assert_eq!(fs::read_to_string(&metrics).unwrap(), "other");
        for d in [role, moved] {
            fs::remove_dir(d).unwrap();
        }
        fs::remove_file(metrics).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
