//! Debounced recovery snapshots. Keep one operation in flight. Ordinary project
//! operations live in files.rs and never borrow the recovery journal.
use eframe::egui::{self, Context};
use meridian_project::{
    Design,
    editor::Editor,
    recovery::{Catalog, DraftText, Entry, Recovered, SourceStatus, Store},
};
use std::{
    io,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const INTERVAL: Duration = Duration::from_millis(650);
const RETRY: Duration = Duration::from_secs(2);

struct Mark {
    revision: u64,
    draft: Option<DraftText>,
    beam: Option<String>,
    source: Option<PathBuf>,
}

enum Command {
    Write(
        Box<Design>,
        Option<PathBuf>,
        Option<DraftText>,
        Option<String>,
    ),
    Clear,
    Restore(Entry),
    Discard(Entry),
    Scan,
    Finish,
}

// Retain the operation that actually failed. The active project and
// its dirty state may already have changed when the reply arrives.
pub(super) enum Warning {
    Update(io::Error),
    Cleanup(io::Error),
    Unavailable(String),
}

impl Warning {
    pub(super) fn summary(&self) -> &'static str {
        match self {
            Self::Update(_) => "Recovery update unconfirmed. Retrying automatically.",
            Self::Cleanup(_) => "An older recovery copy may remain. Retrying cleanup.",
            Self::Unavailable(_) => "Automatic recovery unavailable. Save changes manually.",
        }
    }

    pub(super) fn show(&self, ui: &mut egui::Ui, color: egui::Color32) {
        ui.add(egui::Label::new(egui::RichText::new(self.summary()).color(color)).truncate())
            .on_hover_ui(|ui| {
                match self {
                    Self::Update(err) | Self::Cleanup(err) => ui.label(err.to_string()),
                    Self::Unavailable(reason) => ui.label(reason),
                };
            });
    }
}

enum Report {
    Updated(Result<(), Warning>),
    List(io::Result<Catalog>),
    Restored(io::Result<Box<Recovered>>),
    Discarded(io::Result<()>),
    Offline(String),
}

pub struct Recovery {
    tx: Sender<Command>,
    rx: Receiver<Report>,
    join: Option<JoinHandle<()>>,
    writing: bool,
    pub loading: bool,
    pub visible: bool,
    auto_open: bool,
    deferred_open: bool,
    catalog: Option<Catalog>,
    discard: Option<Confirmation>,
    pending_restore: Option<Entry>,
    pending_scan: bool,
    mark: Option<Mark>,
    next_write: Option<Instant>,
    retry: Duration,
    /// Picker operations have their own error, independent of automatic writes.
    pub error: Option<String>,
    pub(super) checkpoint_error: Option<Warning>,
    disconnected: bool,
}

fn run(
    open: impl FnOnce() -> io::Result<Store>,
    commands: Receiver<Command>,
    reports: &Sender<Report>,
    wake: &Context,
) -> io::Result<()> {
    let store = open()?;
    let mut journal = store.journal();
    for command in commands {
        let result = match command {
            Command::Write(design, source, draft, beam) => {
                let result = match beam {
                    Some(text) => journal.checkpoint_beam(&design, source.as_deref(), &text),
                    None => journal.checkpoint(&design, source.as_deref(), draft.as_ref()),
                };
                Report::Updated(result.map_err(Warning::Update))
            }
            Command::Clear => Report::Updated(journal.clear().map_err(Warning::Cleanup)),
            Command::Restore(entry) => Report::Restored(entry.restore(1).and_then(|r| {
                if r.design.imaging().is_some() {
                    return Err(io::Error::other(
                        "Multi-field recovery is unavailable in the singlet workbench",
                    ));
                }
                Ok(Box::new(r))
            })),
            Command::Discard(entry) => Report::Discarded(entry.discard()),
            Command::Scan => Report::List(store.scan()),
            Command::Finish => {
                if let Err(e) = journal.clear() {
                    eprintln!("Could not remove the active recovery copy. {e}");
                }
                break;
            }
        };
        if reports.send(result).is_err() {
            break;
        }
        wake.request_repaint();
    }
    Ok(())
}

impl Recovery {
    pub fn start(ctx: &Context) -> io::Result<Self> {
        Self::spawn(ctx, Store::local)
    }

