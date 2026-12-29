//! A read-only spectral study can coexist with an unsaved on-axis lens.
use crate::{
    Bench,
    shell::{card, pressed},
    spectral_plot,
    study_job::{Phase, Source, Study, StudyJob},
};
use eframe::egui::{self, Align, Color32, Context, Key, Layout, Modifiers, RichText, Ui, vec2};
use meridian_project::{
    comparison::{SamplingMismatch, check_sampling},
    saved_study::{Diagram, StudyView},
};
use std::sync::Arc;

#[path = "sampling_trial.rs"]
mod sampling_trial;
use sampling_trial::Setting;
#[path = "copy_trial.rs"]
mod copy_trial;

struct Reference {
    snapshot: Arc<Study>,
    // None until a second successful load. Never match two partial jobs.
    comparison: Option<Result<(), SamplingMismatch>>,
}

const SIDE_BY_SIDE: f32 = 815.;
const CROWN: &str = include_str!("../../../examples/crown.json");
const ACHROMAT: &str = include_str!("../../../examples/achromat.json");

pub(super) struct Workspace {
    pub open: bool,
    pub export: Option<crate::study_export::Export>,
    trial: Option<copy_trial::Trial>,
    sampling: Option<sampling_trial::Trial>,
    job: StudyJob,
    source: Source,
    result: Option<Arc<Study>>,
    reference: Option<Reference>,
    error: Option<String>,
    field: usize,
    reset_scroll: [bool; 2],
    start_on_axis: bool,
    restored: bool,
    ray_fan: bool,
    line: Option<usize>,
}

impl Bench {
    pub(super) fn open_study(&mut self, ctx: &Context) {
        self.enter_study(ctx, Source::Example(CROWN));
    }

    pub(super) fn study_lens(&mut self, ctx: &Context) {
        // The last displayed plot can belong to an earlier lens revision.
        self.enter_study(ctx, Source::Lens(Arc::new(self.editor.design().clone())));
    }

    fn enter_study(&mut self, ctx: &Context, source: Source) {
        if self.blocked()
            || self.preview.is_some()
            || self.editor.has_draft()
            || self.table.editing()
            || Self::queued_text(ctx)
            || self.ignore_pointer
        {
            return;
        }
        if self.study.is_none() {
            let wake = ctx.clone();
            let job = match StudyJob::new(move || wake.request_repaint()) {
                Ok(job) => job,
                Err(e) => {
                    self.message(format!("Could not start the imaging worker. {e}"), true);
                    return;
                }
            };
            self.study = Some(Workspace {
                open: false,
                export: None,
                trial: None,
                sampling: None,
                job,
                source: Source::Example(CROWN),
                result: None,
                reference: None,
                error: None,
                field: 0,
                reset_scroll: [true; 2],
                start_on_axis: true,
                restored: false,
                ray_fan: false,
                line: None,
            });
        }
        self.plots.cancel_drag();
        let study = self.study.as_mut().unwrap();
        study.open = true;
        study.start_on_axis = true;
        study.ray_fan = false;
        study.line = None;

        study.load(source);
        ctx.request_repaint();
    }

    pub(super) fn leave_study(&mut self, ctx: &Context) {
        let study = self.study.as_mut().unwrap();
        study.open = false;
        study.job.cancel();
        study.trial = None;
        study.sampling = None;
        study.source = Source::Example(CROWN);
        study.reference = None;
        study.result = None;
        // A compact Plots tab hides the table. A wider window may still
        // remember that tab, even though it now shows both panes.
        if Self::narrow(ctx) {
            self.show_plots = false;
        }
        self.table.return_to_lens();
        ctx.request_repaint();
    }

