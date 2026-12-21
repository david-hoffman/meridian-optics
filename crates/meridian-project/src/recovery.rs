//! User-local draft journals for named and untitled documents. See docs/recovery.md.
//! Calls perform synchronous disk I/O. Keep a Journal on the document's file worker.
use crate::{
    Design, MAX_BYTES,
    editor::{Column, Draft},
};
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsString,
    fs::{self, File, Metadata, OpenOptions, TryLockError},
    io::{self, Error, ErrorKind, Read, Write},
    os::unix::{
        ffi::{OsStrExt, OsStringExt},
        fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

/// Only the active edit. Recompute diagnostics when staging it in a new editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftText {
    pub row: usize,
    pub column: Column,
    pub text: String,
}

impl From<&Draft> for DraftText {
    fn from(d: &Draft) -> Self {
        Self {
            row: d.row,
            column: d.column,
            text: d.text.clone(),
        }
    }
}

/// Always open as untitled. No file handle or save destination travels with a recovery.
#[derive(Debug)]
pub struct Recovered {
    pub design: Design,
    pub draft: Option<DraftText>,
    /// Raw incident beam input, including an empty field. Mutually exclusive with draft.
    pub beam_draft: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceStatus {
    Untitled,
    /// The source metadata still matches the checkpoint observation.
    Unchanged,
    /// The source was replaced, modified or newly appeared since the checkpoint.
    Changed,
    Missing,
    Unavailable,
}

#[derive(Debug, Clone)]
pub struct Store {
    root: PathBuf,
    directory: Arc<File>,
}

#[derive(Debug)]
pub struct Journal {
    store: Store,
    path: PathBuf,
    state: JournalState,
}

#[derive(Debug)]
enum JournalState {
    Empty,
    // Holding the lock across edits distinguishes a live session from a crash.
    Published(File),
    // The name is gone, but the directory sync still needs confirmation.
    Removed,
}

#[derive(Debug, Default)]
pub struct Catalog {
    /// Inactive, validated checkpoints, newest first.
    pub entries: Vec<Entry>,
    pub active: usize,
    pub invalid: Vec<Issue>,
}

#[derive(Debug)]
pub struct Issue {
    pub path: PathBuf,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub timestamp_ms: u64,
    pub source: Option<PathBuf>,
    pub status: SourceStatus,
    pub name: String,
    /// A grid edit or an incident beam field is pending.
    pub has_draft: bool,
    store: Store,
    path: PathBuf,
    stamp: Stamp,
}

fn invalid(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::InvalidData, message.into())
}

fn unique() -> String {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!(
        "{}-{}-{}",
        t.as_nanos(),
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    )
}

// Record source metadata only. Discovery never reads a source project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stamp {
    dev: u64,
    ino: u64,
    len: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

impl Stamp {
    fn of(m: &Metadata) -> Self {
        Self {
            dev: m.dev(),
            ino: m.ino(),
            len: m.len(),
            modified: (m.mtime(), m.mtime_nsec()),
            changed: (m.ctime(), m.ctime_nsec()),
        }
    }

    fn source(path: &Path) -> io::Result<Self> {
        let m = path.symlink_metadata()?;
        if !m.is_file() {
            return Err(invalid("source is not a regular file"));
        }
        Ok(Self::of(&m))
    }
}

fn source_status(path: Option<&Path>, saved: Option<Stamp>) -> SourceStatus {
    let Some(path) = path else {
        return SourceStatus::Untitled;
    };
    match Stamp::source(path) {
        Ok(now) if Some(now) == saved => SourceStatus::Unchanged,
        Ok(_) => SourceStatus::Changed,
        Err(e) if e.kind() == ErrorKind::NotFound => SourceStatus::Missing,
        Err(_) => SourceStatus::Unavailable,
    }
}

// Length-delimited UTF-8 bodies avoid JSON escape expansion on a large paste.
// The version pins the column ordinals to Radius, Gap, Medium, SemiDiameter.
const MAGIC: &[u8] = b"MERIDIAN-RECOVERY-1\n";
// Beam records alone use version 2. An older reader must reject the entire
// record, even if the field is empty and the model itself is compatible.
const BEAM_MAGIC: &[u8; MAGIC.len()] = b"MERIDIAN-RECOVERY-2\n";
/// Maximum UTF-8 length of a single pending incident diameter.
/// Unlike rectangular grid pastes, the field holds just one scalar.
pub const MAX_BEAM_BYTES: usize = 4096;
const MAX_HEADER: usize = 64 * 1024;
const MAX_RECORD: usize = MAGIC.len() + MAX_HEADER + 1 + 2 * MAX_BYTES + 8;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    timestamp_ms: u64,
    source: Option<Vec<u8>>,
    stamp: Option<Stamp>,
    model_len: usize,
    draft: Option<(usize, usize, usize)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    beam_len: Option<usize>,
}

fn validate_source(path: &Path) -> io::Result<()> {
    let bytes = path.as_os_str().as_bytes();
    if !path.is_absolute() || path.file_name().is_none() || bytes.contains(&0) || bytes.len() > 8192
    {
        return Err(invalid(
            "expected an absolute source file path up to 8192 bytes",
        ));
    }
    Ok(())
}