    fn spawn(
        ctx: &Context,
        open: impl FnOnce() -> io::Result<Store> + Send + 'static,
    ) -> io::Result<Self> {
        let (tx, commands) = mpsc::channel();
        let (reports, rx) = mpsc::channel();
        let wake = ctx.clone();
        let join = thread::Builder::new()
            .name("meridian-checkpoints".into())
            .spawn(move || {
                let result =
                    catch_unwind(AssertUnwindSafe(|| run(open, commands, &reports, &wake)));
                let reason = match result {
                    Ok(Ok(())) => return,
                    Ok(Err(e)) => format!("Recovery storage unavailable. {e}"),
                    Err(_) => "The checkpoint service stopped unexpectedly".into(),
                };
                if reports.send(Report::Offline(reason)).is_ok() {
                    wake.request_repaint();
                }
            })?;
        // A store startup failure arrives on the reply channel even if the
        // worker has already gone away at this point.
        let _ = tx.send(Command::Scan);
        Ok(Self {
            tx,
            rx,
            join: Some(join),
            writing: true,
            loading: false,
            visible: false,
            auto_open: true,
            deferred_open: false,
            catalog: None,
            discard: None,
            pending_restore: None,
            pending_scan: false,
            mark: None,
            next_write: None,
            retry: RETRY,
            error: None,
            checkpoint_error: None,
            disconnected: false,
        })
    }

    fn issue(&mut self, action: Command) {
        debug_assert!(!self.writing);
        if self.tx.send(action).is_err() {
            self.unavailable("The checkpoint service stopped".into());
        } else {
            self.writing = true;
        }
    }

    fn unavailable(&mut self, reason: String) {
        self.disconnected = true;
        self.writing = false;
        self.loading = false;
        self.pending_restore = None;
        self.pending_scan = false;
        self.checkpoint_error = Some(Warning::Unavailable(reason));
    }

    pub fn scan(&mut self) {
        if self.loading {
            return;
        }
        self.auto_open = false;
        self.deferred_open = false;
        self.visible = true;
        self.discard = None;
        if self.disconnected {
            return;
        }
        if self.writing {
            self.pending_scan = true;
        } else {
            self.issue(Command::Scan);
        }
    }

    pub fn restore(&mut self, entry: Entry) {
        if self.loading || self.disconnected {
            return;
        }
        self.auto_open = false;
        self.deferred_open = false;
        self.loading = true;
        self.visible = false;
        self.pending_scan = false;
        self.discard = None;
        // A write can become due while the discard prompt is open. Defer
        // restore until its reply has been collected and block edits throughout.
        if self.writing {
            self.pending_restore = Some(entry);
        } else {
            self.issue(Command::Restore(entry));
        }
    }

    // Continue collecting checkpoint acknowledgements behind dialogs and
    // detector previews. Only defer the initial chooser, never storage.
    pub fn collect_background(&mut self, allow_chooser: bool) {
        debug_assert!(!self.loading);
        let was_visible = self.visible;
        let restored = self.poll();
        debug_assert!(restored.is_none());
        if allow_chooser {
            self.visible |= std::mem::take(&mut self.deferred_open);
        } else if !was_visible && self.visible {
            self.visible = false;
            self.deferred_open = true;
        }
    }

    pub fn poll(&mut self) -> Option<Recovered> {
        if self.disconnected {
            return None;
        }
        let reply = match self.rx.try_recv() {
            Ok(report) => report,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => {
                self.unavailable("The checkpoint service stopped".into());
                return None;
            }
        };
        self.writing = false;
        match reply {
            Report::Offline(reason) => self.unavailable(reason),
            Report::Updated(Ok(())) => {
                self.retry = RETRY;
                self.checkpoint_error = None;
            }
            Report::Updated(Err(e)) => {
                self.checkpoint_error = Some(e);
                // Preserve an earlier deadline for a newer edit or clear.
                // Retry the current editor state, never the failed snapshot.
                self.next_write.get_or_insert(Instant::now() + self.retry);
                self.retry = (self.retry * 2).min(Duration::from_secs(30));
            }
            Report::List(result) => {
                let first = std::mem::take(&mut self.auto_open);
                match result {
                    Ok(list) => {
                        if first
                            && !self.loading
                            && (!list.entries.is_empty() || !list.invalid.is_empty())
                        {
                            self.visible = true;
                        }
                        self.catalog = Some(list);
                        self.discard = None;
                        self.error = None;
                    }
                    Err(e) => {
                        self.error = Some(e.to_string());
                        if first && !self.loading {
                            self.visible = true;
                        }
                    }
                }
            }
            Report::Discarded(Ok(())) => {
                self.catalog = Some(Catalog::default());
                self.pending_scan = true;
                self.error = None;
            }
            Report::Discarded(Err(e)) => self.error = Some(e.to_string()),
            Report::Restored(result) => {
                self.loading = false;
                match result {
                    Ok(item) => {
                        self.visible = false;
                        self.error = None;
                        self.replaced();
                        return Some(*item);
                    }
                    Err(e) => {
                        self.visible = true;
                        self.error = Some(e.to_string());
                    }
                }
            }
        }
        if let Some(entry) = self.pending_restore.take() {
            self.issue(Command::Restore(entry));
        } else if std::mem::take(&mut self.pending_scan) {
            self.issue(Command::Scan);
        }
        None
    }

