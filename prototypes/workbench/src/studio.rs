//! Native design studio. The classic editor stays alive and owns its original file.
mod controls;
mod edit;
mod films;
mod plots;
mod quality;
use super::{
    Bench,
    dialogs::{DialogResult, Dialogs},
};
use eframe::egui::{self, Color32, Context, RichText, Ui};
use meridian_project::studio::{Document, Lens, geometry, spots::Snapshot};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

const SEA: Color32 = Color32::from_rgb(8, 119, 109);
const INK: Color32 = Color32::from_rgb(17, 42, 67);

// DragValue reparses its displayed text on Tab or focus loss. Preserve
// binary64 precision even when the default display rounds a solved gap.
fn exact(v: &mut f64) -> egui::DragValue<'_> {
    egui::DragValue::new(v)
        .custom_formatter(|x, decimals| {
            let short = egui::emath::format_with_decimals_in_range(x, decimals);
            if short.parse::<f64>() == Ok(x) {
                short
            } else if x.abs() < 1e-6 {
                format!("{x:e}")
            } else {
                x.to_string()
            }
        })
        .custom_parser(|text| {
            text.trim()
                .replace('−', "-")
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
        })
}

impl Bench {
    pub(super) fn enter_studio(&mut self, ctx: &Context) {
        let studio = match Document::from_design(self.editor.design()) {
            Ok(doc) => Studio::new(doc),
            Err(reason) => {
                let mut blank = Studio::new(Document::new(Lens::default()));
                blank.message = format!("Started blank. Editor unchanged · {reason}");
                blank
            }
        };
        self.studio = Some(Box::new(studio));
        egui::Popup::close_all(ctx);
        ctx.request_repaint();
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Lens,
    Fields,
    Spots,
    Spatial,
    Controls,
    Quality,
    Films,
    Exchange,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum FileKind {
    Studio,
    Classic,
    Zmx,
    Report,
}
enum Intent {
    Back,
    Quit,
    Blank,
    Triplet,
    Fold,
    Open(bool),
}

struct Work {
    stop: Arc<AtomicBool>,
    output: mpsc::Receiver<Result<Snapshot, String>>,
    revision: u64,
}
impl Drop for Work {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub(super) struct Studio {
    doc: Document,
    baseline: Document,
    undo: Vec<Document>,
    redo: Vec<Document>,
    revision: u64,
    page: Page,
    row: usize,
    running: Option<Work>,
    snapshot: Option<Snapshot>,
    needs_trace: bool,
    problem: Option<String>,
    message: String,
    dialogs: Dialogs,
    file: FileKind,
    prompt: Option<Intent>,
    back: bool,
    pub(super) quit: bool,
    view: plots::View,
    query: String,
    paste: String,
    controls: controls::State,
    films: films::State,
    quality: quality::State,
}

impl Studio {
    fn new(doc: Document) -> Self {
        Self {
            baseline: doc.clone(),
            doc,
            undo: vec![],
            redo: vec![],
            revision: 1,
            page: Page::Lens,
            row: 0,
            running: None,
            snapshot: None,
            needs_trace: true,
            problem: None,
            message: "Working copy · Save as creates a new file".into(),
            dialogs: Dialogs::default(),
            file: FileKind::Studio,
            prompt: None,
            back: false,
            quit: false,
            view: Default::default(),
            query: String::new(),
            paste: String::new(),
            controls: Default::default(),
            quality: Default::default(),
            films: Default::default(),
        }
    }
    fn dirty(&self) -> bool {
        self.doc != self.baseline
    }
    fn invalidate(&mut self) {
        self.revision += 1;
        self.snapshot = None;
        self.quality = Default::default();
        self.controls = Default::default();
        self.needs_trace = true;
        self.problem = None;
        self.message.clear();
        if let Some(job) = &self.running {
            job.stop.store(true, Ordering::Relaxed);
        }
        self.row = self.row.min(self.doc.lens.rows.len() - 1);
        self.doc.field = self.doc.field.min(self.doc.lens.fields.len() - 1);
        self.doc.line = self.doc.line.min(self.doc.lens.lines.len() - 1);
    }
    fn pump(&mut self, ctx: &Context) {
        if let Some(work) = &self.running {
            let status = match work.output.try_recv() {
                Ok(r) => r,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => Err("Trace worker stopped".into()),
            };
            if work.revision == self.revision && !work.stop.load(Ordering::Relaxed) {
                match status {
                    Ok(r) => self.snapshot = Some(r),
                    Err(e) => self.problem = Some(e),
                }
            }
            self.running = None;
        }
        if self.needs_trace {
            self.needs_trace = false;
            let (tx, output) = mpsc::sync_channel(1);
            let lens = self.doc.lens.clone();
            let stop = Arc::new(AtomicBool::new(false));
            let cancel = stop.clone();
            let repaint = ctx.clone();
            match std::thread::Builder::new()
                .name("studio-spots".into())
                .spawn(move || {
                    let _ = tx.send(lens.spots(&cancel));
                    repaint.request_repaint();
                }) {
                Ok(_) => {
                    self.running = Some(Work {
                        stop,
                        output,
                        revision: self.revision,
                    })
                }
                Err(e) => self.problem = Some(e.to_string()),
            }
        }
    }
    fn history(&mut self, redo: bool) {
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(doc) = from.pop() {
            to.push(std::mem::replace(&mut self.doc, doc));
            self.invalidate();
        }
    }
    fn reset(&mut self, doc: Document) {
        self.doc = doc;
        self.baseline = self.doc.clone();
        self.undo.clear();
        self.redo.clear();
        self.row = 0;
        self.query.clear();
        self.paste.clear();
        self.films = Default::default();
        self.page = Page::Lens;
        self.invalidate();
    }
    fn ask(&mut self, ctx: &Context, action: Intent) {
        if self.dirty() {
            self.prompt = Some(action);
        } else {
            self.act(ctx, action);
        }
    }
    fn act(&mut self, ctx: &Context, action: Intent) {
        match action {
            Intent::Back => self.back = true,
            Intent::Quit => {
                self.quit = true;
                self.back = true;
            }
            Intent::Blank => self.reset(Document::new(Lens::default())),
            Intent::Triplet => self.reset(Document::new(Lens::triplet())),
            Intent::Fold => self.reset(Document::new(geometry::folded())),
            Intent::Open(typed) => {
                if typed {
                    self.dialogs.open_path(ctx)
                } else {
                    self.dialogs.open(ctx)
                }
            }
        }
    }
    fn save(&mut self, ctx: &Context, kind: FileKind, typed: bool) {
        self.file = kind;
        if typed {
            self.dialogs.save_as_path(ctx)
        } else {
            self.dialogs.save_as(ctx)
        }
    }
    fn handle_file(&mut self, result: DialogResult) -> Result<(), String> {
        let action = match result {
            DialogResult::Open(p) => {
                let doc = Document::open(&p)?;
                self.reset(doc);
                "Opened a working copy"
            }
            DialogResult::SaveAs(path) => match self.file {
                FileKind::Studio => {
                    self.doc.save_as(&path)?;
                    self.baseline = self.doc.clone();
                    "Saved studio project"
                }
                FileKind::Classic => {
                    if path
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("zmx"))
                    {
                        return Err("Choose a JSON filename".into());
                    }
                    let d = self.doc.design()?;
                    meridian_project::storage::ProjectFile::create(&path, &d)
                        .map_err(|e| e.to_string())?;
                    "Exported 1.1 study"
                }
                FileKind::Zmx => {
                    self.doc.export_zmx(&path)?;
                    "Exported ZMX"
                }
                FileKind::Report => {
                    self.doc.export_report(&path)?;
                    "Exported manufacturing report"
                }
            },
            _ => "File selection cancelled",
        };
        self.message = action.into();
        Ok(())
    }
    fn toolbar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal_wrapped(|ui| {
            if ui.button("← Editor").clicked() {
                self.ask(&ctx, Intent::Back)
            }
            ui.separator();
            if ui.button("New").clicked() {
                self.ask(&ctx, Intent::Blank)
            }
            if ui.button("Cooke triplet").clicked() {
                self.ask(&ctx, Intent::Triplet)
            }
            if ui.button("Folded asphere").clicked() {
                self.ask(&ctx, Intent::Fold)
            }
            if ui.button("Open…").clicked() {
                self.ask(&ctx, Intent::Open(false))
            }
            if ui.button("Save as…").clicked() {
                self.save(&ctx, FileKind::Studio, false)
            }
            ui.menu_button("By path", |ui| {
                if ui.button("Open JSON or ZMX…").clicked() {
                    ui.close();
                    self.ask(&ctx, Intent::Open(true));
                }
                if ui.button("Save studio copy…").clicked() {
                    ui.close();
                    self.save(&ctx, FileKind::Studio, true);
                }
            });
            ui.separator();
            if ui
                .add_enabled(!self.undo.is_empty(), egui::Button::new("Undo"))
                .clicked()
            {
                self.history(false)
            }
            if ui
                .add_enabled(!self.redo.is_empty(), egui::Button::new("Redo"))
                .clicked()
            {
                self.history(true)
            }
            if self.dirty() {
                ui.strong("Unsaved");
            }
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            for (page, label) in [
                (Page::Lens, "Prescription"),
                (Page::Fields, "Fields & lines"),
                (Page::Spots, "Spots"),
                (Page::Spatial, "3D layout"),
                (Page::Quality, "Diffraction"),
                (Page::Controls, "Design tools"),
                (Page::Films, "Films & polarization"),
                (Page::Exchange, "Exchange"),
            ] {
                ui.selectable_value(&mut self.page, page, label);
            }
        });
    }
    fn status(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("Rev {}", self.revision));
            if let Some(s) = &self.snapshot {
                ui.separator();
                ui.strong(format!("Weighted RMS  {:.3} µm", s.rms_um));
                if let Some(gap) = s.focus_mm {
                    ui.label(format!("Best gap  {gap:.6} mm"));
                    let last = self.doc.lens.rows.last_mut().unwrap();
                    if ui
                        .add_enabled(
                            (last.gap - gap).abs() > 1e-10,
                            egui::Button::new(RichText::new("Apply focus").color(Color32::WHITE))
                                .fill(SEA),
                        )
                        .clicked()
                    {
                        last.gap = gap;
                    }
                } else {
                    ui.label("No forward focus");
                }
            } else if let Some(e) = &self.problem {
                ui.colored_label(ui.visuals().error_fg_color, e);
                if ui.button("Retry").clicked() {
                    self.needs_trace = true;
                    self.problem = None;
                }
            } else {
                ui.spinner();
                ui.label("Tracing edited lens…");
                if ui.button("Cancel").clicked() {
                    self.needs_trace = false;
                    if let Some(job) = &self.running {
                        job.stop.store(true, Ordering::Relaxed);
                    }
                    self.problem = Some("Trace cancelled".into());
                }
            }
        });
        if !self.message.is_empty() {
            ui.label(&self.message);
        }
    }
    fn selection(&mut self, ui: &mut Ui) {
        let doc = &mut self.doc;
        ui.horizontal_wrapped(|ui| {
            ui.label("Field");
            for (i, [angle, _]) in doc.lens.fields.iter().enumerate() {
                ui.selectable_value(&mut doc.field, i, format!("{angle}°"));
            }
            ui.separator();
            ui.label("Line");
            for (i, [nm, _]) in doc.lens.lines.iter().enumerate() {
                ui.selectable_value(&mut doc.line, i, format!("{nm} nm"));
            }
        });
    }
    fn exchange(&mut self, ui: &mut Ui) {
        ui.heading("Exchange & fabrication");
        ui.label("Use a new path for each export. Only a studio JSON copy retains every studio parameter.");
        let ctx = ui.ctx().clone();
        for (kind, label, note) in [
            (
                FileKind::Classic,
                "Export 1.1 JSON…",
                "Centered planes and spheres. Open as an imaging study in the editor.",
            ),
            (
                FileKind::Zmx,
                "Export .zmx…",
                "Sequential millimetre subset. Use Open by path to import a compatible file.",
            ),
            (
                FileKind::Report,
                "Export report .txt…",
                "Surface dimensions, materials and shop review data. Verify before fabrication.",
            ),
        ] {
            ui.separator();
            if ui.button(label).clicked() {
                self.save(&ctx, kind, true)
            }
            ui.label(note);
        }
        if ui.button("Import by path…").clicked() {
            self.ask(&ctx, Intent::Open(true))
        }
    }
    pub(super) fn show(&mut self, ctx: &Context, close: bool) -> bool {
        self.pump(ctx);
        let modal = self.dialogs.pending() || self.prompt.is_some();
        if !modal {
            if close {
                self.ask(ctx, Intent::Quit);
            } else if !ctx.wants_keyboard_input() {
                let pressed = |key, mods| super::shell::pressed(ctx, key, mods);
                let m = egui::Modifiers::COMMAND;
                if pressed(egui::Key::S, m) {
                    self.save(ctx, FileKind::Studio, true);
                } else if pressed(egui::Key::O, m) {
                    self.ask(ctx, Intent::Open(true));
                } else if pressed(egui::Key::N, m) {
                    self.ask(ctx, Intent::Blank);
                } else if pressed(egui::Key::Z, m) {
                    self.history(false);
                } else if pressed(egui::Key::Z, m.plus(egui::Modifiers::SHIFT)) {
                    self.history(true);
                }
            }
        }
        egui::TopBottomPanel::top("studio-tools").show(ctx, |ui| {
            ui.add_enabled_ui(!modal, |ui| self.toolbar(ui));
        });
        let before = self.doc.clone();
        egui::TopBottomPanel::bottom("studio-summary").show(ctx, |ui| {
            ui.add_enabled_ui(!self.dialogs.pending() && self.prompt.is_none(), |ui| {
                self.status(ui)
            });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            if self.dialogs.pending() || self.prompt.is_some() {
                ui.disable();
            }
            egui::ScrollArea::vertical()
                .id_salt(self.page as usize)
                .show(ui, |ui| {
                    ui.add_space(6.);
                    if !matches!(self.page, Page::Lens | Page::Fields) {
                        self.selection(ui);
                        ui.separator();
                    }
                    match self.page {
                        Page::Lens => self.prescription(ui),
                        Page::Fields => self.spectrum(ui),
                        Page::Spots => self.spots(ui),
                        Page::Spatial => self.layout(ui),
                        Page::Exchange => self.exchange(ui),
                        Page::Controls => controls::show(
                            ui,
                            &mut self.doc.lens,
                            self.doc.field,
                            self.doc.line,
                            &mut self.controls,
                        ),
                        Page::Quality => quality::show(
                            ui,
                            &self.doc.lens,
                            self.doc.field,
                            self.doc.line,
                            &mut self.quality,
                        ),
                        Page::Films => {
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Surface");
                                for i in 0..self.doc.lens.rows.len() {
                                    ui.selectable_value(&mut self.row, i, (i + 1).to_string());
                                }
                            });
                            films::show(
                                ui,
                                &mut self.doc.lens,
                                self.row,
                                self.doc.field,
                                self.doc.line,
                                &mut self.films,
                            )
                        }
                    }
                });
        });
        if self.doc != before {
            let lens_changed = self.doc.lens != before.lens;
            if self.undo.len() == 100 {
                self.undo.remove(0);
            }
            self.undo.push(before);
            self.redo.clear();
            if lens_changed {
                self.invalidate();
                ctx.request_discard("Refresh the edited prescription before presenting analysis");
            } else {
                self.message.clear();
            }
            ctx.request_repaint();
        }
        if self.prompt.is_some() {
            let mut decision = None;
            egui::Modal::new("studio-discard".into()).show(ctx, |ui| {
                ui.heading("Discard unsaved studio changes?");
                ui.label("The original editor and saved projects stay unchanged.");
                ui.horizontal(|ui| {
                    if ui.button("Keep editing").clicked()
                        || ctx.input(|i| i.key_pressed(egui::Key::Escape))
                    {
                        decision = Some(false)
                    }
                    if ui.button("Discard").clicked() {
                        decision = Some(true)
                    }
                });
            });
            if let Some(discard) = decision {
                let action = self.prompt.take().unwrap();
                if discard {
                    self.act(ctx, action)
                }
            }
        }
        if let Some(choice) = self.dialogs.poll() {
            if let Err(e) = self.handle_file(choice) {
                self.message = format!("File error · {e}");
            }
            ctx.request_repaint();
        }
        if self.needs_trace || self.running.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }
        self.back
    }
}

#[cfg(test)]
mod tests;