    pub(super) fn paint_study(&mut self, ctx: &Context) {
        let study = self.study.as_mut().unwrap();
        let enabled = !self.dialogs.pending() && !study.modal_open();
        let mut glass = false;
        let mut focus = false;
        let mut setting = None;
        let mut export = false;
        let command = Modifiers::COMMAND;
        let mut back = false;
        let mut theme = false;
        let mut picker = None;
        if enabled {
            if pressed(ctx, Key::O, command | Modifiers::ALT) {
                picker = Some(true);
            } else if pressed(ctx, Key::O, command) {
                picker = Some(false);
            } else if pressed(ctx, Key::E, command | Modifiers::SHIFT) {
                export = study.result.is_some();
            } else if pressed(ctx, Key::F, command | Modifiers::SHIFT) {
                setting = Some(Setting::Fields);
            } else if pressed(ctx, Key::L, command | Modifiers::SHIFT) {
                setting = Some(Setting::Spectrum);
            } else if pressed(ctx, Key::P, command | Modifiers::SHIFT) {
                focus = study.result.is_some();
            } else if pressed(ctx, Key::G, command | Modifiers::SHIFT) {
                glass = study.result.is_some();
            } else if pressed(ctx, Key::R, command | Modifiers::SHIFT) {
                study.toggle_reference();
            } else if pressed(ctx, Key::D, command | Modifiers::SHIFT) && study.result.is_some() {
                study.ray_fan = !study.ray_fan;
            } else if pressed(ctx, Key::D, command | Modifiers::ALT) {
                theme = true;
            } else if pressed(ctx, Key::Escape, Modifiers::NONE) && !egui::Popup::is_any_open(ctx) {
                back = true;
            } else {
                study.navigate(ctx);
            }
        }
        egui::TopBottomPanel::top("study-title")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(20, 41, 63))
                    .inner_margin(egui::Margin::symmetric(15, 10)),
            )
            .show(ctx, |ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(if ui.available_width() < 575. {
                                "Study"
                            } else {
                                "Imaging study"
                            })
                            .size(20.)
                            .color(Color32::WHITE),
                        );
                        ui.label(
                            RichText::new("Read-only").color(Color32::from_rgb(101, 232, 209)),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            back |= ui
                                .button("Back to editor")
                                .on_hover_text("Return to the selected prescription cell (Esc)")
                                .clicked();
                            theme |= ui
                                .button(if self.dark { "Light" } else { "Dark" })
                                .clicked();
                            let pinned = study.reference.is_some();
                            let label = if pinned {
                                "Unpin"
                            } else if ui.available_width() < 195. {
                                "Pin"
                            } else {
                                "Pin reference"
                            };
                            let modifier = if ctx.os().is_mac() { "Command" } else { "Ctrl" };
                            if ui
                                .add_enabled(
                                    pinned || study.result.is_some(),
                                    egui::Button::new(label),
                                )
                                .on_hover_text(format!(
                                    "Toggle the comparison reference ({modifier} + Shift + R)"
                                ))
                                .clicked()
                            {
                                study.toggle_reference();
                            }
                            export |= ui
                                .add_enabled(study.result.is_some(), egui::Button::new("Export…"))
                                .on_hover_text(format!(
                                    "Export all fields and wavelengths ({modifier} + Shift + E)"
                                ))
                                .clicked();
                        });
                    })
                });
            });
        egui::TopBottomPanel::top("study-tools")
            .frame(
                egui::Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(egui::Margin::symmetric(12, 7)),
            )
            .show(ctx, |ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    ui.horizontal(|ui| {
                        let width = ui.available_width();
                        // Leave room for both indices even at the smallest size.
                        let tight = width < 550.;
                        if width < 760. {
                            ui.spacing_mut().item_spacing.x = if tight { 3. } else { 4. };
                            ui.spacing_mut().button_padding.x = if tight { 3. } else { 5. };
                        }
                        if ui
                            .button("Open…")
                            .on_hover_text("Inspect a version 1.1 project or reopen an exported study")
                            .clicked()
                        {
                            picker = Some(false);
                        }
                        if ui.button("By path…").clicked() {
                            picker = Some(true);
                        }
                        if !tight { ui.separator(); }
                        if width >= 660. {
                            ui.label("Examples");
                        }
                        for (label, text) in [("Crown", CROWN), ("Achromat", ACHROMAT)] {
                            let selected =
                                matches!(study.source, Source::Example(example) if text == example);
                            if ui.selectable_label(selected, label).clicked()
                                && (!selected || study.result.is_none())
                            {
                                study.load(Source::Example(text));
                            }
                        }
                        let modifier = if ctx.os().is_mac() { "Command" } else { "Ctrl" };
                        glass |= ui
                            .add_enabled(study.result.is_some(), egui::Button::new("Glass…"))
                            .on_hover_text(format!("Try a different glass in a copy ({modifier} + Shift + G)"))
                            .clicked();
                        if let Some(result) = &study.result {
                            if !tight { ui.separator(); }
                            let shortcut = format!("Switch between geometric spot and ray fan ({modifier} + Shift + D)");
                            if ui.available_width() > 270. {
                                ui.selectable_value(&mut study.ray_fan, false, "Spot").on_hover_text(&shortcut);
                                ui.selectable_value(&mut study.ray_fan, true, "Ray fan").on_hover_text(&shortcut);
                            } else if ui.button(if study.ray_fan { "Spot" } else { "Ray fan" })
                                .on_hover_text(shortcut).clicked() {
                                study.ray_fan = !study.ray_fan;
                            }
                            focus |= ui.button("Focus…").on_hover_text(format!(
                                "Try a common detector position on a copy ({modifier} + Shift + P)"
                            )).clicked();
                            let angle = result.design().imaging().unwrap().fields[study.field].angle_deg;
                            selection(ui, result, study.field, study.line).on_hover_text(format!(
                                "Field angle {angle:?}°\n{modifier} + Left or Right changes field.\n{modifier} + Up or Down changes wavelength."
                            ));
                        }
                    })
                });
            });
        let canvas = if self.dark {
            Color32::from_rgb(14, 29, 44)
        } else {
            Color32::from_rgb(240, 245, 250)
        };
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(canvas).inner_margin(12))
            .show(ctx, |ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    if let Some(result) = &study.result {
                        let height = ui.available_height().clamp(490., 870.);
                        // Keep scroll offsets separate. A stacked plot can be
                        // hundreds of points lower than its wide counterpart.
                        let wide = ui.available_width() >= SIDE_BY_SIDE;
                        let previous = (study.field, study.line);
                        let comparison = study.reference.as_ref().and_then(|r| r.comparison);
                        let mut scroll = egui::ScrollArea::vertical()
                            .id_salt(("study-content", wide, comparison == Some(Ok(()))));
                        // Keep a newly loaded project's identity and any mismatch
                        // visible, even after scrolling to the previous footer.
                        if std::mem::take(&mut study.reset_scroll[usize::from(wide)]) {
                            scroll = scroll.vertical_scroll_offset(0.);
                        }
                        scroll.show(ui, |ui| {
                                if matches!(study.source, Source::Lens(_)) {
                                    ui.label("Checked copy of the edited lens");
                                } else if matches!(study.source, Source::Fields { .. }) {
                                    ui.label("Field trial · original unchanged");
                                } else if matches!(study.source, Source::Spectrum { .. }) {
                                    ui.label("Spectrum trial · original unchanged");
                                } else if let Source::Focus { criterion, .. } = study.source {
                                    let label = match criterion {
                                        meridian_project::focus::FocusCriterion::Rms => "Minimum RMS",
                                        meridian_project::focus::FocusCriterion::Paraxial => "Paraxial",
                                    };
                                    // A second focus trial may start from a different
                                    // plane than the reference still plotted on the left.
                                    let lhs = study.reference.as_ref()
                                        .filter(|r| r.comparison == Some(Ok(())))
                                        .and_then(|r| r.snapshot.spots.report.rms_radius_m)
                                        .map(|v| format!("{} → ", number(v * 1e6, 4)))
                                        .unwrap_or_default();
                                    let rhs = number(result.spots.report.rms_radius_m.unwrap() * 1e6, 4);
                                    ui.label(format!("{label} copy · All fields RMS   {lhs}{rhs} µm"))
                                        .on_hover_text("Weighted across all fields and wavelengths. The left value, when present, is the pinned reference.");
                                } else if study.restored {
                                    ui.label("Recomputed from embedded prescriptions");
                                }
                                if let Some(reference) = &study.reference {
                                    match comparison {
                                        Some(Ok(())) => {
                                            setting = paired(ui, &reference.snapshot, result, &mut study.field, &mut study.line, height, study.ray_fan).or(setting);
                                            return;
                                        }
                                        Some(Err(reason)) => {
                                            let name = display_text(&reference.snapshot.design().prescription().name, 50);
                                            ui.label(RichText::new(format!("Showing one study. {reason}")).strong());
                                            ui.add(egui::Label::new(format!("Pinned reference   ·   {name}")).truncate());
                                        }
                                        None => {
                                            ui.label("Reference pinned. Open another project or select an example to compare.");
                                        }
                                    }
                                }
                                setting = render(
                                    ui,
                                    result,
                                    &mut study.field,
                                    &mut study.line,
                                    &study.source,
                                    height,
                                    study.ray_fan,
                                ).or(setting);
                            });
                        if previous != (study.field, study.line) {
                            ctx.request_discard("Synchronize study selectors, weights and plot");
                        }
                    } else {
                        study.status(ui);
                    }
                });
            });
        if study.sampling.is_some() {
            study.paint_sampling(ctx);
            return;
        }
        if let Some(setting) = setting
            && !export
            && !back
            && picker.is_none()
            && study.result.is_some()
        {
            study.open_sampling(ctx, setting);
            return;
        }
        if study.trial.is_some() {
            study.paint_trial(ctx);
            return;
        }
        if focus && !export && !back && picker.is_none() && study.result.is_some() {
            study.open_focus(ctx);
            return;
        }
        if glass && !export && !back && picker.is_none() && study.result.is_some() {
            study.open_trial(ctx);
            return;
        }
        if let Some(dialog) = &mut study.export {
            if dialog.show(ctx) {
                study.export = None;
                ctx.request_repaint();
            }
            return;
        }
        if export
            && !back
            && picker.is_none()
            && let Some(current) = &study.result
        {
            let reference = study
                .reference
                .as_ref()
                .filter(|r| r.comparison == Some(Ok(())))
                .map(|r| r.snapshot.snapshot());
            egui::Popup::close_all(ctx);
            study.export = Some(crate::study_export::Export::new(
                ctx,
                current.snapshot(),
                reference,
                StudyView {
                    field: study.field,
                    line: study.line,
                    diagram: if study.ray_fan {
                        Diagram::RayFan
                    } else {
                        Diagram::Spot
                    },
                },
            ));
            ctx.request_repaint();
            return;
        }
        // Dispatch input against the last visible state. A field or pin
        // shortcut sent during loading must not change a newly arrived view.
        let phase = study.job.phase();
        study.collect();
        if phase != study.job.phase() {
            ctx.request_repaint();
        }
        if back {
            self.leave_study(ctx);
            return;
        }
        if theme {
            self.dark = !self.dark;
            self.theme(ctx);
        }
        match picker {
            Some(true) => self.dialogs.open_path(ctx),
            Some(false) => self.dialogs.open(ctx),
            None => {}
        }
        self.poll_dialog(ctx);
    }
}

impl Workspace {
    pub(super) fn modal_open(&self) -> bool {
        self.export.is_some() || self.trial.is_some() || self.sampling.is_some()
    }