    pub fn observe(
        &mut self,
        ctx: &Context,
        editor: &Editor,
        source: Option<&Path>,
        dirty: bool,
        preview: bool,
        beam: Option<&str>,
    ) {
        if self.disconnected || self.loading {
            return;
        }
        let now = Instant::now();
        let design = editor.design();
        // The editor uses a temporary gap draft for a held detector. Only
        // the previous committed prescription is durable until release.
        let draft = if preview { None } else { editor.draft() };
        let same = match &self.mark {
            None => !dirty,
            Some(last) => {
                dirty
                    && last.revision == design.revision()
                    && last.source.as_deref() == source
                    && last.beam.as_deref() == beam
                    && match (last.draft.as_ref(), draft) {
                        (None, None) => true,
                        (Some(old), Some(d)) => {
                            old.row == d.row && old.column == d.column && old.text == d.text
                        }
                        _ => false,
                    }
            }
        };
        if !same {
            self.mark = dirty.then(|| Mark {
                revision: design.revision(),
                source: source.map(Path::to_owned),
                draft: draft.map(DraftText::from),
                beam: beam.map(str::to_owned),
            });
            // Even with continuous typing, send the latest state after one interval.
            let due = if dirty { now + INTERVAL } else { now };
            self.next_write = Some(self.next_write.map_or(due, |prior| prior.min(due)));
        }
        if let Some(deadline) = self.next_write {
            if deadline > now {
                ctx.request_repaint_after(deadline - now);
            } else if !self.writing {
                self.next_write = None;
                self.issue(match &self.mark {
                    Some(mark) => Command::Write(
                        Box::new(design.clone()),
                        mark.source.clone(),
                        mark.draft.clone(),
                        mark.beam.clone(),
                    ),
                    None => Command::Clear,
                });
            }
        }
    }

    /// Invalidate across documents even if the new revision number repeats.
    pub fn replaced(&mut self) {
        if self.mark.take().is_some() {
            self.next_write = Some(Instant::now());
        }
    }