// FNV-1a catches accidental damage, including changes that still form valid JSON.
// It is not an authentication code. Use only a trusted private directory.
fn checksum(data: &[u8]) -> [u8; 8] {
    data.iter()
        .fold(0xcbf29ce484222325_u64, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        })
        .to_le_bytes()
}

enum Edit<'a> {
    Grid(&'a DraftText),
    Beam(&'a str),
}

fn require_incident_beam(design: &Design, bytes: usize) -> io::Result<()> {
    if bytes > MAX_BEAM_BYTES {
        return Err(invalid("beam field exceeds 4 KiB"));
    }
    let version = design.prescription().schema;
    if version.major != 1 || version.minor != 0 {
        return Err(invalid("beam draft requires a version 1.0 project"));
    }
    Ok(())
}

fn encode(design: &Design, source: Option<&Path>, edit: Option<Edit<'_>>) -> io::Result<Vec<u8>> {
    if let Some(p) = source {
        validate_source(p)?;
    }
    let (draft, beam_len, text) = match edit {
        Some(Edit::Grid(d)) => {
            if d.row >= design.prescription().surfaces.len() {
                return Err(invalid("draft row out of bounds"));
            }
            let column = Column::ALL.iter().position(|&c| c == d.column).unwrap();
            (Some((d.row, column, d.text.len())), None, d.text.as_str())
        }
        Some(Edit::Beam(text)) => {
            require_incident_beam(design, text.len())?;
            (None, Some(text.len()), text)
        }
        None => (None, None, ""),
    };
    if text.len() > MAX_BYTES {
        return Err(invalid("draft exceeds 8 MiB"));
    }
    let model = design.to_json();
    let header = Header {
        timestamp_ms: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(Error::other)?
            .as_millis()
            .try_into()
            .map_err(Error::other)?,
        source: source.map(|p| p.as_os_str().as_bytes().to_vec()),
        stamp: source.and_then(|p| Stamp::source(p).ok()),
        model_len: model.len(),
        draft,
        beam_len,
    };
    let mut bytes = if beam_len.is_some() {
        BEAM_MAGIC
    } else {
        MAGIC
    }
    .to_vec();
    serde_json::to_writer(&mut bytes, &header)?;
    if bytes.len() > MAGIC.len() + MAX_HEADER || model.len() > MAX_BYTES {
        return Err(invalid("oversized recovery metadata or project"));
    }
    bytes.push(b'\n');
    bytes.extend_from_slice(model.as_bytes());
    bytes.extend_from_slice(text.as_bytes());
    bytes.extend_from_slice(&checksum(&bytes));
    Ok(bytes)
}

fn decode(bytes: &[u8], revision: u64) -> io::Result<(Header, Recovered)> {
    let beam = bytes.starts_with(BEAM_MAGIC);
    if bytes.len() > MAX_RECORD
        || bytes.len() < MAGIC.len() + 8
        || !(beam || bytes.starts_with(MAGIC))
    {
        return Err(invalid("unknown or invalid recovery format"));
    }
    let (record, check) = bytes.split_at(bytes.len() - 8);
    if check != checksum(record) {
        return Err(invalid("damaged recovery record"));
    }
    let content = &record[MAGIC.len()..];
    let end = content
        .iter()
        .take(MAX_HEADER + 1)
        .position(|&b| b == b'\n')
        .ok_or_else(|| invalid("invalid recovery header length"))?;
    let header: Header = serde_json::from_slice(&content[..end])?;
    if header.model_len > MAX_BYTES
        || header.beam_len.is_some() != beam
        || (beam && header.draft.is_some())
        || (header.source.is_none() && header.stamp.is_some())
        || serde_json::to_vec(&header)? != content[..end]
    {
        return Err(invalid("inconsistent recovery metadata"));
    }
    if let Some(path) = &header.source {
        validate_source(Path::new(std::ffi::OsStr::from_bytes(path)))?;
    }
    let (model, text) = content[end + 1..]
        .split_at_checked(header.model_len)
        .ok_or_else(|| invalid("truncated recovery project"))?;
    let design = Design::load(std::str::from_utf8(model).map_err(Error::other)?, revision)
        .map_err(|e| invalid(e.to_string()))?;
    if design.to_json().as_bytes() != model {
        return Err(invalid("noncanonical recovery project"));
    }
    if text.len() > MAX_BYTES {
        return Err(invalid("draft exceeds 8 MiB"));
    }
    let text = std::str::from_utf8(text).map_err(Error::other)?;
    let (draft, beam_draft) = match (header.draft, header.beam_len) {
        (Some((row, col, len)), None)
            if row < design.prescription().surfaces.len() && len == text.len() =>
        {
            let column = *Column::ALL
                .get(col)
                .ok_or_else(|| invalid("invalid draft column"))?;
            (
                Some(DraftText {
                    row,
                    column,
                    text: text.to_owned(),
                }),
                None,
            )
        }
        (None, Some(len)) if len == text.len() => {
            require_incident_beam(&design, text.len())?;
            (None, Some(text.to_owned()))
        }
        (None, None) if text.is_empty() => (None, None),
        _ => return Err(invalid("invalid draft position or length")),
    };
    Ok((
        header,
        Recovered {
            design,
            draft,
            beam_draft,
        },
    ))
}

// Check the path again after opening or locking. A name may have been replaced.
fn verify(path: &Path, file: &File) -> io::Result<Metadata> {
    let m = path.symlink_metadata()?;
    let held = file.metadata()?;
    if m.mode() & 0o077 != 0 {
        return Err(invalid("recovery location is no longer private"));
    }
    if (held.dev(), held.ino()) != (m.dev(), m.ino()) {
        return Err(Error::new(
            ErrorKind::WouldBlock,
            "recovery location changed, rescan",
        ));
    }
    Ok(m)
}

fn open_private(path: &Path) -> io::Result<File> {
    let m = path.symlink_metadata()?;
    if !m.is_file() || m.mode() & 0o077 != 0 {
        return Err(invalid("expected a private regular recovery file"));
    }
    let file = File::open(path)?;
    verify(path, &file)?;
    Ok(file)
}

fn read(file: &File) -> io::Result<Vec<u8>> {
    let len = file.metadata()?.len();
    if len > MAX_RECORD as u64 {
        return Err(invalid("recovery file too large"));
    }
    let mut data = Vec::with_capacity(len as usize);
    file.take(MAX_RECORD as u64 + 1).read_to_end(&mut data)?;
    if data.len() as u64 != len {
        return Err(invalid("recovery file changed during read"));
    }
    Ok(data)
}

impl Store {
    pub fn local() -> io::Result<Self> {
        let home = || {
            std::env::home_dir()
                .filter(|p| p.is_absolute())
                .ok_or_else(|| Error::other("no absolute home directory for recovery"))
        };
        #[cfg(target_os = "macos")]
        let data = home()?.join("Library/Application Support");
        #[cfg(not(target_os = "macos"))]
        let data = match std::env::var_os("XDG_DATA_HOME").map(PathBuf::from) {
            Some(path) if path.is_absolute() => path,
            _ => home()?.join(".local/share"),
        };
        Self::at(data.join("meridian-optics/recovery-v1"))
    }

    /// Use a dedicated, private local directory. Never change existing permissions.
    pub fn at(path: impl AsRef<Path>) -> io::Result<Self> {
        // A trailing slash or "/." would force symlink_metadata through a final link.
        let path = &path.as_ref().components().collect::<PathBuf>();
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)?;
        let m = path.symlink_metadata()?;
        if !m.is_dir() || m.mode() & 0o077 != 0 {
            return Err(invalid(
                "use a private recovery directory without a symbolic link",
            ));
        }
        let directory = Arc::new(File::open(path)?);
        verify(path, &directory)?;
        let root = path.canonicalize()?;
        verify(&root, &directory)?;
        Ok(Self { root, directory })
    }

    /// Each new session owns a distinct path, even when editing the same source.
    pub fn journal(&self) -> Journal {
        Journal {
            store: self.clone(),
            path: self.root.join(format!("meridian-{}.draft", unique())),
            state: JournalState::Empty,
        }
    }

    fn sync(&self) -> io::Result<()> {
        self.directory
            .sync_all()
            .map_err(|e| Error::other(format!("recovery directory changed but sync failed ({e})")))
    }

    pub fn scan(&self) -> io::Result<Catalog> {
        verify(&self.root, &self.directory)?;
        let mut catalog = Catalog::default();
        for child in fs::read_dir(&self.root)? {
            let child = child?;
            let name = child.file_name();
            let name = name.as_bytes();
            if !name.starts_with(b"meridian-") || !name.ends_with(b".draft") {
                continue;
            }
            let path = child.path();
            match self.inspect(&path) {
                Ok(Some(entry)) => catalog.entries.push(entry),
                Ok(None) => catalog.active += 1,
                // A writer may rename between open and lock, or clear during discovery.
                Err(e) if e.kind() == ErrorKind::WouldBlock => catalog.active += 1,
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                Err(e) => catalog.invalid.push(Issue {
                    path,
                    message: e.to_string().chars().take(512).collect(),
                }),
            }
        }
        catalog.entries.sort_by(|a, b| {
            b.timestamp_ms
                .cmp(&a.timestamp_ms)
                .then(a.path.cmp(&b.path))
        });
        Ok(catalog)
    }

    fn inspect(&self, path: &Path) -> io::Result<Option<Entry>> {
        let file = open_private(path)?;
        match file.try_lock() {
            Ok(()) => (),
            Err(TryLockError::WouldBlock) => return Ok(None),
            Err(TryLockError::Error(e)) => return Err(e),
        }
        let stamp = Stamp::of(&verify(path, &file)?);
        let (header, recovered) = decode(&read(&file)?, 0)?;
        let source = header
            .source
            .map(|bytes| PathBuf::from(OsString::from_vec(bytes)));
        Ok(Some(Entry {
            timestamp_ms: header.timestamp_ms,
            status: source_status(source.as_deref(), header.stamp),
            source,
            name: recovered
                .design
                .prescription()
                .name
                .chars()
                .take(256)
                .collect(),
            has_draft: recovered.draft.is_some() || recovered.beam_draft.is_some(),
            store: self.clone(),
            path: path.to_owned(),
            stamp,
        }))
    }
}

