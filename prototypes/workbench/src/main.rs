//! U01–U04. Provisional native workbench for a validated on-axis prescription.
#![forbid(unsafe_code)]

mod beam;
mod dialogs;
#[cfg(test)]
mod discard_tests;
mod files;
mod focus_curve;
mod optics;
mod path_entry;
mod plots;
mod prescription;
mod restore;
mod shell;
mod spectral_plot;
mod studio;
mod study;
mod study_export;
mod study_export_job;
mod study_job;
#[path = "../../shared/system_fonts.rs"]
mod system_fonts;

use dialogs::{DialogResult, Dialogs};
use eframe::egui::{self, Context, ViewportCommand};
use files::{FileEvent, Files};
use meridian_project::{
    Design,
    editor::{Column, Editor},
    recovery::{Entry, Recovered},
    worker::{Frame, SpotWorker},
};
use optics::{Views, layout_ids};
use plots::{FocusEdit, Plots};
use prescription::Table;
use std::sync::Arc;

const EXAMPLE: &str = include_str!("../../../examples/singlet.json");
const STARTER: &str = include_str!("../../../examples/blank.json");

struct Display {
    design: Arc<Design>,
    frame: Arc<Frame>,
    views: Views,
    curve: focus_curve::Curve,
    paraxial_gap_m: Result<f64, meridian_project::editor::Diagnostic>,
}

#[derive(Clone, Copy)]
enum Action {
    New,
    Open(bool),
    Reset,
    Restore,
    Quit,
}

impl Action {
    fn discard_warning(self) -> &'static str {
        match self {
            Action::New => "Unsaved changes. Starting a new prescription will discard your edits.",
            Action::Open(_) => "Unsaved changes. Opening another project will discard your edits.",
            Action::Reset => {
                "Unsaved changes. Loading the example singlet will discard your edits."
            }
            Action::Restore => "Unsaved changes. Restoring a copy will discard your current edits.",
            Action::Quit => "Unsaved changes. Quitting will discard your edits.",
        }
    }
}

// A path from Files always takes precedence over the untitled label.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Untitled {
    Example,
    Starter,
    Recovered,
}

struct Bench {
    studio: Option<Box<studio::Studio>>,
    editor: Editor,
    table: Table,
    beam: Option<beam::Beam>,
    sweep: Option<focus_curve::Sweep>,
    plots: Plots,
    worker: SpotWorker<Display>,
    study: Option<study::Workspace>,
    display: Option<Display>,
    requested: u64,
    preview: Option<f64>,
    ignore_pointer: bool,
    cancelled: bool,
    failed: Option<String>,
    files: Files,
    recovery: Option<restore::Recovery>,
    restoration: Option<Entry>,
    recovery_start_error: Option<restore::Warning>,
    untitled: Untitled,
    dialogs: Dialogs,
    saved: String,
    notice: String,
    error: bool,
    save_confirmation: bool,
    file_announcement: Option<&'static str>,
    recovery_speech: Option<(&'static str, f64)>,
    confirm: Option<Action>,
    confirm_id: u64,
    focus_keep: bool,
    announce_confirm: bool,
    quitting: bool,
    dark: bool,
    show_plots: bool,
    focus_origin: f64,
    announced_gap: Option<u64>,
    refined: Option<u64>,
}

impl Bench {
    fn new(ctx: &Context) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        system_fonts::install(ctx);
        let repaint = ctx.clone();
        let mut curve = focus_curve::Curve::default();
        let worker = SpotWorker::with_output(
            move || repaint.request_repaint(),
            move |design, frame, check| {
                let views = Views::prepare(&design, frame.as_ref(), check)?;
                curve.prepare(&design, &frame, check)?;
                let paraxial_gap_m = design.paraxial_gap_m();
                check()?;
                Ok(Display {
                    paraxial_gap_m,
                    design,
                    frame,
                    views,
                    curve: curve.clone(),
                })
            },
        )?;
        let design = Design::load(EXAMPLE, 1)?;
        let mut bench = Self {
            studio: None,
            editor: Editor::new(design.clone()),
            table: Table::default(),
            beam: None,
            sweep: None,
            plots: Plots::default(),
            worker,
            study: None,
            display: None,
            requested: 0,
            preview: None,
            ignore_pointer: false,
            cancelled: false,
            failed: None,
            files: Files::default(),
            recovery: None,
            restoration: None,
            recovery_start_error: None,
            untitled: Untitled::Example,
            dialogs: Dialogs::default(),
            saved: String::new(),
            notice: String::new(),
            error: false,
            save_confirmation: false,
            file_announcement: None,
            recovery_speech: None,
            confirm: None,
            confirm_id: 0,
            focus_keep: false,
            announce_confirm: false,
            quitting: false,
            dark: false,
            show_plots: false,
            focus_origin: 0.,
            announced_gap: None,
            refined: None,
        };
        bench.load(design);
        bench.theme(ctx);
        Ok(bench)
    }

    fn load(&mut self, design: Design) {
        self.worker.cancel();
        if let Some(recovery) = &mut self.recovery {
            recovery.replaced();
        }
        self.untitled = Untitled::Example;
        self.restoration = None;
        self.saved = design.to_json().to_owned();
        self.focus_origin = design.gap_m() * 1000.;
        self.announced_gap = None;
        self.editor = Editor::new(design);
        self.preview = None;
        self.table = Table::default();
        self.beam = None;
        self.table.selected_surface = Some(0);
        self.plots = Plots::default();
        self.display = None;
        self.message("", false);
        self.submit();
    }

    fn open_recovered(&mut self, ctx: &Context, item: Recovered) {
        self.files = Files::default();
        self.load(item.design);
        self.saved.clear();
        self.untitled = Untitled::Recovered;
        self.show_plots = false;
        if let Some(text) = item.beam_draft {
            self.beam = Some(beam::Beam::new(ctx, &self.editor, text));
        } else if let Some(draft) = item.draft {
            self.table.restore_draft(ctx, &mut self.editor, draft);
        }
        self.message("Recovered a copy. Use Save As to keep it.", false);
    }

    fn dirty(&self) -> bool {
        self.editor.design().to_json() != self.saved
            || self.editor.has_draft()
            || self.table.editing()
            || self.beam.is_some()
    }

    fn blocked(&self) -> bool {
        self.study.as_ref().is_some_and(|s| s.open)
            || self.files.busy()
            || self.sweep.is_some()
            || self.beam.is_some()
            || self.dialogs.pending()
            || self.confirm.is_some()
            || self
                .recovery
                .as_ref()
                .is_some_and(|r| r.visible || r.loading)
    }

    fn message(&mut self, text: impl Into<String>, error: bool) {
        self.notice = text.into();
        self.error = error;
        self.save_confirmation = false;
        self.refined = None;
        self.file_announcement = None;
    }

    fn submit(&mut self) {
        self.cancelled = false;
        self.failed = None;
        let design = self.editor.design();
        self.requested = self.worker.submit(design, &layout_ids(design)).revision;
    }

    fn current(&self) -> bool {
        !self.cancelled
            && !self.worker.is_busy()
            && self.failed.is_none()
            && self
                .display
                .as_ref()
                .is_some_and(|d| d.design.revision() == self.requested)
    }

    fn focus(&mut self, action: FocusEdit) {
        if self.table.editing()
            || self.blocked()
            || (self.ignore_pointer && !matches!(action, FocusEdit::Cancel))
        {
            return;
        }
        let result = (|| {
            let mm = match action {
                FocusEdit::Cancel => return Ok(()),
                FocusEdit::Preview(v) | FocusEdit::Commit(v) => v,
            };
            let row = self.editor.design().prescription().surfaces.len() - 1;
            self.editor.stage(row, Column::Gap, &format!("{mm} mm"))?;
            if matches!(action, FocusEdit::Preview(_)) {
                let design = self.editor.preview()?;
                self.requested = self.worker.submit(&design, &layout_ids(&design)).revision;
                if self.preview.is_none() {
                    self.plots
                        .set_sweep_range(self.display.as_ref().map(|d| &d.views));
                }
                self.preview = Some(mm);
                self.failed = None;
                self.cancelled = false;
            } else if self.editor.commit()? {
                self.announced_gap = Some(self.editor.design().revision());
            }
            Ok::<_, meridian_project::editor::Diagnostic>(())
        })();
        if let Err(e) = &result {
            self.message(e.to_string(), true);
        }
        if result.is_err() || !matches!(action, FocusEdit::Preview(_)) {
            self.editor.cancel();
            self.preview = None;
            self.plots.set_sweep_range(None);
            self.submit();
        }
    }

    fn execute(&mut self, ctx: &Context, action: Action) {
        self.confirm = None;
        match action {
            Action::Quit => {
                self.quitting = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Action::Open(typed) => {
                // Only an enabled edit field consumes this request. Cancellation
                // and errors keep the old table, while load replaces it on success.
                if self.table.editing() {
                    self.table.resume_edit();
                }
                if typed {
                    self.dialogs.open_path(ctx)
                } else {
                    self.dialogs.open(ctx)
                }
            }
            Action::Restore => {
                if let (Some(r), Some(entry)) = (&mut self.recovery, self.restoration.take()) {
                    r.restore(entry);
                }
            }
            Action::New | Action::Reset => {
                let starter = matches!(action, Action::New);
                let source = if starter { STARTER } else { EXAMPLE };
                ctx.memory_mut(|m| m.stop_text_input());
                self.files = Files::default();
                self.load(Design::load(source, 1).expect("tested built-in prescription"));
                if starter {
                    self.untitled = Untitled::Starter;
                }
                self.show_plots = false;
                ctx.request_repaint();
            }
        }
    }

    // Shortcuts run before the grid receives this frame's events. A paste
    // or new draft must reach the original prescription at its original focus.
    fn queued_text(ctx: &Context) -> bool {
        ctx.input(|i| {
            i.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::Paste(_)
                        | egui::Event::Text(_)
                        | egui::Event::Cut
                        | egui::Event::Ime(_)
                )
            })
        })
    }

    fn queued_edit(ctx: &Context) -> bool {
        Self::queued_text(ctx)
            || ctx.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::F2))
    }

    fn ask(&mut self, ctx: &Context, action: Action) {
        if self.blocked() {
            return;
        }
        // Enter can activate the focused File menu item.
        if matches!(action, Action::New | Action::Reset) && Self::queued_text(ctx) {
            self.message("Finish the current edit before replacing the project", true);
            return;
        }
        if self.preview.is_some() {
            self.focus(FocusEdit::Cancel);
            self.ignore_pointer = true;
        }
        if self.dirty() {
            self.confirm = Some(action);
            self.confirm_id = self.confirm_id.wrapping_add(1);
            self.focus_keep = true;
            // With focus on the window itself, Orca can adopt the new
            // button silently while processing a shortcut. A transfer
            // from another widget already reads the button description.
            self.announce_confirm = ctx.memory(|m| m.focused().is_none());
        } else {
            self.execute(ctx, action);
        }
    }

    fn keyboard_save(&mut self, ctx: &Context, copy: bool, typed: bool) {
        self.save(ctx, copy, typed);
        if self.files.busy() || self.dialogs.pending() {
            self.table.remember_save_cell(ctx, &self.editor);
        }
    }

    fn save(&mut self, ctx: &Context, copy: bool, typed: bool) {
        if self.blocked() {
            return;
        }
        if self.table.editing() || self.editor.has_draft() {
            self.message("Apply or cancel the draft before saving", true);
        } else if typed {
            self.dialogs.save_as_path(ctx);
        } else if copy || self.files.path().is_none() {
            self.dialogs.save_as(ctx);
        } else {
            self.files.save(ctx, self.editor.design());
        }
    }

    fn collect(&mut self) {
        if let Some(result) = self.files.poll() {
            let announcement = match result {
                Ok(FileEvent::Opened(design)) => {
                    self.load(design);
                    "Project opened"
                }
                Ok(FileEvent::Saved(text)) => {
                    self.saved = text;
                    self.message("Project saved", false);
                    self.save_confirmation = true;
                    "Project saved"
                }
                Ok(FileEvent::Recovery(p)) => {
                    self.message(format!("Recovery copy saved to {}", p.display()), false);
                    "Recovery copy saved"
                }
                Err(e) => {
                    if self.files.replacement_unconfirmed() {
                        // The old baseline no longer names the on-disk project.
                        // Keep Undo, the close guard and recovery dirty until
                        // a successful Save or Open establishes a new one.
                        self.saved.clear();
                    }
                    self.message(e, true);
                    self.files.failure_announcement()
                }
            };
            self.file_announcement = Some(announcement);
        }
        if let Some(job) = self.worker.poll() {
            // SpotWorker has already checked the unique request identity.
            if job.ticket.revision != self.requested {
                return;
            }
            match job.result {
                Ok(d) => {
                    // The slider is usable before the first trace arrives.
                    if self.preview.is_some() && self.display.is_none() {
                        self.plots.set_sweep_range(Some(&d.views));
                    }
                    self.display = Some(d);
                }
                Err(e) => self.failed = Some(e.to_string()),
            }
        }
    }
}

impl eframe::App for Bench {
    fn raw_input_hook(&mut self, ctx: &Context, raw: &mut egui::RawInput) {
        // A compositor can move the window and warp the pointer without
        // delivering the new position in the same frame. Do not show the
        // old cell's tooltip at a different scale. Leave drags, actual
        // pointer events and keyboard focus alone.
        let Some(scale) = raw.viewport().native_pixels_per_point else {
            return;
        };
        let stale = ctx.input(|i| {
            i.viewport()
                .native_pixels_per_point
                .is_some_and(|old| old != scale)
                && i.pointer.hover_pos().is_some()
                && !i.pointer.any_down()
        });
        if stale
            && !raw.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::PointerMoved(_)
                        | egui::Event::PointerButton { .. }
                        | egui::Event::PointerGone
                        | egui::Event::Touch { .. }
                )
            })
        {
            raw.events.push(egui::Event::PointerGone);
        }
    }

    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.paint(ctx);
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        // Leave the last checkpoint intact on unconfirmed teardown.
        if self.quitting
            && let Some(r) = &mut self.recovery
        {
            r.finish();
        }
    }
}

impl Bench {
    fn presentation(&self) -> (u64, bool, bool, bool, bool) {
        (
            self.requested,
            self.worker.is_busy(),
            self.table.editing() || self.beam.is_some(),
            self.cancelled,
            self.failed.is_some(),
        )
    }

    fn observe_editor(&mut self, ctx: &Context) {
        if let Some(r) = &mut self.recovery {
            let dirty = self.editor.design().to_json() != self.saved
                || (self.preview.is_none() && self.editor.has_draft())
                || self.beam.is_some();
            r.observe(
                ctx,
                &self.editor,
                self.files.path(),
                dirty,
                self.preview.is_some(),
                self.beam.as_ref().map(|b| b.text.as_str()),
            );
        }
    }

    fn recovery_warning(&self) -> Option<&restore::Warning> {
        self.recovery_start_error
            .as_ref()
            .or_else(|| self.recovery.as_ref()?.checkpoint_error.as_ref())
    }