    /// Only on a deliberate exit after resolving unsaved edits. A crash or
    /// an unwinding application must leave its last checkpoint intact.
    pub fn finish(&mut self) {
        let _ = self.tx.send(Command::Finish);
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

struct Confirmation {
    index: usize,
    ready_at: f64,
}

enum Choice {
    Open,
    Delete,
}

fn actions(ui: &mut egui::Ui, index: usize, discard: &mut Option<Confirmation>) -> Option<Choice> {
    let mut choice = None;
    let now = ui.input(|i| i.time);
    let confirming = discard.as_ref().is_some_and(|d| d.index == index);
    ui.horizontal(|ui| {
        if ui.button("Open a copy").clicked() {
            choice = Some(Choice::Open);
        }
        if confirming {
            if ui.button("Keep").clicked() {
                *discard = None;
            }
        } else if ui.button("Discard…").clicked() {
            // A second click here must never confirm irreversible deletion.
            *discard = Some(Confirmation {
                index,
                ready_at: now + 0.6,
            });
            ui.ctx().request_repaint_after(Duration::from_millis(600));
        }
    });
    if let Some(d) = discard
        && d.index == index
    {
        // Put the destructive control on a separate row and allow the modal
        // to settle before accepting input, including keyboard activation.
        let delete = ui.add_enabled(
            now >= d.ready_at,
            egui::Button::new("Permanently delete this copy"),
        );
        if delete.clicked() && !delete.double_clicked() && !delete.triple_clicked() {
            choice = Some(Choice::Delete);
        }
    }
    choice
}

fn path_label(ui: &mut egui::Ui, path: &Path) {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    ui.add(egui::Label::new(name.as_ref()).truncate())
        .on_hover_text(path.display().to_string());
}

impl Recovery {
    pub fn show(&mut self, ctx: &Context) -> Option<Entry> {
        if !self.visible || self.loading {
            return None;
        }
        let mut chosen = None;
        let mut delete = None;
        let mut refresh = false;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let response = egui::Modal::new("recovery-journal".into()).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 60.).clamp(240., 550.));
            ui.heading("Recover a session");
            ui.label(
                "Open an interrupted edit as an unsaved copy. The original file stays untouched.",
            );
            if let Some(err) = &self.checkpoint_error {
                err.show(ui, ui.visuals().error_fg_color);
            }
            if let Some(err) = &self.error {
                ui.colored_label(ui.visuals().error_fg_color, err);
            }
            if let Some(catalog) = &self.catalog {
                ui.separator();
                if !self.writing && catalog.entries.is_empty() {
                    ui.label("No interrupted sessions found.");
                }
                egui::ScrollArea::vertical()
                    .max_height(ctx.content_rect().height() * 0.5)
                    .show(ui, |ui| {
                        for (index, entry) in catalog.entries.iter().enumerate() {
                            ui.add(
                                egui::Label::new(egui::RichText::new(&entry.name).strong())
                                    .truncate(),
                            );
                            let status = match entry.status {
                                SourceStatus::Changed => "Source changed on disk",
                                SourceStatus::Missing => "Source unavailable",
                                SourceStatus::Unchanged => "Source metadata unchanged",
                                SourceStatus::Unavailable => "Source status unknown",
                                SourceStatus::Untitled => "Untitled",
                            };
                            let age = now.saturating_sub(entry.timestamp_ms / 1000);
                            let elapsed = match age {
                                0..=59 => format!("{age} s ago"),
                                60..=3599 => format!("{} min ago", age / 60),
                                3600..=86399 => format!("{} h ago", age / 3600),
                                _ => format!("{} days ago", age / 86400),
                            };
                            ui.label(format!(
                                "{elapsed}   ·   {status}{}",
                                if entry.has_draft {
                                    "   ·   Pending edit"
                                } else {
                                    ""
                                }
                            ))
                            .on_hover_text(format!("Unix time {} ms", entry.timestamp_ms));
                            if let Some(source) = &entry.source {
                                path_label(ui, source);
                            }
                            ui.add_enabled_ui(!self.writing && !self.disconnected, |ui| {
                                match actions(ui, index, &mut self.discard) {
                                    Some(Choice::Open) => chosen = Some(entry.clone()),
                                    Some(Choice::Delete) => delete = Some(entry.clone()),
                                    None => (),
                                }
                            });
                            ui.separator();
                        }
                    });
                if catalog.active > 0 {
                    ui.small(format!("{} live sessions skipped", catalog.active));
                }
                if !catalog.invalid.is_empty() {
                    ui.collapsing(
                        format!(
                            "{} unreadable entries left untouched",
                            catalog.invalid.len()
                        ),
                        |ui| {
                            for issue in &catalog.invalid {
                                path_label(ui, &issue.path);
                                ui.label(&issue.message);
                            }
                        },
                    );
                }
            }
            ui.horizontal(|ui| {
                if ui.button("Close").clicked() {
                    self.visible = false;
                }
                if ui
                    .add_enabled(
                        !self.disconnected && !self.writing,
                        egui::Button::new("Refresh"),
                    )
                    .clicked()
                {
                    refresh = true;
                }
                if self.writing {
                    ui.spinner();
                }
            });
        });
        if chosen.is_some() || response.should_close() {
            self.visible = false;
        }
        if !self.visible {
            self.discard = None;
        }
        if let Some(entry) = delete {
            self.discard = None;
            self.issue(Command::Discard(entry));
        } else if refresh {
            self.scan();
        }
        chosen
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use meridian_project::editor::Column;
    use std::{
        fs,
        os::unix::fs::PermissionsExt,
        sync::atomic::{AtomicUsize, Ordering},
    };

    const SOURCE: &str = include_str!("../../../examples/singlet.json");
    const MULTI: &str = include_str!("../../../examples/crown.json");

    pub(crate) struct Fixture(PathBuf, Store);

    impl Fixture {
        fn new() -> Self {
            static SEQ: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "meridian-picker-{}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                SEQ.fetch_add(1, Ordering::Relaxed)
            ));
            let store = Store::at(&path).unwrap();
            Self(path, store)
        }

        fn start(&self, ctx: &Context) -> Recovery {
            let store = self.1.clone();
            Recovery::spawn(ctx, move || Ok(store)).unwrap()
        }

        fn entry(&self, source: &str) -> Entry {
            self.1
                .journal()
                .checkpoint(&Design::load(source, 5).unwrap(), None, None)
                .unwrap();
            self.1.scan().unwrap().entries.remove(0)
        }

        fn mode(&self, mode: u32) {
            fs::set_permissions(&self.0, fs::Permissions::from_mode(mode)).unwrap();
        }
    }

    pub(crate) fn visible_picker(ctx: &Context) -> (Recovery, Fixture) {
        let fixture = Fixture::new();
        let mut recovery = fixture.start(ctx);
        settle(&mut recovery);
        recovery.visible = true;
        (recovery, fixture)
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    fn settle(r: &mut Recovery) -> Option<Recovered> {
        let deadline = Instant::now() + Duration::from_secs(10);
        while r.writing {
            if let Some(item) = r.poll() {
                return Some(item);
            }
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(1));
        }
        None
    }

    fn due(r: &mut Recovery, ctx: &Context, editor: &Editor, dirty: bool) {
        assert!(r.next_write.is_some());
        r.next_write = Some(Instant::now());
        r.observe(ctx, editor, None, dirty, false, None);
        assert!(r.writing);
    }

    #[test]
    fn recovery_status_is_separate_from_save_and_keeps_diagnostics_private() {
        use egui::accesskit::{Live, NodeId, Role};

        let ctx = Context::default();
        ctx.enable_accesskit();
        let mut bench = crate::Bench::new(&ctx).unwrap();
        let f = Fixture::new();
        let mut recovery = f.start(&ctx);
        settle(&mut recovery);
        bench.recovery = Some(recovery);
        bench.file_announcement = Some("Project saved");
        let diagnostic = "private test filename";
        let mut check = |time: f64, warning: Option<Warning>, expected: Option<&str>| {
            bench.recovery.as_mut().unwrap().checkpoint_error = warning;
            let input = egui::RawInput {
                time: Some(time),
                ..Default::default()
            };
            let update = ctx
                .run(input, |ctx| bench.paint(ctx))
                .platform_output
                .accesskit_update
                .unwrap();
            for (key, message) in [
                ("recovery-result", expected),
                ("file-result", Some("Project saved")),
            ] {
                let id = NodeId(egui::Id::new(key).value());
                let (_, node) = update.nodes.iter().find(|(key, _)| *key == id).unwrap();
                assert_eq!(node.role(), Role::Status);
                assert_eq!(node.label(), message);
                assert_eq!(node.live(), message.map(|_| Live::Polite));
                #[cfg(target_os = "macos")]
                assert_eq!(node.value(), message);
            }
            for (_, node) in &update.nodes {
                for text in [node.label(), node.value(), node.description()]
                    .into_iter()
                    .flatten()
                {
                    assert!(!text.contains(diagnostic));
                }
            }
        };
        let cleanup = || Some(Warning::Cleanup(io::Error::other(diagnostic)));
        let update = || Some(Warning::Update(io::Error::other(diagnostic)));
        let unavailable = || Some(Warning::Unavailable(diagnostic.into()));
        check(0., None, None);
        check(0.01, cleanup(), None);
        check(0.09, cleanup(), None);
        check(
            0.75,
            cleanup(),
            Some("An older recovery copy may remain. Retrying cleanup."),
        );
        check(0.76, update(), None);
        check(
            1.55,
            update(),
            Some("Recovery update unconfirmed. Retrying automatically."),
        );
        check(1.57, cleanup(), None);
        check(1.58, None, None);
        check(2.30, None, None);
        check(3., unavailable(), None);
        check(
            3.8,
            unavailable(),
            Some("Automatic recovery unavailable. Save changes manually."),
        );
        bench.recovery.take().unwrap().finish();
    }

    #[test]
    fn background_writes_continue_behind_dialogs_and_omit_uncommitted_drags() {
        let f = Fixture::new();
        let ctx = Context::default();
        f.entry(SOURCE);
        let mut r = f.start(&ctx);
        let mut editor = Editor::load(SOURCE, 1).unwrap();
        editor.stage(1, Column::Gap, "47.1 mm").unwrap();
        editor.commit().unwrap();
        r.observe(&ctx, &editor, None, true, false, None);
        editor.stage(1, Column::Gap, "45.5 mm").unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        r.next_write = Some(Instant::now());
        while r.writing || r.next_write.is_some() {
            assert!(Instant::now() < deadline);
            r.collect_background(false);
            assert!(!r.visible);
            r.observe(&ctx, &editor, None, true, true, None);
            thread::yield_now();
        }
        assert!(r.deferred_open);
        assert_eq!(f.1.scan().unwrap().active, 1);
        r.collect_background(true);
        assert!(r.visible);
        drop(r);
        loop {
            assert!(Instant::now() < deadline);
            let catalog = f.1.scan().unwrap();
            if catalog.active == 0 {
                assert_eq!(catalog.entries.len(), 2);
                assert!(catalog.entries.iter().any(|entry| {
                    let copy = entry.restore(1).unwrap();
                    copy.design.to_json() == editor.design().to_json() && copy.draft.is_none()
                }));
                break;
            }
            thread::yield_now();
        }
    }

    #[test]
    fn closing_the_picker_during_initial_discovery_sticks() {
        let ctx = Context::default();
        let f = Fixture::new();
        f.entry(SOURCE);
        let mut r = f.start(&ctx);
        r.scan();
        assert!(r.visible);
        r.visible = false;
        settle(&mut r);
        r.collect_background(true);
        assert!(!r.visible);
        r.finish();
    }

    #[test]
    fn keys_sent_while_loading_cannot_change_the_incoming_draft() {
        use egui::{Event, Key, Modifiers, RawInput};
        let key = |key| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        for input in [key(Key::Enter), key(Key::Escape), Event::Paste("99".into())] {
            let ctx = Context::default();
            ctx.enable_accesskit();
            let check_focus = |out: egui::FullOutput| {
                let tree = out.platform_output.accesskit_update.unwrap();
                assert!(
                    tree.nodes.iter().any(|(id, _)| *id == tree.focus),
                    "Missing focused node {:?}",
                    tree.focus
                );
            };
            let f = Fixture::new();
            let draft = DraftText {
                row: 1,
                column: Column::Radius,
                text: "-65".into(),
            };
            f.1.journal()
                .checkpoint(&Design::load(SOURCE, 1).unwrap(), None, Some(&draft))
                .unwrap();
            let mut r = f.start(&ctx);
            settle(&mut r);
            let mut bench = crate::Bench::new(&ctx).unwrap();
            r.restore(f.1.scan().unwrap().entries.remove(0));
            bench.recovery = Some(r);
            let deadline = Instant::now() + Duration::from_secs(10);
            while bench.recovery.as_ref().unwrap().loading {
                assert!(Instant::now() < deadline);
                check_focus(ctx.run(
                    RawInput {
                        events: vec![input.clone()],
                        ..Default::default()
                    },
                    |ctx| bench.paint(ctx),
                ));
            }
            check_focus(ctx.run(RawInput::default(), |ctx| bench.paint(ctx)));
            assert!(bench.untitled == crate::Untitled::Recovered && bench.table.editing());
            assert_eq!(DraftText::from(bench.editor.draft().unwrap()), draft);
            assert_eq!(bench.editor.text(1, Column::Radius).unwrap(), "-50");
            bench.recovery.as_mut().unwrap().finish();
        }
    }

    #[test]
    fn restore_stays_blocked_until_its_own_reply() {
        let ctx = Context::default();
        let f = Fixture::new();
        let entry = f.entry(SOURCE);
        let mut r = f.start(&ctx);
        settle(&mut r);
        let editor = Editor::load(SOURCE, 1).unwrap();
        r.observe(&ctx, &editor, None, true, false, None);
        due(&mut r, &ctx, &editor, true);
        // The write can finish, but remains in flight until it is collected.
        r.restore(entry);
        assert!(r.loading);
        let deadline = Instant::now() + Duration::from_secs(10);
        while r.pending_restore.is_some() {
            assert!(r.poll().is_none());
            assert!(Instant::now() < deadline);
            thread::yield_now();
        }
        assert!(r.loading && r.writing);
        r.observe(&ctx, &editor, None, false, false, None);
        assert!(r.mark.is_some());
        let item = settle(&mut r).unwrap();
        assert_eq!(item.design.to_json(), editor.design().to_json());
        assert!(!r.loading && !r.visible && r.mark.is_none());
        r.finish();
        assert_eq!(f.1.scan().unwrap().entries.len(), 1);
    }

    #[test]
    fn retry_unchanged_write_and_clear_without_losing_picker_errors() {
        let ctx = Context::default();
        let f = Fixture::new();
        let editor = Editor::load(SOURCE, 1).unwrap();
        let mut r = f.start(&ctx);
        settle(&mut r);
        f.mode(0o755);
        r.observe(&ctx, &editor, None, true, false, None);
        due(&mut r, &ctx, &editor, true);
        settle(&mut r);
        assert!(matches!(r.checkpoint_error, Some(Warning::Update(_))));
        assert!(r.next_write.unwrap() > Instant::now());
        f.mode(0o700);
        r.scan();
        settle(&mut r);
        assert!(r.checkpoint_error.is_some());
        r.restore(f.entry(MULTI));
        assert!(settle(&mut r).is_none());
        assert!(r.visible && !r.loading && r.error.as_ref().unwrap().contains("Multi-field"));
        due(&mut r, &ctx, &editor, true);
        settle(&mut r);
        assert!(r.checkpoint_error.is_none() && r.error.is_some());
        assert_eq!(f.1.scan().unwrap().active, 1);
        f.mode(0o755);
        r.observe(&ctx, &editor, None, false, false, None);
        settle(&mut r);
        assert!(matches!(r.checkpoint_error, Some(Warning::Cleanup(_))));
        f.mode(0o700);
        due(&mut r, &ctx, &editor, false);
        settle(&mut r);
        assert!(r.checkpoint_error.is_none());
        assert_eq!(f.1.scan().unwrap().active, 0);
        r.finish();
    }

    #[test]
    fn changed_edit_supersedes_retry_and_replacement_reuses_revision() {
        let ctx = Context::default();
        let f = Fixture::new();
        let mut r = f.start(&ctx);
        settle(&mut r);
        let mut a = Editor::load(SOURCE, 1).unwrap();
        a.stage(0, Column::Gap, "old text").unwrap();
        r.observe(&ctx, &a, None, true, false, None);
        let first = r.next_write;
        a.stage(0, Column::Gap, "new text").unwrap();
        r.observe(&ctx, &a, None, true, false, None);
        assert_eq!(first, r.next_write);
        f.mode(0o755);
        due(&mut r, &ctx, &a, true);
        settle(&mut r);
        assert!(r.checkpoint_error.is_some());
        f.mode(0o700);
        r.replaced();
        let mut b = Editor::load(&SOURCE.replace("Focus a singlet", "Replacement"), 1).unwrap();
        b.stage(0, Column::Gap, "new text").unwrap();
        r.observe(&ctx, &b, None, true, false, None);
        settle(&mut r);
        assert!(r.checkpoint_error.is_none());
        // Unconfirmed teardown preserves the last published edit.
        let join = r.join.take().unwrap();
        drop(r);
        join.join().unwrap();
        let saved = f.1.scan().unwrap().entries.remove(0).restore(2).unwrap();
        assert_eq!(saved.design.to_json(), b.design().to_json());
        assert_eq!(saved.draft.unwrap().text, "new text");
    }

    #[test]
    fn startup_error_is_persistent_and_deliberate_finish_orders_after_write() {
        let ctx = Context::default();
        let mut failed = Recovery::spawn(&ctx, || Err(io::Error::other("test failure"))).unwrap();
        settle(&mut failed);
        assert!(failed.disconnected);
        assert!(
            matches!(failed.checkpoint_error, Some(Warning::Unavailable(reason)) if reason.contains("test failure"))
        );
        let f = Fixture::new();
        let mut r = f.start(&ctx);
        settle(&mut r);
        let editor = Editor::load(SOURCE, 1).unwrap();
        r.observe(&ctx, &editor, None, true, false, None);
        due(&mut r, &ctx, &editor, true);
        r.finish();
        let catalog = f.1.scan().unwrap();
        assert!(catalog.entries.is_empty() && catalog.active == 0);
    }

    #[test]
    fn a_second_fast_click_cannot_permanently_delete_a_recovery() {
        use egui::{Event, Modifiers, PointerButton, RawInput, pos2};
        let ctx = Context::default();
        let mut discard = None;
        let mut frame = |time: f64, click: Option<(f32, f32, bool)>| {
            let mut choice = None;
            let mut input = RawInput {
                time: Some(time),
                ..Default::default()
            };
            if let Some((x, y, pressed)) = click {
                let pos = pos2(x, y);
                input.events = vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ];
            }
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    choice = actions(ui, 0, &mut discard);
                });
            });
            (discard.is_some(), matches!(choice, Some(Choice::Delete)))
        };
        frame(0., None);
        frame(0.1, Some((108., 17., true)));
        assert_eq!(frame(0.15, Some((108., 17., false))), (true, false));
        frame(0.2, Some((64., 38., true)));
        assert_eq!(frame(0.25, Some((64., 38., false))), (true, false));
        frame(1., None);
        frame(1.1, Some((64., 38., true)));
        assert_eq!(frame(1.2, Some((64., 38., false))), (true, true));
    }
    #[test]
    fn restoring_a_beam_needs_explicit_confirmation() {
        use egui::{Event, Key, Modifiers, RawInput};
        let key = |key, pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        for original in ["", "−0 µm\t光学\r\n\0", "25 mm", "10 mm"] {
            let ctx = Context::default();
            ctx.enable_accesskit();
            let f = Fixture::new();
            f.1.journal()
                .checkpoint_beam(&Design::load(SOURCE, 1).unwrap(), None, original)
                .unwrap();
            let mut r = f.start(&ctx);
            settle(&mut r);
            r.restore(f.1.scan().unwrap().entries.remove(0));
            let mut b = crate::Bench::new(&ctx).unwrap();
            b.recovery = Some(r);
            let paint = |b: &mut crate::Bench, events: Vec<Event>| {
                ctx.run(
                    RawInput {
                        events,
                        ..Default::default()
                    },
                    |ctx| b.paint(ctx),
                )
            };
            let stop = Instant::now() + Duration::from_secs(4);
            while b.recovery.as_ref().unwrap().loading {
                assert!(Instant::now() < stop);
                paint(
                    &mut b,
                    vec![
                        Event::Paste("100".into()),
                        key(Key::Enter, true),
                        key(Key::Enter, false),
                    ],
                );
            }
            for _ in 0..3 {
                paint(&mut b, vec![]);
            }
            assert!(
                b.untitled == crate::Untitled::Recovered && b.dirty() && b.files.path().is_none()
            );
            assert_eq!(b.beam.as_ref().unwrap().text, original);
            assert!(!b.editor.has_draft() && !b.editor.can_undo() && !b.table.editing());
            assert_eq!(b.editor.beam_diameter_text(), "10");
            let mark = b.recovery.as_ref().unwrap().mark.as_ref().unwrap();
            assert_eq!(mark.beam.as_deref(), Some(original));
            assert!(mark.source.is_none());
            if original == "25 mm" {
                paint(&mut b, vec![key(Key::Enter, true), key(Key::Enter, false)]);
                assert_eq!(b.editor.beam_diameter_text(), "25");
                assert!(b.editor.can_undo());
            } else {
                paint(
                    &mut b,
                    vec![key(Key::Escape, true), key(Key::Escape, false)],
                );
                assert_eq!(b.editor.beam_diameter_text(), "10");
            }
            assert!(b.beam.is_none() && b.dirty());
            assert!(
                b.recovery
                    .as_ref()
                    .unwrap()
                    .mark
                    .as_ref()
                    .unwrap()
                    .beam
                    .is_none()
            );
            b.recovery.as_mut().unwrap().finish();
            assert_eq!(f.1.scan().unwrap().entries.len(), 1);
        }
    }
}
