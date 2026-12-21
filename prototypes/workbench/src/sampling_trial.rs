//! Field or spectrum settings for one immutable study. Keep edits and the current
//! plot separate until the worker has compiled, traced and prepared the copy.
use super::{Source, Study, Workspace, check_sampling, display_text, spectral_plot};
use eframe::egui::{self, Align, Context, Event, Id, ImeEvent, Key, Layout, Modifiers, Ui};
use meridian_core::spot::MAX_SAMPLES;
use meridian_project::{comparison::MAX_COMBINATIONS, editor::scalar, schema::FieldSpec};
use std::sync::Arc;

const PAGE: usize = 6;
const CHARS: usize = 128;
const BAD_PASTE: &str = "Edit a value to retry. Paste one number per cell, up to 128 characters.";

#[derive(Clone, Copy)]
pub(super) enum Setting {
    Fields,
    Spectrum,
}

enum Inputs {
    Fields {
        angles: Vec<String>,
        limit: usize,
        selected: usize,
    },
    Spectrum {
        reference: usize,
    },
}

pub(super) struct Trial {
    inputs: Inputs,
    weights: Vec<String>,
    page: usize,
    focus: Option<(usize, usize)>,
    ids: Id,
    error: Option<String>,
    pending: Option<Source>,
    composing: String,
}

impl Workspace {
    pub(super) fn open_sampling(&mut self, ctx: &Context, setting: Setting) {
        egui::Popup::close_all(ctx);
        let study = self.result.as_ref().unwrap();
        self.sampling = Some(Trial::new(ctx, study, self.field, self.line, setting));
        ctx.request_repaint();
    }

    pub(super) fn paint_sampling(&mut self, ctx: &Context) {
        let mut trial = self.sampling.take().unwrap();
        let current = self.result.as_ref().unwrap();
        let escape = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let mut cancel = escape && trial.composing.is_empty();
        if escape {
            trial.composing.clear();
        }
        let modal = egui::Modal::new("sampling-trial".into())
            .frame(egui::Frame::popup(&ctx.style()).inner_margin(14))
            .show(ctx, |ui| trial.content(ui, current, &mut cancel));
        if (modal.response.rect.center() - ctx.content_rect().center()).length() > 1.5 {
            ctx.request_discard("Center the study controls");
        }
        // A cancellation wins over a reply arriving during this frame.
        if cancel || modal.should_close() {
            if trial.pending.is_some() {
                self.job.cancel();
            }
            trial.clear_inputs(ctx);
            ctx.request_repaint();
            return;
        }
        if modal.inner {
            match trial.source(current) {
                Ok(source) => {
                    self.job.start(source.clone());
                    trial.pending = Some(source);
                    trial.error = None;
                }
                Err((row, column, reason)) => {
                    let name = match trial.inputs {
                        Inputs::Fields { .. } => "Field",
                        Inputs::Spectrum { .. } => "Line",
                    };
                    trial.error = Some(format!("{name} {} {reason}", row + 1));
                    trial.reveal(row, column);
                }
            }
            ctx.request_repaint();
        } else if let Some(reply) = self.job.poll() {
            let source = trial.pending.take().unwrap();
            ctx.request_repaint();
            match reply {
                Ok(loaded) => {
                    if let Some(pin) = self.reference.as_mut() {
                        pin.comparison = Some(check_sampling(
                            pin.snapshot.design(),
                            loaded.current.design(),
                        ));
                    }
                    self.source = source;
                    self.result = Some(Arc::new(loaded.current));
                    if let Inputs::Fields { selected, .. } = trial.inputs {
                        self.field = selected;
                    }
                    self.restored = false;
                    self.reset_scroll = [true; 2];
                    trial.clear_inputs(ctx);
                    return;
                }
                Err(e) => trial.error = Some(e.to_string()),
            }
        }
        self.sampling = Some(trial);
    }
}

fn decimal(value: f64) -> String {
    let plain = value.to_string();
    if plain.len() > 16 {
        format!("{value:e}")
    } else {
        plain
    }
}