    fn toggle_reference(&mut self) {
        self.reset_scroll = [true; 2];
        self.reference = if self.reference.is_some() {
            None
        } else {
            self.result.as_ref().map(|study| Reference {
                snapshot: Arc::clone(study),
                comparison: None,
            })
        };
    }

    pub(super) fn load(&mut self, source: Source) {
        self.trial = None;
        self.sampling = None;
        if let Some(reference) = &mut self.reference {
            reference.comparison = None;
        }
        // The two examples have identical fields and spectrum. Preserve
        // their current selection, but never reuse indices for other files.
        if !(matches!(self.source, Source::Example(_)) && matches!(source, Source::Example(_))) {
            self.field = 0;
            self.start_on_axis = matches!(source, Source::Example(_));
            self.line = None;
        }
        self.restored = false;
        self.source = source;
        self.result = None;
        self.error = None;
        self.job.start(self.source.clone());
    }

    fn collect(&mut self) {
        match self.job.poll() {
            Some(Ok(loaded)) => {
                let study = loaded.current;
                let fields = &study.design().imaging().unwrap().fields;
                if let Some(saved) = loaded.saved {
                    // Replace both roles together. A restored single clears
                    // the old pin even if it would have been compatible.
                    self.reference = saved.reference.map(|study| Reference {
                        snapshot: Arc::new(study),
                        comparison: None,
                    });
                    self.restored = true;
                    self.field = saved.view.field;
                    self.line = saved.view.line;
                    self.ray_fan = saved.view.diagram == Diagram::RayFan;
                } else if self.start_on_axis {
                    self.start_on_axis = false;
                    self.field = fields.iter().position(|f| f.angle_deg == 0.).unwrap_or(0);
                }
                self.field = self.field.min(fields.len() - 1);
                self.line = self
                    .line
                    .filter(|&i| i < study.design().wavelengths().len());
                if let Some(reference) = &mut self.reference {
                    reference.comparison =
                        Some(check_sampling(reference.snapshot.design(), study.design()));
                }
                self.reset_scroll = [true; 2];
                self.result = Some(Arc::new(study));
            }
            Some(Err(e)) => self.error = Some(e.to_string()),
            None => {}
        }
    }

    fn navigate(&mut self, ctx: &Context) {
        let Some(study) = &self.result else {
            return;
        };
        let count = study.spots.report.fields.len();
        let lines = study.design().wavelengths().len();
        let key = |k| pressed(ctx, k, Modifiers::COMMAND);
        if key(Key::ArrowLeft) {
            self.field = (self.field + count - 1) % count;
        }
        if key(Key::ArrowRight) {
            self.field = (self.field + 1) % count;
        }
        let index = self.line.map_or(0, |i| i + 1);
        if key(Key::ArrowDown) {
            self.line = ((index + 1) % (lines + 1)).checked_sub(1);
        }
        if key(Key::ArrowUp) {
            self.line = ((index + lines) % (lines + 1)).checked_sub(1);
        }
    }

    fn status(&mut self, ui: &mut Ui) {
        ui.add_space(12.);
        card(ui).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if let Some(reference) = &self.reference {
                let name = display_text(&reference.snapshot.design().prescription().name, 120);
                ui.add(egui::Label::new(format!("Pinned reference   ·   {name}")).truncate());
            }
            if let Some(phase) = self.job.phase() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(match phase {
                        Phase::Loading => "Loading project…",
                        Phase::Comparing if matches!(self.source, Source::Lens(_)) => {
                            "Checking both pupil traces…"
                        }
                        Phase::Comparing => "Tracing fields and wavelengths…",
                    });
                    if ui.button("Cancel").clicked() {
                        self.job.cancel();
                    }
                });
            } else {
                ui.heading(if self.error.is_some() {
                    "Study unavailable"
                } else {
                    "Study cancelled"
                });
                if let Some(message) = &self.error {
                    ui.label(display_text(message, 512));
                }
                if ui.button("Retry").clicked() {
                    self.load(self.source.clone());
                }
            }
            if let Source::File(p) = &self.source {
                ui.label(p.to_string_lossy().as_ref());
            }
        });
    }
}

// Limit shaping work even for multi-megabyte names and diagnostic strings.
// The loaded project is immutable and keeps the full input.
pub(super) fn display_text(value: &str, limit: usize) -> String {
    let mut chars = value.chars();
    let mut text: String = chars
        .by_ref()
        .take(limit)
        .map(|c| {
            if c.is_control() || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
                ' '
            } else {
                c
            }
        })
        .collect();
    if chars.next().is_some() {
        text.push('…');
    }
    text
}

fn number(v: f64, precision: usize) -> String {
    if !v.is_finite() {
        "Out of range".into()
    } else if v != 0. && (v.abs() < 10f64.powi(-(precision as i32)) || v.abs() >= 1e6) {
        format!("{v:.4e}")
    } else {
        format!("{v:.precision$}")
    }
}

fn metric(ui: &mut Ui, label: &str, v: Option<f64>, unit: &str) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.monospace(
                v.map(|n| format!("{} {unit}", number(n, 4)))
                    .unwrap_or_else(|| "—".into()),
            );
        });
    });
}

// A saved trial retains the source title. Identify the actual installed
// glass even when the original is no longer pinned or available.
pub(super) fn glass_summary(design: &meridian_project::Design) -> String {
    use meridian_project::schema::Medium;
    let mut rows = design
        .prescription()
        .surfaces
        .iter()
        .enumerate()
        .filter_map(|(i, s)| match &s.medium {
            Medium::Glass { name, .. } => Some(format!("S{} {name}", i + 1)),
            _ => None,
        });
    let mut names = rows.by_ref().take(3).collect::<Vec<_>>();
    if rows.next().is_some() {
        names.push("…".into());
    }
    names.join(" · ")
}

fn render(
    ui: &mut Ui,
    s: &Study,
    field: &mut usize,
    line: &mut Option<usize>,
    source: &Source,
    height: f32,
    ray_fan: bool,
) -> Option<Setting> {
    let mut edit = None;
    let width = ui.available_width();
    ui.set_min_width(width);
    let design = s.design();
    let title = display_text(&design.prescription().name, 120);
    let materials = match source {
        Source::Trial { surface, glass, .. } => {
            format!("Trial · S{} {}", surface + 1, glass.name)
        }
        _ => glass_summary(design),
    };
    let diagram = |ui: &mut Ui, field, line| {
        if ray_fan {
            spectral_plot::fan::show(ui, s, None, field, line, &materials);
        } else {
            spectral_plot::show(ui, design, &s.spots, field, line, &materials);
        }
    };
    ui.horizontal(|ui| {
        if !materials.is_empty() {
            let max = ui.available_width() * 0.48;
            let text = RichText::new(&materials).size(14.);
            let size = egui::WidgetText::from(text.clone())
                .into_galley(
                    ui,
                    Some(egui::TextWrapMode::Extend),
                    max,
                    egui::TextStyle::Body,
                )
                .size()
                .x
                .min(max);
            ui.allocate_ui_with_layout(
                vec2(size, 24.),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.add(egui::Label::new(text).truncate())
                        .on_hover_text(&materials);
                },
            );
            ui.separator();
        }
        let name = ui.add(egui::Label::new(RichText::new(title).size(20.).strong()).truncate());
        if let Source::File(path) = source {
            name.on_hover_text(path.display().to_string());
        }
    });
    if width >= SIDE_BY_SIDE {
        let left = 300.;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                vec2(left, height - 42.),
                Layout::top_down(Align::Min),
                |ui| {
                    card(ui).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        edit = controls(ui, s, field, line);
                    });
                    card(ui).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        details(ui, s, *field, *line);
                    });
                },
            );
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), height - 42.),
                Layout::top_down(Align::Min),
                |ui| {
                    card(ui).show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        diagram(ui, *field, *line);
                    });
                },
            );
        });
    } else {
        card(ui).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            edit = controls(ui, s, field, line);
        });
        card(ui).show(ui, |ui| {
            ui.allocate_ui(vec2(ui.available_width(), 420.), |ui| {
                ui.set_min_size(ui.available_size());
                diagram(ui, *field, *line);
            });
        });
        card(ui).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            details(ui, s, *field, *line);
        });
    }
    edit
}

