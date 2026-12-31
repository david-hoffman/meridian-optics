//! Local project transactions. Only an opened, unmodified source can be replaced.
//! Use a fresh path for Save As or recovery. See docs/storage.md.
use crate::{
    Design, MAX_BYTES,
    saved_study::{MAX_STUDY_BYTES, SavedStudy},
    schema::Version,
};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Error, ErrorKind, Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::Arc,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

/// Keep the actual original bytes. Pretty-printing a valid hand-edited file may change it.
#[derive(Debug)]
pub struct ProjectFile {
    path: PathBuf,
    original: String,
    schema: Version,
    handle: File,
    pending_sync: bool,
}

/// A name was published, but the parent directory did not sync. Inspect
/// this payload with `io::Error::get_ref` before deciding what to retry.
#[derive(Debug)]
pub enum DirectorySyncError {
    /// The backup was created. This save did not replace the project.
    Backup(io::Error),
    /// The project was replaced. Keep the document dirty until a verified save.
    Replacement(io::Error),
    /// Save As or a recovery copy published a separate file.
    NewFile(io::Error),
}

impl std::fmt::Display for DirectorySyncError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Backup(e) => write!(
                f,
                "Backup folder sync failed. Project unchanged by this save. ({e})"
            ),
            Self::Replacement(e) => write!(
                f,
                "Project replaced. Folder sync failed. Retry Save or use Save As. ({e})"
            ),
            Self::NewFile(e) => write!(
                f,
                "New file published. Folder sync failed. Reopen to verify before retrying. ({e})"
            ),
        }
    }
}

impl std::error::Error for DirectorySyncError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Backup(e) | Self::Replacement(e) | Self::NewFile(e) => Some(e),
        }
    }
}

fn invalid(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::InvalidData, message.into())
}

fn resolve(path: &Path) -> io::Result<PathBuf> {
    if path.as_os_str().as_encoded_bytes().ends_with(b"/")
        || path.as_os_str().as_encoded_bytes().ends_with(b"/.")
        || path == Path::new(".")
    {
        return Err(invalid("expected a file name, not a directory"));
    }
    let absolute = std::path::absolute(path)?;
    let name = absolute
        .file_name()
        .ok_or_else(|| invalid("expected a file name"))?;
    Ok(absolute.parent().unwrap().canonicalize()?.join(name))
}

fn same_file(a: &File, b: &File) -> io::Result<bool> {
    let a = a.metadata()?;
    let b = b.metadata()?;
    Ok((a.dev(), a.ino()) == (b.dev(), b.ino()))
}

fn source(path: &Path) -> io::Result<File> {
    access(path, false)
}

fn access(path: &Path, write: bool) -> io::Result<File> {
    if !path.symlink_metadata()?.is_file() {
        return Err(invalid(
            "select a regular file directly, without a symbolic link",
        ));
    }
    let file = OpenOptions::new().read(true).write(write).open(path)?;
    if !file.metadata()?.is_file() {
        return Err(invalid("the selected file changed type"));
    }
    Ok(file)
}

fn read(file: &File) -> io::Result<String> {
    read_limited(file, MAX_BYTES, "project exceeds 8 MiB")
}

fn read_limited(file: &File, limit: usize, overflow: &str) -> io::Result<String> {
    let mut text = String::new();
    file.take(limit as u64 + 1).read_to_string(&mut text)?;
    if text.len() > limit {
        return Err(invalid(overflow));
    }
    Ok(text)
}

fn parse(text: &str, revision: u64) -> io::Result<Design> {
    Design::load(text, revision).map_err(|e| invalid(e.to_string()))
}

fn unique() -> String {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!(
        "{}-{}-{}",
        stamp.as_nanos(),
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    )
}

/// An unpublished sibling is never a recovery point.
struct Stage(PathBuf, File);

impl Drop for Stage {
    fn drop(&mut self) {
        // This private temporary name is owned only after successful create_new.
        if source(&self.0)
            .and_then(|f| same_file(&f, &self.1))
            .unwrap_or(false)
        {
            let _ = fs::remove_file(&self.0);
        }
    }
}

impl Stage {
    fn write(dest: &Path, text: &str) -> io::Result<Self> {
        let stage = Self::write_text(dest, text)?;
        parse(text, 0)?;
        Ok(stage)
    }

    fn write_text(dest: &Path, text: &str) -> io::Result<Self> {
        let path = dest.with_file_name(format!(".meridian-{}.tmp", unique()));
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)?;
        let mut stage = Self(path, file);
        stage.1.write_all(text.as_bytes())?;
        stage.1.sync_all()?;
        let copy = read(&source(&stage.0)?)?;
        if copy != text {
            return Err(invalid("project write did not read back exactly"));
        }
        Ok(stage)
    }

    fn verify(&self, text: &str) -> io::Result<()> {
        let current = source(&self.0)?;
        if !same_file(&current, &self.1)? || read(&current)? != text {
            return Err(invalid("temporary file changed before publication"));
        }
        Ok(())
    }

    fn publish_new(
        self,
        dest: &Path,
        text: &str,
        on_error: fn(Error) -> DirectorySyncError,
    ) -> io::Result<File> {
        let handle = self.1.try_clone()?;
        // This one operation refuses any existing destination, including dangling links.
        self.verify(text)?;
        fs::hard_link(&self.0, dest)?;
        drop(self);
        sync_directory(dest).map_err(|e| Error::other(on_error(e)))?;
        Ok(handle)
    }
}