    // Orca 48 drops a second announcement from the same application
    // within 100 ms. Show the warning immediately, but give Save its own
    // speech event. Never announce a warning that has since cleared.
    fn recovery_announcement(&mut self, ctx: &Context) -> Option<&'static str> {
        let message = self.recovery_warning().map(restore::Warning::summary);
        let now = ctx.input(|i| i.time);
        if self.recovery_speech.map(|(text, _)| text) != message {
            self.recovery_speech = message.map(|text| (text, now + 0.6));
        }
        let (text, due) = self.recovery_speech?;
        if due > now {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(due - now));
            return None;
        }
        Some(text)
    }

    fn paint(&mut self, ctx: &Context) {
        self.paint_workbench(ctx);
        // Keep the same status node mounted in every view. Removing it
        // during a dialog or write leaves Orca ignoring the next result
        // as a defunct object. Clear the label so identical saves repeat.
        if self.blocked() {
            self.file_announcement = None;
        }
        let status = |name: &'static str, text: Option<&str>| {
            ctx.accesskit_node_builder(egui::Id::new(name), |node| {
                node.set_role(egui::accesskit::Role::Status);
                if let Some(text) = text {
                    node.set_label(text);
                    // AccessKit on macOS announces the value.
                    #[cfg(target_os = "macos")]
                    node.set_value(text);
                    node.set_live(egui::accesskit::Live::Polite);
                }
            });
        };
        let warning = self
            .confirm
            .filter(|_| self.announce_confirm)
            .map(Action::discard_warning);
        status("file-result", warning.or(self.file_announcement));
        // A confirmed Save can coexist with a failed cleanup. Announce
        // each independently, without sending technical details to speech.
        status("recovery-result", self.recovery_announcement(ctx));
        // egui's label cursor survives keyboard focus changes. Its plugin
        // emits a pending copy after widgets, overriding the editor's copy.
        // Give fresh focus, edits and explicit clipboard writes priority,
        // while preserving later deliberate drags on ordinary labels.
        let gained = ctx.memory(|m| m.focused().filter(|id| !m.had_focus_last_frame(*id)));
        let handled = ctx.output(|o| {
            o.events
                .iter()
                .any(|e| e.widget_info().typ == egui::WidgetType::TextEdit)
                || o.commands
                    .iter()
                    .any(|c| matches!(c, egui::OutputCommand::CopyText(_)))
        });
        if handled || gained.is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some()) {
            *ctx.plugin::<egui::text_selection::LabelSelectionState>()
                .lock() = Default::default();
        }
    }

    fn paint_workbench(&mut self, ctx: &Context) {
        self.collect();
        // Paint the disabled document before collecting the result. A key,
        // paste or pointer release sent while loading must never reach the
        // freshly restored edit, including Enter and Escape.
        if self.recovery.as_ref().is_some_and(|r| r.loading) {
            if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
            self.panels(ctx, false);
            if let Some(r) = &mut self.recovery {
                let item = r.poll();
                if !r.loading {
                    ctx.request_repaint();
                }
                if let Some(item) = item {
                    self.open_recovered(ctx, item);
                }
            }
            return;
        }
        if let Some(r) = &mut self.recovery {
            r.collect_background(
                self.confirm.is_none()
                    && self.studio.is_none()
                    && !self.study.as_ref().is_some_and(|s| s.open)
                    && self.beam.is_none()
                    && self.sweep.is_none()
                    && !self.files.busy()
                    && !self.dialogs.pending()
                    && self.preview.is_none(),
            );
        }
        if self.study.as_ref().is_some_and(|s| s.open) {
            // A pending journal write still belongs to the editable project.
            self.observe_editor(ctx);
            if ctx.input(|i| i.viewport().close_requested()) {
                if self.dialogs.pending() || self.study.as_ref().unwrap().modal_open() {
                    ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                } else if self.dirty() {
                    ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                    self.leave_study(ctx);
                    self.ask(ctx, Action::Quit);
                    return;
                } else {
                    self.quitting = true;
                    return;
                }
            }
            self.paint_study(ctx);
            return;
        }
        if self.studio.is_none()
            && ctx.input(|i| i.focused)
            && !self.blocked()
            && !self.table.editing()
            && !self.editor.has_draft()
            && self.preview.is_none()
            && shell::pressed(
                ctx,
                egui::Key::D,
                egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT),
            )
        {
            self.enter_studio(ctx);
        }
        if let Some(studio) = &mut self.studio {
            let closing = ctx.input(|i| i.viewport().close_requested());
            if closing {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
            if studio.show(ctx, closing) {
                let quit = studio.quit;
                self.studio = None;
                ctx.request_repaint();
                if quit {
                    self.ask(ctx, Action::Quit);
                }
            }
            self.observe_editor(ctx);
            return;
        }
        // Resolve the old Save before another shortcut can open a dialog.
        if !self.dialogs.pending() {
            let enabled = !self.blocked() && (!self.show_plots || !Self::narrow(ctx));
            self.table
                .resume_save_cell(ctx, &self.editor, self.files.busy(), enabled);
        }
        // A cancelled drag may report drag_stopped in the very same frame.
        // Suppress all resulting edits through the matching pointer release.
        let (aborted, held) = ctx.input(|i| {
            (
                !i.focused || i.key_pressed(egui::Key::Escape),
                i.pointer.primary_down(),
            )
        });
        if aborted {
            self.plots.cancel_drag();
            self.ignore_pointer = true;
            if self.preview.is_some() {
                self.focus(FocusEdit::Cancel);
            }
        }
        // History may postpone global shortcuts until a focus transfer
        // is resolved by the grid. Never lose a blocked Save silently.
        const RETRY_SAVE: &str = "Project not saved. Check the selection and repeat Save.";
        let queued_save = ctx.input(|i| {
            i.events.iter().any(|event| {
                matches!(event, egui::Event::Key { key: egui::Key::S, modifiers, pressed: true, .. } if modifiers.command)
            })
        });
        let history = self.history_commands(ctx, queued_save);
        if matches!(history, shell::HistoryInput::Redraw) {
            if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
            if queued_save {
                self.message(RETRY_SAVE, true);
            }
            self.submit();
            self.observe_editor(ctx);
            ctx.request_discard("History changed the target of a pending activation");
            return;
        }
        // Both the header and global commands run before the grid. Resolve
        // its pending edits before letting a modal block their destination.
        let grid_input = !self.blocked() && self.preview.is_none() && self.table.ordered_input(ctx);
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            if grid_input {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            } else if self.dirty() || self.blocked() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.ask(ctx, Action::Quit);
            } else {
                self.quitting = true;
            }
        }
        if self.quitting {
            return;
        }
        // The toolbar is rendered before the editor and plots.
        // Rebuild this frame if the later widgets change its data.
        let presented = self.presentation();
        let previewing = self.preview.is_some();
        if !grid_input && matches!(history, shell::HistoryInput::Continue) {
            self.shortcuts(ctx);
        }
        if self.study.as_ref().is_some_and(|s| s.open) {
            // Deliver this frame's input to exactly one workspace.
            ctx.request_discard("Switch to imaging study");
            self.observe_editor(ctx);
            return;
        }
        let skip_actions = grid_input
            && ctx.input(|i| {
                i.pointer.any_released()
                    || i.events.iter().any(|event| {
                        matches!(
                            event,
                            egui::Event::AccessKitActionRequest(request)
                                if matches!(request.action,
                                    egui::accesskit::Action::Click | egui::accesskit::Action::Focus)
                        )
                    })
            });
        self.panels(ctx, skip_actions);
        if skip_actions {
            ctx.request_discard("Restore toolbar after delivering queued edits");
        }
        self.show_beam(ctx);
        if let Some(sweep) = &mut self.sweep {
            // No optical edits or worker submissions can cross this modal.
            if self.display.as_ref().is_none_or(|d| sweep.show(ctx, d)) {
                self.sweep = None;
                if !Self::narrow(ctx) || !self.show_plots {
                    self.table.return_to_lens();
                }
                ctx.request_repaint();
            }
        }
        if !held {
            // A resize or a modal can remove the active slider before egui
            // sends its release. Never leave a hidden draft blocking the editor.
            if self.preview.is_some() {
                self.focus(FocusEdit::Cancel);
            }
            self.ignore_pointer = false;
        }
        if self.preview.is_none() && self.editor.design().revision() != self.requested {
            self.message("", false);
            self.submit();
            ctx.request_repaint();
        }
        if queued_save && let shell::HistoryInput::Grid { conflict } = history {
            // Only the resolved cell can acknowledge reaching Save after
            // the preceding history. A new dialog needs a fresh focus pass.
            if !conflict
                && self.table.history_save
                    == Some((ctx.cumulative_pass_nr(), self.editor.design().revision()))
                && self.files.path().is_some()
                && !self.blocked()
                && self.preview.is_none()
            {
                self.keyboard_save(ctx, false, false);
            } else {
                self.message(RETRY_SAVE, true);
            }
            ctx.request_discard("Refresh deferred Save status");
        }
        if presented != self.presentation() {
            if held && previewing && self.preview.is_some() {
                // Target, status and slider already reflect this input. A
                // second layout pass is only needed on entry or exit.
                ctx.request_repaint();
            } else {
                ctx.request_discard(
                    "Synchronize the prescription, status and displayed optical revision",
                );
            }
        }
        self.observe_editor(ctx);
        if self.beam.is_some() {
            return;
        }
        // Never put a second modal into the same focus pass. The closing
        // discard prompt would consume the path field's focus request.
        if self.confirm.is_some() {
            self.confirm_discard(ctx);
            if self.confirm.is_none() {
                self.restoration = None;
            }
            if self.dialogs.pending() {
                ctx.request_repaint();
            }
            return;
        }
        if let Some(picker) = self.recovery.as_mut().filter(|r| r.visible) {
            let chosen = picker.show(ctx);
            if !picker.visible {
                // As for Open, only the next enabled edit field consumes this
                // request. A successful restore replaces the entire table.
                if self.table.editing() {
                    self.table.resume_edit();
                }
                ctx.request_repaint();
            }
            if let Some(entry) = chosen {
                self.restoration = Some(entry);
                self.ask(ctx, Action::Restore);
                return;
            }
        }
        self.poll_dialog(ctx);
    }

    fn poll_dialog(&mut self, ctx: &Context) {
        if let Some(choice) = self.dialogs.poll() {
            if let Some(study) = &mut self.study
                && study.open
            {
                if let DialogResult::Open(path) = choice {
                    study.load(study_job::Source::File(path));
                }
                ctx.request_repaint();
                return;
            }
            match choice {
                DialogResult::Open(path) => self.files.open(ctx, path),
                DialogResult::SaveAs(path) => self.files.save_as(ctx, path, self.editor.design()),
                DialogResult::LocationClosed => {}
                DialogResult::Cancelled => self.message(
                    "No file selected. You can also enter a path in the File menu.",
                    false,
                ),
            }
            ctx.request_repaint();
        }
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280., 820.])
            .with_min_inner_size([510., 570.]),
        ..Default::default()
    };
    eframe::run_native(
        "Meridian Optics",
        options,
        Box::new(|cc| {
            let mut app = Bench::new(&cc.egui_ctx)?;
            match restore::Recovery::start(&cc.egui_ctx) {
                Ok(r) => app.recovery = Some(r),
                Err(err) => {
                    app.recovery_start_error = Some(restore::Warning::Unavailable(err.to_string()))
                }
            }
            if std::env::args_os().any(|arg| arg == "--studio") && !app.blocked() {
                app.enter_studio(&cc.egui_ctx);
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};

    fn paint(
        bench: &mut Bench,
        ctx: &Context,
        focused: bool,
        events: Vec<Event>,
    ) -> egui::FullOutput {
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 820.))),
            events,
            focused,
            ..Default::default()
        };
        ctx.run(raw, |ctx| bench.paint(ctx))
    }

    fn button(x: f32, pressed: bool) -> Event {
        Event::PointerButton {
            pos: pos2(x, 480.),
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    fn start() -> (Bench, Context) {
        let ctx = Context::default();
        let mut bench = Bench::new(&ctx).unwrap();
        for _ in 0..3 {
            paint(&mut bench, &ctx, true, vec![]);
        }
        (bench, ctx)
    }

    fn scaled(bench: &mut Bench, ctx: &Context, scale: f32, events: Vec<Event>) {
        let mut raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 820.))),
            events,
            ..Default::default()
        };
        raw.viewports
            .get_mut(&raw.viewport_id)
            .unwrap()
            .native_pixels_per_point = Some(scale);
        eframe::App::raw_input_hook(bench, ctx, &mut raw);
        let _ = ctx.run(raw, |ctx| bench.paint(ctx));
    }

    #[test]
    fn scale_change_expires_only_the_old_idle_hover() {
        let (mut bench, ctx) = start();
        let old = pos2(180., 230.);
        let new = pos2(640., 410.);
        let hover = || ctx.input(|i| i.pointer.hover_pos());
        scaled(&mut bench, &ctx, 1., vec![Event::PointerMoved(old)]);
        scaled(&mut bench, &ctx, 1., vec![]);
        assert_eq!(hover(), Some(old));
        scaled(&mut bench, &ctx, 2., vec![]);
        assert_eq!(hover(), None);
        scaled(&mut bench, &ctx, 2., vec![Event::PointerMoved(new)]);
        assert_eq!(hover(), Some(new));
        scaled(&mut bench, &ctx, 1., vec![Event::PointerMoved(old)]);
        assert_eq!(hover(), Some(old));
        scaled(&mut bench, &ctx, 2., vec![button(211., true)]);
        assert_eq!(hover(), Some(pos2(211., 480.)));
        scaled(&mut bench, &ctx, 1., vec![]);
        assert!(ctx.input(|i| i.pointer.primary_down()));
        assert_eq!(hover(), Some(pos2(211., 480.)));
        scaled(&mut bench, &ctx, 2., vec![button(215., false)]);
        assert!(!ctx.input(|i| i.pointer.primary_down()));
        assert_eq!(hover(), Some(pos2(215., 480.)));
    }

    #[test]
    fn scale_change_keeps_pointer_departure_and_touch_packets_intact() {
        let (mut bench, ctx) = start();
        let pos = pos2(180., 230.);
        scaled(&mut bench, &ctx, 1., vec![Event::PointerMoved(pos)]);
        for event in [
            Event::PointerGone,
            Event::Touch {
                device_id: egui::TouchDeviceId(1),
                id: egui::TouchId(1),
                phase: egui::TouchPhase::Start,
                pos,
                force: None,
            },
        ] {
            let mut raw = RawInput::default();
            raw.viewports
                .get_mut(&raw.viewport_id)
                .unwrap()
                .native_pixels_per_point = Some(2.);
            raw.events.push(event.clone());
            eframe::App::raw_input_hook(&mut bench, &ctx, &mut raw);
            assert_eq!(raw.events, [event]);
        }
    }

    fn new_command(b: &mut Bench, ctx: &Context) -> egui::FullOutput {
        let key = |pressed| Event::Key {
            key: Key::N,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        };
        paint(b, ctx, true, vec![key(true), key(false)])
    }

    fn label(frame: &egui::FullOutput, text: &str) -> bool {
        frame
            .shapes
            .iter()
            .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == text))
    }

    #[test]
    fn a_focused_editor_owns_copy_and_cut_after_a_label_click() {
        let copied = |out: egui::FullOutput| {
            out.platform_output
                .commands
                .into_iter()
                .filter_map(|cmd| match cmd {
                    egui::OutputCommand::CopyText(value) => Some(value),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let cmd = Modifiers::COMMAND;
        for (key, modifiers, text) in [
            (Key::S, cmd | Modifiers::ALT, "α lens.json"),
            (Key::B, cmd | Modifiers::SHIFT, "8.125"),
            (Key::F2, Modifiers::NONE, "51.125"),
        ] {
            let (mut b, ctx) = with_radius_selected();
            let cell = ctx.memory(|m| m.focused()).unwrap();
            let heading = paint(&mut b, &ctx, true, vec![])
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == "Prescription" => {
                        Some(Rect::from_min_size(t.pos, t.galley.size()))
                    }
                    _ => None,
                })
                .unwrap();
            let p = heading.center();
            paint(
                &mut b,
                &ctx,
                true,
                vec![Event::PointerMoved(p), button(p, true)],
            );
            paint(&mut b, &ctx, true, vec![button(p, false)]);
            assert_eq!(
                copied(paint(&mut b, &ctx, true, vec![Event::Copy])),
                ["Prescription"]
            );
            if key == Key::F2 {
                ctx.memory_mut(|m| m.request_focus(cell));
                paint(&mut b, &ctx, true, vec![]);
                let press = Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                };
                let out = paint(&mut b, &ctx, true, vec![press, Event::Copy]);
                assert_eq!(copied(out), ["50"], "same pass F2 and Copy");
            } else {
                study_key(&mut b, &ctx, key, modifiers);
            }
            paint(&mut b, &ctx, true, vec![]);
            study_key(&mut b, &ctx, Key::A, cmd);
            paint(&mut b, &ctx, true, vec![Event::Paste(text.to_owned())]);
            if key == Key::F2 {
                // A new drag can still select a label while the draft is open.
                let p = heading.left_center() + vec2(1., 0.);
                let q = heading.right_center() - vec2(1., 0.);
                paint(
                    &mut b,
                    &ctx,
                    true,
                    vec![Event::PointerMoved(p), button(p, true)],
                );
                paint(&mut b, &ctx, true, vec![Event::PointerMoved(q)]);
                paint(&mut b, &ctx, true, vec![button(q, false)]);
                assert_eq!(
                    copied(paint(&mut b, &ctx, true, vec![Event::Copy])),
                    ["Prescription"]
                );
            }
            study_key(&mut b, &ctx, Key::A, cmd);
            for event in [Event::Copy, Event::Cut] {
                assert_eq!(
                    copied(paint(&mut b, &ctx, true, vec![event])),
                    [text],
                    "{key:?}"
                );
            }
            assert!(copied(paint(&mut b, &ctx, true, vec![Event::Copy])).is_empty());
        }
    }

    fn with_radius_selected() -> (Bench, Context) {
        let (mut b, ctx) = start();
        let cell = pos2(180., 230.);
        let mouse = |pressed| Event::PointerButton {
            pos: cell,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        paint(
            &mut b,
            &ctx,
            true,
            vec![Event::PointerMoved(cell), mouse(true)],
        );
        paint(&mut b, &ctx, true, vec![mouse(false)]);
        (b, ctx)
    }

    #[test]
    fn dismissing_recovery_returns_to_rejected_radius_paste() {
        let bad = "59\t5\t1.51\t10\r\n-48\t0\tAir\t10";
        for close_with_pointer in [false, true] {
            let (mut b, ctx) = with_radius_selected();
            ctx.enable_accesskit();
            study_key(&mut b, &ctx, Key::Enter, Modifiers::NONE);
            paint(&mut b, &ctx, true, vec![Event::Paste(bad.into())]);
            study_key(&mut b, &ctx, Key::Enter, Modifiers::NONE);
            let focused_draft = ctx.memory(|m| m.focused()).unwrap();
            assert!(!b.editor.draft().unwrap().diagnostics.is_empty());
            let original_selection = b.table.selected_surface;
            let (recovery, _fixture) = restore::tests::visible_picker(&ctx);
            b.recovery = Some(recovery);
            paint(&mut b, &ctx, true, vec![]);

            if close_with_pointer {
                let frame = paint(&mut b, &ctx, true, vec![]);
                let pos = frame
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.text() == "Close" => {
                            Some(text.pos + 0.5 * text.galley.size())
                        }
                        _ => None,
                    })
                    .expect("recovery Close button is visible");
                let button = |pressed| Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                paint(
                    &mut b,
                    &ctx,
                    true,
                    vec![Event::PointerMoved(pos), button(true)],
                );
                paint(&mut b, &ctx, true, vec![button(false)]);
            } else {
                study_key(&mut b, &ctx, Key::Escape, Modifiers::NONE);
            }
            paint(&mut b, &ctx, true, vec![]);

            assert!(!b.recovery.as_ref().unwrap().visible);
            assert_eq!(b.table.selected_surface, original_selection);
            assert_eq!(b.editor.draft().unwrap().text, bad);
            assert_eq!(ctx.memory(|m| m.focused()), Some(focused_draft));
            study_key(&mut b, &ctx, Key::A, Modifiers::COMMAND);
            let copied = paint(&mut b, &ctx, true, vec![Event::Copy]);
            assert!(copied.platform_output.commands.iter().any(|command| {
                matches!(command, egui::OutputCommand::CopyText(value) if value == bad)
            }));
            b.recovery.take().unwrap().finish();
        }
    }

    fn radius_draft(text: &str) -> (Bench, Context) {
        let (mut b, ctx) = with_radius_selected();
        study_key(&mut b, &ctx, Key::Enter, Modifiers::NONE);
        paint(&mut b, &ctx, true, vec![Event::Paste(text.into())]);
        if text == "0" {
            study_key(&mut b, &ctx, Key::Enter, Modifiers::NONE);
            assert!(!b.editor.draft().unwrap().diagnostics.is_empty());
        }
        assert_eq!(b.editor.draft().unwrap().text, text);
        (b, ctx)
    }

    fn check_pending_radius(mut b: Bench, ctx: &Context, value: &str) {
        // The editor may defer the command or ask for confirmation.
        if b.confirm.is_some() {
            study_key(&mut b, ctx, Key::Escape, Modifiers::NONE);
        }
        paint(&mut b, ctx, true, vec![]);
        assert!(!b.blocked() && b.dirty() && b.table.editing());
        let draft = b.editor.draft().unwrap();
        assert_eq!(
            (draft.row, draft.column, draft.text.as_str()),
            (0, Column::Radius, value)
        );
        assert!(draft.diagnostics.is_empty());
        let mut expected = Editor::load(EXAMPLE, 1).unwrap();
        assert_eq!(b.saved, expected.design().to_json());
        assert_eq!(b.editor.design().to_json(), b.saved);
        assert_eq!(b.editor.design().revision(), 1);

        // Enter must still belong to this field. Only its final text is committed.
        study_key(&mut b, ctx, Key::Enter, Modifiers::NONE);
        expected.stage(0, Column::Radius, value).unwrap();
        let changed = expected.commit().unwrap();
        assert!(!b.editor.has_draft() && !b.table.editing());
        assert_eq!(b.editor.design().to_json(), expected.design().to_json());
        assert_eq!(b.editor.design().revision(), expected.design().revision());
        if changed {
            study_key(&mut b, ctx, Key::Z, Modifiers::COMMAND);
            assert!(b.editor.can_redo());
        }
        assert!(!b.editor.can_undo() && !b.dirty());
        assert_eq!(b.editor.design().to_json(), b.saved);
    }

    #[test]
    fn pending_radius_replacement_precedes_an_open_button_click() {
        for text in ["51", "0"] {
            for paste in [false, true] {
                let (mut b, ctx) = radius_draft(text);
                study_key(&mut b, &ctx, Key::A, Modifiers::COMMAND);
                let pos = paint(&mut b, &ctx, true, vec![])
                    .shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        egui::Shape::Text(t) if t.galley.text() == "Open" => {
                            Some(t.pos + 0.5 * t.galley.size())
                        }
                        _ => None,
                    })
                    .unwrap();
                paint(&mut b, &ctx, true, vec![Event::PointerMoved(pos)]);
                let mut events = if paste {
                    vec![Event::Paste("57".into())]
                } else {
                    vec![Event::Text("5".into()), Event::Text("7".into())]
                };
                events.extend([true, false].map(|pressed| Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }));
                paint(&mut b, &ctx, true, events);
                check_pending_radius(b, &ctx, "57");
            }
        }
    }

    fn accessible_open(b: &mut Bench, ctx: &Context, key: Option<Key>) -> Vec<Event> {
        use egui::accesskit::{Action, ActionRequest, Role};
        ctx.enable_accesskit();
        let tree = paint(b, ctx, true, vec![])
            .platform_output
            .accesskit_update
            .unwrap();
        let (target, _) = tree
            .nodes
            .into_iter()
            .find(|(_, node)| node.role() == Role::Button && node.label() == Some("Open"))
            .unwrap();
        let mut events = vec![Event::AccessKitActionRequest(ActionRequest {
            action: if key.is_some() {
                Action::Focus
            } else {
                Action::Click
            },
            target,
            data: None,
        })];
        if let Some(key) = key {
            for pressed in [true, false] {
                events.push(Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                });
                if pressed && key == Key::Space {
                    events.push(Event::Text(" ".into()));
                }
            }
        }
        events
    }

    #[test]
    fn accessible_open_without_an_earlier_edit_asks_before_discarding() {
        for key in [None, Some(Key::Enter), Some(Key::Space)] {
            let (mut b, ctx) = radius_draft("51");
            let events = accessible_open(&mut b, &ctx, key);
            paint(&mut b, &ctx, true, events);
            assert!(matches!(b.confirm, Some(Action::Open(false))), "{key:?}");
            check_pending_radius(b, &ctx, "51");
        }
    }

    fn focus_second_radius(b: &mut Bench, ctx: &Context) -> Event {
        use egui::accesskit::{Action, ActionRequest, Role};
        ctx.enable_accesskit();
        let tree = paint(b, ctx, true, vec![])
            .platform_output
            .accesskit_update
            .unwrap();
        let (target, _) = tree
            .nodes
            .into_iter()
            .find(|(_, node)| {
                node.role() == Role::Cell
                    && node.label().is_some_and(|label| {
                        label.contains("Surface 2") && label.contains("Radius")
                    })
            })
            .unwrap();
        Event::AccessKitActionRequest(ActionRequest {
            action: Action::Focus,
            target,
            data: None,
        })
    }

    #[test]
    fn paste_precedes_focus_on_another_grid_cell() {
        let (mut b, ctx) = radius_draft("51");
        study_key(&mut b, &ctx, Key::A, Modifiers::COMMAND);
        let events = vec![Event::Paste("57".into()), focus_second_radius(&mut b, &ctx)];
        paint(&mut b, &ctx, true, events);
        check_pending_radius(b, &ctx, "57");
    }

    #[test]
    fn focus_on_another_cell_keeps_its_keys_out_of_the_old_draft() {
        for key in [Key::Enter, Key::Tab, Key::Escape] {
            let (mut b, ctx) = radius_draft("51");
            let mut events = vec![focus_second_radius(&mut b, &ctx)];
            events.extend([true, false].map(|pressed| Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }));
            paint(&mut b, &ctx, true, events);
            assert_eq!(b.editor.draft().unwrap().text, "51", "{key:?}");
            assert_eq!(b.editor.design().to_json(), b.saved);
            assert_eq!(b.editor.design().revision(), 1);
            assert!(!b.editor.can_undo());
        }
    }

    #[test]
    fn refocusing_the_same_field_keeps_paste_ahead_of_open() {
        let (mut b, ctx) = radius_draft("51");
        study_key(&mut b, &ctx, Key::A, Modifiers::COMMAND);
        let open = accessible_open(&mut b, &ctx, None);
        let target = paint(&mut b, &ctx, true, vec![])
            .platform_output
            .accesskit_update
            .unwrap()
            .focus;
        let mut events = vec![
            Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Focus,
                target,
                data: None,
            }),
            Event::Paste("57".into()),
        ];
        events.extend(open);
        paint(&mut b, &ctx, true, events);
        check_pending_radius(b, &ctx, "57");
    }

    #[test]
    fn pending_paste_precedes_accessible_open_button_activation() {
        for key in [None, Some(Key::Enter), Some(Key::Space)] {
            let (mut b, ctx) = radius_draft("51");
            study_key(&mut b, &ctx, Key::A, Modifiers::COMMAND);
            let mut events = vec![Event::Paste("57".into())];
            events.extend(accessible_open(&mut b, &ctx, key));
            paint(&mut b, &ctx, true, events);
            let tree = paint(&mut b, &ctx, true, vec![])
                .platform_output
                .accesskit_update
                .unwrap();
            assert!(
                tree.nodes
                    .iter()
                    .any(|(id, node)| *id == tree.focus
                        && node.label() == Some("Row 1   ·   Radius")),
                "Expected the pending edit to keep focus after {key:?}"
            );
            check_pending_radius(b, &ctx, "57");
        }
    }

    #[test]
    fn pending_radius_deletion_and_undo_precede_replacement_shortcuts() {
        let key = |key, modifiers| Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers,
        };
        for (action, modifiers) in [
            (Key::N, Modifiers::COMMAND),
            (Key::O, Modifiers::COMMAND | Modifiers::ALT),
        ] {
            for edit in [Key::Backspace, Key::Delete, Key::X, Key::Z] {
                let (mut b, ctx) = radius_draft("515");
                let event = match edit {
                    Key::Delete => {
                        study_key(&mut b, &ctx, Key::ArrowLeft, Modifiers::NONE);
                        key(edit, Modifiers::NONE)
                    }
                    Key::X => {
                        study_key(&mut b, &ctx, Key::ArrowLeft, Modifiers::SHIFT);
                        Event::Cut
                    }
                    Key::Z => key(edit, Modifiers::COMMAND),
                    _ => key(edit, Modifiers::NONE),
                };
                let output = paint(&mut b, &ctx, true, vec![event, key(action, modifiers)]);
                if edit == Key::X {
                    assert!(
                        output
                            .platform_output
                            .commands
                            .iter()
                            .any(|c| matches!(c, egui::OutputCommand::CopyText(s) if s=="5"))
                    );
                }
                check_pending_radius(b, &ctx, if edit == Key::Z { "50" } else { "51" });
            }
        }
    }

    mod history_packets {
        use super::*;

        fn stroke(key: Key, modifiers: Modifiers) -> [Event; 2] {
            [true, false].map(|pressed| Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers,
            })
        }

        fn undo() -> [Event; 2] {
            stroke(Key::Z, Modifiers::COMMAND)
        }

        fn redo() -> [Event; 2] {
            stroke(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT)
        }

        fn change_radius(b: &mut Bench, ctx: &Context, radius: &str) {
            let mut events = vec![Event::Paste(radius.into())];
            events.extend(stroke(Key::Enter, Modifiers::NONE));
            paint(b, ctx, true, events);
            assert_eq!(b.editor.text(0, Column::Radius).unwrap(), radius);
        }

        fn two_edits() -> (Bench, Context) {
            let (mut b, ctx) = with_radius_selected();
            change_radius(&mut b, &ctx, "55");
            change_radius(&mut b, &ctx, "57");
            (b, ctx)
        }

        fn await_file(b: &mut Bench) {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while b.files.busy() {
                b.collect();
                assert!(std::time::Instant::now() < deadline);
                std::thread::yield_now();
            }
        }

        fn assert_cell_copy(b: &mut Bench, ctx: &Context, expected: egui::Id, value: &str) {
            let frame = paint(b, ctx, true, vec![]);
            let tree = frame.platform_output.accesskit_update.unwrap();
            assert_eq!(tree.focus, egui::accesskit::NodeId(expected.value()));
            assert!(tree.nodes.iter().any(|(id, cell)| {
                *id == tree.focus && cell.is_selected() == Some(true) && cell.value() == Some(value)
            }));
            let copy = paint(b, ctx, true, vec![Event::Copy]);
            assert!(
                copy.platform_output
                    .commands
                    .iter()
                    .any(|c| matches!(c, egui::OutputCommand::CopyText(text) if text == value))
            );
        }

        #[test]
        fn compact_tabs_keep_the_invalid_radius_for_repair_and_one_undo() {
            let (mut b, ctx) = pending_radius("0");
            study_key(&mut b, &ctx, Key::Enter, Modifiers::NONE);
            let errors = b.editor.draft().unwrap().diagnostics.clone();
            assert!(!errors.is_empty());
            let revision = b.editor.design().revision();
            let original = b.editor.design().to_json().to_owned();
            let frame = |b: &mut Bench, events| {
                let raw = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(770., 600.))),
                    events,
                    ..Default::default()
                };
                ctx.run(raw, |ctx| b.paint(ctx))
            };
            let click = |b: &mut Bench, tab: &str| {
                let pos = frame(b, vec![])
                    .shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        egui::Shape::Text(t) if t.galley.text() == tab => {
                            Some(t.pos + 0.5 * t.galley.size())
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("missing {tab}"));
                let button = |pressed| Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                frame(b, vec![Event::PointerMoved(pos), button(true)]);
                frame(b, vec![button(false)]);
            };
            for tab in ["Plots", "Lens"] {
                click(&mut b, tab);
                let view = frame(&mut b, vec![]);
                assert_eq!(b.show_plots, tab == "Plots");
                let draft = b.editor.draft().unwrap();
                assert_eq!(
                    (draft.row, draft.column, draft.text.as_str()),
                    (0, Column::Radius, "0")
                );
                assert_eq!(draft.diagnostics, errors);
                assert!(b.dirty() && !b.editor.can_undo());
                assert_eq!(b.editor.design().revision(), revision);
                assert_eq!(b.editor.design().to_json(), original);
                if tab == "Lens" {
                    let tree = view.platform_output.accesskit_update.unwrap();
                    assert!(tree.nodes.iter().any(|(id, node)| {
                        *id == tree.focus
                            && node.label() == Some("Row 1   ·   Radius")
                            && node.value() == Some("0")
                    }));
                }
            }
            frame(&mut b, stroke(Key::A, Modifiers::COMMAND).into());
            frame(&mut b, vec![Event::Paste("51".into())]);
            frame(&mut b, stroke(Key::Enter, Modifiers::NONE).into());
            assert!(!b.editor.has_draft() && !b.table.editing());
            assert_eq!(b.editor.text(0, Column::Radius).unwrap(), "51");
            assert_eq!(b.editor.design().revision(), revision + 1);
            frame(&mut b, undo().into());
            assert_eq!(b.editor.design().to_json(), original);
            assert!(!b.editor.can_undo());
        }

        fn check_file_status(b: &mut Bench, ctx: &Context, expected: Option<&str>) {
            use egui::accesskit::{Live, Role};
            let update = paint(b, ctx, true, vec![])
                .platform_output
                .accesskit_update
                .unwrap();
            // Keep this ID through dialogs, errors and retries. Orca
            // ignores repeated announcements on a removed and reused ID.
            let id = egui::accesskit::NodeId(egui::Id::new("file-result").value());
            let (_, node) = update.nodes.iter().find(|(key, _)| *key == id).unwrap();
            assert_eq!(node.role(), Role::Status);
            assert_eq!(node.label(), expected);
            assert_eq!(node.live(), expected.map(|_| Live::Polite));
            #[cfg(target_os = "macos")]
            assert_eq!(node.value(), expected);
        }

        #[test]
        fn project_path_is_explicit_and_follows_only_successful_file_changes() {
            let (mut b, ctx) = with_radius_selected();
            ctx.enable_accesskit();
            let root =
                std::env::temp_dir().join(format!("meridian-location-{}", std::process::id()));
            std::fs::create_dir(&root).unwrap();
            let first = root.join("Alpha/Lens.json");
            let second = root.join("Étalon/Lens.json");
            for path in [&first, &second] {
                std::fs::create_dir(path.parent().unwrap()).unwrap();
            }
            let mut previous = None;
            let mut inspect = |b: &mut Bench, path: Option<&std::path::Path>, menu: bool| {
                let expected = path.map_or_else(
                    || "No file yet. Use Save As to choose a path.".to_owned(),
                    |p| p.canonicalize().unwrap().to_str().unwrap().to_owned(),
                );
                let cell = ctx.memory(|m| m.focused());
                let frame = if menu {
                    enter_menu(b, &ctx, "File");
                    enter_menu(b, &ctx, "Show project path")
                } else {
                    paint(
                        b,
                        &ctx,
                        true,
                        stroke(Key::P, Modifiers::COMMAND | Modifiers::ALT).into(),
                    )
                };
                assert!(b.dialogs.pending() && !b.files.busy());
                let visible = paint(b, &ctx, true, vec![]);
                for output in [&frame, &visible] {
                    assert!(
                        !output
                            .platform_output
                            .commands
                            .iter()
                            .any(|cmd| matches!(cmd, egui::OutputCommand::CopyText(_)))
                    );
                }
                let tree = visible.platform_output.accesskit_update.unwrap();
                let (_, close) = tree.nodes.iter().find(|(id, _)| *id == tree.focus).unwrap();
                assert_ne!(previous.replace(tree.focus), Some(tree.focus));
                assert_eq!(close.label(), Some("Close"));
                assert_eq!(close.description(), Some(expected.as_str()));
                study_key(b, &ctx, Key::Escape, Modifiers::NONE);
                assert!(!b.dialogs.pending());
                let tree = paint(b, &ctx, true, vec![])
                    .platform_output
                    .accesskit_update
                    .unwrap();
                assert!(tree.nodes.iter().all(|(_, n)| {
                    [n.label(), n.description(), n.value()]
                        .into_iter()
                        .flatten()
                        .all(|v| !v.contains(&expected))
                }));
                if !menu && let Some(id) = cell {
                    assert_eq!(tree.focus, egui::accesskit::NodeId(id.value()));
                }
            };
            inspect(&mut b, None, false);
            b.files.save_as(&ctx, first.clone(), b.editor.design());
            await_file(&mut b);
            inspect(&mut b, Some(&first), false);
            b.files.save_as(&ctx, second.clone(), b.editor.design());
            await_file(&mut b);
            b.files.save_as(&ctx, first.clone(), b.editor.design());
            await_file(&mut b);
            assert!(b.error);
            let report = b.files.report().unwrap();
            inspect(&mut b, Some(&second), true);
            assert_eq!(b.files.report().unwrap(), report);
            assert!(b.error && !b.dirty());
            assert_eq!(
                std::fs::read(&first).unwrap(),
                std::fs::read(&second).unwrap()
            );
            std::fs::remove_dir_all(root).unwrap();
        }

        #[test]
        fn only_a_replaced_project_invalidates_the_saved_baseline_on_sync_error() {
            for replaced in [false, true] {
                let (mut b, ctx) = with_radius_selected();
                ctx.enable_accesskit();
                let original = b.saved.clone();
                change_radius(&mut b, &ctx, "55");
                b.files.simulate_save_sync_error(&ctx, replaced);
                await_file(&mut b);
                assert!(b.error && b.dirty() && !b.save_confirmation);
                let status = if replaced {
                    "Save unconfirmed"
                } else {
                    "Save failed"
                };
                check_file_status(&mut b, &ctx, Some(status));
                paint(&mut b, &ctx, true, undo().to_vec());
                assert_eq!(b.editor.design().to_json(), original);
                assert_eq!(b.dirty(), replaced);
                if replaced {
                    // Even a later, unrelated error must not restore the
                    // stale baseline. A confirmed Save As may set a new one.
                    b.files.simulate_save_sync_error(&ctx, false);
                    await_file(&mut b);
                    assert!(b.dirty());
                    b.ask(&ctx, Action::Quit);
                    assert!(matches!(b.confirm, Some(Action::Quit)) && !b.quitting);
                    b.confirm = None;
                    let path = std::env::temp_dir()
                        .join(format!("meridian-confirm-save-{}.json", std::process::id()));
                    b.files.save_as(&ctx, path.clone(), b.editor.design());
                    await_file(&mut b);
                    assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
                    std::fs::remove_file(path).unwrap();
                    assert!(b.save_confirmation && !b.dirty());
                }
            }
        }

        #[test]
        fn file_results_report_only_the_completed_operation() {
            let (mut b, ctx) = with_radius_selected();
            ctx.enable_accesskit();
            let path =
                std::env::temp_dir().join(format!("meridian-private-{}.json", std::process::id()));
            check_file_status(&mut b, &ctx, None);
            b.files.open(&ctx, path.clone());
            await_file(&mut b);
            check_file_status(&mut b, &ctx, Some("Open failed"));
            b.files.save_as(&ctx, path.clone(), b.editor.design());
            await_file(&mut b);
            check_file_status(&mut b, &ctx, Some("Project saved"));
            study_key(&mut b, &ctx, Key::S, Modifiers::COMMAND | Modifiers::ALT);
            check_file_status(&mut b, &ctx, None);
            study_key(&mut b, &ctx, Key::Escape, Modifiers::NONE);
            check_file_status(&mut b, &ctx, None);
            study_key(&mut b, &ctx, Key::S, Modifiers::COMMAND);
            await_file(&mut b);
            check_file_status(&mut b, &ctx, Some("Project saved"));

            b.files.open(&ctx, path.clone());
            await_file(&mut b);
            check_file_status(&mut b, &ctx, Some("Project opened"));

            b.files.save(&ctx, b.editor.design());
            // The UI blocks normal edits until collection. Advance the
            // model directly to simulate a late reply for an older snapshot.
            b.editor.stage(1, Column::Gap, "48.625 mm").unwrap();
            assert!(b.editor.commit().unwrap());
            b.submit();
            await_file(&mut b);
            assert!(b.dirty());
            check_file_status(&mut b, &ctx, None);
            std::fs::remove_file(path).unwrap();
        }

        #[test]
        fn keyboard_save_as_returns_to_the_exact_cell_and_keeps_path_input_local() {
            for (cancel, collision) in [(true, false), (false, false), (false, true)] {
                let (mut b, ctx) = with_radius_selected();
                ctx.enable_accesskit();
                study_key(&mut b, &ctx, Key::End, Modifiers::NONE);
                study_key(&mut b, &ctx, Key::ArrowRight, Modifiers::NONE);
                let cell = ctx.memory(|m| m.focused()).unwrap();
                let path = std::env::temp_dir().join(format!(
                    "meridian-keyboard-{}-{cancel}-{collision}.json",
                    std::process::id()
                ));
                let text = path.to_str().unwrap();
                if collision {
                    std::fs::File::create_new(&path).unwrap();
                }
                study_key(&mut b, &ctx, Key::S, Modifiers::COMMAND | Modifiers::ALT);
                check_file_status(&mut b, &ctx, None);
                paint(&mut b, &ctx, true, vec![Event::Paste(text.into())]);
                study_key(&mut b, &ctx, Key::A, Modifiers::COMMAND);
                let copy = paint(&mut b, &ctx, true, vec![Event::Copy]);
                assert!(
                    copy.platform_output
                        .commands
                        .iter()
                        .any(|c| matches!(c, egui::OutputCommand::CopyText(s) if s == text))
                );
                study_key(
                    &mut b,
                    &ctx,
                    if cancel { Key::Escape } else { Key::Enter },
                    Modifiers::NONE,
                );
                assert!(!b.dialogs.pending());
                await_file(&mut b);
                if cancel {
                    assert!(!path.exists());
                } else {
                    let disk = std::fs::read_to_string(&path).unwrap();
                    std::fs::remove_file(path).unwrap();
                    assert_eq!(
                        disk,
                        if collision {
                            ""
                        } else {
                            b.editor.design().to_json()
                        }
                    );
                }
                assert!(!b.table.editing() && !b.editor.can_undo());
                let expected = if cancel {
                    None
                } else if collision {
                    Some("Save As failed")
                } else {
                    Some("Project saved")
                };
                check_file_status(&mut b, &ctx, expected);
                assert_cell_copy(&mut b, &ctx, cell, "49.152542372881356");
            }
        }

        #[test]
        fn keyboard_save_returns_to_the_cell_after_writing_the_edited_lens() {
            let (mut b, ctx) = with_radius_selected();
            ctx.enable_accesskit();
            let path = std::env::temp_dir()
                .join(format!("meridian-named-focus-{}.json", std::process::id()));
            b.files.save_as(&ctx, path.clone(), b.editor.design());
            await_file(&mut b);
            change_radius(&mut b, &ctx, "55");
            let cell = ctx.memory(|m| m.focused()).unwrap();
            study_key(&mut b, &ctx, Key::S, Modifiers::COMMAND);
            await_file(&mut b);
            let disk = std::fs::read_to_string(&path).unwrap();
            std::fs::remove_file(path).unwrap();
            assert_eq!(disk, b.editor.design().to_json());
            assert_cell_copy(&mut b, &ctx, cell, "55");
            study_key(&mut b, &ctx, Key::Enter, Modifiers::NONE);
            assert_eq!(b.editor.draft().unwrap().text, "55");
        }

        #[test]
        fn keyboard_save_never_claims_another_control_or_a_replaced_lens() {
            for case in [
                "elsewhere",
                "changed",
                "revision",
                "new",
                "blur",
                "transfer",
            ] {
                let (mut b, ctx) = with_radius_selected();
                let focus = focus_second_radius(&mut b, &ctx);
                let original = ctx.memory(|m| m.focused()).unwrap();
                if case == "elsewhere" {
                    ctx.memory_mut(|m| m.surrender_focus(original));
                }
                study_key(&mut b, &ctx, Key::S, Modifiers::COMMAND | Modifiers::ALT);
                study_key(&mut b, &ctx, Key::Escape, Modifiers::NONE);
                assert!(!b.dialogs.pending());
                let mut input = vec![];
                match case {
                    "changed" => b.table.selected_surface = Some(1),
                    "revision" => {
                        b.editor.stage(0, Column::Radius, "52").unwrap();
                        b.editor.commit().unwrap();
                    }
                    "new" => b.load(Design::load(STARTER, 1).unwrap()),
                    "transfer" => input.push(focus),
                    _ => {}
                }
                paint(&mut b, &ctx, case != "blur", input);
                let out = paint(&mut b, &ctx, true, vec![Event::Copy]);
                assert!(!ctx.memory(|m| m.has_focus(original)), "{case}");
                if case == "transfer" {
                    assert!(
                        out.platform_output
                            .commands
                            .iter()
                            .any(|c| matches!(c, egui::OutputCommand::CopyText(s) if s == "-50"))
                    );
                } else {
                    assert!(
                        out.platform_output
                            .commands
                            .iter()
                            .all(|c| !matches!(c, egui::OutputCommand::CopyText(_))),
                        "{case}"
                    );
                }
            }
        }

        #[test]
        fn keyboard_save_does_not_restore_across_a_new_dialog_or_pointer_target() {
            for next in ["open", "pointer", "tab", "toolbar", "queued tab"] {
                let (mut b, ctx) = with_radius_selected();
                let cell = ctx.memory(|m| m.focused()).unwrap();
                if next == "queued tab" {
                    let mut input = stroke(Key::Tab, Modifiers::NONE).to_vec();
                    input.extend(stroke(Key::S, Modifiers::COMMAND | Modifiers::ALT));
                    paint(&mut b, &ctx, true, input);
                    assert!(b.dialogs.pending());
                } else if next == "toolbar" {
                    b.save(&ctx, true, true);
                    paint(&mut b, &ctx, true, vec![]);
                } else {
                    study_key(&mut b, &ctx, Key::S, Modifiers::COMMAND | Modifiers::ALT);
                }
                study_key(&mut b, &ctx, Key::Escape, Modifiers::NONE);
                match next {
                    "open" => {
                        study_key(&mut b, &ctx, Key::O, Modifiers::COMMAND | Modifiers::ALT);
                        assert!(b.dialogs.pending());
                        study_key(&mut b, &ctx, Key::Escape, Modifiers::NONE);
                    }
                    "pointer" => {
                        let p = pos2(670., 650.);
                        let button = |pressed| Event::PointerButton {
                            pos: p,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        };
                        paint(
                            &mut b,
                            &ctx,
                            true,
                            vec![Event::PointerMoved(p), button(true)],
                        );
                        paint(&mut b, &ctx, true, vec![button(false)]);
                    }
                    "tab" => study_key(&mut b, &ctx, Key::Tab, Modifiers::NONE),
                    _ => {}
                }
                paint(&mut b, &ctx, true, vec![]);
                assert!(!ctx.memory(|m| m.has_focus(cell)), "{next}");
            }
        }

        #[test]
        fn keyboard_save_while_editing_keeps_the_invalid_draft_focused() {
            let (mut b, ctx) = radius_draft("0");
            let draft = ctx.memory(|m| m.focused()).unwrap();
            study_key(&mut b, &ctx, Key::S, Modifiers::COMMAND | Modifiers::ALT);
            assert!(!b.blocked());
            assert!(ctx.memory(|m| m.has_focus(draft)));
            assert_eq!(b.editor.draft().unwrap().text, "0");
            assert_eq!(b.editor.text(0, Column::Radius).unwrap(), "50");
        }

        #[test]
        fn keyboard_save_as_releases_the_activated_dialog_button() {
            for (cancel, key) in [
                (false, Key::Enter),
                (false, Key::Space),
                (true, Key::Enter),
                (true, Key::Space),
            ] {
                let (mut b, ctx) = with_radius_selected();
                ctx.enable_accesskit();
                let cell = ctx.memory(|m| m.focused()).unwrap();
                study_key(&mut b, &ctx, Key::S, Modifiers::COMMAND | Modifiers::ALT);
                let path = std::env::temp_dir().join(format!(
                    "meridian-button-{}-{key:?}.json",
                    std::process::id()
                ));
                if !cancel {
                    paint(
                        &mut b,
                        &ctx,
                        true,
                        vec![Event::Paste(path.to_str().unwrap().to_owned())],
                    );
                }
                paint(&mut b, &ctx, true, vec![]);
                study_key(&mut b, &ctx, Key::Tab, Modifiers::NONE);
                let tree = paint(&mut b, &ctx, true, vec![])
                    .platform_output
                    .accesskit_update
                    .unwrap();
                let button = if cancel { "Cancel" } else { "Save project as" };
                assert!(
                    tree.nodes
                        .iter()
                        .any(|(id, n)| *id == tree.focus && n.label() == Some(button))
                );
                let mut input = stroke(key, Modifiers::NONE).to_vec();
                if key == Key::Space {
                    input.insert(1, Event::Text(" ".into()));
                }
                paint(&mut b, &ctx, true, input);
                assert!(!b.dialogs.pending());
                await_file(&mut b);
                if !cancel {
                    assert_eq!(b.files.path(), Some(path.canonicalize().unwrap().as_path()));
                    std::fs::remove_file(path).unwrap();
                }
                assert_cell_copy(&mut b, &ctx, cell, "50");
            }
        }

        #[test]
        fn history_outside_the_grid_matches_separate_frames() {
            for split in [false, true] {
                let (mut b, ctx) = start();
                b.focus(FocusEdit::Commit(48.625));
                b.focus(FocusEdit::Commit(47.5));
                paint(&mut b, &ctx, true, vec![]);
                assert!(ctx.memory(|m| m.focused().is_none()));
                let lens = b.editor.design().to_json().to_owned();
                let revision = b.editor.design().revision();
                for platform in [Modifiers::CTRL, Modifiers::MAC_CMD] {
                    let cmd = platform | Modifiers::COMMAND;
                    let keys = [
                        stroke(Key::Z, cmd),
                        stroke(Key::Z, cmd),
                        stroke(Key::Z, cmd | Modifiers::SHIFT),
                        stroke(Key::Y, cmd),
                    ];
                    if split {
                        for event in keys {
                            paint(&mut b, &ctx, true, event.into());
                        }
                    } else {
                        paint(&mut b, &ctx, true, keys.concat());
                    }
                    assert_eq!(b.editor.design().to_json(), lens);
                    assert!(b.editor.can_undo() && !b.editor.can_redo());
                }
                assert_eq!(b.editor.design().revision(), revision + 8);
                assert_eq!(b.requested, b.editor.design().revision());
            }
        }

        #[test]
        fn history_respects_window_focus_and_modifiers() {
            let (mut b, ctx) = two_edits();
            let lens = b.editor.design().to_json().to_owned();
            paint(&mut b, &ctx, false, undo().into());
            let mut events = stroke(Key::Z, Modifiers::COMMAND | Modifiers::ALT).to_vec();
            events.extend(stroke(Key::Z, Modifiers::CTRL));
            paint(&mut b, &ctx, true, events);
            assert_eq!(b.editor.design().to_json(), lens);
            assert!(!b.editor.can_redo());
        }

        #[test]
        fn rejected_rectangular_paste_owns_copy_and_history() {
            let (mut b, ctx) = two_edits();
            let bad = "59\t5\t1.51\t10\r\n-48\t0\tAir\t10";
            let lens = b.editor.design().to_json().to_owned();
            let mut events = vec![Event::Paste(bad.into())];
            events.extend(stroke(Key::Enter, Modifiers::NONE));
            paint(&mut b, &ctx, true, events);
            assert!(!b.editor.draft().unwrap().diagnostics.is_empty());
            let mut events = stroke(Key::A, Modifiers::COMMAND).to_vec();
            events.push(Event::Copy);
            events.extend(undo());
            let frame = paint(&mut b, &ctx, true, events);
            assert!(frame.platform_output.commands.iter().any(|command| {
                matches!(command, egui::OutputCommand::CopyText(value) if value == bad)
            }));
            assert_eq!(b.editor.draft().unwrap().text, "57");
            paint(&mut b, &ctx, true, redo().into());
            assert_eq!(b.editor.draft().unwrap().text, bad);
            assert_eq!(b.editor.design().to_json(), lens);
        }

        fn inserted_radius() -> (Bench, Context) {
            let (mut b, ctx) = with_radius_selected();
            change_radius(&mut b, &ctx, "55");
            let mut surface = b.editor.design().prescription().surfaces[0].clone();
            surface.id = "s3".to_owned();
            b.editor.insert(1, surface).unwrap();
            paint(&mut b, &ctx, true, vec![]);
            (b, ctx)
        }

        #[test]
        fn structural_history_does_not_retarget_a_queued_activation() {
            for redo_first in [false, true] {
                for accessible in [false, true] {
                    let (mut b, ctx) = inserted_radius();
                    if redo_first {
                        paint(&mut b, &ctx, true, undo().into());
                    }
                    let mut events = if redo_first { redo() } else { undo() }.to_vec();
                    if accessible {
                        events.push(focus_second_radius(&mut b, &ctx));
                    } else {
                        let pos = pos2(180., 270.);
                        events.push(Event::PointerMoved(pos));
                        events.extend([true, false].map(|pressed| Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        }));
                    }
                    events.push(Event::Paste("-57".into()));
                    events.extend(stroke(Key::Enter, Modifiers::NONE));
                    paint(&mut b, &ctx, true, events);
                    paint(&mut b, &ctx, true, vec![]);
                    let expected = if redo_first { "s3" } else { "rear" };
                    assert_eq!(b.editor.design().surface_id(1), expected);
                    assert_eq!(
                        b.editor.text(1, Column::Radius).unwrap(),
                        if redo_first { "55" } else { "-50" }
                    );
                    assert_eq!(b.editor.text(0, Column::Radius).unwrap(), "55");
                    assert!(!b.editor.has_draft());
                    assert_eq!(b.requested, b.editor.design().revision());
                }
            }
        }

        #[test]
        fn navigation_after_redo_uses_the_new_row_map() {
            let (mut b, ctx) = inserted_radius();
            paint(&mut b, &ctx, true, undo().into());
            paint(
                &mut b,
                &ctx,
                true,
                stroke(Key::ArrowDown, Modifiers::NONE).into(),
            );
            let mut events = redo().to_vec();
            events.extend(stroke(Key::ArrowUp, Modifiers::NONE));
            events.push(Event::Paste("31".into()));
            events.extend(stroke(Key::Enter, Modifiers::NONE));
            paint(&mut b, &ctx, true, events);
            assert_eq!(b.editor.design().surface_id(1), "s3");
            assert_eq!(b.editor.text(1, Column::Radius).unwrap(), "31");
            assert_eq!(b.editor.text(2, Column::Radius).unwrap(), "-50");
        }

        #[test]
        fn deleting_the_selection_by_undo_keeps_later_history_but_never_copies_its_neighbor() {
            let (mut b, ctx) = inserted_radius();
            let mut events = stroke(Key::ArrowDown, Modifiers::NONE).to_vec();
            events.extend(undo());
            events.push(Event::Copy);
            events.extend(undo());
            let frame = paint(&mut b, &ctx, true, events);
            assert!(
                !frame
                    .platform_output
                    .commands
                    .iter()
                    .any(|c| matches!(c, egui::OutputCommand::CopyText(_)))
            );
            assert_eq!(b.editor.text(0, Column::Radius).unwrap(), "50");
            assert!(!b.editor.can_undo());
            paint(&mut b, &ctx, true, [redo(), redo()].concat());
            assert_eq!(b.editor.design().surface_id(1), "s3");
            assert_eq!(b.editor.text(0, Column::Radius).unwrap(), "55");
        }

        #[test]
        fn transfer_then_undo_deletes_the_cell_but_preserves_history() {
            for copy in [false, true] {
                let (mut b, ctx) = inserted_radius();
                let mut events = vec![focus_second_radius(&mut b, &ctx)];
                events.extend(undo());
                if copy {
                    events.push(Event::Copy);
                }
                events.extend(undo());
                if copy {
                    events.push(Event::Paste("-57".into()));
                    events.extend(stroke(Key::Enter, Modifiers::NONE));
                }
                let frame = paint(&mut b, &ctx, true, events);
                assert!(
                    !frame
                        .platform_output
                        .commands
                        .iter()
                        .any(|c| matches!(c, egui::OutputCommand::CopyText(_)))
                );
                assert_eq!(b.editor.design().surface_id(1), "rear");
                assert_eq!(b.editor.text(1, Column::Radius).unwrap(), "-50");
                assert!(!b.editor.has_draft());
                assert_eq!(b.editor.text(0, Column::Radius).unwrap(), "50");
                assert!(!b.editor.can_undo() && b.editor.can_redo());
                assert_eq!(b.requested, b.editor.design().revision());
            }
        }

        #[test]
        fn save_after_grid_history_uses_the_exact_intermediate_lens() {
            for (steps, trailing) in [(1, false), (1, true), (2, false)] {
                let (mut b, ctx) = inserted_radius();
                let path = std::env::temp_dir().join(format!(
                    "meridian-transfer-{}-{steps}-{trailing}.json",
                    std::process::id()
                ));
                b.files.save_as(&ctx, path.clone(), b.editor.design());
                await_file(&mut b);
                assert!(b.files.path().is_some());
                let mut events = vec![focus_second_radius(&mut b, &ctx)];
                for _ in 0..steps {
                    events.extend(undo());
                }
                events.extend(stroke(Key::S, Modifiers::COMMAND));
                if trailing {
                    events.extend(undo());
                }
                paint(&mut b, &ctx, true, events);
                await_file(&mut b);
                let disk = std::fs::read_to_string(&path).unwrap();
                std::fs::remove_file(path).unwrap();
                assert_eq!(b.editor.design().surface_id(1), "rear");
                assert_eq!(
                    b.editor.text(0, Column::Radius).unwrap(),
                    if steps == 1 { "55" } else { "50" }
                );
                assert_eq!(disk, b.editor.design().to_json());
                assert_eq!(b.saved, disk);
                assert!(!b.dirty() && b.editor.can_redo());
            }
        }

        #[test]
        fn another_shortcut_cannot_let_save_overtake_grid_history() {
            for prefix_first in [true, false] {
                let (mut b, ctx) = inserted_radius();
                let path = std::env::temp_dir().join(format!(
                    "meridian-conflict-{}-{prefix_first}.json",
                    std::process::id()
                ));
                b.files.save_as(&ctx, path.clone(), b.editor.design());
                await_file(&mut b);
                assert!(b.files.path().is_some());
                let saved = b.saved.clone();
                let focus = focus_second_radius(&mut b, &ctx);
                let mut events = stroke(Key::A, Modifiers::COMMAND).to_vec();
                events.insert(if prefix_first { 0 } else { events.len() }, focus);
                events.extend(undo());
                events.extend(stroke(Key::S, Modifiers::COMMAND));
                paint(&mut b, &ctx, true, events);
                await_file(&mut b);
                let disk = std::fs::read_to_string(&path).unwrap();
                std::fs::remove_file(path).unwrap();
                assert!(b.error && b.notice.contains("not saved"));
                assert_eq!(disk, saved);
                assert_eq!(b.editor.design().surface_id(1), "rear");
                assert!(b.dirty());
            }
        }

        #[test]
        fn unresolved_grid_history_save_warns_in_the_same_frame() {
            for inverse in [false, true] {
                let (mut b, ctx) = inserted_radius();
                let focus = focus_second_radius(&mut b, &ctx);
                let mut events = if inverse {
                    let mut prefix = undo().to_vec();
                    prefix.push(focus);
                    prefix
                } else {
                    let mut prefix = vec![focus.clone(), focus];
                    prefix.extend(undo());
                    prefix
                };
                events.extend(stroke(Key::S, Modifiers::COMMAND));
                b.failed = Some("Trace unavailable".into());
                let frame = paint(&mut b, &ctx, true, events);
                assert!(!b.dialogs.pending() && !b.files.busy() && b.dirty());
                assert!(b.error && b.notice.contains("not saved"));
                assert!(frame.shapes.iter().any(|s| matches!(
                    &s.shape, egui::Shape::Text(t) if t.galley.text().contains("not saved")
                )));
            }
        }

        #[test]
        fn named_save_takes_the_lens_at_its_position_in_the_packet() {
            for (save_first, select_all) in [(true, false), (false, false), (false, true)] {
                let (mut b, ctx) = with_radius_selected();
                let path = std::env::temp_dir().join(format!(
                    "meridian-history-{}-{save_first}.json",
                    std::process::id()
                ));
                b.files.save_as(&ctx, path.clone(), b.editor.design());
                await_file(&mut b);
                assert!(b.files.path().is_some());
                change_radius(&mut b, &ctx, "55");
                let prior = b.editor.design().to_json().to_owned();
                change_radius(&mut b, &ctx, "57");
                let latest = b.editor.design().to_json().to_owned();

                let save = stroke(Key::S, Modifiers::COMMAND);
                let pair = if save_first {
                    [save, undo()]
                } else {
                    [undo(), save]
                };
                let mut events = Vec::new();
                if select_all {
                    events.extend(stroke(Key::A, Modifiers::COMMAND));
                }
                events.extend(pair.concat());
                paint(&mut b, &ctx, true, events);
                await_file(&mut b);
                let disk = std::fs::read_to_string(&path).unwrap();
                std::fs::remove_file(path).unwrap();
                let expected = if save_first { latest } else { prior };
                assert_eq!(disk, expected, "save_first={save_first}");
                assert_eq!(b.saved, disk);
                if !save_first {
                    assert_eq!(b.editor.design().to_json(), disk);
                    assert!(b.editor.can_redo() && !b.dirty());
                }
            }
        }

        #[test]
        fn two_undo_presses_revert_two_edits() {
            let (mut b, ctx) = two_edits();
            paint(&mut b, &ctx, true, [undo(), undo()].concat());
            assert_eq!(b.editor.text(0, Column::Radius).unwrap(), "50");
            assert!(!b.editor.can_undo() && b.editor.can_redo());
            assert_eq!(b.requested, b.editor.design().revision());
        }

        #[test]
        fn two_redo_presses_reapply_two_edits() {
            for keys in [redo(), stroke(Key::Y, Modifiers::COMMAND)] {
                let (mut b, ctx) = two_edits();
                for _ in 0..2 {
                    paint(&mut b, &ctx, true, undo().into());
                }
                assert!(!b.dirty());
                paint(&mut b, &ctx, true, [keys.clone(), keys].concat());
                assert_eq!(b.editor.text(0, Column::Radius).unwrap(), "57");
                assert!(b.editor.can_undo() && !b.editor.can_redo());
                assert_eq!(b.requested, b.editor.design().revision());
            }
        }

        #[test]
        fn opposite_history_actions_keep_their_order() {
            for redo_first in [true, false] {
                let (mut b, ctx) = two_edits();
                let actions = if redo_first {
                    paint(&mut b, &ctx, true, undo().into());
                    [redo(), undo()]
                } else {
                    [undo(), redo()]
                };
                let before = b.editor.design().to_json().to_owned();
                let revision = b.editor.design().revision();
                paint(&mut b, &ctx, true, actions.concat());
                assert_eq!(b.editor.design().to_json(), before);
                assert_eq!(b.editor.design().revision(), revision + 2);
                assert_eq!(b.editor.can_redo(), redo_first);
            }
        }

        #[test]
        fn copy_reads_the_value_at_its_position_in_the_packet() {
            for copy_first in [false, true] {
                let (mut b, ctx) = two_edits();
                let mut events = undo().to_vec();
                events.insert(if copy_first { 0 } else { events.len() }, Event::Copy);
                let frame = paint(&mut b, &ctx, true, events);
                let copied: Vec<_> = frame
                    .platform_output
                    .commands
                    .iter()
                    .filter_map(|command| match command {
                        egui::OutputCommand::CopyText(value) => Some(value.as_str()),
                        _ => None,
                    })
                    .collect();
                assert_eq!(copied, [if copy_first { "57" } else { "55" }]);
                assert_eq!(b.editor.text(0, Column::Radius).unwrap(), "55");
            }
        }
    }

    #[test]
    fn rapid_grid_input_stays_ahead_of_history_and_dialog_shortcuts() {
        for shortcut in [Key::Z, Key::S] {
            let (mut b, ctx) = with_radius_selected();
            b.focus(FocusEdit::Commit(48.625));
            paint(&mut b, &ctx, true, vec![]);
            let stroke = |key, modifiers| Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers,
            };
            let modifiers = if shortcut == Key::S {
                Modifiers::COMMAND | Modifiers::ALT
            } else {
                Modifiers::COMMAND
            };
            let mut events = vec![
                Event::Paste("61".into()),
                stroke(Key::Escape, Modifiers::NONE),
                Event::Text("55".into()),
                stroke(Key::Tab, Modifiers::NONE),
                Event::Text("6".into()),
                stroke(Key::Enter, Modifiers::NONE),
                stroke(shortcut, modifiers),
            ];
            if shortcut == Key::S {
                events.push(Event::Paste("path.json".into()));
            }
            paint(&mut b, &ctx, true, events);
            paint(&mut b, &ctx, true, vec![]);
            assert_eq!(b.editor.text(0, Column::Radius).unwrap(), "55");
            let gap = if shortcut == Key::Z { "5" } else { "6" };
            assert_eq!(b.editor.text(0, Column::Gap).unwrap(), gap);
            assert_eq!(b.editor.text(1, Column::Gap).unwrap(), "48.625");
            assert_eq!(b.requested, b.editor.design().revision());
            assert!(!b.editor.has_draft() && !b.dialogs.pending());
        }
    }

    #[test]
    fn a_pending_tab_is_validated_before_a_replacement_shortcut() {
        for value in ["55", "0"] {
            let (mut b, ctx) = with_radius_selected();
            paint(&mut b, &ctx, true, vec![Event::Text(value.into())]);
            let press = |key, modifiers| Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            };
            paint(
                &mut b,
                &ctx,
                true,
                vec![
                    press(Key::Tab, Modifiers::NONE),
                    press(Key::O, Modifiers::COMMAND | Modifiers::ALT),
                ],
            );
            assert!(b.confirm.is_none() && !b.dialogs.pending());
            if value == "0" {
                assert_eq!(b.editor.draft().unwrap().text, "0");
                assert_eq!(b.editor.design().revision(), 1);
            } else {
                assert!(!b.editor.has_draft());
                assert_eq!(b.editor.text(0, Column::Radius).unwrap(), "55");
            }
        }
    }

    #[test]
    fn a_quick_click_after_insert_selects_without_opening_a_draft() {
        let (mut b, ctx) = start();
        new_command(&mut b, &ctx);
        let frame = paint(&mut b, &ctx, true, vec![]);
        let insert = frame
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.galley.text() == "+ Insert" => {
                    Some(t.pos + 0.5 * t.galley.size())
                }
                _ => None,
            })
            .unwrap();
        let click = |b: &mut Bench, pos: Pos2| {
            let mouse = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            paint(b, &ctx, true, vec![Event::PointerMoved(pos), mouse(true)]);
            paint(b, &ctx, true, vec![mouse(false)]);
        };
        click(&mut b, insert);
        assert_eq!(b.editor.design().prescription().surfaces.len(), 2);
        click(&mut b, pos2(180., 230.));
        assert_eq!(b.table.selected_surface, Some(0));
        assert!(!b.table.editing() && !b.editor.has_draft());
        let copied = paint(&mut b, &ctx, true, vec![Event::Copy]);
        assert!(copied.platform_output.commands.iter().any(
            |command| matches!(command,egui::OutputCommand::CopyText(value) if value == "Plane")
        ));
    }

    #[test]
    fn new_does_not_redirect_an_earlier_edit_to_the_starter() {
        let (mut b, ctx) = with_radius_selected();
        let key = |key, modifiers, pressed| Event::Key {
            key,
            physical_key: None,
            modifiers,
            pressed,
            repeat: false,
        };
        paint(
            &mut b,
            &ctx,
            true,
            vec![
                Event::Paste("72".into()),
                key(Key::N, Modifiers::COMMAND, true),
                key(Key::N, Modifiers::COMMAND, false),
                key(Key::Enter, Modifiers::NONE, true),
                key(Key::Enter, Modifiers::NONE, false),
            ],
        );
        assert!(b.untitled == Untitled::Example && b.dirty());
        assert_eq!(b.editor.design().prescription().surfaces.len(), 2);
        assert!(
            b.editor.text(0, Column::Radius).as_deref() == Some("72")
                || b.editor.draft().is_some_and(|pending| pending.text == "72")
        );
    }

    #[test]
    fn new_requires_its_exact_shortcut() {
        let (mut b, ctx) = start();
        for modifiers in [
            Modifiers::NONE,
            Modifiers::COMMAND | Modifiers::ALT,
            Modifiers::COMMAND | Modifiers::SHIFT,
        ] {
            let key = |pressed| Event::Key {
                key: Key::N,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            };
            paint(&mut b, &ctx, true, vec![key(true), key(false)]);
            assert!(b.untitled == Untitled::Example && b.confirm.is_none());
        }
        new_command(&mut b, &ctx);
        assert!(b.untitled == Untitled::Starter);
    }

    #[test]
    fn cancelling_new_restores_grid_typing() {
        for click in [false, true] {
            let (mut b, ctx) = start();
            b.table.restore_draft(
                &ctx,
                &mut b.editor,
                meridian_project::recovery::DraftText {
                    row: 1,
                    column: Column::Radius,
                    text: "bad".into(),
                },
            );
            paint(&mut b, &ctx, true, vec![]);
            let key = |key, modifiers, pressed| Event::Key {
                key,
                physical_key: None,
                modifiers,
                pressed,
                repeat: false,
            };
            new_command(&mut b, &ctx);
            assert!(matches!(b.confirm, Some(Action::New)));
            if click {
                let frame = paint(&mut b, &ctx, true, vec![]);
                let pos = frame
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(t) if t.galley.text() == "Keep editing" => {
                            Some(t.pos + 0.5 * t.galley.size())
                        }
                        _ => None,
                    })
                    .unwrap();
                let button = |pressed| Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                paint(
                    &mut b,
                    &ctx,
                    true,
                    vec![Event::PointerMoved(pos), button(true)],
                );
                paint(&mut b, &ctx, true, vec![button(false)]);
            } else {
                paint(
                    &mut b,
                    &ctx,
                    true,
                    vec![
                        key(Key::Escape, Modifiers::NONE, true),
                        key(Key::Escape, Modifiers::NONE, false),
                    ],
                );
            }
            paint(&mut b, &ctx, true, vec![]);
            assert!(b.confirm.is_none() && b.table.editing());
            assert_eq!(b.editor.draft().unwrap().text, "bad");
            paint(
                &mut b,
                &ctx,
                true,
                vec![
                    key(Key::A, Modifiers::COMMAND, true),
                    key(Key::A, Modifiers::COMMAND, false),
                    Event::Paste("-54".into()),
                ],
            );
            assert_eq!(b.editor.draft().unwrap().text, "-54");
            assert_eq!(b.editor.text(1, Column::Radius).as_deref(), Some("-50"));
        }
    }

    #[test]
    fn new_starts_an_untitled_plane_and_drops_the_previous_worker_result() {
        let (mut b, ctx) = start();
        let startup = paint(&mut b, &ctx, true, vec![]);
        assert!(label(&startup, "Singlet example") && label(&startup, "Example"));
        let example = b.editor.design().to_json().to_owned();
        b.show_plots = true;
        // Both documents use revision 1. An uncollected example job is obsolete.
        b.submit();
        let fresh = new_command(&mut b, &ctx);
        assert!(label(&fresh, "Untitled") && label(&fresh, "New"));
        assert!(!b.show_plots && !b.dirty() && b.untitled != Untitled::Recovered);
        assert!(b.files.path().is_none() && !b.editor.can_undo() && !b.editor.can_redo());
        assert_eq!(b.table.selected_surface, Some(0));
        assert_eq!(b.editor.text(0, Column::Radius).as_deref(), Some("Plane"));
        assert_eq!(b.focus_origin, 5.);
        await_display(&mut b);
        let d = b.display.as_ref().unwrap();
        assert_eq!(d.design.to_json(), b.editor.design().to_json());
        assert_eq!(d.views.surfaces.len(), 1);
        assert_eq!(d.frame.report.spot.transmitted, 2048);
        assert!(d.frame.report.spot.best.is_none());
        // The short air gap leaves room to label the detector on its
        // right, away from the stop. Confirm the actual rendered geometry.
        let plane = paint(&mut b, &ctx, true, vec![]);
        assert!(plane.shapes.iter().any(|shape| {
            let egui::Shape::Text(label) = &shape.shape else {
                return false;
            };
            let caption = label.visual_bounding_rect();
            label.galley.text() == "Detector"
                && plane.shapes.iter().any(|s| {
                    matches!(&s.shape,
                egui::Shape::Circle(c) if c.radius == 5. &&
                (caption.left() - c.center.x - 11.).abs() < 2. &&
                (caption.center().y - c.center.y + 7.).abs() < 2.)
                })
        }));
        b.focus(FocusEdit::Commit(49.152542372881356));
        assert!(label(&paint(&mut b, &ctx, true, vec![]), "Unsaved"));
        assert!(b.editor.undo().unwrap());
        assert!(label(&paint(&mut b, &ctx, true, vec![]), "New"));
        b.ask(&ctx, Action::Reset);
        assert_eq!(b.editor.design().to_json(), example);
        assert!(label(&paint(&mut b, &ctx, true, vec![]), "Singlet example"));
    }

    #[test]
    fn new_keeps_the_pending_grid_draft_until_explicit_discard() {
        let (mut b, ctx) = start();
        b.focus(FocusEdit::Commit(48.625));
        let before = b.editor.design().to_json().to_owned();
        let draft = meridian_project::recovery::DraftText {
            row: 1,
            column: Column::Radius,
            text: "−bad".into(),
        };
        b.table.restore_draft(&ctx, &mut b.editor, draft);
        new_command(&mut b, &ctx);
        assert!(matches!(b.confirm, Some(Action::New)));
        paint(
            &mut b,
            &ctx,
            true,
            vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        assert!(b.confirm.is_none() && b.dirty() && b.table.editing());
        assert_eq!(b.editor.draft().unwrap().text, "−bad");
        assert_eq!(b.editor.design().to_json(), before);
        new_command(&mut b, &ctx);
        assert!(matches!(b.confirm, Some(Action::New)));
        b.execute(&ctx, Action::New);
        assert!(!b.table.editing() && !b.editor.has_draft() && !b.dirty());
        assert!(!b.editor.can_undo() && !b.editor.can_redo());
        assert_eq!(
            b.editor.design().to_json(),
            Design::load(STARTER, 1).unwrap().to_json()
        );
    }

    #[test]
    fn new_respects_recovered_copies_and_beam_and_file_dialogs() {
        let (mut b, ctx) = start();
        let recovered = |text| Recovered {
            design: Design::load(STARTER, 1).unwrap(),
            draft: None,
            beam_draft: text,
        };
        b.open_recovered(&ctx, recovered(Some("bad".into())));
        new_command(&mut b, &ctx);
        assert!(b.confirm.is_none() && b.untitled == Untitled::Recovered && b.dirty());
        assert_eq!(b.beam.as_ref().unwrap().text, "bad");
        b.open_recovered(&ctx, recovered(None));
        let frame = paint(&mut b, &ctx, true, vec![]);
        assert!(label(&frame, "Recovered copy") && label(&frame, "Unsaved"));
        new_command(&mut b, &ctx);
        assert!(matches!(b.confirm, Some(Action::New)) && b.untitled == Untitled::Recovered);
        b.execute(&ctx, Action::New);
        assert!(!b.dirty() && b.untitled != Untitled::Recovered);
        b.ask(&ctx, Action::Reset);
        b.dialogs.open_path(&ctx);
        new_command(&mut b, &ctx);
        assert!(b.dialogs.pending() && b.confirm.is_none());
        assert_eq!(
            b.editor.design().to_json(),
            Design::load(EXAMPLE, 1).unwrap().to_json()
        );
    }

    #[test]
    fn new_detaches_an_open_project_before_the_first_edit() {
        let (mut b, ctx) = start();
        let example =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/singlet.json");
        b.files.open(&ctx, example);
        b.ask(&ctx, Action::New);
        assert!(b.files.busy() && b.untitled != Untitled::Starter);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while b.files.busy() {
            b.collect();
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        let frame = paint(&mut b, &ctx, true, vec![]);
        assert!(label(&frame, "singlet.json") && label(&frame, "Saved"));
        new_command(&mut b, &ctx);
        assert!(b.files.path().is_none() && !b.dirty());
        assert_eq!(
            b.editor.design().to_json(),
            Design::load(STARTER, 1).unwrap().to_json()
        );
    }

    fn enter_menu(b: &mut Bench, ctx: &Context, name: &str) -> egui::FullOutput {
        use egui::accesskit::{Action, ActionRequest, Role};
        let tree = paint(b, ctx, true, vec![])
            .platform_output
            .accesskit_update
            .unwrap();
        let target = tree
            .nodes
            .into_iter()
            .find(|(_, n)| {
                n.role() == Role::Button
                    && n.label().is_some_and(|s| {
                        s == name
                            || s.strip_prefix(name)
                                .is_some_and(|suffix| suffix.starts_with(' '))
                    })
            })
            .unwrap()
            .0;
        let focus = Event::AccessKitActionRequest(ActionRequest {
            action: Action::Focus,
            target,
            data: None,
        });
        let focused = paint(b, ctx, true, vec![focus]);
        assert!(
            focused
                .platform_output
                .commands
                .iter()
                .all(|c| !matches!(c, egui::OutputCommand::CopyText(_)))
        );
        assert_eq!(
            focused.platform_output.accesskit_update.unwrap().focus,
            target
        );
        let enter = |pressed| Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        paint(b, ctx, true, vec![enter(true), enter(false)])
    }

    #[test]
    fn enter_activates_the_focused_new_menu_item() {
        let (mut b, ctx) = start();
        ctx.enable_accesskit();
        enter_menu(&mut b, &ctx, "File");
        enter_menu(&mut b, &ctx, "New");
        assert!(b.untitled == Untitled::Starter && !b.dirty());
    }

    #[test]
    fn file_report_requires_explicit_copy_and_excludes_the_failed_path() {
        let (mut b, ctx) = start();
        let missing = std::env::temp_dir().join(format!(
            "meridian-private-example-{}/missing.json",
            std::process::id()
        ));
        b.files.open(&ctx, missing);
        let start = std::time::Instant::now();
        while b.files.busy() {
            assert!(start.elapsed() < std::time::Duration::from_secs(10));
            b.collect();
            std::thread::yield_now();
        }
        assert!(b.error);
        ctx.enable_accesskit();
        let opened = enter_menu(&mut b, &ctx, "File");
        assert!(
            opened
                .platform_output
                .commands
                .iter()
                .all(|c| !matches!(c, egui::OutputCommand::CopyText(_)))
        );
        let frame = enter_menu(&mut b, &ctx, "Copy file report");
        let text = frame
            .platform_output
            .commands
            .iter()
            .filter_map(|command| match command {
                egui::OutputCommand::CopyText(value) => Some(value.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>();
        let expected = format!(
            "Meridian {}\n{} / {}\nOpen · not-found",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH
        );
        assert_eq!(text, [expected.as_str()]);
        assert_eq!(b.files.report().as_deref(), Some(expected.as_str()));
    }

    fn study_key(b: &mut Bench, ctx: &Context, key: Key, modifiers: Modifiers) {
        let events = [true, false].map(|pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        });
        paint(b, ctx, true, events.into());
    }

    #[test]
    fn study_this_lens_uses_the_committed_edit_and_leaves_undo_intact() {
        let (mut b, ctx) = radius_draft("51");
        let cmd = Modifiers::COMMAND;
        let study = cmd | Modifiers::ALT;
        study_key(&mut b, &ctx, Key::A, cmd);
        let mut events = vec![Event::Text("53".into())];
        for (key, modifiers) in [(Key::Enter, Modifiers::NONE), (Key::I, study)] {
            events.extend([true, false].map(|pressed| Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            }));
        }
        paint(&mut b, &ctx, true, events);
        assert!(!b.study.as_ref().is_some_and(|w| w.open));
        if b.table.editing() {
            study_key(&mut b, &ctx, Key::Enter, Modifiers::NONE);
        }
        assert_eq!(b.editor.text(0, Column::Radius).as_deref(), Some("53"));
        let original = b.editor.design().to_json().to_owned();
        study_key(&mut b, &ctx, Key::I, study);
        assert!(b.study.as_ref().is_some_and(|w| w.open));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
        loop {
            let frame = paint(&mut b, &ctx, true, vec![]);
            if label(&frame, "Checked copy of the edited lens") {
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        study_key(&mut b, &ctx, Key::Escape, Modifiers::NONE);
        assert_eq!(b.editor.design().to_json(), original);
        assert!(b.editor.can_undo() && b.dirty());
        study_key(&mut b, &ctx, Key::Z, cmd);
        assert_eq!(b.editor.text(0, Column::Radius).as_deref(), Some("50"));
    }

    #[test]
    fn study_this_lens_respects_invalid_drafts_and_detector_previews() {
        let cmd = Modifiers::COMMAND | Modifiers::ALT;
        let (mut b, ctx) = radius_draft("bad");
        study_key(&mut b, &ctx, Key::I, cmd);
        assert!(b.study.is_none() && b.table.editing());
        let (mut b, ctx) = start();
        b.focus(FocusEdit::Preview(48.625));
        study_key(&mut b, &ctx, Key::I, cmd);
        assert!(b.study.is_none());
    }

    #[test]
    fn study_preserves_saved_binding_pending_edit_and_history() {
        let (mut b, ctx) = start();
        let example =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/singlet.json");
        b.files.open(&ctx, example.clone());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while b.files.busy() {
            b.collect();
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        let original = b.editor.design().to_json().to_owned();
        let binding = b.files.path().unwrap().to_owned();
        assert_eq!(
            binding.canonicalize().unwrap(),
            example.canonicalize().unwrap()
        );
        b.focus(FocusEdit::Commit(48.75));
        paint(&mut b, &ctx, true, vec![]);
        let edited = b.editor.design().to_json().to_owned();
        assert_ne!(edited, original);
        let cmd = Modifiers::COMMAND;
        study_key(&mut b, &ctx, Key::I, cmd | Modifiers::SHIFT);
        assert!(b.study.as_ref().is_some_and(|s| s.open));
        for key in [Key::N, Key::Z] {
            study_key(&mut b, &ctx, key, cmd);
        }
        study_key(&mut b, &ctx, Key::S, cmd | Modifiers::ALT);
        assert!(!b.dialogs.pending() && b.confirm.is_none());
        study_key(&mut b, &ctx, Key::O, cmd | Modifiers::ALT);
        assert!(b.dialogs.pending());
        paint(&mut b, &ctx, true, vec![Event::Paste("unfinished".into())]);
        study_key(&mut b, &ctx, Key::Escape, Modifiers::NONE);
        assert!(!b.dialogs.pending() && b.study.as_ref().unwrap().open);
        study_key(&mut b, &ctx, Key::Escape, Modifiers::NONE);
        assert!(!b.study.as_ref().unwrap().open);
        assert_eq!(b.files.path(), Some(binding.as_path()));
        assert_eq!(b.editor.design().to_json(), edited);
        assert!(b.dirty() && b.editor.can_undo());
        study_key(&mut b, &ctx, Key::Z, cmd);
        assert_eq!(b.editor.design().to_json(), original);
        assert!(!b.dirty());
    }

    #[test]
    fn closing_a_study_preserves_the_unsaved_lens_and_prompts_before_quitting() {
        let (mut b, ctx) = start();
        b.focus(FocusEdit::Commit(48.75));
        let edited = b.editor.design().to_json().to_owned();
        study_key(&mut b, &ctx, Key::I, Modifiers::COMMAND | Modifiers::SHIFT);
        assert!(b.study.as_ref().is_some_and(|s| s.open));
        let mut raw = RawInput::default();
        raw.viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .events
            .push(egui::ViewportEvent::Close);
        let out = ctx.run(raw, |ctx| b.paint(ctx));
        assert!(
            out.viewport_output[&egui::ViewportId::ROOT]
                .commands
                .iter()
                .any(|cmd| matches!(cmd, ViewportCommand::CancelClose))
        );
        assert!(!b.quitting && !b.study.as_ref().unwrap().open);
        assert!(matches!(b.confirm, Some(Action::Quit)));
        assert_eq!(b.editor.design().to_json(), edited);
    }

    #[test]
    fn study_entry_cannot_swallow_or_abandon_a_pending_radius() {
        let (mut b, ctx) = with_radius_selected();
        let modifiers = Modifiers::COMMAND | Modifiers::SHIFT;
        let enter = Event::Key {
            key: Key::I,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        paint(
            &mut b,
            &ctx,
            true,
            vec![enter, Event::Paste("bad radius".into())],
        );
        assert!(b.study.is_none() && b.table.editing());
        study_key(&mut b, &ctx, Key::I, modifiers);
        assert!(b.study.is_none() && b.table.editing());
    }
    #[test]
    fn a_study_drops_a_grabbed_but_unmoved_detector_handle() {
        let (mut b, ctx) = start();
        await_display(&mut b);
        paint(&mut b, &ctx, true, vec![]);
        let grip = |x, pressed| Event::PointerButton {
            pos: pos2(x, 166.),
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let moved = |x| Event::PointerMoved(pos2(x, 166.));
        paint(&mut b, &ctx, true, vec![moved(1124.), grip(1124., true)]);
        assert!(b.preview.is_none());
        let stroke = |key, modifiers| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        paint(
            &mut b,
            &ctx,
            true,
            vec![stroke(Key::I, Modifiers::COMMAND | Modifiers::SHIFT)],
        );
        assert!(b.study.as_ref().is_some_and(|s| s.open));
        paint(&mut b, &ctx, true, vec![moved(1144.), grip(1144., false)]);
        paint(
            &mut b,
            &ctx,
            true,
            vec![stroke(Key::Escape, Modifiers::NONE)],
        );
        paint(&mut b, &ctx, true, vec![]);
        assert!(!b.study.as_ref().unwrap().open);
        assert_eq!(b.editor.design().revision(), 1);
        assert!(!b.dirty() && !b.editor.can_undo());
    }

    #[test]
    fn entering_a_study_cannot_release_a_click_into_the_editor() {
        let (mut b, ctx) = start();
        let frame = paint(&mut b, &ctx, true, vec![]);
        let pos = frame
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == "+ Insert" => {
                    Some(t.pos + 0.5 * t.galley.size())
                }
                _ => None,
            })
            .unwrap();
        let mouse = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        paint(
            &mut b,
            &ctx,
            true,
            vec![Event::PointerMoved(pos), mouse(true)],
        );
        let study = Event::Key {
            key: Key::I,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND | Modifiers::SHIFT,
        };
        paint(&mut b, &ctx, true, vec![study, mouse(false)]);
        assert!(b.study.as_ref().is_some_and(|s| s.open));
        assert_eq!(b.editor.design().revision(), 1);
        assert!(!b.dirty() && !b.editor.can_undo());
    }

    #[test]
    fn new_menu_item_opens_the_starter() {
        let (mut b, ctx) = start();
        let click = |b: &mut Bench, text| {
            let output = paint(b, &ctx, true, vec![]);
            let pos = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == text => {
                        Some(t.pos + 0.5 * t.galley.size())
                    }
                    _ => None,
                })
                .unwrap();
            let button = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            paint(b, &ctx, true, vec![Event::PointerMoved(pos), button(true)]);
            paint(b, &ctx, true, vec![button(false)]);
        };
        click(&mut b, "File");
        click(&mut b, "New");
        let frame = paint(&mut b, &ctx, true, vec![]);
        assert!(label(&frame, "Untitled") && label(&frame, "New"));
        assert_eq!(
            b.editor.design().to_json(),
            Design::load(STARTER, 1).unwrap().to_json()
        );
    }

    fn await_display(b: &mut Bench) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !b.current() {
            b.collect();
            assert!(std::time::Instant::now() < deadline, "{:?}", b.failed);
            std::thread::yield_now();
        }
    }

    fn paraxial_keys(modifiers: Modifiers) -> Vec<Event> {
        [true, false]
            .map(|pressed| Event::Key {
                key: Key::P,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            })
            .into()
    }

    #[test]
    fn sweep_requires_a_current_committed_lens() {
        let cmd = Modifiers::COMMAND | Modifiers::SHIFT;
        let (mut b, ctx) = radius_draft("bad");
        study_key(&mut b, &ctx, Key::T, cmd);
        assert!(b.sweep.is_none() && b.table.editing());
        let (mut b, ctx) = start();
        await_display(&mut b);
        b.focus(FocusEdit::Preview(48.625));
        study_key(&mut b, &ctx, Key::T, cmd);
        assert!(b.sweep.is_none());
        b.focus(FocusEdit::Cancel);
        b.focus(FocusEdit::Commit(48.75));
        await_display(&mut b);
        let before = b.editor.design().to_json().to_owned();
        study_key(&mut b, &ctx, Key::T, cmd);
        assert!(b.sweep.is_some() && b.dirty());
        study_key(&mut b, &ctx, Key::Z, Modifiers::COMMAND);
        study_key(&mut b, &ctx, Key::Escape, Modifiers::NONE);
        assert!(b.sweep.is_none() && b.editor.can_undo());
        assert_eq!(b.editor.design().to_json(), before);
        study_key(&mut b, &ctx, Key::Z, Modifiers::COMMAND);
        assert!(!b.dirty());
    }

    #[test]
    fn sweep_recenters_on_the_first_narrow_frame_without_pointer_input() {
        let (mut b, ctx) = start();
        ctx.enable_accesskit();
        await_display(&mut b);
        study_key(&mut b, &ctx, Key::T, Modifiers::COMMAND | Modifiers::SHIFT);
        let _ = paint(&mut b, &ctx, true, vec![]);
        let _ = paint(&mut b, &ctx, true, vec![]);
        for size in [vec2(510., 570.), vec2(1280., 820.)] {
            let out = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ctx| b.paint(ctx),
            );
            let ax = out.platform_output.accesskit_update.unwrap();
            for name in ["Near gap (mm)", "Far gap (mm)", "Done", "Automatic range"] {
                let node = ax
                    .nodes
                    .iter()
                    .find(|(_, n)| n.label() == Some(name) || n.value() == Some(name))
                    .unwrap();
                let r = node.1.bounds().unwrap();
                assert!(
                    r.x0 > 0. && r.y0 > 0. && r.x1 < f64::from(size.x) && r.y1 < f64::from(size.y),
                    "{size} {name} {r:?}"
                );
            }
        }
    }

    #[test]
    fn sweep_controls_keep_the_displayed_prescription_read_only() {
        let (mut bench, ctx) = start();
        ctx.enable_accesskit();
        await_display(&mut bench);
        let cmd = Modifiers::COMMAND | Modifiers::SHIFT;
        let original = bench.editor.design().to_json().to_owned();
        let revision = bench.requested;
        let frame = Arc::clone(&bench.display.as_ref().unwrap().frame);
        let sweep = |b: &mut Bench| {
            study_key(b, &ctx, Key::T, cmd);
            paint(b, &ctx, true, vec![]);
            let out = paint(b, &ctx, true, vec![]);
            let ax = out.platform_output.accesskit_update.unwrap();
            ax.nodes.iter().any(|(_, n)| {
                n.label() == Some("Near gap (mm)") || n.value() == Some("Near gap (mm)")
            })
        };
        assert!(sweep(&mut bench));
        assert!(bench.blocked() && !bench.dirty());
        for key in [Key::F, Key::P, Key::I, Key::B, Key::T] {
            study_key(&mut bench, &ctx, key, cmd);
            assert!(bench.blocked());
        }
        study_key(&mut bench, &ctx, Key::Escape, Modifiers::NONE);
        paint(&mut bench, &ctx, true, vec![]);
        assert!(!bench.blocked() && !bench.dirty());
        assert_eq!(bench.editor.design().to_json(), original);
        assert_eq!(bench.requested, revision);
        assert!(!bench.editor.can_undo());
        assert!(Arc::ptr_eq(&frame, &bench.display.as_ref().unwrap().frame));
        bench.cancelled = true;
        assert!(!sweep(&mut bench));
        bench.cancelled = false;
        bench.begin_beam(&ctx);
        assert!(!sweep(&mut bench));
        assert!(bench.beam.is_some());
    }

    #[test]
    fn paraxial_shortcut_reuses_exits_and_undoes_the_exact_edit() {
        let (mut b, ctx) = start();
        b.focus(FocusEdit::Commit(48.625));
        await_display(&mut b);
        let before = b.editor.design().to_json().to_owned();
        let initial = b.display.as_ref().unwrap().frame.clone();
        let shortcut = Modifiers::COMMAND | Modifiers::SHIFT;
        for m in [Modifiers::COMMAND, shortcut | Modifiers::ALT] {
            paint(&mut b, &ctx, true, paraxial_keys(m));
            assert_eq!(b.editor.design().to_json(), before);
        }
        let expected = b.editor.design().paraxial_gap_m().unwrap();
        let updated = paint(&mut b, &ctx, true, paraxial_keys(shortcut));
        let revision = b.editor.design().revision();
        assert_eq!(revision, 3);
        assert_eq!(b.requested, revision);
        assert_eq!(b.editor.design().gap_m(), expected);
        assert!(label(&updated, "Paraxial"));
        assert!(label(&updated, "Tracing  ·  previous plots") || label(&updated, "Revision 3"));
        await_display(&mut b);
        let adjusted = b.display.as_ref().unwrap().frame.clone();
        assert!(adjusted.reprojected && Arc::ptr_eq(&initial.exits, &adjusted.exits));
        assert!(
            (adjusted.report.spot.current.unwrap().rms_radius_m * 1e6 - 39.262813488).abs() < 1e-8
        );
        paint(&mut b, &ctx, true, paraxial_keys(shortcut));
        assert_eq!(b.requested, revision);
        assert!(Arc::ptr_eq(&adjusted, &b.display.as_ref().unwrap().frame));
        assert!(!b.error && b.notice.contains("already"));
        b.editor.undo().unwrap();
        assert_eq!(b.editor.design().to_json(), before);
        b.editor.redo().unwrap();
        assert_eq!(b.editor.design().gap_m(), expected);
    }

    #[test]
    fn doubling_rings_ignores_pending_input_and_key_repeat() {
        let modifier = Modifiers::COMMAND | Modifiers::ALT;
        let stroke = |repeat| Event::Key {
            key: Key::R,
            physical_key: None,
            pressed: true,
            repeat,
            modifiers: modifier,
        };
        let (mut b, ctx) = radius_draft("0");
        study_key(&mut b, &ctx, Key::R, modifier);
        assert_eq!(b.editor.draft().unwrap().text, "0");
        assert!(!b.editor.can_undo());

        let (mut b, ctx) = with_radius_selected();
        let original = b.editor.design().prescription().clone();
        paint(
            &mut b,
            &ctx,
            true,
            vec![Event::Paste("51".into()), stroke(false)],
        );
        assert_eq!(b.editor.design().prescription(), &original);
        assert_eq!(b.editor.draft().unwrap().text, "51");

        let (mut b, ctx) = start();
        paint(&mut b, &ctx, false, vec![stroke(false)]);
        assert!(!b.editor.can_undo());
        study_key(&mut b, &ctx, Key::R, modifier);
        paint(&mut b, &ctx, true, vec![stroke(true)]);
        await_display(&mut b);
        let mut expected = original.clone();
        expected.analysis.rings *= 2;
        assert_eq!(b.editor.design().prescription(), &expected);
        assert_eq!(b.refined, Some(b.editor.design().revision()));
        assert_eq!(b.display.as_ref().unwrap().frame.exits.results.len(), 4096);
        study_key(&mut b, &ctx, Key::Z, Modifiers::COMMAND);
        await_display(&mut b);
        assert_eq!(b.editor.design().prescription(), &original);
        assert_eq!(b.display.as_ref().unwrap().frame.exits.results.len(), 2048);
        assert!(!b.dirty());
    }

    #[test]
    fn focus_shortcuts_do_not_jump_ahead_of_a_pasted_radius() {
        for key in [Key::P, Key::F] {
            for text in ["72", "bad"] {
                let (mut b, ctx) = with_radius_selected();
                b.focus(FocusEdit::Commit(48.));
                await_display(&mut b);
                let stroke = |key, modifiers| {
                    [true, false].map(|pressed| Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers,
                    })
                };
                let mut events = vec![Event::Paste(text.into())];
                events.extend(stroke(Key::Enter, Modifiers::NONE));
                events.extend(stroke(key, Modifiers::COMMAND | Modifiers::SHIFT));
                paint(&mut b, &ctx, true, events);
                assert_eq!(b.editor.text(1, Column::Gap).as_deref(), Some("48"));
                if text == "bad" {
                    assert_eq!(b.editor.draft().unwrap().text, "bad");
                    assert_eq!(b.editor.design().revision(), 2);
                } else {
                    assert_eq!(b.editor.text(0, Column::Radius).as_deref(), Some("72"));
                    assert_eq!(b.editor.design().revision(), 3);
                }
            }
        }
    }

    #[test]
    fn paraxial_shortcut_rejects_a_detector_beyond_the_layout_range() {
        use meridian_project::schema::{LengthUnit, Medium, Shape};
        let (mut b, ctx) = start();
        let mut p = Design::load(STARTER, 1).unwrap().prescription().clone();
        p.units.length = LengthUnit::M;
        p.object.beam_diameter = 0.01;
        p.surfaces[0].shape = Shape::Sphere { radius: 1e304 };
        p.surfaces[0].semi_diameter = 1e-5;
        p.surfaces[0].medium = Medium::Constant { index: 1.01 };
        b.load(Design::compile(p, 1).unwrap());
        await_display(&mut b);
        assert!(b.editor.design().paraxial_gap_m().unwrap().is_finite());
        paint(
            &mut b,
            &ctx,
            true,
            paraxial_keys(Modifiers::COMMAND | Modifiers::SHIFT),
        );
        assert!(b.error && b.notice.contains("millimetre range"));
        assert!(!b.dirty() && !b.editor.can_undo());
    }

    #[test]
    fn paraxial_shortcut_rejects_stale_display_and_preserves_pending_input() {
        let (mut b, ctx) = start();
        let keys = || paraxial_keys(Modifiers::COMMAND | Modifiers::SHIFT);
        await_display(&mut b);
        b.cancelled = true;
        paint(&mut b, &ctx, true, keys());
        assert!(b.error && b.notice.contains("current CPU result"));
        b.cancelled = false;
        b.failed = Some("unavailable".into());
        paint(&mut b, &ctx, true, keys());
        assert!(b.error && !b.dirty());
        b.failed = None;
        b.confirm = Some(Action::Quit);
        paint(&mut b, &ctx, true, keys());
        assert!(b.confirm.is_some() && !b.dirty());
        b.confirm = None;
        b.editor.stage(0, Column::Radius, "invalid").unwrap();
        assert!(b.editor.commit().is_err());
        paint(&mut b, &ctx, true, keys());
        assert_eq!(b.editor.draft().unwrap().text, "invalid");
        b.editor.cancel();
        b.focus(FocusEdit::Preview(48.625));
        await_display(&mut b);
        let _ = ctx.run(
            RawInput {
                events: keys(),
                ..Default::default()
            },
            |ctx| b.shortcuts(ctx),
        );
        assert_eq!(b.preview, Some(48.625));
        b.focus(FocusEdit::Cancel);
        assert!(!b.dirty() && !b.editor.can_undo());
        // A fresh document can have the same revision as its predecessor.
        b.load(Design::load(STARTER, 1).unwrap());
        await_display(&mut b);
        paint(&mut b, &ctx, true, keys());
        assert!(b.error && b.notice.contains("afocal"));
        assert!(!b.dirty() && !b.editor.can_undo());
        b.load(Design::load(EXAMPLE, u64::MAX).unwrap());
        await_display(&mut b);
        paint(&mut b, &ctx, true, keys());
        assert!(b.error && b.notice.contains("revision limit"));
        assert!(!b.dirty() && !b.editor.can_undo());
    }

    #[test]
    fn committed_focus_announces_the_gap_without_moving_the_active_cell() {
        use egui::accesskit::{Live, Role};
        let (mut b, ctx) = start();
        ctx.enable_accesskit();
        let tree = |b: &mut Bench| {
            paint(b, &ctx, true, vec![])
                .platform_output
                .accesskit_update
                .unwrap()
        };
        let aperture = tree(&mut b)
            .nodes
            .into_iter()
            .find(|(_, n)| {
                n.role() == Role::Cell && n.label().unwrap().contains("Clear semi-diameter")
            })
            .unwrap()
            .0;
        let raw = Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Focus,
            target: aperture,
            data: None,
        });
        paint(&mut b, &ctx, true, vec![raw]);
        assert_eq!(tree(&mut b).focus, aperture);
        let status = |tree: egui::accesskit::TreeUpdate| {
            tree.nodes
                .into_iter()
                .find(|(_, n)| {
                    n.role() == Role::Status
                        && n.label().is_some_and(|s| s.starts_with("Detector gap "))
                })
                .unwrap()
        };
        b.focus(FocusEdit::Commit(48.625));
        let after = tree(&mut b);
        assert_eq!(after.focus, aperture);
        let (id, node) = status(after);
        assert_eq!(node.live(), Some(Live::Polite));
        assert_eq!(node.label(), Some("Detector gap 48.625 mm"));
        #[cfg(target_os = "macos")]
        assert_eq!(node.value(), node.label());
        b.editor.undo().unwrap();
        let (undo_id, node) = status(tree(&mut b));
        assert_eq!(id, undo_id);
        assert_eq!(node.live(), None);
        ctx.memory_mut(|m| m.request_focus(prescription::detector_gap_id(&b.editor)));
        b.focus(FocusEdit::Commit(48.625));
        assert_eq!(status(tree(&mut b)).1.live(), None);
        // Leaving that cell must not replay the previous refocus announcement.
        ctx.memory_mut(|m| m.surrender_focus(prescription::detector_gap_id(&b.editor)));
        assert_eq!(status(tree(&mut b)).1.live(), None);
    }

    #[test]
    fn spoken_focus_uses_the_exact_prescription_cell_and_unit() {
        use egui::accesskit::{Live, Role};
        use meridian_project::schema::{LengthUnit, Shape};
        for (unit, scale, target_mm, cell, suffix) in [
            (LengthUnit::M, 0.001, 45.004, "0.045004", "m"),
            (LengthUnit::Mm, 1., 51., "51", "mm"),
            (LengthUnit::Um, 1000., 48.625, "48625", "µm"),
        ] {
            let (mut b, ctx) = start();
            ctx.enable_accesskit();
            let mut p = b.editor.design().prescription().clone();
            p.units.length = unit;
            p.object.launch_z *= scale;
            p.object.beam_diameter *= scale;
            for row in &mut p.surfaces {
                if let Shape::Sphere { radius } = &mut row.shape {
                    *radius *= scale;
                }
                row.gap *= scale;
                row.semi_diameter *= scale;
            }
            b.load(Design::compile(p, 1).unwrap());
            paint(&mut b, &ctx, true, vec![]);
            b.focus(FocusEdit::Commit(target_mm));
            assert_eq!(b.editor.text(1, Column::Gap).as_deref(), Some(cell));
            let tree = paint(&mut b, &ctx, true, vec![])
                .platform_output
                .accesskit_update
                .unwrap();
            let (_, status) = tree
                .nodes
                .iter()
                .find(|(_, n)| {
                    n.role() == Role::Status
                        && n.label().is_some_and(|s| s.starts_with("Detector gap "))
                })
                .unwrap();
            assert_eq!(status.live(), Some(Live::Polite));
            assert_eq!(
                status.label().unwrap(),
                format!("Detector gap {cell} {suffix}")
            );
        }
    }

    #[test]
    fn dialog_errors_and_selected_text_meet_body_contrast_in_both_themes() {
        // WCAG 2.2 relative luminance of opaque sRGB colors.
        fn luminance(color: egui::Color32) -> f64 {
            assert_eq!(color.a(), 255);
            let [r, g, b, _] = color.to_array().map(|byte| {
                let c = f64::from(byte) / 255.0;
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b
        }
        let (mut bench, _) = start();
        for dark in [false, true] {
            let ctx = Context::default();
            let desktop_change = |dark| {
                let _ = ctx.run(
                    egui::RawInput {
                        system_theme: Some(if dark {
                            egui::Theme::Dark
                        } else {
                            egui::Theme::Light
                        }),
                        ..Default::default()
                    },
                    |_| {},
                );
            };
            desktop_change(dark);
            bench.dark = dark;
            bench.theme(&ctx);
            // A desktop appearance change must not replace the selected
            // palette with the toolkit defaults on the next frame.
            desktop_change(!dark);
            assert_eq!(ctx.style().visuals.dark_mode, dark);
            assert!(!ctx.style().visuals.text_cursor.blink);
            let style = ctx.style();
            let v = &style.visuals;
            let selection = v.selection;
            for (role, text, fill) in [
                (
                    "dialog error",
                    v.error_fg_color,
                    egui::Frame::popup(&style).fill,
                ),
                ("panel error", v.error_fg_color, v.panel_fill),
                ("selected text", selection.stroke.color, selection.bg_fill),
            ] {
                let (a, b) = (luminance(text), luminance(fill));
                let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(ratio >= 4.5, "{role} dark={dark}, contrast {ratio:.3}");
            }
        }
    }

    #[test]
    fn focused_text_settles_in_both_themes() {
        let (mut bench, _) = start();
        for dark in [false, true] {
            // Isolate the insertion point from the worker's completion repaint.
            let ctx = Context::default();
            bench.dark = dark;
            bench.theme(&ctx);
            let mut text = String::from("55");
            for _ in 0..8 {
                let _ = ctx.run(egui::RawInput::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.text_edit_singleline(&mut text).request_focus();
                    });
                });
            }
            assert!(ctx.wants_keyboard_input());
            assert!(!ctx.has_requested_repaint());
        }
    }

    #[test]
    fn undo_refreshes_the_status_before_presenting_the_edited_frame() {
        let (mut b, ctx) = start();
        b.focus(FocusEdit::Commit(48.625));
        let old = b.requested;
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 820.))),
            events: vec![Event::Key {
                key: Key::Z,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::COMMAND,
            }],
            focused: true,
            ..Default::default()
        };
        let mut passes = 0;
        let _ = ctx.run(raw, |ctx| {
            passes += 1;
            b.paint(ctx);
        });
        assert!(passes >= 2);
        assert_ne!(b.requested, old);
        assert_eq!(b.requested, b.editor.design().revision());
        assert!(!b.dirty() && b.editor.can_redo());
        if b.current() {
            assert_eq!(b.display.unwrap().design.revision(), b.requested);
        }
    }

    #[test]
    fn a_radius_draft_expires_only_the_save_confirmation() {
        let (mut b, ctx) = with_radius_selected();
        let path = std::env::temp_dir().join(format!("meridian-draft-{}.json", std::process::id()));
        b.files.save_as(&ctx, path.clone(), b.editor.design());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while b.files.busy() {
            b.collect();
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert!(b.files.path().is_some());
        std::fs::remove_file(path).unwrap();
        let saved = paint(&mut b, &ctx, true, vec![]);
        assert!(label(&saved, "Saved") && label(&saved, "Project saved"));

        let draft = paint(&mut b, &ctx, true, vec![Event::Paste("0".into())]);
        assert!(label(&draft, "Unsaved"));
        assert!(!label(&draft, "Project saved"));
        study_key(&mut b, &ctx, Key::Enter, Modifiers::NONE);
        let pending = b.editor.draft().unwrap();
        assert_eq!((pending.row, pending.column), (0, Column::Radius));
        assert!(!pending.diagnostics.is_empty());
        study_key(&mut b, &ctx, Key::Escape, Modifiers::NONE);
        let cancelled = paint(&mut b, &ctx, true, vec![]);
        assert!(label(&cancelled, "Saved") && !label(&cancelled, "Project saved"));
    }

    #[test]
    fn recovered_draft_is_pending_and_the_copy_stays_dirty_after_escape() {
        use meridian_project::recovery::DraftText;
        for text in ["-51", "0\t光学"] {
            let (mut b, ctx) = start();
            b.focus(FocusEdit::Commit(48.625));
            let model = b.editor.design().clone();
            let draft = DraftText {
                row: 1,
                column: Column::Radius,
                text: text.to_owned(),
            };
            b.open_recovered(
                &ctx,
                Recovered {
                    design: model.clone(),
                    beam_draft: None,
                    draft: Some(draft.clone()),
                },
            );
            let restored = paint(&mut b, &ctx, true, vec![]);
            assert!(label(
                &restored,
                "Recovered a copy. Use Save As to keep it."
            ));
            assert_eq!(b.editor.design().to_json(), model.to_json());
            let pending = b.editor.draft().unwrap();
            assert_eq!(DraftText::from(pending), draft);
            assert_eq!(pending.diagnostics.is_empty(), text == "-51");
            assert!(b.untitled == Untitled::Recovered && b.table.editing() && b.dirty());
            assert!(!b.editor.can_undo());
            assert_eq!(b.table.selected_surface, Some(1));
            assert!(b.files.path().is_none());
            b.save(&ctx, false, true);
            assert!(!b.dialogs.pending());
            let blocked = paint(&mut b, &ctx, true, vec![]);
            assert!(label(&blocked, "Apply or cancel the draft before saving"));
            paint(
                &mut b,
                &ctx,
                true,
                vec![Event::Key {
                    key: Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }],
            );
            assert!(!b.editor.has_draft() && !b.table.editing());
            assert!(b.dirty() && b.untitled == Untitled::Recovered);
            assert_eq!(b.editor.design().to_json(), model.to_json());
            b.ask(&ctx, Action::Reset);
            assert!(matches!(b.confirm, Some(Action::Reset)));
            b.execute(&ctx, Action::Reset);
            assert!(!b.dirty() && b.untitled != Untitled::Recovered);
        }
    }

    #[test]
    fn recovered_example_without_a_draft_still_requires_save_as() {
        let (mut b, ctx) = start();
        let example = b.editor.design().clone();
        b.open_recovered(
            &ctx,
            Recovered {
                design: example,
                beam_draft: None,
                draft: None,
            },
        );
        assert!(b.untitled == Untitled::Recovered && b.dirty());
        assert!(!b.table.editing() && b.files.path().is_none());
        b.ask(&ctx, Action::Quit);
        assert!(matches!(b.confirm, Some(Action::Quit)));
        assert!(!b.quitting);
    }

    #[test]
    fn continuous_drag_labels_the_new_target_and_previous_plots_in_one_pass() {
        let (mut b, ctx) = start();
        let contains = |frame: &egui::FullOutput, text: &str| {
            frame
                .shapes
                .iter()
                .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == text))
        };
        let settle = |b: &mut Bench| {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            loop {
                let frame = paint(b, &ctx, true, vec![]);
                if b.current() {
                    return frame;
                }
                assert!(std::time::Instant::now() < deadline);
                std::thread::yield_now();
            }
        };
        settle(&mut b);
        let moved = |x| Event::PointerMoved(pos2(x, 480.));
        paint(&mut b, &ctx, true, vec![moved(243.), button(243., true)]);
        paint(&mut b, &ctx, true, vec![moved(262.)]);
        for x in [275., 289., 301., 317., 331.] {
            let previous = b.preview.unwrap();
            let frame = paint(&mut b, &ctx, true, vec![moved(x)]);
            assert_eq!(frame.platform_output.num_completed_passes, 1);
            let next = b.preview.unwrap();
            assert!(next > previous);
            let shown = b.display.as_ref().unwrap();
            assert_ne!(shown.views.revision, b.requested);
            assert!(contains(&frame, &format!("{next:.6} mm")));
            assert!(contains(&frame, "Tracing  ·  previous plots"));
            assert!(contains(
                &frame,
                &format!("Revision {}", shown.views.revision)
            ));
        }
        let frame = settle(&mut b);
        assert!(contains(&frame, "Preview"));
        assert!(contains(&frame, &format!("Revision {}", b.requested)));
        paint(&mut b, &ctx, true, vec![button(331., false)]);
        assert!(b.preview.is_none() && b.editor.can_undo());
        b.editor.undo().unwrap();
        assert!(!b.editor.can_undo());
    }

    #[test]
    fn layout_drag_moves_the_slider_and_readout_in_the_same_frame() {
        let (mut b, ctx) = start();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !b.current() {
            assert!(std::time::Instant::now() < deadline);
            paint(&mut b, &ctx, true, vec![]);
        }
        let grip = |x, pressed| Event::PointerButton {
            pos: pos2(x, 166.),
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let moved = |x| Event::PointerMoved(pos2(x, 166.));
        // In this fixture the slider rail crosses y=480 in the left panel.
        let thumb = |frame: &egui::FullOutput| {
            frame
                .shapes
                .iter()
                .find_map(|s| {
                    let p = match &s.shape {
                        egui::Shape::Rect(r) if r.rect.width() < 30. => r.rect.center(),
                        egui::Shape::Circle(c) => c.center,
                        _ => return None,
                    };
                    ((p.y - 480.).abs() < 2. && (65. ..420.).contains(&p.x)).then_some(p.x)
                })
                .expect("visible detector slider")
        };
        let saved_gap = b.editor.design().gap_m();
        paint(&mut b, &ctx, true, vec![moved(1124.), grip(1124., true)]);
        let first = paint(&mut b, &ctx, true, vec![moved(1130.)]);
        let next = paint(&mut b, &ctx, true, vec![moved(1140.)]);
        let target = b.preview.unwrap();
        assert_eq!(next.platform_output.num_completed_passes, 1);
        assert!(thumb(&next) > thumb(&first));
        assert_eq!(thumb(&next), thumb(&paint(&mut b, &ctx, true, vec![])));
        assert_eq!(b.editor.design().gap_m(), saved_gap);
        let released = paint(&mut b, &ctx, true, vec![grip(1140., false)]);
        assert!(b.preview.is_none() && b.editor.can_undo());
        assert_eq!(thumb(&next), thumb(&released));
        assert!((b.editor.design().gap_m() * 1000. - target).abs() < 1e-12);
        for frame in [&next, &released] {
            assert!(frame.shapes.iter().any(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.text()==format!("{target:.6} mm"))));
        }
    }

    #[test]
    fn first_render_and_undo_preserve_the_unrounded_gap() {
        let (mut b, ctx) = start();
        let original = Design::load(EXAMPLE, 1).unwrap();
        assert_eq!(b.editor.design().to_json(), original.to_json());
        assert_eq!(b.editor.design().revision(), 1);
        assert!(!b.dirty() && !b.editor.can_undo());
        b.focus(FocusEdit::Commit(48.625));
        b.editor.undo().unwrap();
        for _ in 0..4 {
            paint(&mut b, &ctx, true, vec![]);
        }
        assert_eq!(b.editor.design().to_json(), original.to_json());
        assert!(!b.dirty() && b.editor.can_redo());
    }

    #[test]
    fn resizing_away_a_detector_drag_cannot_commit_it_later() {
        let (mut b, ctx) = start();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !b.current() {
            assert!(std::time::Instant::now() < deadline);
            paint(&mut b, &ctx, true, vec![]);
            std::thread::yield_now();
        }
        let grip = |x, pressed| Event::PointerButton {
            pos: pos2(x, 166.),
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        paint(
            &mut b,
            &ctx,
            true,
            vec![Event::PointerMoved(pos2(1124., 166.)), grip(1124., true)],
        );
        paint(
            &mut b,
            &ctx,
            true,
            vec![Event::PointerMoved(pos2(1144., 166.))],
        );
        assert!(b.preview.is_some());
        for events in [
            vec![Event::PointerMoved(pos2(865., 166.))],
            vec![grip(865., false)],
        ] {
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(905., 770.))),
                focused: true,
                events,
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| b.paint(ctx));
        }
        assert!(b.preview.is_none());
        for _ in 0..3 {
            paint(&mut b, &ctx, true, vec![]);
        }
        assert!(!b.dirty() && !b.editor.can_undo());
        assert_eq!(b.editor.design().revision(), 1);
    }

    #[test]
    fn escape_and_focus_loss_do_not_commit_a_drag_or_open_a_modal() {
        for escape in [false, true] {
            let (mut b, ctx) = start();
            paint(
                &mut b,
                &ctx,
                true,
                vec![Event::PointerMoved(pos2(243., 480.)), button(243., true)],
            );
            paint(
                &mut b,
                &ctx,
                true,
                vec![Event::PointerMoved(pos2(345., 480.))],
            );
            assert!(b.preview.is_some());
            let key = |key, modifiers| Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            };
            paint(
                &mut b,
                &ctx,
                true,
                vec![key(Key::O, Modifiers::COMMAND | Modifiers::ALT)],
            );
            assert!(!b.blocked());
            let events = if escape {
                vec![key(Key::Escape, Modifiers::NONE)]
            } else {
                vec![]
            };
            paint(&mut b, &ctx, escape, events);
            paint(&mut b, &ctx, true, vec![button(345., false)]);
            assert!(!b.dirty() && b.preview.is_none() && !b.editor.can_undo());
            assert_eq!(b.editor.design().revision(), 1);
        }
    }

    fn pending_radius(text: &str) -> (Bench, Context) {
        let (mut b, ctx) = with_radius_selected();
        await_display(&mut b);
        ctx.enable_accesskit();
        let frame = paint(&mut b, &ctx, true, vec![Event::Paste(text.into())]);
        let tree = frame.platform_output.accesskit_update.unwrap();
        assert!(
            tree.nodes
                .iter()
                .any(|(id, n)| { *id == tree.focus && n.label() == Some("Row 1   ·   Radius") })
        );
        assert_eq!(b.editor.draft().unwrap().text, text);
        (b, ctx)
    }

    fn click_outside_radius(b: &mut Bench, ctx: &Context, pos: Pos2) -> egui::FullOutput {
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        paint(b, ctx, true, vec![Event::PointerMoved(pos), button(true)]);
        paint(b, ctx, true, vec![button(false)]);
        paint(b, ctx, true, vec![])
    }

    #[test]
    fn escape_in_file_menu_preserves_the_radius_draft() {
        let (mut b, ctx) = pending_radius("51");
        click_outside_radius(&mut b, &ctx, pos2(36., 69.)); // File
        assert!(egui::Popup::is_any_open(&ctx));
        study_key(&mut b, &ctx, Key::Escape, Modifiers::NONE);
        let frame = paint(&mut b, &ctx, true, vec![]);
        assert!(!egui::Popup::is_any_open(&ctx));
        let draft = b.editor.draft().expect("Escape should only dismiss File");
        assert_eq!(draft.text, "51");
        assert!(label(&frame, "Unsaved"));
    }

    #[test]
    fn escape_in_trace_details_preserves_the_invalid_radius_draft() {
        let (mut b, ctx) = pending_radius("0");
        study_key(&mut b, &ctx, Key::Enter, Modifiers::NONE);
        let errors = b.editor.draft().unwrap().diagnostics.clone();
        assert!(!errors.is_empty());
        let details = click_outside_radius(&mut b, &ctx, pos2(1227., 447.)); // Details
        let tree = details.platform_output.accesskit_update.unwrap();
        assert!(tree.nodes.iter().any(|(id, n)| {
            *id == tree.focus && n.label().is_some_and(|s| s.starts_with("Ray 0 · "))
        }));
        study_key(&mut b, &ctx, Key::Escape, Modifiers::NONE);
        let frame = paint(&mut b, &ctx, true, vec![]);
        let draft = b.editor.draft().expect("Trace details owned Escape");
        assert_eq!(draft.text, "0");
        assert_eq!(draft.diagnostics, errors);
        assert!(label(&frame, "Unsaved"));
    }

    #[test]
    fn enter_without_focus_does_not_commit_a_stale_radius_draft() {
        let (mut b, ctx) = pending_radius("51");
        click_outside_radius(&mut b, &ctx, pos2(698., 642.)); // Blank spot plot
        assert!(ctx.memory(|m| m.focused().is_none()));
        paint(&mut b, &ctx, true, vec![Event::Text("61".into())]);
        assert_eq!(b.editor.draft().unwrap().text, "51");
        study_key(&mut b, &ctx, Key::Enter, Modifiers::NONE);
        assert_eq!(b.editor.text(0, Column::Radius).unwrap(), "50");
        assert_eq!(b.editor.draft().unwrap().text, "51");
        assert!(!b.editor.can_undo());
    }

    #[test]
    fn keys_in_an_unfocused_window_cannot_finish_a_draft() {
        for key in [Key::Enter, Key::Escape, Key::Tab] {
            let (mut b, ctx) = pending_radius("51");
            paint(&mut b, &ctx, false, vec![]);
            let pressed = Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            };
            paint(&mut b, &ctx, false, vec![pressed]);
            assert_eq!(b.editor.draft().unwrap().text, "51");
            assert_eq!(b.editor.text(0, Column::Radius).unwrap(), "50");
            assert!(!b.editor.can_undo());
        }
    }

    #[test]
    fn escape_in_the_focused_editor_still_cancels_the_radius_draft() {
        let (mut b, ctx) = pending_radius("51");
        study_key(&mut b, &ctx, Key::Escape, Modifiers::NONE);
        assert!(!b.dirty() && !b.table.editing() && !b.editor.has_draft());
        assert_eq!(b.editor.text(0, Column::Radius).unwrap(), "50");
        assert!(!b.editor.can_undo());
    }
}

#[cfg(test)]
mod dense_test;