impl Entry {
    fn select(&self) -> io::Result<File> {
        verify(&self.store.root, &self.store.directory)?;
        let file = open_private(&self.path)?;
        file.try_lock().map_err(Error::from)?;
        if Stamp::of(&verify(&self.path, &file)?) != self.stamp {
            return Err(invalid("recovery changed since discovery, rescan"));
        }
        Ok(file)
    }

    /// Load only the chosen inactive checkpoint, leaving it available until discarded.
    pub fn restore(&self, revision: u64) -> io::Result<Recovered> {
        let file = self.select()?;
        Ok(decode(&read(&file)?, revision)?.1)
    }

    pub fn discard(&self) -> io::Result<()> {
        let _guard = self.select()?;
        fs::remove_file(&self.path)?;
        self.store
            .sync()
            .map_err(|e| Error::other(format!("{e}, rescan before retrying")))
    }
}

// Only a successful create_new gives permission to clean up this name.
struct Pending(PathBuf, File);

impl Drop for Pending {
    fn drop(&mut self) {
        if verify(&self.0, &self.1).is_ok() {
            let _ = fs::remove_file(&self.0);
        }
    }
}

impl Journal {
    /// After an error, keep the document dirty. Never treat a checkpoint as a save.
    pub fn checkpoint(
        &mut self,
        design: &Design,
        source: Option<&Path>,
        draft: Option<&DraftText>,
    ) -> io::Result<()> {
        self.publish(&encode(design, source, draft.map(Edit::Grid))?, |_| Ok(()))
    }