// Keep the selection visible even when the controls scroll off screen.
fn selection(ui: &mut Ui, s: &Study, field: usize, line: Option<usize>) -> egui::Response {
    let angle = s.design().imaging().unwrap().fields[field].angle_deg;
    let angle = spectral_plot::field_angle(angle);
    let tag = line.map_or_else(
        || "All".to_owned(),
        |i| spectral_plot::line_label(s.design(), i),
    );
    let label = format!("Field {}   {angle}°   ·   {tag}", field + 1);
    let measure = |text: String, style: egui::TextStyle| {
        ui.painter()
            .layout_no_wrap(text, style.resolve(ui.style()), ui.visuals().text_color())
    };
    let mut galley = measure(label, egui::TextStyle::Body);
    if galley.size().x.ceil() > ui.available_width() {
        let short = format!("#{} · {tag}", field + 1);
        galley = measure(short.clone(), egui::TextStyle::Body);
        if galley.size().x.ceil() > ui.available_width() {
            galley = measure(short, egui::TextStyle::Small);
        }
    }
    // Keep the painted text and its accessibility bounds in the same
    // left-to-right coordinate system, even when aligning to the far edge.
    ui.add_space((ui.available_width() - galley.size().x.ceil()).max(0.));
    ui.add(egui::Label::new(galley))
}

// A stacked layout can scroll every selector off screen. Follow Tab and
// accessibility focus, but keep the diagram in place for Ctrl+arrows.
fn reveal(response: &egui::Response) {
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
}

fn pupil(rings: usize, azimuths: usize) -> String {
    let ring = if rings == 1 { "ring" } else { "rings" };
    let azimuth = if azimuths == 1 { "azimuth" } else { "azimuths" };
    format!("{rings} {ring} × {azimuths} {azimuth}")
}

fn paired(
    ui: &mut Ui,
    reference: &Study,
    current: &Study,
    field: &mut usize,
    line: &mut Option<usize>,
    height: f32,
    ray_fan: bool,
) -> Option<Setting> {
    let mut edit = None;
    let header = card(ui).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        let gap = ui.spacing().item_spacing.x;
        ui.spacing_mut().item_spacing.x = 28.;
        ui.columns(2, |cols| {
            for col in cols.iter_mut() {
                col.spacing_mut().item_spacing.x = gap;
            }
            edit = field_control(&mut cols[0], current, field);
            let sampling = &current.design().prescription().analysis;
            cols[0].label(pupil(sampling.rings, sampling.azimuths));
            edit = wavelength_control(&mut cols[1], current, line).or(edit);
        });
    });
    let plot_height = (height - header.response.rect.height() - ui.spacing().item_spacing.y - 28.)
        .clamp(485., 760.);
    card(ui).show(ui, |ui| {
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), plot_height),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_min_size(ui.available_size());
                if ray_fan {
                    spectral_plot::fan::show(ui, current, Some(reference), *field, *line, "");
                } else {
                    spectral_plot::pair(ui, reference, current, *field, *line);
                }
            },
        );
    });
    edit
}

fn controls(
    ui: &mut Ui,
    s: &Study,
    field: &mut usize,
    line: &mut Option<usize>,
) -> Option<Setting> {
    let edit = field_control(ui, s, field);
    ui.separator();
    wavelength_control(ui, s, line).or(edit)
}

fn control_heading(ui: &mut Ui, weight: f64, setting: Setting) -> Option<Setting> {
    ui.horizontal(|ui| {
        let modifier = if ui.ctx().os().is_mac() {
            "Command"
        } else {
            "Ctrl"
        };
        let (label, description, key) = match setting {
            Setting::Fields => ("Fields…", "Try different angles and weights on a copy", "F"),
            Setting::Spectrum => (
                "Spectrum…",
                "Try different weights and a reference line on a copy",
                "L",
            ),
        };
        let button = ui
            .button(label)
            .on_hover_text(format!("{description} ({modifier} + Shift + {key})"));
        reveal(&button);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if weight > 0. {
                let text = if weight.to_string().len() > 9 {
                    format!("{weight:.3e}")
                } else {
                    weight.to_string()
                };
                ui.label(format!("Weight {text}"))
                    .on_hover_text(format!("{weight:?}"));
            } else {
                ui.label("Weighted");
            }
        });
        button.clicked().then_some(setting)
    })
    .inner
}

fn field_control(ui: &mut Ui, s: &Study, field: &mut usize) -> Option<Setting> {
    let fields = &s.design().imaging().unwrap().fields;
    let short = fields.len() <= 4
        && fields.iter().enumerate().all(|(i, f)| {
            f.angle_deg.to_string().len() <= 5
                && !fields[..i].iter().any(|g| g.angle_deg == f.angle_deg)
        });
    let angle = |i: usize| {
        let theta = fields[i].angle_deg;
        if short {
            format!("{theta}°")
        } else {
            format!("#{}   {}°", i + 1, number(theta, 8))
        }
    };
    let edit = control_heading(ui, fields[*field].weight, Setting::Fields);
    if short {
        ui.horizontal_wrapped(|ui| {
            for i in 0..fields.len() {
                reveal(&ui.selectable_value(field, i, angle(i)));
            }
        });
    } else {
        let response = egui::ComboBox::from_id_salt("field")
            .width(ui.available_width())
            .selected_text(angle(*field))
            .show_index(ui, field, fields.len(), angle)
            .on_hover_text(format!(
                "Field {} · {:?}°",
                *field + 1,
                fields[*field].angle_deg
            ));
        reveal(&response);
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_label(format!("Field {}", angle(*field)));
        });
    }
    edit
}

fn wavelength_control(ui: &mut Ui, s: &Study, line: &mut Option<usize>) -> Option<Setting> {
    let imaging = s.design().imaging().unwrap();
    let lines = s.design().wavelengths();
    let lambda = |i: usize| spectral_plot::wavelength(s.design(), i);
    let tag = |i: usize| spectral_plot::line_label(s.design(), i);
    let edit = control_heading(ui, line.map_or(0., |i| lines[i].weight), Setting::Spectrum);
    if lines.len() <= 3 {
        ui.horizontal_wrapped(|ui| {
            reveal(&ui.selectable_value(line, None, "All"));
            for (i, sample) in lines.iter().enumerate() {
                reveal(
                    &ui.selectable_value(line, Some(i), tag(i))
                        .on_hover_text(format!("Line {} · {:?} m", i + 1, sample.value)),
                );
            }
        });
    } else {
        let mut at = line.map_or(0, |i| i + 1);
        let response = egui::ComboBox::from_id_salt("line")
            .width(ui.available_width())
            .show_index(ui, &mut at, lines.len() + 1, |i| {
                if i == 0 {
                    "All".into()
                } else {
                    format!("{}   {}", tag(i - 1), lambda(i - 1))
                }
            });
        *line = at.checked_sub(1);
        let text = line.map_or_else(
            || "All".to_owned(),
            |i| format!("{}   {}", tag(i), lambda(i)),
        );
        reveal(&response);
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_label(format!("Wavelength {text}"));
        });
        if let Some(i) = *line {
            response.on_hover_text(format!("Line {} · {:?} m", i + 1, lines[i].value));
        }
    }
    let reference = imaging.reference_line;
    ui.label(format!(
        "Reference   {}   {}",
        tag(reference),
        lambda(reference)
    ))
    .on_hover_text(format!(
        "Line {} · {:?} m",
        reference + 1,
        lines[reference].value
    ));
    edit
}

