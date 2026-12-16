//! A read-only spectral study can coexist with an unsaved on-axis lens.
use crate::{
    Bench,
    shell::{card, pressed},
    spectral_plot,
    study_job::{Phase, Source, Study, StudyJob},
};
use eframe::egui::{self, Align, Color32, Context, Key, Layout, Modifiers, RichText, Ui, vec2};
use meridian_project::comparison::{SamplingMismatch, check_sampling};
use std::sync::Arc;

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
    job: StudyJob,
    source: Source,
    result: Option<Arc<Study>>,
    reference: Option<Reference>,
    error: Option<String>,
    field: usize,
    reset_scroll: [bool; 2],
    start_on_axis: bool,
    restored: bool,
    line: Option<usize>,
}

impl Bench {
    pub(super) fn open_study(&mut self, ctx: &Context) {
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
                job,
                source: Source::Example(CROWN),
                result: None,
                reference: None,
                error: None,
                field: 0,
                reset_scroll: [true; 2],
                start_on_axis: true,
                restored: false,
                line: None,
            });
        }
        self.plots.cancel_drag();
        let study = self.study.as_mut().unwrap();
        study.open = true;
        study.start_on_axis = true;
        study.line = None;

        study.load(Source::Example(CROWN));
        ctx.request_repaint();
    }

    pub(super) fn leave_study(&mut self, ctx: &Context) {
        let study = self.study.as_mut().unwrap();
        study.open = false;
        study.job.cancel();
        study.reference = None;
        study.result = None;
        if !self.show_plots {
            self.table.return_to_lens();
        }
        ctx.request_repaint();
    }

    pub(super) fn paint_study(&mut self, ctx: &Context) {
        let study = self.study.as_mut().unwrap();
        let enabled = !self.dialogs.pending() && study.export.is_none();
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
            } else if pressed(ctx, Key::R, command | Modifiers::SHIFT) {
                study.toggle_reference();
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
                                .button("Back to lens")
                                .on_hover_text("Return to your editable project (Esc)")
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
                        ui.separator();
                        if ui.available_width() > 460. {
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
                        if let Some(result) = &study.result {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let detail = selection(ui, result, study.field, study.line);
                                let angle = result.design().imaging().unwrap().fields[study.field].angle_deg;
                                let modifier = if ctx.os().is_mac() { "Command" } else { "Ctrl" };
                                ui.add(egui::Label::new(detail).truncate()).on_hover_text(format!(
                                    "Field angle {angle:?}°\n{modifier} + Left or Right changes field.\n{modifier} + Up or Down changes wavelength."
                                ));
                            });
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
                                if study.restored {
                                    ui.label("Recomputed from embedded prescriptions");
                                }
                                if let Some(reference) = &study.reference {
                                    match comparison {
                                        Some(Ok(())) => {
                                            paired(ui, &reference.snapshot, result, &mut study.field, &mut study.line, height);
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
                                render(
                                    ui,
                                    result,
                                    &mut study.field,
                                    &mut study.line,
                                    &study.source,
                                    height,
                                );
                            });
                        if previous != (study.field, study.line) {
                            ctx.request_discard("Synchronize study selectors, weights and plot");
                        }
                    } else {
                        study.status(ui);
                    }
                });
            });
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
                study.field,
                study.line,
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
                    self.field = saved.field;
                    self.line = saved.line;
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
        .map(|c| if c.is_control() { ' ' } else { c })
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

fn render(
    ui: &mut Ui,
    s: &Study,
    field: &mut usize,
    line: &mut Option<usize>,
    source: &Source,
    height: f32,
) {
    let width = ui.available_width();
    ui.set_min_width(width);
    let design = s.design();
    let title = display_text(&design.prescription().name, 120);
    ui.horizontal(|ui| {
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
                        controls(ui, s, field, line);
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
                        spectral_plot::show(ui, design, &s.spots, *field, *line);
                    });
                },
            );
        });
    } else {
        card(ui).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            controls(ui, s, field, line);
        });
        card(ui).show(ui, |ui| {
            ui.allocate_ui(vec2(ui.available_width(), 420.), |ui| {
                ui.set_min_size(ui.available_size());
                spectral_plot::show(ui, design, &s.spots, *field, *line);
            });
        });
        card(ui).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            details(ui, s, *field, *line);
        });
    }
}

// Keep the selection visible even when the controls scroll off screen.
fn selection(ui: &Ui, s: &Study, field: usize, line: Option<usize>) -> String {
    let angle = s.design().imaging().unwrap().fields[field].angle_deg;
    let angle = if angle.to_string().len() > 7 {
        format!("{angle:.3e}")
    } else {
        angle.to_string()
    };
    let tag = line.map_or_else(
        || "All".to_owned(),
        |i| spectral_plot::line_label(s.design(), i),
    );
    let label = format!("Field {}   {angle}°   ·   {tag}", field + 1);
    let font = egui::TextStyle::Body.resolve(ui.style());
    let width = ui
        .painter()
        .layout_no_wrap(label.clone(), font, ui.visuals().text_color())
        .size()
        .x;
    if width > ui.available_width() {
        format!("Field {} · {tag}", field + 1)
    } else {
        label
    }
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
) {
    let header = card(ui).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        let gap = ui.spacing().item_spacing.x;
        ui.spacing_mut().item_spacing.x = 28.;
        ui.columns(2, |cols| {
            for col in cols.iter_mut() {
                col.spacing_mut().item_spacing.x = gap;
            }
            field_control(&mut cols[0], current, field);
            let sampling = &current.design().prescription().analysis;
            cols[0].label(pupil(sampling.rings, sampling.azimuths));
            wavelength_control(&mut cols[1], current, line);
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
                spectral_plot::pair(ui, reference, current, *field, *line);
            },
        );
    });
}

fn controls(ui: &mut Ui, s: &Study, field: &mut usize, line: &mut Option<usize>) {
    field_control(ui, s, field);
    ui.separator();
    wavelength_control(ui, s, line);
}

fn control_heading(ui: &mut Ui, title: &str, weight: f64) {
    ui.horizontal(|ui| {
        ui.strong(title);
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
    });
}

fn field_control(ui: &mut Ui, s: &Study, field: &mut usize) {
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
    control_heading(ui, "Field", fields[*field].weight);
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
}

fn wavelength_control(ui: &mut Ui, s: &Study, line: &mut Option<usize>) {
    let imaging = s.design().imaging().unwrap();
    let lines = s.design().wavelengths();
    let lambda = |i: usize| spectral_plot::wavelength(s.design(), i);
    let tag = |i: usize| spectral_plot::line_label(s.design(), i);
    control_heading(ui, "Wavelength", line.map_or(0., |i| lines[i].weight));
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