    /// Checkpoint one possibly invalid incident beam edit separately from the
    /// last valid version 1.0 design. Never submit a numeric value on restore.
    pub fn checkpoint_beam(
        &mut self,
        design: &Design,
        source: Option<&Path>,
        text: &str,
    ) -> io::Result<()> {
        self.publish(&encode(design, source, Some(Edit::Beam(text)))?, |_| Ok(()))
    }

    fn publish(
        &mut self,
        bytes: &[u8],
        before_publish: impl FnOnce(&Path) -> io::Result<()>,
    ) -> io::Result<()> {
        verify(&self.store.root, &self.store.directory)?;
        let pending = self.store.root.join(format!(".pending-{}", unique()));
        let file = OpenOptions::new()
            .write(true)
            .read(true)
            .create_new(true)
            .mode(0o600)
            .open(&pending)?;
        let mut stage = Pending(pending, file);
        stage.1.try_lock().map_err(Error::from)?;
        stage.1.write_all(bytes)?;
        stage.1.sync_all()?;
        before_publish(&stage.0)?;
        let copy = read(&open_private(&stage.0)?)?;
        if copy != bytes {
            return Err(invalid("recovery write did not read back exactly"));
        }
        decode(&copy, 0)?;
        // try_clone shares the Unix file description and keeps its lock alive.
        // The previous file stays locked until the new one is already public.
        let next = stage.1.try_clone()?;
        verify(&self.store.root, &self.store.directory)?;
        verify(&stage.0, &stage.1)?;
        if let JournalState::Published(previous) = &self.state {
            verify(&self.path, previous)?;
            fs::rename(&stage.0, &self.path)?;
        } else {
            fs::hard_link(&stage.0, &self.path)?;
        }
        // A new publication supersedes any pending removal. Even if sync
        // fails, hold its lock and treat the new name as the current file.
        self.state = JournalState::Published(next);
        drop(stage);
        self.store.sync()
    }

    /// Only after a confirmed save or deliberate discard. Drop alone preserves recovery.
    pub fn clear(&mut self) -> io::Result<()> {
        self.clear_with(Store::sync)
    }

    fn clear_with(&mut self, sync: impl FnOnce(&Store) -> io::Result<()>) -> io::Result<()> {
        if matches!(self.state, JournalState::Empty) {
            return Ok(());
        }
        verify(&self.store.root, &self.store.directory)?;
        if let JournalState::Published(current) = &self.state {
            verify(&self.path, current)?;
            fs::remove_file(&self.path)?;
            self.state = JournalState::Removed;
        } else {
            // Retry only the sync. A replacement (even a dangling symlink)
            // belongs to someone else and must never be unlinked here.
            match self.path.symlink_metadata() {
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) => return Err(e),
                Ok(_) => return Err(Error::new(ErrorKind::WouldBlock, "recovery path reused")),
            }
        }
        sync(&self.store)?;
        self.state = JournalState::Empty;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Editor;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::thread;

    const MODEL: &str = include_str!("../../../examples/singlet.json");
    const MULTI: &str = include_str!("../../../examples/achromat.json");