impl Trial {
    fn new(
        ctx: &Context,
        study: &Study,
        field: usize,
        line: Option<usize>,
        setting: Setting,
    ) -> Self {
        let design = study.design();
        let imaging = design.imaging().unwrap();
        let (inputs, weights, focus) = match setting {
            Setting::Fields => {
                let sampling = design.prescription().analysis;
                let points = sampling.rings * sampling.azimuths;
                let limit = MAX_COMBINATIONS.min(MAX_SAMPLES / points) / design.wavelengths().len();
                let angles = imaging
                    .fields
                    .iter()
                    .map(|f| decimal(f.angle_deg))
                    .collect();
                let weights = imaging.fields.iter().map(|f| decimal(f.weight)).collect();
                (
                    Inputs::Fields {
                        angles,
                        limit,
                        selected: field,
                    },
                    weights,
                    (field, 0),
                )
            }
            Setting::Spectrum => {
                let reference = imaging.reference_line;
                let weights = design
                    .wavelengths()
                    .iter()
                    .map(|w| decimal(w.weight))
                    .collect();
                (
                    Inputs::Spectrum { reference },
                    weights,
                    (line.unwrap_or(reference), 1),
                )
            }
        };
        Self {
            inputs,
            weights,
            page: focus.0 / PAGE,
            focus: Some(focus),
            ids: Id::new(("sampling-trial", ctx.cumulative_pass_nr())),
            error: None,
            pending: None,
            composing: String::new(),
        }
    }

    fn source(&self, current: &Study) -> Result<Source, (usize, usize, &'static str)> {
        let number = |text: &str| {
            if text.chars().count() > CHARS {
                None
            } else {
                scalar(text)
            }
        };
        let weight = |i: usize| {
            number(&self.weights[i])
                .filter(|w| *w > 0.)
                .ok_or((i, 1, "needs a positive weight."))
        };
        let base = Arc::clone(current.snapshot().design());
        match &self.inputs {
            Inputs::Fields { angles, .. } => {
                let mut fields = Vec::with_capacity(angles.len());
                for (row, angle) in angles.iter().enumerate() {
                    let angle_deg = number(angle).filter(|x| x.abs() < 90.).ok_or((
                        row,
                        0,
                        "needs an angle strictly between −90° and 90°.",
                    ))?;
                    fields.push(FieldSpec {
                        angle_deg,
                        weight: weight(row)?,
                    });
                }
                Ok(Source::Fields { base, fields })
            }
            Inputs::Spectrum { reference } => Ok(Source::Spectrum {
                base,
                weights: (0..self.weights.len())
                    .map(weight)
                    .collect::<Result<_, _>>()?,
                reference: *reference,
            }),
        }
    }

    fn reveal(&mut self, row: usize, col: usize) {
        self.page = row / PAGE;
        self.focus = Some((row, col));
    }

    fn clear_inputs(&self, ctx: &Context) {
        ctx.data_mut(|m| {
            for i in 0..self.weights.len() {
                for col in 0..2usize {
                    m.remove::<egui::text_edit::TextEditState>(self.ids.with((i, col)));
                }
            }
        });
    }

    // Keep uncommitted composition and multiline pastes out of TextEdit.
    // Enter following an IME event must never start a trace.
    fn input(&mut self, ctx: &Context) -> bool {
        let mut blocked = !self.composing.is_empty();
        ctx.input_mut(|i| {
            i.events.retain_mut(|event| {
                if let Event::Ime(ime) = event {
                    blocked = true;
                    match ime {
                        ImeEvent::Enabled => return false,
                        ImeEvent::Disabled => {
                            self.composing.clear();
                            return false;
                        }
                        ImeEvent::Preedit(s) => {
                            self.composing = display_text(s, CHARS);
                            return false;
                        }
                        ImeEvent::Commit(s) => {
                            self.composing.clear();
                            *event = Event::Text(std::mem::take(s));
                        }
                    }
                }
                if let Event::Text(text) | Event::Paste(text) = event
                    && (text.contains(['\t', '\n', '\r']) || text.chars().count() > CHARS)
                {
                    self.error = Some(BAD_PASTE.into());
                    blocked = true;
                    return false;
                }
                true
            });
        });
        blocked
    }