/// Studio projects and reports use the same durable, exclusive publication as Save As.
pub(crate) fn publish_text(path: &Path, text: &str) -> io::Result<()> {
    let path = resolve(path)?;
    Stage::write_text(&path, text)?.publish_new(&path, text, DirectorySyncError::NewFile)?;
    Ok(())
}

pub(crate) fn read_studio(path: &Path, zmx: bool) -> io::Result<String> {
    let file = source(&resolve(path)?)?;
    if !zmx {
        return read(&file);
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_BYTES {
        return Err(invalid("ZMX exceeds 8 MiB"));
    }
    if bytes.starts_with(&[255, 254]) || bytes.starts_with(&[254, 255]) {
        if !bytes.len().is_multiple_of(2) {
            return Err(invalid("Truncated ZMX text"));
        }
        let words = bytes[2..]
            .chunks_exact(2)
            .map(|v| {
                if bytes[0] == 255 {
                    u16::from_le_bytes([v[0], v[1]])
                } else {
                    u16::from_be_bytes([v[0], v[1]])
                }
            })
            .collect::<Vec<_>>();
        return String::from_utf16(&words).map_err(|_| invalid("Invalid UTF-16 ZMX"));
    }
    String::from_utf8(bytes).map_err(|_| invalid("Expected UTF-8 or UTF-16 ZMX with BOM"))
}

fn sync_directory(path: &Path) -> io::Result<()> {
    #[cfg(test)]
    tests::before_directory_sync()?;
    File::open(path.parent().unwrap())?.sync_all()
}

enum Snapshot {
    Backup,
    Recovery,
}

fn snapshot(path: &Path, text: &str, snapshot: Snapshot) -> io::Result<PathBuf> {
    let (kind, on_error): (_, fn(Error) -> DirectorySyncError) = match snapshot {
        Snapshot::Backup => ("backup", DirectorySyncError::Backup),
        Snapshot::Recovery => ("recovery", DirectorySyncError::NewFile),
    };
    let base = path.file_name().unwrap();
    let mut name = if base.len() <= 128 {
        base.to_owned()
    } else {
        "project".into()
    };
    name.push(format!(".meridian-{kind}-{}.json", unique()));
    let target = path.with_file_name(name);
    Stage::write(&target, text)?.publish_new(&target, text, on_error)?;
    Ok(target)
}

/// One read-only file selected inside Imaging study. A project can use
/// either schema so the caller can explain where to edit a 1.0 lens.
#[derive(Debug)]
pub enum StudyInput {
    Project(Arc<Design>),
    Saved(SavedStudy),
}

impl StudyInput {
    /// Open one bounded regular file. Classify by its top-level format key,
    /// independent of its name. Never follow paths from the record.
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        #[derive(serde::Deserialize)]
        struct Header {
            #[serde(rename = "format")]
            _format: serde::de::IgnoredAny,
        }

        let file = source(&resolve(path.as_ref())?)?;
        let text = read_limited(&file, MAX_STUDY_BYTES, "saved study exceeds the size limit")?;
        // Only probe for the key. Validate the original text, including
        // duplicate keys, with the corresponding strict reader.
        if text.trim_start().starts_with('{') && serde_json::from_str::<Header>(&text).is_ok() {
            return SavedStudy::parse(&text)
                .map(Self::Saved)
                .map_err(|e| invalid(e.to_string()));
        }
        if text.len() > MAX_BYTES {
            return Err(invalid("project exceeds 8 MiB"));
        }
        Ok(Self::Project(Arc::new(parse(&text, 1)?)))
    }
}

impl ProjectFile {
    pub fn open(path: impl AsRef<Path>, revision: u64) -> io::Result<(Self, Design)> {
        let path = resolve(path.as_ref())?;
        let handle = source(&path)?;
        let original = read(&handle)?;
        let model = parse(&original, revision)?;
        Ok((
            Self {
                path,
                original,
                schema: model.prescription().schema,
                handle,
                pending_sync: false,
            },
            model,
        ))
    }