    struct Fixture(Store);
    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("meridian-test-{}", unique()));
            Self(Store::at(root).unwrap())
        }

        fn entry(&self) -> Entry {
            let mut catalog = self.0.scan().unwrap();
            assert!(catalog.invalid.is_empty());
            assert_eq!(catalog.entries.len(), 1);
            catalog.entries.pop().unwrap()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0.root).unwrap();
        }
    }

    #[test]
    fn untitled_survives_drop_and_invalid_text_stays_separate() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let f = Fixture::new();
        let mut journal = f.0.journal();
        let mut editor = Editor::new(Design::load(MODEL, 5).unwrap());
        let text = "oops\t−12.0\r\n\tµm\n";
        editor.stage(1, Column::Gap, text).unwrap();
        assert!(editor.preview().is_err());
        let draft = DraftText::from(editor.draft().unwrap());
        journal
            .checkpoint(editor.design(), None, Some(&draft))
            .unwrap();
        drop(journal);
        let entry = f.entry();
        assert_eq!(entry.status, SourceStatus::Untitled);
        assert!(entry.has_draft);
        assert!(entry.timestamp_ms > 0);
        assert_eq!(entry.name, "Focus a singlet");
        let recovered = entry.restore(123).unwrap();
        assert_eq!(recovered.design.revision(), 123);
        assert_eq!(recovered.design.to_json(), editor.design().to_json());
        assert_eq!(recovered.draft.unwrap(), draft);
        // Merely inspecting a recovery never consumes it.
        f.entry().discard().unwrap();
        assert!(f.0.scan().unwrap().entries.is_empty());
        assert!(entry.restore(1).is_err());
    }

    #[test]
    fn journal_preserves_raw_path_bytes_even_when_the_source_is_unavailable() {
        let _files = crate::FILE_TESTS.read().unwrap();
        // The journal records a Unix path as bytes. A mounted filesystem
        // may reject that name (EILSEQ on the macOS runner).
        let f = Fixture::new();
        let source =
            f.0.root
                .join(OsString::from_vec(b"lens-\xff.json".to_vec()));
        let design = Design::load(MODEL, 1).unwrap();
        f.0.journal()
            .checkpoint(&design, Some(&source), None)
            .unwrap();
        let entry = f.entry();
        assert_eq!(entry.source.as_deref(), Some(source.as_path()));
        assert!(matches!(
            entry.status,
            SourceStatus::Missing | SourceStatus::Unavailable
        ));
        assert_eq!(entry.restore(2).unwrap().design.to_json(), design.to_json());
    }

    #[test]
    fn named_session_detects_stale_source_and_never_writes_it() {
        let _files = crate::FILE_TESTS.read().unwrap();
        check_named_source(OsString::from("lens-光学.json"));
        #[cfg(target_os = "linux")]
        check_named_source(OsString::from_vec(b"lens-\xff.json".to_vec()));
    }

    fn check_named_source(filename: OsString) {
        let f = Fixture::new();
        let source = f.0.root.join(filename);
        fs::write(&source, MODEL).unwrap();
        let design = Design::load(MULTI, 0).unwrap();
        f.0.journal()
            .checkpoint(&design, Some(&source), None)
            .unwrap();
        let entry = f.entry();
        assert_eq!(entry.source.as_deref(), Some(source.as_path()));
        assert_eq!(entry.status, SourceStatus::Unchanged);
        assert_eq!(fs::read_to_string(&source).unwrap(), MODEL);
        fs::write(&source, "new user content").unwrap();
        assert_eq!(f.entry().status, SourceStatus::Changed);
        assert_eq!(entry.restore(9).unwrap().design.to_json(), design.to_json());
        assert_eq!(fs::read_to_string(&source).unwrap(), "new user content");
        fs::remove_file(&source).unwrap();
        assert_eq!(f.entry().status, SourceStatus::Missing);
        symlink("/dev/null", &source).unwrap();
        assert_eq!(f.entry().status, SourceStatus::Unavailable);
        entry.discard().unwrap();
        assert!(source.is_symlink());
    }

    #[test]
    fn two_sessions_same_source_and_repeated_replacement() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let f = Fixture::new();
        let viewer = Store::at(&f.0.root).unwrap();
        let source = f.0.root.join("lens.json");
        fs::write(&source, MODEL).unwrap();
        let a = Design::load(MODEL, 1).unwrap();
        let b = Design::load(MULTI, 2).unwrap();
        let mut left = f.0.journal();
        let mut right = viewer.journal();
        thread::scope(|scope| {
            scope.spawn(|| left.checkpoint(&a, Some(&source), None).unwrap());
            scope.spawn(|| right.checkpoint(&b, Some(&source), None).unwrap());
        });
        let catalog = viewer.scan().unwrap();
        assert_eq!(catalog.active, 2);
        assert!(catalog.entries.is_empty() && catalog.invalid.is_empty());
        drop(right);
        for model in [&b, &a, &b, &a] {
            left.checkpoint(model, Some(&source), None).unwrap();
            assert_eq!(viewer.scan().unwrap().active, 1);
            assert_eq!(f.entry().restore(7).unwrap().design.to_json(), b.to_json());
        }
        left.clear().unwrap();
        left.clear().unwrap();
        assert_eq!(viewer.scan().unwrap().active, 0);
        left.checkpoint(&a, Some(&source), None).unwrap();
        drop(left);
        let entries = viewer.scan().unwrap().entries;
        assert_eq!(entries.len(), 2);
        assert!(entries[0].timestamp_ms >= entries[1].timestamp_ms);
        assert_ne!(entries[0].name, entries[1].name);
        assert_eq!(fs::read_to_string(source).unwrap(), MODEL);
    }

    fn fail_sync(_: &Store) -> io::Result<()> {
        Err(Error::other("simulated directory sync failure"))
    }

    #[test]
    fn removed_checkpoint_needs_a_successful_directory_sync() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let f = Fixture::new();
        let mut session = f.0.journal();
        session.clear_with(|_| panic!("empty journal")).unwrap();
        let design = Design::load(MODEL, 1).unwrap();
        session.checkpoint(&design, None, None).unwrap();
        for _ in 0..2 {
            let error = session.clear_with(fail_sync).unwrap_err();
            assert_eq!(error.to_string(), "simulated directory sync failure");
            assert!(!session.path.try_exists().unwrap());
        }
        let mut synced = false;
        session
            .clear_with(|store| {
                store.sync()?;
                synced = true;
                Ok(())
            })
            .unwrap();
        assert!(synced);
        session.clear_with(|_| panic!("already synced")).unwrap();
    }

    #[test]
    fn removal_retry_refuses_a_substituted_name_or_directory() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let f = Fixture::new();
        let root = f.0.root.join("journal");
        let mut session = Store::at(&root).unwrap().journal();
        let design = Design::load(MODEL, 1).unwrap();
        session.checkpoint(&design, None, None).unwrap();
        session.clear_with(fail_sync).unwrap_err();
        symlink("missing", &session.path).unwrap();
        assert!(session.clear().is_err());
        assert!(session.checkpoint(&design, None, None).is_err());
        assert!(session.path.is_symlink());
        fs::remove_file(&session.path).unwrap();
        let old = f.0.root.join("old");
        fs::rename(&root, &old).unwrap();
        Store::at(&root).unwrap();
        assert!(session.clear().is_err());
        assert!(session.checkpoint(&design, None, None).is_err());
        fs::remove_dir(&root).unwrap();
        fs::rename(&old, &root).unwrap();
        session.clear_with(fail_sync).unwrap_err();
        session.clear().unwrap();
    }

    #[test]
    fn new_checkpoint_can_supersede_an_unconfirmed_removal() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let f = Fixture::new();
        let mut session = f.0.journal();
        let design = Design::load(MODEL, 1).unwrap();
        session.checkpoint(&design, None, None).unwrap();
        session.clear_with(fail_sync).unwrap_err();
        let draft = DraftText {
            row: 1,
            column: Column::Gap,
            text: "42.8e+ µm".into(),
        };
        session.checkpoint(&design, None, Some(&draft)).unwrap();
        assert_eq!(f.0.scan().unwrap().active, 1);
        assert_eq!(fs::read_dir(&f.0.root).unwrap().count(), 1);
        drop(session);
        let restored = f.entry().restore(2).unwrap();
        assert_eq!(restored.draft, Some(draft));
        assert_eq!(restored.design.to_json(), design.to_json());
    }

    #[test]
    fn interrupted_or_corrupt_update_keeps_previous_checkpoint() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let f = Fixture::new();
        let mut session = f.0.journal();
        let a = Design::load(MODEL, 0).unwrap();
        let b = Design::load(MULTI, 1).unwrap();
        session.checkpoint(&a, None, None).unwrap();
        let before = fs::read(&session.path).unwrap();
        let result = session.publish(&encode(&b, None, None).unwrap(), |temp| {
            assert_eq!(f.0.scan().unwrap().active, 1);
            fs::write(temp, "short").unwrap();
            Ok(())
        });
        assert!(result.is_err());
        assert_eq!(fs::read(&session.path).unwrap(), before);
        let result = session.publish(&encode(&b, None, None).unwrap(), |_| {
            Err(Error::other("simulated interruption"))
        });
        assert!(result.is_err());
        fs::write(f.0.root.join(".pending-orphan"), "incomplete").unwrap();
        drop(session);
        assert_eq!(f.entry().restore(0).unwrap().design.to_json(), a.to_json());
    }

    #[test]
    fn malformed_or_oversize_records_do_not_hide_valid_sessions() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let f = Fixture::new();
        let a = Design::load(MODEL, 0).unwrap();
        f.0.journal().checkpoint(&a, None, None).unwrap();
        let bytes = fs::read(&f.entry().path).unwrap();
        let mut damaged = bytes.clone();
        damaged[20] ^= 1;
        for bad in [&bytes[..bytes.len() - 1], &damaged, b""] {
            let path = f.0.journal().path;
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)
                .unwrap()
                .write_all(bad)
                .unwrap();
        }
        let huge = f.0.journal().path;
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&huge)
            .unwrap()
            .set_len(MAX_RECORD as u64 + 1)
            .unwrap();
        let catalog = f.0.scan().unwrap();
        assert_eq!(catalog.invalid.len(), 4);
        assert_eq!(catalog.entries.len(), 1);
        assert_eq!(
            catalog.entries[0].restore(3).unwrap().design.to_json(),
            a.to_json()
        );
    }

    #[test]
    fn boundaries_and_unsupported_versions() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let a = Design::load(MODEL, 0).unwrap();
        let mut draft = DraftText {
            row: 0,
            column: Column::Radius,
            text: String::new(),
        };
        for col in Column::ALL {
            draft.column = col;
            let bytes = encode(&a, None, Some(Edit::Grid(&draft))).unwrap();
            assert_eq!(decode(&bytes, 1).unwrap().1.draft.as_ref(), Some(&draft));
        }
        draft.row = usize::MAX;
        assert!(encode(&a, None, Some(Edit::Grid(&draft))).is_err());
        draft.row = 0;
        draft.text = "\0".repeat(MAX_BYTES);
        assert!(encode(&a, None, Some(Edit::Grid(&draft))).is_ok());
        draft.text.push('\n');
        assert!(encode(&a, None, Some(Edit::Grid(&draft))).is_err());
        assert!(encode(&a, Some(Path::new("relative")), None).is_err());
        let mut bytes = encode(&a, None, None).unwrap();
        bytes[0] ^= 1;
        assert!(decode(&bytes, 0).is_err());
    }

    #[test]
    fn private_modes_and_stale_actions_cannot_remove_substituted_files() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let f = Fixture::new();
        let design = Design::load(MODEL, 1).unwrap();
        let mut active = f.0.journal();
        active.checkpoint(&design, None, None).unwrap();
        assert_eq!(f.0.root.metadata().unwrap().mode() & 0o777, 0o700);
        assert_eq!(active.path.metadata().unwrap().mode() & 0o777, 0o600);
        let alias = f.0.root.join("alias");
        symlink(&f.0.root, &alias).unwrap();
        assert!(Store::at(&alias).is_err());
        assert!(Store::at(alias.join("")).is_err());
        assert!(Store::at(alias.join(".")).is_err());
        let public = f.0.root.join("public");
        fs::create_dir(&public).unwrap();
        fs::set_permissions(&public, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(Store::at(&public).is_err());
        let original = f.0.root.join("project.json");
        fs::write(&original, MODEL).unwrap();
        let parked = f.0.root.join("parked");
        fs::rename(&active.path, &parked).unwrap();
        symlink(&original, &active.path).unwrap();
        assert!(active.clear().is_err());
        assert!(active.checkpoint(&design, None, None).is_err());
        assert_eq!(f.0.scan().unwrap().invalid.len(), 1);
        assert_eq!(fs::read_to_string(&original).unwrap(), MODEL);
        fs::rename(&parked, &active.path).unwrap();
        drop(active);
        let old = f.entry();
        f.0.journal().checkpoint(&design, None, None).unwrap();
        let new =
            f.0.scan()
                .unwrap()
                .entries
                .into_iter()
                .find(|e| e.path != old.path)
                .unwrap();
        fs::rename(new.path, &old.path).unwrap();
        assert!(old.restore(0).is_err());
        assert!(old.discard().is_err());
        assert!(old.path.is_file());
    }

    #[test]
    fn abrupt_exit_while_writing_exposes_only_the_previous_checkpoint() {
        let _files = crate::FILE_TESTS.write().unwrap();
        // Re-enter this test in a child. Exit before rename without running Drop.
        const DIR: &str = "MERIDIAN_RECOVERY_CRASH_TEST_DIR";
        if let Some(path) = std::env::var_os(DIR) {
            let store = Store::at(path).unwrap();
            let mut session = store.journal();
            let previous = Design::load(MODEL, 0).unwrap();
            let next = Design::load(MULTI, 1).unwrap();
            session.checkpoint(&previous, None, None).unwrap();
            session
                .publish(&encode(&next, None, None).unwrap(), |_| {
                    assert_eq!(store.scan().unwrap().active, 1);
                    std::process::exit(73);
                })
                .unwrap();
            unreachable!();
        }
        let f = Fixture::new();
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "recovery::tests::abrupt_exit_while_writing_exposes_only_the_previous_checkpoint",
            ])
            .env(DIR, &f.0.root)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(73), "{result:?}");
        assert_eq!(
            f.entry().restore(1).unwrap().design.to_json(),
            Design::load(MODEL, 1).unwrap().to_json()
        );
        assert_eq!(f.0.scan().unwrap().active, 0);
        assert!(
            f.0.root.read_dir().unwrap().any(|e| e
                .unwrap()
                .file_name()
                .as_bytes()
                .starts_with(b".pending-"))
        );
    }

    #[test]
    fn scanning_during_rename_keeps_active_document_hidden() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let f = Fixture::new();
        let a = Design::load(MODEL, 0).unwrap();
        let b = Design::load(MULTI, 0).unwrap();
        let mut journal = f.0.journal();
        journal.checkpoint(&a, None, None).unwrap();
        thread::scope(|scope| {
            let updates = scope.spawn(|| {
                for _ in 0..12 {
                    journal.checkpoint(&b, None, None).unwrap();
                    journal.checkpoint(&a, None, None).unwrap();
                }
            });
            loop {
                let catalog = f.0.scan().unwrap();
                assert!(catalog.entries.is_empty() && catalog.invalid.is_empty());
                if updates.is_finished() {
                    break;
                }
            }
        });
        drop(journal);
        assert_eq!(f.entry().restore(1).unwrap().design.to_json(), a.to_json());
    }

    #[test]
    fn beam_journal_restores_only_the_verbatim_incident_field() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let f = Fixture::new();
        let design = Design::load(MODEL, 4).unwrap();
        let source = f.0.root.join("original.json");
        fs::write(&source, MODEL).unwrap();
        for text in ["", "  −0 µm\t光学\r\n\0", "25 mm"] {
            let mut journal = f.0.journal();
            journal
                .checkpoint_beam(&design, Some(&source), text)
                .unwrap();
            assert_eq!(f.0.scan().unwrap().active, 1);
            drop(journal);
            let entry = f.entry();
            assert!(entry.has_draft);
            assert_eq!(entry.status, SourceStatus::Unchanged);
            let restored = entry.restore(42).unwrap();
            assert_eq!(restored.design.revision(), 42);
            assert_eq!(restored.design.to_json(), design.to_json());
            assert!(restored.draft.is_none());
            assert_eq!(restored.beam_draft.as_deref(), Some(text));
            entry.discard().unwrap();
        }
        assert_eq!(fs::read_to_string(source).unwrap(), MODEL);
    }

    #[test]
    fn beam_and_grid_replacements_keep_their_own_format() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let f = Fixture::new();
        let d = Design::load(MODEL, 0).unwrap();
        let mut journal = f.0.journal();
        let grid = DraftText {
            row: 1,
            column: Column::Gap,
            text: "bad".into(),
        };
        for draft in [Some(&grid), None] {
            journal.checkpoint_beam(&d, None, "").unwrap();
            let previous = fs::read(&journal.path).unwrap();
            assert!(!previous.starts_with(MAGIC));
            let multi = Design::load(MULTI, 2).unwrap();
            assert!(journal.checkpoint_beam(&multi, None, "8").is_err());
            assert!(
                journal
                    .checkpoint_beam(&d, None, &"x".repeat(MAX_BEAM_BYTES + 1))
                    .is_err()
            );
            assert!(
                journal
                    .checkpoint_beam(&d, None, &"x".repeat(MAX_BYTES + 1))
                    .is_err()
            );
            assert_eq!(fs::read(&journal.path).unwrap(), previous);
            journal.checkpoint(&d, None, draft).unwrap();
            let bytes = fs::read(&journal.path).unwrap();
            let (header, old) = decode(&bytes, 5).unwrap();
            assert_eq!(old.draft.as_ref(), draft);
            assert!(old.beam_draft.is_none());
            let field = if draft.is_some() { "[1,1,3]" } else { "null" };
            let body = if draft.is_some() { "bad" } else { "" };
            let expected = format!(
                "MERIDIAN-RECOVERY-1\n{{\"timestamp_ms\":{},\"source\":null,\"stamp\":null,\"model_len\":{},\"draft\":{field}}}\n{}{body}",
                header.timestamp_ms,
                d.to_json().len(),
                d.to_json()
            );
            assert_eq!(&bytes[..bytes.len() - 8], expected.as_bytes());
        }
    }

    #[test]
    fn checksummed_beam_records_reject_inconsistent_metadata_and_payloads() {
        let _files = crate::FILE_TESTS.read().unwrap();
        let d = Design::load(MODEL, 0).unwrap();
        let multi = Design::load(MULTI, 1).unwrap();
        let record = |version, model: &Design, fields, text: &[u8]| {
            let mut bytes = format!(
                "MERIDIAN-RECOVERY-{version}\n{{\"timestamp_ms\":1,\"source\":null,\"stamp\":null,\"model_len\":{},{fields}}}\n{}",
                model.to_json().len(), model.to_json()
            ).into_bytes();
            bytes.extend_from_slice(text);
            bytes.extend_from_slice(&checksum(&bytes));
            decode(&bytes, 2)
        };
        let beam = r#""draft":null,"beam_len":1"#;
        assert_eq!(
            record(2, &d, beam, b"X").unwrap().1.beam_draft.as_deref(),
            Some("X")
        );
        assert!(record(1, &d, beam, b"X").is_err());
        assert!(record(3, &d, beam, b"X").is_err());
        assert!(record(2, &multi, beam, b"X").is_err());
        assert!(record(2, &d, beam, b"").is_err());
        assert!(record(2, &d, beam, b"XX").is_err());
        assert!(record(2, &d, beam, &[0xff]).is_err());
        assert!(record(2, &d, r#""draft":null"#, b"").is_err());
        assert!(record(2, &d, r#""draft":[0,0,1],"beam_len":1"#, b"X").is_err());
        let mut text = vec![0; MAX_BEAM_BYTES];
        let fields = format!(r#""draft":null,"beam_len":{MAX_BEAM_BYTES}"#);
        assert!(record(2, &d, &fields, &text).is_ok());
        text.push(0);
        let fields = format!(r#""draft":null,"beam_len":{}"#, text.len());
        assert!(record(2, &d, &fields, &text).is_err());
    }
}