    fn content(&mut self, ui: &mut Ui, study: &Study, cancel: &mut bool) -> bool {
        let ctx = ui.ctx().clone();
        ui.set_width((ctx.content_rect().width() - 64.).clamp(340., 468.));
        let (title, detail) = match self.inputs {
            Inputs::Fields { .. } => (
                "Try different fields",
                "Positive angles point toward +y. Overall RMS uses each field’s weight and transmitted fraction.",
            ),
            Inputs::Spectrum { .. } => (
                "Try a different spectrum",
                "Weights affect the combined spot. The reference line sets the ideal image height for distortion.",
            ),
        };
        ui.heading(title);
        ui.add(egui::Label::new(display_text(&study.design().prescription().name, 100)).truncate());
        ui.add_space(5.);
        ui.label(detail);
        ui.add_space(6.);
        let busy = self.pending.is_some();
        let composing = !busy && self.input(&ctx);
        // A later Enter must not trace the old number after a rejected paste.
        let blocked = composing || self.error.as_deref() == Some(BAD_PASTE);
        let mut submit = ui.add_enabled_ui(!busy, |ui| self.table(ui, study)).inner;
        ui.separator();
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, display_text(error, 220));
        } else if !self.composing.is_empty() {
            ui.add(egui::Label::new(format!("Composing  {}", self.composing)).truncate());
        } else {
            ui.label("Only the copy changes. Export the study to keep it.");
        }
        ui.add_space(6.);
        ui.horizontal(|ui| {
            if busy {
                ui.spinner();
                ui.label("Tracing the copy…");
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !busy {
                    let trace = egui::Button::new(
                        egui::RichText::new("Trace copy").color(egui::Color32::WHITE),
                    )
                    .fill(egui::Color32::from_rgb(8, 119, 109));
                    submit |= ui.add_enabled(!blocked, trace).clicked();
                }
                *cancel |= ui.button("Cancel").clicked();
            });
        });
        submit && !busy && !blocked
    }

    fn cell(&mut self, ui: &mut Ui, row: usize, col: usize, width: f32) -> bool {
        let ctx = ui.ctx().clone();
        let id = self.ids.with((row, col));
        let (value, label) = match (&mut self.inputs, col) {
            (Inputs::Fields { angles, .. }, 0) => (
                &mut angles[row],
                format!("Field {} angle (degrees)", row + 1),
            ),
            (Inputs::Fields { .. }, _) => {
                (&mut self.weights[row], format!("Field {} weight", row + 1))
            }
            (Inputs::Spectrum { .. }, _) => {
                (&mut self.weights[row], format!("Line {} weight", row + 1))
            }
        };
        let response = ui.add_sized(
            egui::vec2(width, 26.),
            egui::TextEdit::singleline(value)
                .id(id)
                .font(egui::TextStyle::Monospace)
                .char_limit(CHARS + 1)
                .return_key(None)
                .desired_width(width),
        );
        ctx.accesskit_node_builder(id, |node| node.set_label(label));
        if self.focus == Some((row, col)) {
            self.focus = None;
            response.request_focus();
        }
        if response.changed() {
            self.error = None;
        }
        response.has_focus() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter))
    }

    fn table(&mut self, ui: &mut Ui, study: &Study) -> bool {
        let ctx = ui.ctx().clone();
        let mut submit = false;
        let mut remove = None;
        let start = self.page * PAGE;
        let end = (start + PAGE).min(self.weights.len());
        let width = (ui.available_width() - 150.) / 2.;
        let spectrum = matches!(self.inputs, Inputs::Spectrum { .. });
        egui::Grid::new(("study-inputs", spectrum))
            .num_columns(4)
            .min_col_width(22.)
            .spacing([9., 5.])
            .show(ui, |ui| {
                ui.strong(if spectrum { "Line" } else { "#" });
                for title in [if spectrum { "Wavelength" } else { "Angle (°)" }, "Weight"] {
                    ui.add_sized(
                        egui::vec2(width, 20.),
                        egui::Label::new(egui::RichText::new(title).strong()).halign(Align::Min),
                    );
                }
                if spectrum {
                    ui.strong("Reference");
                }
                ui.end_row();
                for i in start..end {
                    match self.inputs {
                        Inputs::Fields { selected, .. } => {
                            let rank = egui::RichText::new((i + 1).to_string()).strong();
                            ui.label(if i == selected {
                                rank.color(ui.visuals().hyperlink_color)
                            } else {
                                rank
                            });
                            submit |= self.cell(ui, i, 0, width);
                        }
                        Inputs::Spectrum { .. } => {
                            let design = study.design();
                            ui.strong(spectral_plot::line_label(design, i));
                            ui.add_sized(
                                egui::vec2(width, 26.),
                                egui::Label::new(spectral_plot::wavelength(design, i)).truncate(),
                            )
                            .on_hover_text(format!(
                                "Line {} · {:?} m",
                                i + 1,
                                design.wavelengths()[i].value
                            ));
                        }
                    }
                    submit |= self.cell(ui, i, 1, width);
                    match &mut self.inputs {
                        Inputs::Fields { .. } => {
                            let button =
                                ui.add_enabled(self.weights.len() > 1, egui::Button::new("Remove"));
                            ctx.accesskit_node_builder(button.id, |node| {
                                node.set_label(format!("Remove field {}", i + 1))
                            });
                            if button.clicked() {
                                remove = Some(i);
                            }
                        }
                        Inputs::Spectrum { reference } => {
                            let button = ui
                                .scope(|ui| {
                                    // Keep the empty ring legible against both popup themes.
                                    let color = ui.visuals().text_color();
                                    ui.visuals_mut().widgets.inactive.bg_stroke =
                                        (1., color).into();
                                    let name = if *reference == i { "Active" } else { "Use" };
                                    ui.radio_value(reference, i, name)
                                })
                                .inner;
                            ctx.accesskit_node_builder(button.id, |node| {
                                node.set_label(format!("Reference line {}", i + 1))
                            });
                        }
                    }
                    ui.end_row();
                }
            });
        ui.add_space(4.);
        ui.horizontal(|ui| {
            if let Inputs::Fields {
                angles,
                limit,
                selected,
            } = &mut self.inputs
                && ui
                    .add_enabled(self.weights.len() < *limit, egui::Button::new("Add field"))
                    .on_disabled_hover_text(format!(
                        "At most {limit} fields with this spectrum and pupil sampling."
                    ))
                    .clicked()
            {
                let row = self.weights.len();
                angles.push(String::new());
                self.weights.push("1".into());
                *selected = row;
                self.error = None;
                self.reveal(row, 0);
                ctx.request_repaint();
            }
            let col = usize::from(spectrum);
            if self.weights.len() > PAGE {
                if ui
                    .add_enabled(start > 0, egui::Button::new("Previous"))
                    .clicked()
                {
                    self.reveal(start - PAGE, col);
                }
                ui.label(format!("{}–{} of {}", start + 1, end, self.weights.len()));
                if ui
                    .add_enabled(end < self.weights.len(), egui::Button::new("Next"))
                    .clicked()
                {
                    self.reveal(end, col);
                }
            }
        });
        if let Some(row) = remove {
            // Shifted rows must not inherit their predecessor's undo history.
            self.clear_inputs(&ctx);
            if let Inputs::Fields {
                angles, selected, ..
            } = &mut self.inputs
            {
                angles.remove(row);
                self.weights.remove(row);
                *selected = (*selected - usize::from(row < *selected)).min(self.weights.len() - 1);
                self.error = None;
                self.reveal(row.min(self.weights.len() - 1), 0);
                ctx.request_repaint();
            }
        }
        submit
    }
}