fn details(ui: &mut Ui, s: &Study, field: usize, line: Option<usize>) {
    let report = &s.spots.report;
    let design = s.design();
    let selected = &report.fields[field];
    let metrics = if let Some(i) = line {
        selected.lines[i].metrics
    } else {
        selected.combined
    };
    ui.strong("All fields and wavelengths");
    metric(ui, "RMS radius", report.rms_radius_m.map(|v| v * 1e6), "µm");
    metric(ui, "Detector gap", Some(design.gap_m() * 1e3), "mm");
    metric(
        ui,
        "Axial color",
        report.axial_color_m.map(|v| v * 1e3),
        "mm",
    );
    ui.separator();
    ui.strong("Selected field and spectrum");
    metric(
        ui,
        "Tangential gap",
        metrics.and_then(|m| m.tangential_gap_m).map(|m| m * 1e3),
        "mm",
    );
    metric(
        ui,
        "Sagittal gap",
        metrics.and_then(|m| m.sagittal_gap_m).map(|m| m * 1e3),
        "mm",
    );
    metric(
        ui,
        "Centroid distortion",
        metrics.and_then(|m| m.distortion_percent),
        "%",
    );
    let lines = if let Some(i) = line {
        &selected.lines[i..=i]
    } else {
        selected.lines.as_slice()
    };
    let mut counts = std::collections::BTreeMap::new();
    for l in lines {
        for (&key, n) in &l.status_counts {
            if key != "transmitted" {
                *counts.entry(key).or_insert(0) += n;
            }
        }
    }
    ui.separator();
    let sampling = &design.prescription().analysis;
    ui.label(format!(
        "Equal area   ·   {}",
        pupil(sampling.rings, sampling.azimuths)
    ))
    .on_hover_text("Stop samples per field and wavelength. Chief and fan rays are separate.");
    if counts.is_empty() {
        ui.label("No rejected area rays");
    } else {
        ui.strong("Area ray diagnostics");
        for (kind, n) in counts {
            ui.label(format!("{n}  {}", kind.replace('_', " ")));
        }
    }
    ui.separator();
    ui.label("CPU f64   ·   Geometric optics");
}

#[test]
fn long_titles_and_errors_are_bounded_before_layout() {
    let name = "光学
🔍"
    .repeat(262144);
    assert_eq!(display_text(&name, 4), "光学 🔍…");
    assert_eq!(display_text(&name, 512).chars().count(), 513);
    assert_eq!(display_text("Lens", 4), "Lens");
}

#[test]
fn focus_reveals_a_scrolled_study_selector() {
    use egui::{
        Event, RawInput,
        accesskit::{Action, ActionRequest},
    };
    use std::sync::{Arc, atomic::AtomicBool};
    let design = Arc::new(meridian_project::Design::load(CROWN, 1).unwrap());
    let snapshot =
        meridian_project::worker::ImagingSnapshot::compute(design, &AtomicBool::new(false))
            .unwrap();
    let study = Study::prepare(snapshot, &|| Ok(())).unwrap();
    let ctx = Context::default();
    ctx.enable_accesskit();
    let frame = |down, events| {
        ctx.run(
            RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.set_width(486.);
                    let mut panel = egui::ScrollArea::vertical()
                        .animated(false)
                        .max_height(450.);
                    if down {
                        panel = panel.vertical_scroll_offset(500.);
                    }
                    panel.show(ui, |ui| {
                        controls(ui, &study, &mut 1, &mut None);
                        ui.add_space(900.);
                    });
                });
            },
        )
        .platform_output
        .accesskit_update
        .unwrap()
    };
    for label in ["-3°", "F"] {
        let tree = frame(true, vec![]);
        let (id, button) = tree
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some(label))
            .unwrap();
        assert!(button.bounds().unwrap().y1 < 0.);
        frame(
            false,
            vec![Event::AccessKitActionRequest(ActionRequest {
                action: Action::Focus,
                target: *id,
                data: None,
            })],
        );
        let tree = frame(false, vec![]);
        assert_eq!(tree.focus, *id);
        let node = tree.nodes.iter().find(|(target, _)| target == id).unwrap();
        assert!(node.1.bounds().unwrap().y0 >= 0.);
    }
}

#[test]
fn pin_keeps_a_single_snapshot_across_replacement_and_failure_until_exit() {
    fn finish(study: &mut Workspace) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while study.result.is_none() && study.error.is_none() {
            study.collect();
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
    }
    let ctx = Context::default();
    let mut bench = Bench::new(&ctx).unwrap();
    bench.open_study(&ctx);
    let workspace = bench.study.as_mut().unwrap();
    workspace.toggle_reference();
    assert!(workspace.reference.is_none()); // Loading has no snapshot to pin.
    finish(workspace);
    let first = Arc::downgrade(workspace.result.as_ref().unwrap());
    workspace.toggle_reference();
    let pinned = |w: &Workspace| {
        let r = w.reference.as_ref().unwrap();
        assert!(first.ptr_eq(&Arc::downgrade(&r.snapshot)));
        r.comparison
    };
    assert_eq!(pinned(workspace), None);
    workspace.field = 3;
    workspace.line = Some(0);
    workspace.load(Source::Example(ACHROMAT));
    finish(workspace);
    assert_eq!(pinned(workspace), Some(Ok(())));
    assert_eq!((workspace.field, workspace.line), (3, Some(0)));
    workspace.load(Source::Example("broken"));
    assert!(workspace.result.is_none() && pinned(workspace).is_none());
    finish(workspace);
    assert!(workspace.error.is_some() && pinned(workspace).is_none());
    workspace.load(Source::Example(ACHROMAT));
    workspace.job.cancel();
    assert!(workspace.result.is_none() && pinned(workspace).is_none());
    workspace.load(Source::Example(ACHROMAT));
    finish(workspace);
    assert_eq!(pinned(workspace), Some(Ok(())));
    workspace.toggle_reference();
    assert!(first.upgrade().is_none());
    let current = Arc::downgrade(workspace.result.as_ref().unwrap());
    workspace.toggle_reference();
    bench.leave_study(&ctx);
    assert!(current.upgrade().is_none());
}