    /// Save As. Any existing destination fails, even if its content matches.
    pub fn create(path: impl AsRef<Path>, design: &Design) -> io::Result<Self> {
        let path = resolve(path.as_ref())?;
        let original = design.to_json().to_owned();
        let handle = Stage::write(&path, &original)?.publish_new(
            &path,
            &original,
            DirectorySyncError::NewFile,
        )?;
        Ok(Self {
            path,
            original,
            schema: design.prescription().schema,
            handle,
            pending_sync: false,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Publish the exact bytes read at Open (or last saved) at a fresh path.
    /// Use the same snapshot as the linked design even if another process
    /// has since replaced the source. This never changes the save target.
    pub fn backup_as(&self, path: impl AsRef<Path>) -> io::Result<()> {
        let path = resolve(path.as_ref())?;
        Stage::write(&path, &self.original)?.publish_new(
            &path,
            &self.original,
            DirectorySyncError::NewFile,
        )?;
        Ok(())
    }

    // Version 1.0 samples the incident beam and 1.1 samples the projected
    // stop. Saving must never switch sampling conventions implicitly.
    fn require_same_schema(&self, design: &Design) -> io::Result<()> {
        let next = design.prescription().schema;
        if next != self.schema {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                format!(
                    "The open project uses schema {}.{} and the new design uses {}.{}. Use Save As with a new path.",
                    self.schema.major, self.schema.minor, next.major, next.minor
                ),
            ));
        }
        Ok(())
    }

    /// Publish a timestamped, same-version recovery document without touching the source.
    pub fn recoverable_copy(&self, design: &Design) -> io::Result<PathBuf> {
        self.require_same_schema(design)?;
        snapshot(&self.path, design.to_json(), Snapshot::Recovery)
    }

    /// Save a design with the same schema. Return the backup path on
    /// replacement or None if no new replacement was necessary. After
    /// `DirectorySyncError::Replacement`, saving the same design checks the
    /// published bytes and identity and retries the sync without a new backup.
    /// Use create for other versions.
    pub fn save(&mut self, design: &Design) -> io::Result<Option<PathBuf>> {
        self.replace(design, || Ok(()))
    }

    fn replace(
        &mut self,
        design: &Design,
        before_publish: impl FnOnce() -> io::Result<()>,
    ) -> io::Result<Option<PathBuf>> {
        self.require_same_schema(design)?;
        // Serialize cooperating writers on the current inode. Re-open the name after
        // locking in case it has already been replaced since this handle was acquired.
        let lock = access(&self.path, true)?;
        lock.try_lock().map_err(Error::from)?;
        let unchanged = || -> io::Result<()> {
            let current = access(&self.path, true)?;
            let metadata = current.metadata()?;
            if metadata.permissions().readonly() {
                return Err(Error::new(
                    ErrorKind::PermissionDenied,
                    "read-only project, save a copy",
                ));
            }
            if !same_file(&current, &lock)? || !same_file(&current, &self.handle)? {
                return Err(Error::other("project was replaced on disk, reopen it"));
            }
            if read(&current)? != self.original {
                return Err(Error::other(
                    "project changed on disk, reopen it or save a copy",
                ));
            }
            Ok(())
        };
        unchanged()?;
        if self.original == design.to_json() {
            if self.pending_sync {
                self.confirm_replacement()?;
            }
            return Ok(None);
        }
        let stage = Stage::write(&self.path, design.to_json())?;
        let backup = snapshot(&self.path, &self.original, Snapshot::Backup)?;
        let next = stage.1.try_clone()?;
        before_publish()?;
        if read(&source(&backup)?)? != self.original {
            return Err(invalid("backup changed before replacement"));
        }
        stage.verify(design.to_json())?;
        unchanged()?;
        fs::rename(&stage.0, &self.path)?;
        self.handle = next;
        self.original = design.to_json().to_owned();
        self.pending_sync = true;
        self.confirm_replacement()?;
        Ok(Some(backup))
    }

    fn confirm_replacement(&mut self) -> io::Result<()> {
        sync_directory(&self.path).map_err(|e| Error::other(DirectorySyncError::Replacement(e)))?;
        self.pending_sync = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    const ORIGINAL: &str = include_str!("../../../examples/singlet.json");
    const IMAGING: &str = include_str!("../../../examples/achromat.json");

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("meridian-storage-{}", unique()));
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }
        fn file(&self) -> PathBuf {
            self.0.join("étalon.json")
        }
        fn matching(&self, suffix: &str) -> PathBuf {
            fs::read_dir(&self.0)
                .unwrap()
                .map(|e| e.unwrap().path())
                .find(|p| p.file_name().unwrap().to_string_lossy().contains(suffix))
                .unwrap()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    fn edited() -> Design {
        Design::load(&ORIGINAL.replace("49.152542372881356", "48.625"), 2).unwrap()
    }

    // Count only directory syncs in this test thread. Data and names are
    // written by the real save path, including the backup and rename.
    thread_local! {
        static EXIT_BEFORE_SYNC: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
        static FAIL_SYNC: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    pub(super) fn before_directory_sync() -> io::Result<()> {
        let exit = EXIT_BEFORE_SYNC.get();
        EXIT_BEFORE_SYNC.set(exit.saturating_sub(1));
        if exit == 1 {
            std::process::exit(74);
        }
        let remaining = FAIL_SYNC.get();
        FAIL_SYNC.set(remaining.saturating_sub(1));
        if remaining == 1 {
            return Err(Error::other("simulated folder failure"));
        }
        Ok(())
    }

    fn sync_error(err: &Error) -> &DirectorySyncError {
        err.get_ref().unwrap().downcast_ref().unwrap()
    }

    #[test]
    fn unconfirmed_replacement_retries_the_sync_without_another_backup() {
        let _files = crate::FILE_TESTS.read().unwrap();
        for source in [ORIGINAL, IMAGING] {
            let dir = Fixture::new();
            let raw = source.replace('\n', "\r\n");
            fs::write(dir.file(), &raw).unwrap();
            let (mut file, lens) = ProjectFile::open(dir.file(), 1).unwrap();
            let mut model = lens.prescription().clone();
            model.surfaces.last_mut().unwrap().gap += 0.25;
            let changed = Design::compile(model, 2).unwrap();
            FAIL_SYNC.set(2);
            let err = file.save(&changed).unwrap_err();
            assert!(matches!(
                sync_error(&err),
                DirectorySyncError::Replacement(_)
            ));
            let published = File::open(dir.file()).unwrap();
            assert_eq!(read(&published).unwrap(), changed.to_json());
            let backup = dir.matching(".meridian-backup-");
            assert_eq!(fs::read_to_string(&backup).unwrap(), raw);

            // A same-byte retry must really attempt the failed operation.
            FAIL_SYNC.set(1);
            let err = file.save(&changed).unwrap_err();
            assert!(matches!(
                sync_error(&err),
                DirectorySyncError::Replacement(_)
            ));
            assert_eq!(FAIL_SYNC.get(), 0);
            assert!(file.save(&changed).unwrap().is_none());
            FAIL_SYNC.set(1);
            assert!(file.save(&changed).unwrap().is_none());
            assert_eq!(FAIL_SYNC.replace(0), 1, "confirmed no-op attempted a sync");
            assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 2);
            assert!(same_file(&published, &File::open(dir.file()).unwrap()).unwrap());
            assert_eq!(fs::read_to_string(backup).unwrap(), raw);
            let next = file.save(&lens).unwrap().unwrap();
            assert_eq!(fs::read_to_string(next).unwrap(), changed.to_json());
            assert_eq!(fs::read_to_string(dir.file()).unwrap(), lens.to_json());
        }
    }

    #[test]
    fn unconfirmed_retry_checks_original_identity_and_bytes_first() {
        let _files = crate::FILE_TESTS.read().unwrap();
        for identical in [false, true] {
            let dir = Fixture::new();
            fs::write(dir.file(), ORIGINAL).unwrap();
            let (mut file, _) = ProjectFile::open(dir.file(), 1).unwrap();
            FAIL_SYNC.set(2);
            let err = file.save(&edited()).unwrap_err();
            assert!(matches!(
                sync_error(&err),
                DirectorySyncError::Replacement(_)
            ));
            let changed = edited();
            let external = if identical {
                let path = dir.0.join("external.json");
                fs::write(&path, changed.to_json()).unwrap();
                fs::rename(path, dir.file()).unwrap();
                changed.to_json()
            } else {
                fs::write(dir.file(), ORIGINAL).unwrap();
                ORIGINAL
            };
            FAIL_SYNC.set(1);
            let err = file.save(&changed).unwrap_err();
            assert!(err.to_string().contains("on disk"));
            assert_eq!(FAIL_SYNC.replace(0), 1);
            assert_eq!(fs::read_to_string(dir.file()).unwrap(), external);
        }
    }

    #[test]
    fn backup_and_new_file_sync_failures_do_not_replace_the_open_project() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let dir = Fixture::new();
        fs::write(dir.file(), ORIGINAL).unwrap();
        let original = File::open(dir.file()).unwrap();
        let (mut file, _) = ProjectFile::open(dir.file(), 1).unwrap();
        FAIL_SYNC.set(1);
        let err = file.save(&edited()).unwrap_err();
        assert!(matches!(sync_error(&err), DirectorySyncError::Backup(_)));
        let new = dir.0.join("new.json");
        FAIL_SYNC.set(1);
        let err = ProjectFile::create(&new, &edited()).unwrap_err();
        assert!(matches!(sync_error(&err), DirectorySyncError::NewFile(_)));
        assert_eq!(fs::read_to_string(new).unwrap(), edited().to_json());
        FAIL_SYNC.set(1);
        let err = file.recoverable_copy(&edited()).unwrap_err();
        assert!(matches!(sync_error(&err), DirectorySyncError::NewFile(_)));
        assert!(same_file(&original, &File::open(dir.file()).unwrap()).unwrap());
        assert_eq!(fs::read_to_string(dir.file()).unwrap(), ORIGINAL);
        assert!(file.save(&edited()).unwrap().is_some());
    }