#[test]
fn opening_a_file_dialog_blocks_the_pin_shortcut() {
    use egui::{Event, RawInput};
    let ctx = Context::default();
    let mut bench = Bench::new(&ctx).unwrap();
    bench.open_study(&ctx);
    let w = bench.study.as_mut().unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while w.result.is_none() {
        w.collect();
        assert!(w.error.is_none() && std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
    let key = |modifiers, pressed| Event::Key {
        key: Key::R,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    };
    let send = |bench: &mut Bench, modifiers| {
        let _ = ctx.run(
            RawInput {
                events: vec![key(modifiers, true), key(modifiers, false)],
                ..Default::default()
            },
            |ctx| bench.paint_study(ctx),
        );
    };
    send(&mut bench, Modifiers::COMMAND);
    assert!(bench.study.as_ref().unwrap().reference.is_none());
    send(&mut bench, Modifiers::COMMAND | Modifiers::SHIFT);
    assert!(bench.study.as_ref().unwrap().reference.is_some());
    bench.dialogs.open_path(&ctx);
    send(&mut bench, Modifiers::COMMAND | Modifiers::SHIFT);
    assert!(bench.study.as_ref().unwrap().reference.is_some());
}

#[test]
fn loading_shortcuts_cannot_change_a_new_result_before_its_first_paint() {
    use egui::{Event, RawInput};
    let ctx = Context::default();
    let mut bench = Bench::new(&ctx).unwrap();
    bench.open_study(&ctx);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let frame = |bench: &mut Bench| {
        let events = [true, false].map(|pressed| Event::Key {
            key: Key::ArrowUp,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        });
        let _ = ctx.run(
            RawInput {
                events: events.into(),
                ..Default::default()
            },
            |ctx| bench.paint_study(ctx),
        );
    };
    while bench.study.as_ref().unwrap().job.phase().is_some() {
        frame(&mut bench);
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
    let workspace = bench.study.as_ref().unwrap();
    assert!(workspace.result.is_some());
    assert_eq!((workspace.field, workspace.line), (1, None));
    frame(&mut bench);
    assert_eq!(bench.study.as_ref().unwrap().line, Some(2));
}

#[cfg(test)]
mod trial_tests {
    use super::*;
    use egui::{Event, RawInput, accesskit::TreeUpdate};
    use std::time::{Duration, Instant};

    fn frame(b: &mut Bench, ctx: &Context, size: egui::Vec2, events: Vec<Event>) -> TreeUpdate {
        ctx.run(
            RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ctx| b.paint_study(ctx),
        )
        .platform_output
        .accesskit_update
        .unwrap()
    }

    fn key(key: Key, modifiers: Modifiers) -> Vec<Event> {
        [true, false]
            .map(|pressed| Event::Key {
                key,
                pressed,
                physical_key: None,
                modifiers,
                repeat: false,
            })
            .into()
    }

    fn wait(b: &mut Bench, ctx: &Context) {
        let deadline = Instant::now() + Duration::from_secs(8);
        while b.study.as_ref().unwrap().job.phase().is_some() {
            frame(b, ctx, vec2(510., 570.), vec![]);
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
    }

    fn ready() -> (Bench, Context) {
        let ctx = Context::default();
        ctx.enable_accesskit();
        let mut b = Bench::new(&ctx).unwrap();
        b.open_study(&ctx);
        wait(&mut b, &ctx);
        (b, ctx)
    }

    fn button(tree: &TreeUpdate, label: &str) -> egui::Pos2 {
        let r = tree
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some(label))
            .unwrap_or_else(|| panic!("missing {label}"))
            .1
            .bounds()
            .unwrap();
        egui::pos2(((r.x0 + r.x1) / 2.) as f32, ((r.y0 + r.y1) / 2.) as f32)
    }

    #[test]
    fn field_trial_retraces_a_copy_without_mispairing_the_pinned_design() {
        let (mut b, ctx) = ready();
        let size = vec2(510., 570.);
        let w = b.study.as_mut().unwrap();
        w.load(Source::Example(ACHROMAT));
        wait(&mut b, &ctx);
        let w = b.study.as_mut().unwrap();
        w.field = 3;
        w.line = Some(0);
        w.toggle_reference();
        let original = w.result.clone().unwrap();
        let editor = b.editor.design().to_json().to_owned();
        click(&mut b, &ctx, size, "Fields…");
        frame(&mut b, &ctx, size, vec![]);
        for _ in 0..2 {
            click(&mut b, &ctx, size, "Remove field 2");
            frame(&mut b, &ctx, size, vec![]);
        }
        click(&mut b, &ctx, size, "Trace copy");
        wait(&mut b, &ctx);
        let w = b.study.as_ref().unwrap();
        let pin = w.reference.as_ref().unwrap();
        assert!(Arc::ptr_eq(&pin.snapshot, &original));
        assert_eq!(pin.comparison, Some(Err(SamplingMismatch::Fields)));
        assert_eq!((w.field, w.line), (1, Some(0)));
        let mut expected = original.design().prescription().clone();
        expected.imaging.as_mut().unwrap().fields.drain(1..3);
        assert_eq!(
            w.result.as_ref().unwrap().design().prescription(),
            &expected
        );
        assert_eq!(b.editor.design().to_json(), editor);
    }

    #[test]
    fn field_cancel_beats_completion_and_blocks_study_shortcuts() {
        let (mut b, ctx) = ready();
        let size = vec2(1280., 820.);
        let original = b.study.as_ref().unwrap().result.clone().unwrap();
        let command = Modifiers::COMMAND | Modifiers::SHIFT;
        frame(&mut b, &ctx, size, key(Key::F, command));
        frame(&mut b, &ctx, size, vec![]);
        for k in [Key::R, Key::G, Key::E] {
            frame(&mut b, &ctx, size, key(k, command));
        }
        frame(&mut b, &ctx, size, key(Key::A, Modifiers::COMMAND));
        frame(&mut b, &ctx, size, vec![Event::Paste("2.5".into())]);
        frame(&mut b, &ctx, size, key(Key::Enter, Modifiers::NONE));
        assert!(b.study.as_ref().unwrap().job.phase().is_some());
        frame(&mut b, &ctx, size, key(Key::Escape, Modifiers::NONE));
        frame(&mut b, &ctx, size, vec![]);
        let w = b.study.as_ref().unwrap();
        assert!(w.open && !w.modal_open() && w.reference.is_none());
        assert!(w.job.phase().is_none());
        assert_eq!((w.field, w.line), (1, None));
        assert!(Arc::ptr_eq(w.result.as_ref().unwrap(), &original));
    }

    #[test]
    fn malformed_paste_or_composition_never_submits_a_previous_number() {
        let (mut b, ctx) = ready();
        let size = vec2(510., 570.);
        let original = b.study.as_ref().unwrap().result.clone().unwrap();
        let enter = || key(Key::Enter, Modifiers::NONE);
        click(&mut b, &ctx, size, "Fields…");
        frame(&mut b, &ctx, size, vec![]);
        for text in [
            "2\t3".to_owned(),
            "1".repeat(129),
            "1e-999".into(),
            "NaN".into(),
        ] {
            frame(&mut b, &ctx, size, key(Key::A, Modifiers::COMMAND));
            frame(&mut b, &ctx, size, vec![Event::Paste(text)]);
            frame(&mut b, &ctx, size, enter());
            let w = b.study.as_ref().unwrap();
            assert!(w.modal_open() && w.job.phase().is_none());
            assert!(Arc::ptr_eq(w.result.as_ref().unwrap(), &original));
        }
        frame(&mut b, &ctx, size, key(Key::A, Modifiers::COMMAND));
        let mut commit = vec![Event::Ime(egui::ImeEvent::Commit("−4.5".into()))];
        commit.extend(enter());
        frame(&mut b, &ctx, size, commit);
        assert!(b.study.as_ref().unwrap().job.phase().is_none());
        frame(&mut b, &ctx, size, enter());
        wait(&mut b, &ctx);
        let w = b.study.as_ref().unwrap();
        let fields = &w
            .result
            .as_ref()
            .unwrap()
            .design()
            .imaging()
            .unwrap()
            .fields;
        assert_eq!(fields[1].angle_deg, -4.5);
    }

    #[test]
    fn new_fields_keep_their_drafts_across_pages_and_select_the_last_addition() {
        let (mut b, ctx) = ready();
        let size = vec2(510., 570.);
        click(&mut b, &ctx, size, "Fields…");
        frame(&mut b, &ctx, size, vec![]);
        for angle in ["-6", "9", "12"] {
            click(&mut b, &ctx, size, "Add field");
            frame(&mut b, &ctx, size, vec![]);
            frame(&mut b, &ctx, size, vec![Event::Paste(angle.into())]);
        }
        click(&mut b, &ctx, size, "Previous");
        frame(&mut b, &ctx, size, vec![]);
        click(&mut b, &ctx, size, "Trace copy");
        wait(&mut b, &ctx);
        let w = b.study.as_ref().unwrap();
        assert!(!w.modal_open());
        let fields = &w
            .result
            .as_ref()
            .unwrap()
            .design()
            .imaging()
            .unwrap()
            .fields;
        assert_eq!(fields.len(), 7);
        assert_eq!(w.field, 6);
        assert_eq!(
            fields[4..].iter().map(|f| f.angle_deg).collect::<Vec<_>>(),
            [-6., 9., 12.]
        );
    }

    #[test]
    fn spectrum_is_independent_of_the_displayed_line_and_the_pin() {
        let (mut b, ctx) = ready();
        let size = vec2(510., 570.);
        b.study.as_mut().unwrap().load(Source::Example(ACHROMAT));
        wait(&mut b, &ctx);
        let w = b.study.as_mut().unwrap();
        w.field = 3;
        w.line = Some(2);
        w.ray_fan = true;
        w.toggle_reference();
        let original = w.result.clone().unwrap();
        let editor = b.editor.design().to_json().to_owned();

        // The line being viewed is C. The reference starts at d.
        click(&mut b, &ctx, size, "Spectrum…");
        frame(&mut b, &ctx, size, vec![]);
        click(&mut b, &ctx, size, "Reference line 1");
        click(&mut b, &ctx, size, "Trace copy");
        wait(&mut b, &ctx);
        let w = b.study.as_ref().unwrap();
        let pin = w.reference.as_ref().unwrap();
        assert!(Arc::ptr_eq(&pin.snapshot, &original));
        assert_eq!(pin.comparison, Some(Err(SamplingMismatch::Reference)));
        assert_eq!((w.field, w.line, w.ray_fan), (3, Some(2), true));
        let mut expected = original.design().prescription().clone();
        expected.imaging.as_mut().unwrap().reference_line = 0;
        assert_eq!(
            w.result.as_ref().unwrap().design().prescription(),
            &expected
        );

        // Restore the reference then change the selected line's weight.
        frame(
            &mut b,
            &ctx,
            size,
            key(Key::L, Modifiers::COMMAND | Modifiers::SHIFT),
        );
        frame(&mut b, &ctx, size, vec![]);
        frame(&mut b, &ctx, size, key(Key::A, Modifiers::COMMAND));
        frame(&mut b, &ctx, size, vec![Event::Paste("4.5".into())]);
        click(&mut b, &ctx, size, "Reference line 2");
        click(&mut b, &ctx, size, "Trace copy");
        wait(&mut b, &ctx);
        let w = b.study.as_ref().unwrap();
        assert_eq!(
            w.reference.as_ref().unwrap().comparison,
            Some(Err(SamplingMismatch::LineWeights))
        );
        assert_eq!((w.field, w.line, w.ray_fan), (3, Some(2), true));
        expected.imaging.as_mut().unwrap().reference_line = 1;
        expected.wavelengths[2].weight = 4.5;
        assert_eq!(
            w.result.as_ref().unwrap().design().prescription(),
            &expected
        );
        assert_eq!(b.editor.design().to_json(), editor);
    }

    #[test]
    fn study_toolbar_keeps_focus_and_selection_visible_at_width_transitions() {
        let (mut b, ctx) = ready();
        for width in [
            510, 573, 574, 610, 644, 683, 684, 700, 740, 783, 784, 800, 815, 1280,
        ] {
            let size = vec2(width as f32, 570.);
            let tree = frame(&mut b, &ctx, size, vec![]);
            let rect = |labels: &[&str]| {
                tree.nodes
                    .iter()
                    .find_map(|(_, node)| {
                        (labels.contains(&node.value().or(node.label())?))
                            .then(|| node.bounds().unwrap())
                    })
                    .unwrap_or_else(|| panic!("Missing {labels:?} at {width}"))
            };
            let focus = rect(&["Focus…"]);
            let selection = rect(&["#2 · All", "Field 2   0°   ·   All"]);
            assert!(
                focus.x1 < selection.x0
                    && selection.x1 <= f64::from(width)
                    && selection.x1 - selection.x0 >= 40.
                    && focus.y1 - focus.y0 <= 30.,
                "Toolbar at {width} px: {focus:?} and {selection:?}"
            );
        }
    }

    #[test]
    fn focus_shortcut_enters_rms_copy_and_pins_it() {
        let (mut b, ctx) = ready();
        let size = vec2(510., 570.);
        b.study.as_mut().unwrap().load(Source::Example(ACHROMAT));
        wait(&mut b, &ctx);
        let original = b.study.as_ref().unwrap().result.clone().unwrap();
        let editor = b.editor.design().to_json().to_owned();

        let shortcut = Modifiers::COMMAND | Modifiers::SHIFT;
        frame(&mut b, &ctx, size, key(Key::P, shortcut));
        frame(&mut b, &ctx, size, vec![]);
        frame(&mut b, &ctx, size, key(Key::Enter, Modifiers::NONE));
        wait(&mut b, &ctx);

        let w = b.study.as_ref().unwrap();
        assert!(matches!(&w.source, Source::Focus { .. }));
        assert!((w.result.as_ref().unwrap().design().gap_m() * 1e3 - 94.938859609950).abs() < 1e-9);
        assert_eq!((w.field, w.line, w.ray_fan), (1, None, false));
        assert!(Arc::ptr_eq(
            &w.reference.as_ref().unwrap().snapshot,
            &original
        ));
        assert_eq!(b.editor.design().to_json(), editor);
    }

    #[test]
    fn pointer_focus_cancel_before_and_during_trace_keeps_original_and_pin() {
        let (mut b, ctx) = ready();
        let size = vec2(510., 570.);
        b.study.as_mut().unwrap().load(Source::Example(ACHROMAT));
        wait(&mut b, &ctx);
        let w = b.study.as_mut().unwrap();
        w.field = 3;
        w.line = Some(2);
        w.ray_fan = true;
        w.toggle_reference();
        let original = w.result.clone().unwrap();
        let pin = w.reference.as_ref().unwrap().snapshot.clone();

        click(&mut b, &ctx, size, "Focus…");
        frame(&mut b, &ctx, size, vec![]);
        frame(&mut b, &ctx, size, key(Key::Escape, Modifiers::NONE));
        assert!(Arc::ptr_eq(
            b.study.as_ref().unwrap().result.as_ref().unwrap(),
            &original
        ));

        click(&mut b, &ctx, size, "Focus…");
        frame(&mut b, &ctx, size, vec![]);
        click(&mut b, &ctx, size, "Paraxial");
        click(&mut b, &ctx, size, "Compare");
        assert!(b.study.as_ref().unwrap().job.phase().is_some());
        frame(&mut b, &ctx, size, key(Key::Escape, Modifiers::NONE));
        frame(&mut b, &ctx, size, vec![]);
        let w = b.study.as_ref().unwrap();
        assert!(Arc::ptr_eq(w.result.as_ref().unwrap(), &original));
        assert!(Arc::ptr_eq(&w.reference.as_ref().unwrap().snapshot, &pin));
        assert_eq!((w.field, w.line, w.ray_fan), (3, Some(2), true));
    }

    #[test]
    fn paraxial_focus_keeps_selected_c_line_fan_and_existing_pin() {
        let (mut b, ctx) = ready();
        let size = vec2(510., 570.);
        b.study.as_mut().unwrap().load(Source::Example(ACHROMAT));
        wait(&mut b, &ctx);
        let w = b.study.as_mut().unwrap();
        w.field = 3;
        w.line = Some(2);
        w.ray_fan = true;
        w.toggle_reference();
        let original = w.result.clone().unwrap();
        let pin = w.reference.as_ref().unwrap().snapshot.clone();
        let editor = b.editor.design().to_json().to_owned();

        click(&mut b, &ctx, size, "Focus…");
        frame(&mut b, &ctx, size, vec![]);
        let tree = frame(&mut b, &ctx, size, key(Key::ArrowDown, Modifiers::NONE));
        let focused = tree.focus;
        assert_eq!(
            tree.nodes
                .iter()
                .find(|(id, _)| *id == focused)
                .unwrap()
                .1
                .label(),
            Some("Compare")
        );
        frame(&mut b, &ctx, size, key(Key::Enter, Modifiers::NONE));
        wait(&mut b, &ctx);

        let w = b.study.as_ref().unwrap();
        assert!(matches!(&w.source, Source::Focus { .. }));
        assert!((w.result.as_ref().unwrap().design().gap_m() * 1e3 - 95.368450026491).abs() < 1e-9);
        assert_eq!((w.field, w.line, w.ray_fan), (3, Some(2), true));
        assert!(Arc::ptr_eq(&w.reference.as_ref().unwrap().snapshot, &pin));
        assert!(!Arc::ptr_eq(w.result.as_ref().unwrap(), &original));
        assert_eq!(b.editor.design().to_json(), editor);
    }

    #[test]
    fn trial_preserves_selection_and_pins_the_original() {
        let (mut b, ctx) = ready();
        let size = vec2(510., 570.);
        let w = b.study.as_mut().unwrap();
        w.field = 3;
        w.line = Some(0);
        let original = w.result.clone().unwrap();
        let before = b.editor.design().to_json().to_owned();
        let toolbar = frame(&mut b, &ctx, size, vec![]);
        assert!(button(&toolbar, "Glass…").x < size.x);
        frame(
            &mut b,
            &ctx,
            size,
            key(Key::G, Modifiers::COMMAND | Modifiers::SHIFT),
        );
        frame(&mut b, &ctx, size, vec![]);
        frame(&mut b, &ctx, size, key(Key::Enter, Modifiers::NONE));
        wait(&mut b, &ctx);
        let w = b.study.as_ref().unwrap();
        let pin = w.reference.as_ref().unwrap();
        assert!(Arc::ptr_eq(&pin.snapshot, &original));
        assert_eq!(pin.comparison, Some(Ok(())));
        assert_eq!((w.field, w.line), (3, Some(0)));
        let glass = &meridian_core::glass::N_F2;
        let expected = original
            .design()
            .trial_glass("front", glass.name, glass.source_sha256, 2)
            .unwrap();
        let current = w.result.as_ref().unwrap().design();
        assert_eq!(current.to_json(), expected.to_json());
        assert_eq!(current.revision(), 2);
        assert_eq!(b.editor.design().to_json(), before);
    }

    fn click(b: &mut Bench, ctx: &Context, size: egui::Vec2, label: &str) {
        let pos = button(&frame(b, ctx, size, vec![]), label);
        assert!(egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains(pos));
        for pressed in [true, false] {
            frame(
                b,
                ctx,
                size,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
    }

    #[test]
    fn pointer_selects_one_cement_change_and_never_replaces_a_different_pin() {
        let (mut b, ctx) = ready();
        let size = vec2(1280., 820.);
        b.study.as_mut().unwrap().load(Source::Example(ACHROMAT));
        wait(&mut b, &ctx);
        let w = b.study.as_mut().unwrap();
        let original = w.result.clone().unwrap();
        w.toggle_reference();
        click(&mut b, &ctx, size, "Glass…");
        frame(&mut b, &ctx, size, vec![]);
        click(&mut b, &ctx, size, "S3   N-F2 → N-BK7   ·   cement");
        click(&mut b, &ctx, size, "Compare");
        wait(&mut b, &ctx);
        let w = b.study.as_ref().unwrap();
        let trial = w.result.clone().unwrap();
        let to = &meridian_core::glass::N_BK7;
        let expected = original
            .design()
            .trial_glass("cement", to.name, to.source_sha256, 2)
            .unwrap();
        assert_eq!(trial.design().to_json(), expected.to_json());
        assert!(matches!(&w.source, Source::Trial { surface: 2, .. }));
        click(&mut b, &ctx, size, "Glass…");
        frame(&mut b, &ctx, size, vec![]);
        click(&mut b, &ctx, size, "Close");
        let w = b.study.as_ref().unwrap();
        assert!(w.trial.is_none());
        assert!(Arc::ptr_eq(w.result.as_ref().unwrap(), &trial));
        assert!(Arc::ptr_eq(
            &w.reference.as_ref().unwrap().snapshot,
            &original
        ));
    }

    #[test]
    fn cancelling_a_busy_trial_keeps_the_source_and_blocks_other_shortcuts() {
        let (mut b, ctx) = ready();
        let size = vec2(510., 570.);
        b.study.as_mut().unwrap().load(Source::Example(ACHROMAT));
        wait(&mut b, &ctx);
        let original = b.study.as_ref().unwrap().result.clone().unwrap();
        let cmd = Modifiers::COMMAND | Modifiers::SHIFT;
        for (k, mods) in [
            (Key::G, cmd),
            (Key::R, cmd),
            (Key::E, cmd),
            (Key::ArrowDown, Modifiers::COMMAND),
            (Key::ArrowDown, Modifiers::NONE),
            (Key::Enter, Modifiers::NONE),
        ] {
            frame(&mut b, &ctx, size, key(k, mods));
        }
        assert!(b.study.as_ref().unwrap().job.phase().is_some());
        frame(&mut b, &ctx, size, key(Key::Escape, Modifiers::NONE));
        frame(&mut b, &ctx, size, vec![]);
        let w = b.study.as_ref().unwrap();
        assert!(w.open && !w.modal_open() && w.reference.is_none());
        assert!(w.job.phase().is_none());
        assert_eq!((w.field, w.line), (1, None));
        assert!(Arc::ptr_eq(w.result.as_ref().unwrap(), &original));
    }

    #[test]
    fn unsupported_wavelength_can_retry_or_cancel_without_discarding_the_result() {
        let (mut b, ctx) = ready();
        let size = vec2(510., 570.);
        let invalid = CROWN.replace("486.1327", "350");
        let design = meridian_project::Design::load(&invalid, 9).unwrap();
        let snapshot =
            meridian_project::worker::ImagingSnapshot::compute(Arc::new(design), &false.into())
                .unwrap();
        let original = Arc::new(Study::prepare(snapshot, &|| Ok(())).unwrap());
        let w = b.study.as_mut().unwrap();
        w.result = Some(original.clone());
        w.source = Source::File("offline.json".into());
        w.restored = true;
        w.field = 3;
        w.line = Some(0);
        frame(
            &mut b,
            &ctx,
            size,
            key(Key::G, Modifiers::COMMAND | Modifiers::SHIFT),
        );
        frame(&mut b, &ctx, size, vec![]);
        frame(&mut b, &ctx, size, key(Key::Enter, Modifiers::NONE));
        wait(&mut b, &ctx);
        frame(&mut b, &ctx, size, vec![]);
        click(&mut b, &ctx, size, "Retry");
        assert!(b.study.as_ref().unwrap().job.phase().is_some());
        wait(&mut b, &ctx);
        frame(&mut b, &ctx, size, key(Key::Escape, Modifiers::NONE));
        let w = b.study.as_ref().unwrap();
        assert!(w.open && w.restored && !w.modal_open() && w.reference.is_none());
        assert_eq!((w.field, w.line), (3, Some(0)));
        assert!(Arc::ptr_eq(w.result.as_ref().unwrap(), &original));
        assert!(matches!(w.source, Source::File(_)));
    }
}