    #[test]
    fn study_input_uses_the_content_of_one_selected_file() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let dir = Fixture::new();
        let path = dir.0.join("study.json");
        for text in [ORIGINAL, IMAGING] {
            fs::write(&path, text).unwrap();
            let StudyInput::Project(project) = StudyInput::open(&path).unwrap() else {
                panic!("ordinary prescription mistaken for a saved study");
            };
            assert_eq!(project.to_json(), Design::load(text, 1).unwrap().to_json());
        }
        let current = Design::load(IMAGING, 1).unwrap();
        let reference = Design::load(include_str!("../../../examples/crown.json"), 1).unwrap();
        let bytes = crate::saved_study::encode(
            current.prescription(),
            Some(reference.prescription()),
            crate::saved_study::StudyView {
                field: 3,
                line: Some(1),
                diagram: crate::saved_study::Diagram::RayFan,
            },
        )
        .unwrap();
        fs::write(&path, &bytes).unwrap();
        fs::rename(&path, dir.file()).unwrap();
        let StudyInput::Saved(record) = StudyInput::open(dir.file()).unwrap() else {
            panic!("moved study mistaken for a prescription");
        };
        assert_eq!((record.field, record.line), (3, Some(1)));
        assert_eq!(record.diagram, crate::saved_study::Diagram::RayFan);
        assert_eq!(record.current.to_json(), current.to_json());
        assert_eq!(record.reference.unwrap().to_json(), reference.to_json());
        assert_eq!(fs::read(dir.file()).unwrap(), bytes);
        assert_eq!(dir.0.read_dir().unwrap().count(), 1);
        symlink(dir.file(), &path).unwrap();
        assert!(StudyInput::open(&path).is_err());
        assert!(StudyInput::open(&dir.0).is_err());
    }

    #[test]
    fn study_input_bounds_both_formats_and_preserves_project_errors() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let dir = Fixture::new();
        let path = dir.file();
        let malformed = IMAGING.replace("\"azimuths\": 16", "\"azimuths\": false");
        for text in ["{", malformed.as_str()] {
            fs::write(&path, text).unwrap();
            assert_eq!(
                StudyInput::open(&path).unwrap_err().to_string(),
                ProjectFile::open(&path, 1).unwrap_err().to_string()
            );
        }
        for text in [r#"{"format":"meridian-study-1"}"#, r#"{"format":null}"#] {
            fs::write(&path, text).unwrap();
            assert!(
                StudyInput::open(&path)
                    .unwrap_err()
                    .to_string()
                    .contains("study")
            );
        }
        let design = Design::load(IMAGING, 1).unwrap();
        let mut bytes =
            crate::saved_study::encode(design.prescription(), None, Default::default()).unwrap();
        bytes.resize(MAX_BYTES + 1, b' ');
        fs::write(&path, &bytes).unwrap();
        assert!(matches!(StudyInput::open(&path), Ok(StudyInput::Saved(_))));
        bytes.resize(MAX_STUDY_BYTES + 1, b' ');
        fs::write(&path, bytes).unwrap();
        assert!(
            StudyInput::open(&path)
                .unwrap_err()
                .to_string()
                .contains("size limit")
        );
        let mut project = IMAGING.as_bytes().to_vec();
        project.resize(MAX_BYTES + 1, b' ');
        fs::write(&path, project).unwrap();
        assert_eq!(
            StudyInput::open(&path).unwrap_err().to_string(),
            "project exceeds 8 MiB"
        );
    }

    #[test]
    fn named_backup_is_an_exclusive_private_snapshot_of_the_validated_input() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let dir = Fixture::new();
        let raw = ORIGINAL.replace('\n', "\r\n");
        fs::write(dir.file(), &raw).unwrap();
        let (file, _) = ProjectFile::open(dir.file(), 1).unwrap();
        fs::write(dir.file(), IMAGING).unwrap();
        let backup = dir.0.join("backup.json");
        let link = dir.0.join("alias");
        symlink(&backup, &link).unwrap();
        assert!(file.backup_as(&link).is_err());
        assert!(!backup.exists());
        file.backup_as(&backup).unwrap();
        assert_eq!(fs::metadata(&backup).unwrap().mode() & 0o777, 0o600);
        assert!(file.backup_as(&backup).is_err());
        assert!(file.backup_as(dir.file()).is_err());
        assert_eq!(fs::read_to_string(&backup).unwrap(), raw);
        assert_eq!(fs::read_to_string(dir.file()).unwrap(), IMAGING);
    }

    #[test]
    fn successive_saves_preserve_handwritten_bytes_and_optical_values() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let dir = Fixture::new();
        let raw = ORIGINAL.replace('\n', "\r\n");
        fs::write(dir.file(), &raw).unwrap();
        let (mut file, original) = ProjectFile::open(dir.file(), 1).unwrap();
        let backup = file.save(&edited()).unwrap().unwrap();
        assert_eq!(fs::read_to_string(&backup).unwrap(), raw);
        assert_eq!(
            ProjectFile::open(backup, 3).unwrap().1.to_json(),
            original.to_json()
        );
        assert_eq!(
            ProjectFile::open(dir.file(), 4).unwrap().1.to_json(),
            edited().to_json()
        );
        assert!(file.save(&edited()).unwrap().is_none());
        let previous = file.save(&original).unwrap().unwrap();
        assert_eq!(fs::read_to_string(previous).unwrap(), edited().to_json());
        assert_eq!(fs::metadata(dir.file()).unwrap().mode() & 0o777, 0o600);
    }

    #[test]
    fn standalone_recovery_and_interruption_never_overwrite_the_last_good_design() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let dir = Fixture::new();
        fs::write(dir.file(), ORIGINAL).unwrap();
        let (mut file, _) = ProjectFile::open(dir.file(), 1).unwrap();
        let recovery = file.recoverable_copy(&edited()).unwrap();
        let result = file.replace(&edited(), || Err(Error::other("simulated interruption")));
        assert!(result.is_err());
        assert_eq!(fs::read_to_string(dir.file()).unwrap(), ORIGINAL);
        assert_eq!(
            fs::read_to_string(dir.matching("-backup-")).unwrap(),
            ORIGINAL
        );
        assert_eq!(
            ProjectFile::open(recovery, 2).unwrap().1.to_json(),
            edited().to_json()
        );
        assert!(
            fs::read_dir(&dir.0).unwrap().all(|e| !e
                .unwrap()
                .path()
                .to_string_lossy()
                .ends_with(".tmp"))
        );
    }

    fn interrupted_save_directory() -> PathBuf {
        let here = std::env::current_dir().unwrap();
        assert!(
            here.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("meridian-storage-")
        );
        here
    }

    fn run_interrupted_save(dir: &Fixture, test: &str, marker: &str, code: i32) {
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg(format!("storage::tests::{test}"))
            .arg("--nocapture")
            .current_dir(&dir.0)
            .env(marker, "1")
            .output()
            .unwrap();
        assert_eq!(child.status.code(), Some(code), "{child:?}");
    }

    fn change_gap(lens: &Design, increment_mm: f64) -> Design {
        let mut p = lens.prescription().clone();
        p.surfaces.last_mut().unwrap().gap += increment_mm;
        Design::compile(p, 2).unwrap()
    }

    #[test]
    fn abrupt_exit_after_study_copy_keeps_the_lens_and_its_draft() {
        use crate::recovery::{SourceStatus, Store};
        use std::sync::atomic::AtomicBool;

        let _files = crate::FILE_TESTS.write().unwrap();
        const CHILD: &str = "MERIDIAN_TEST_EXIT_AFTER_STUDY_COPY";
        const COPY: &str = "étude.json";
        const BEAM: &str = "8.2e+ µm";
        let cancel = AtomicBool::new(false);
        if std::env::var_os(CHILD).is_some() {
            let here = interrupted_save_directory();
            let (file, lens) = ProjectFile::open(here.join("étalon.json"), 1).unwrap();
            let mut journal = Store::at(here.join("sessions")).unwrap().journal();
            journal
                .checkpoint_beam(&change_gap(&lens, 0.125), Some(file.path()), BEAM)
                .unwrap();
            // As in study-copy, convert the saved lens, never the unfinished edit.
            let study = lens.verified_study_copy(2, &cancel).unwrap();
            EXIT_BEFORE_SYNC.set(1); // New file linked, parent folder not yet synced.
            ProjectFile::create(here.join(COPY), &study).unwrap();
            unreachable!("the study copy did not reach its folder sync");
        }

        let dir = Fixture::new();
        let path = dir.file();
        let copy = dir.0.join(COPY);
        let raw = ORIGINAL.replace('\n', "\r\n");
        fs::write(&path, &raw).unwrap();
        let (mut original, lens) = ProjectFile::open(&path, 1).unwrap();
        run_interrupted_save(
            &dir,
            "abrupt_exit_after_study_copy_keeps_the_lens_and_its_draft",
            CHILD,
            74,
        );
        assert!(same_file(&original.handle, &File::open(&path).unwrap()).unwrap());
        assert_eq!(fs::read_to_string(&path).unwrap(), raw);
        let expected = lens.verified_study_copy(2, &cancel).unwrap();
        let (study, reopened) = ProjectFile::open(&copy, 3).unwrap();
        assert_eq!(
            reopened.prescription().schema,
            Version { major: 1, minor: 1 }
        );
        assert_eq!(fs::read_to_string(&copy).unwrap(), expected.to_json());
        assert_eq!(
            ProjectFile::create(&copy, &expected).unwrap_err().kind(),
            ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 3); // Lens, study, sessions.

        let sessions = Store::at(dir.0.join("sessions")).unwrap();
        let catalog = sessions.scan().unwrap();
        assert_eq!(catalog.active, 0);
        assert!(catalog.invalid.is_empty());
        assert_eq!(catalog.entries.len(), 1);
        let entry = &catalog.entries[0];
        assert_eq!(entry.status, SourceStatus::Unchanged);
        let recovered = entry.restore(4).unwrap();
        assert_eq!(recovered.beam_draft.as_deref(), Some(BEAM));
        assert_eq!(
            recovered.design.to_json(),
            change_gap(&lens, 0.125).to_json()
        );
        let backup = original.save(&recovered.design).unwrap().unwrap();
        assert_eq!(fs::read_to_string(backup).unwrap(), raw);
        assert_eq!(
            fs::read_to_string(path).unwrap(),
            recovered.design.to_json()
        );
        assert!(same_file(&study.handle, &File::open(&copy).unwrap()).unwrap());
        assert_eq!(fs::read_to_string(copy).unwrap(), expected.to_json());
    }

    #[test]
    fn abrupt_exit_after_rename_preserves_the_project_and_older_journal() {
        use crate::recovery::{SourceStatus, Store};

        let _files = crate::FILE_TESTS.write().unwrap();
        const CHILD: &str = "MERIDIAN_TEST_EXIT_AFTER_RENAME";
        if std::env::var_os(CHILD).is_some() {
            let here = interrupted_save_directory();
            let (mut file, lens) = ProjectFile::open(here.join("étalon.json"), 1).unwrap();
            let mut journal = Store::at(here.join("sessions")).unwrap().journal();
            journal
                .checkpoint(&change_gap(&lens, 0.125), Some(file.path()), None)
                .unwrap();
            EXIT_BEFORE_SYNC.set(2); // First sync the backup, then exit after the rename.
            file.save(&change_gap(&lens, 0.25)).unwrap();
            unreachable!("the replacement did not reach its folder sync");
        }

        for source in [ORIGINAL, IMAGING] {
            let dir = Fixture::new();
            let path = dir.file();
            let raw = source.replace('\n', "\r\n");
            fs::write(&path, &raw).unwrap();
            let (mut stale, lens) = ProjectFile::open(&path, 1).unwrap();
            run_interrupted_save(
                &dir,
                "abrupt_exit_after_rename_preserves_the_project_and_older_journal",
                CHILD,
                74,
            );
            let backup = dir.matching(".meridian-backup-");
            let published = change_gap(&lens, 0.25);
            assert_eq!(fs::read_to_string(&backup).unwrap(), raw);
            assert_eq!(fs::read_to_string(&path).unwrap(), published.to_json());
            assert!(!same_file(&stale.handle, &File::open(&path).unwrap()).unwrap());

            let sessions = Store::at(dir.0.join("sessions")).unwrap();
            let catalog = sessions.scan().unwrap();
            assert_eq!(catalog.active, 0);
            assert!(catalog.invalid.is_empty());
            assert_eq!(catalog.entries.len(), 1);
            let entry = &catalog.entries[0];
            assert_eq!(entry.status, SourceStatus::Changed);
            let older = entry.restore(3).unwrap().design;
            assert_eq!(older.to_json(), change_gap(&lens, 0.125).to_json());
            assert!(stale.save(&older).is_err());
            assert_eq!(
                ProjectFile::create(&path, &older).unwrap_err().kind(),
                ErrorKind::AlreadyExists
            );

            let (mut fresh, current) = ProjectFile::open(&path, 4).unwrap();
            assert_eq!(current.to_json(), published.to_json());
            assert!(fresh.save(&current).unwrap().is_none());
            assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 3); // Project, backup, sessions.
            let edited = change_gap(&current, 0.5);
            let next_backup = fresh.save(&edited).unwrap().unwrap();
            assert_eq!(
                fs::read_to_string(next_backup).unwrap(),
                published.to_json()
            );
            assert_eq!(fs::read_to_string(backup).unwrap(), raw);
            assert_eq!(
                ProjectFile::open(&path, 5).unwrap().1.to_json(),
                edited.to_json()
            );
            assert_eq!(entry.restore(6).unwrap().design.to_json(), older.to_json());
        }
    }

    #[test]
    fn abrupt_replace_exit_keeps_both_schemas_and_allows_retry() {
        let _files = crate::FILE_TESTS.write().unwrap();
        const CHILD: &str = "MERIDIAN_TEST_INTERRUPT_REPLACE";
        if std::env::var_os(CHILD).is_some() {
            let here = interrupted_save_directory();
            let (mut file, lens) = ProjectFile::open(here.join("étalon.json"), 1).unwrap();
            file.replace(&change_gap(&lens, 0.25), || {
                // The stage and backup are durable to the extent of the
                // local fsync calls. Exit before rename without running Drop.
                std::process::exit(73);
            })
            .unwrap();
            unreachable!("the replacement hook was not reached");
        }

        for source in [ORIGINAL, IMAGING] {
            let dir = Fixture::new();
            let path = dir.file();
            let raw = source.replace('\n', "\r\n");
            fs::write(&path, &raw).unwrap();
            let original = File::open(&path).unwrap();
            let lens = Design::load(&raw, 1).unwrap();
            run_interrupted_save(
                &dir,
                "abrupt_replace_exit_keeps_both_schemas_and_allows_retry",
                CHILD,
                73,
            );
            assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 3);
            let backup = dir.matching(".meridian-backup-");
            let stage = dir.matching(".tmp");
            assert!(same_file(&original, &File::open(&path).unwrap()).unwrap());
            for file in [&path, &backup] {
                assert_eq!(fs::read_to_string(file).unwrap(), raw);
            }
            assert_eq!(
                fs::metadata(&stage).unwrap().permissions().mode() & 0o777,
                0o600
            );
            let pending = change_gap(&lens, 0.25);
            assert_eq!(fs::read_to_string(&stage).unwrap(), pending.to_json());

            // Retry a different edit. The original lock must be released.
            let (mut retry, current) = ProjectFile::open(&path, 3).unwrap();
            assert_eq!(current.to_json(), lens.to_json());
            let replacement = change_gap(&current, 0.5);
            let retry_backup = retry.save(&replacement).unwrap().unwrap();
            assert_ne!(backup, retry_backup);
            for file in [backup, retry_backup] {
                assert_eq!(fs::read_to_string(file).unwrap(), raw);
            }
            let (_, reopened) = ProjectFile::open(&path, 4).unwrap();
            assert_eq!(reopened.to_json(), replacement.to_json());
            assert_eq!(fs::read_to_string(&stage).unwrap(), pending.to_json());
        }
    }

    #[test]
    fn stale_documents_cannot_replace_an_external_save_or_an_identical_new_inode() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let dir = Fixture::new();
        let before = Design::load(ORIGINAL, 1).unwrap();
        for identical in [false, true] {
            let file = dir.0.join(format!("{identical}.json"));
            let mut opened = ProjectFile::create(&file, &before).unwrap();
            let other = if identical {
                before.to_json()
            } else {
                "external document"
            };
            if identical {
                fs::write(dir.file(), other).unwrap();
                fs::rename(dir.file(), &file).unwrap();
            } else {
                fs::write(&file, other).unwrap();
            }
            assert!(opened.save(&edited()).is_err());
            assert_eq!(fs::read_to_string(file).unwrap(), other);
        }
    }

    #[test]
    fn recheck_stage_backup_and_source_permissions_before_replacing() {
        let _files = crate::FILE_TESTS.read().unwrap();
        for fault in ["short stage", "other stage", "backup", "permissions"] {
            let dir = Fixture::new();
            fs::write(dir.file(), ORIGINAL).unwrap();
            let (mut opened, _) = ProjectFile::open(dir.file(), 1).unwrap();
            let result = opened.replace(&edited(), || {
                let stage = dir.matching(".tmp");
                match fault {
                    "short stage" => fs::write(stage, "invalid"),
                    "other stage" => {
                        fs::remove_file(&stage)?;
                        symlink(dir.file(), stage)
                    }
                    "backup" => fs::write(dir.matching("-backup-"), "invalid"),
                    _ => fs::set_permissions(dir.file(), fs::Permissions::from_mode(0o400)),
                }
            });
            assert!(result.is_err(), "{fault}");
            assert_eq!(fs::read_to_string(dir.file()).unwrap(), ORIGINAL);
            if fault == "other stage" {
                assert!(dir.matching(".tmp").is_symlink());
            }
        }
    }

    #[test]
    fn save_as_rechecks_the_stage_before_linking() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let dir = Fixture::new();
        let stage = Stage::write(&dir.file(), ORIGINAL).unwrap();
        let alternative = dir.0.join("other.json");
        fs::write(&alternative, ORIGINAL).unwrap();
        fs::remove_file(&stage.0).unwrap();
        symlink(alternative, &stage.0).unwrap();
        assert!(
            stage
                .publish_new(&dir.file(), ORIGINAL, DirectorySyncError::NewFile)
                .is_err()
        );
        assert!(!dir.file().exists());
    }

    #[test]
    fn refuse_overwrite_links_nonfiles_missing_or_invalid_documents() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let dir = Fixture::new();
        let file = dir.file();
        assert!(ProjectFile::create(file.join(""), &edited()).is_err());
        assert!(ProjectFile::open(&dir.0, 1).is_err());
        assert!(ProjectFile::open(&file, 1).is_err());
        fs::write(&file, b"broken").unwrap();
        assert!(ProjectFile::open(&file, 1).is_err());
        assert!(ProjectFile::create(&file, &edited()).is_err());
        assert_eq!(fs::read(&file).unwrap(), b"broken");
        fs::write(&file, ORIGINAL).unwrap();
        let link = dir.0.join("shortcut");
        symlink(&file, &link).unwrap();
        assert!(ProjectFile::open(&link, 1).is_err());
        assert!(ProjectFile::create(&link, &edited()).is_err());
        fs::remove_file(&file).unwrap();
        assert!(ProjectFile::create(link, &edited()).is_err());
        assert!(!file.exists());
    }

    #[test]
    fn save_as_race_has_one_winner_and_long_names_support_recovery() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let dir = Fixture::new();
        let file = dir.0.join("x".repeat(240));
        let mut winners: Vec<_> = std::thread::scope(|s| {
            let tasks: Vec<_> = (0..8)
                .map(|_| s.spawn(|| ProjectFile::create(&file, &edited())))
                .collect();
            tasks
                .into_iter()
                .filter_map(|t| t.join().unwrap().ok())
                .collect()
        });
        assert_eq!(winners.len(), 1);
        let recovery = winners[0].recoverable_copy(&edited()).unwrap();
        assert!(recovery.is_file());
        assert!(
            winners[0]
                .save(&Design::load(ORIGINAL, 7).unwrap())
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn cross_version_saves_require_a_separate_destination() {
        let _files = crate::FILE_TESTS.read().unwrap();
        for (source, other) in [(ORIGINAL, IMAGING), (IMAGING, ORIGINAL)] {
            let dir = Fixture::new();
            let raw = source.replace('\n', "\r\n");
            fs::write(dir.file(), &raw).unwrap();
            let before = File::open(dir.file()).unwrap();
            let (mut opened, model) = ProjectFile::open(dir.file(), 1).unwrap();
            let different = Design::load(other, 1).unwrap();

            let err = opened.save(&different).unwrap_err();
            assert_eq!(err.kind(), ErrorKind::InvalidInput);
            let reason = err.to_string();
            for detail in ["1.0", "1.1", "Save As"] {
                assert!(reason.contains(detail), "{reason}");
            }
            assert_eq!(
                opened.recoverable_copy(&different).unwrap_err().kind(),
                ErrorKind::InvalidInput
            );
            assert!(same_file(&before, &File::open(dir.file()).unwrap()).unwrap());
            assert_eq!(fs::read_to_string(dir.file()).unwrap(), raw);
            assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);

            // A distinct Save As creates its own binding. Both handles remain usable.
            let path = dir.0.join("separate.json");
            let mut separate = ProjectFile::create(&path, &different).unwrap();
            assert_eq!(
                separate.save(&model).unwrap_err().kind(),
                ErrorKind::InvalidInput
            );
            assert!(separate.save(&different).unwrap().is_none());
            let (_, reopened) = ProjectFile::open(path, 2).unwrap();
            assert_eq!(reopened.to_json(), different.to_json());
            let recovery = opened.recoverable_copy(&model).unwrap();
            assert_eq!(fs::read_to_string(recovery).unwrap(), model.to_json());
            assert_eq!(fs::read_to_string(dir.file()).unwrap(), raw);
        }
    }

    #[test]
    fn same_version_edits_preserve_the_prescription_and_exact_backup() {
        let _files = crate::FILE_TESTS.read().unwrap();
        for data in [ORIGINAL, IMAGING] {
            let dir = Fixture::new();
            fs::write(dir.file(), data).unwrap();
            let (mut file, design) = ProjectFile::open(dir.file(), 1).unwrap();
            let mut updated = design.prescription().clone();
            updated.surfaces.last_mut().unwrap().gap += 0.25;
            let next = Design::compile(updated.clone(), 2).unwrap();
            let copy = file.recoverable_copy(&next).unwrap();
            let backup = file.save(&next).unwrap().unwrap();
            assert_eq!(fs::read_to_string(backup).unwrap(), data);
            for path in [copy, dir.file()] {
                let (_, reopened) = ProjectFile::open(path, 3).unwrap();
                assert_eq!(reopened.prescription(), &updated);
                assert_eq!(reopened.to_json(), next.to_json());
            }
        }
    }

    #[test]
    fn unsupported_or_relabelled_versions_remain_untouched() {
        let _files = crate::FILE_TESTS.read().unwrap();
        for (data, major, minor) in [
            (ORIGINAL, 2, 0),
            (ORIGINAL, 1, 2),
            (IMAGING, 1, 2),
            (ORIGINAL, 1, 1),
            (IMAGING, 1, 0),
        ] {
            let dir = Fixture::new();
            let mut model: serde_json::Value = serde_json::from_str(data).unwrap();
            model["schema"] = serde_json::json!({"major": major, "minor": minor});
            let raw = model.to_string();
            fs::write(dir.file(), &raw).unwrap();
            assert_eq!(
                ProjectFile::open(dir.file(), 1).unwrap_err().kind(),
                ErrorKind::InvalidData
            );
            assert_eq!(fs::read_to_string(dir.file()).unwrap(), raw);
            assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
        }
    }
}
