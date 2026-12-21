//! Temporary field list for one immutable study. Keep edits and the current
//! plot separate until the worker has compiled, traced and prepared the copy.
use super::{Source, Study, Workspace, check_sampling, display_text};
use eframe::egui::{self, Align, Context, Event, Id, ImeEvent, Key, Layout, Modifiers, Ui};
use meridian_core::spot::MAX_SAMPLES;
use meridian_project::{comparison::MAX_COMBINATIONS, editor::scalar, schema::FieldSpec};
use std::sync::Arc;

const PAGE: usize = 6;
const CHARS: usize = 128;
const BAD_PASTE: &str = "Edit a value to retry. Paste one number per cell, up to 128 characters.";

pub(super) struct Trial {
    rows: Vec<[String; 2]>,
    limit: usize,
    selected: usize,
    page: usize,
    focus: Option<(usize, usize)>,
    ids: Id,
    error: Option<String>,
    pending: Option<Source>,
    composing: String,
}

impl Workspace {
    pub(super) fn open_fields(&mut self, ctx: &Context) {
        egui::Popup::close_all(ctx);
        let study = self.result.as_ref().unwrap();
        self.fields = Some(Trial::new(ctx, study, self.field));
        ctx.request_repaint();
    }

    pub(super) fn paint_fields(&mut self, ctx: &Context) {
        let mut trial = self.fields.take().unwrap();
        let current = self.result.as_ref().unwrap();
        let escape = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let mut cancel = escape && trial.composing.is_empty();
        if escape {
            trial.composing.clear();
        }
        let modal = egui::Modal::new("field-trial".into())
            .frame(egui::Frame::popup(&ctx.style()).inner_margin(14))
            .show(ctx, |ui| trial.content(ui, current, &mut cancel));
        if (modal.response.rect.center() - ctx.content_rect().center()).length() > 1.5 {
            ctx.request_discard("Center the field list");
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
            match trial.parse() {
                Ok(fields) => {
                    let source = Source::Fields {
                        base: Arc::clone(current.snapshot().design()),
                        fields,
                    };
                    self.job.start(source.clone());
                    trial.pending = Some(source);
                    trial.error = None;
                }
                Err((row, column, reason)) => {
                    trial.error = Some(format!("Field {} {reason}", row + 1));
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
                    self.field = trial.selected;
                    self.restored = false;
                    self.reset_scroll = [true; 2];
                    trial.clear_inputs(ctx);
                    return;
                }
                Err(e) => trial.error = Some(e.to_string()),
            }
        }
        self.fields = Some(trial);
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
    fn new(ctx: &Context, study: &Study, selected: usize) -> Self {
        let design = study.design();
        let sampling = design.prescription().analysis;
        let points = sampling.rings * sampling.azimuths;
        let limit = MAX_COMBINATIONS.min(MAX_SAMPLES / points) / design.wavelengths().len();
        let rows = design
            .imaging()
            .unwrap()
            .fields
            .iter()
            .map(|f| [decimal(f.angle_deg), decimal(f.weight)])
            .collect();
        Self {
            rows,
            limit,
            selected,
            page: selected / PAGE,
            focus: Some((selected, 0)),
            ids: Id::new(("study-fields", ctx.cumulative_pass_nr())),
            error: None,
            pending: None,
            composing: String::new(),
        }
    }

    fn parse(&self) -> Result<Vec<FieldSpec>, (usize, usize, &'static str)> {
        self.rows
            .iter()
            .enumerate()
            .map(|(row, pair)| {
                let number = |col: usize| {
                    let text = &pair[col];
                    if text.chars().count() > CHARS {
                        None
                    } else {
                        scalar(text)
                    }
                };
                let angle_deg = number(0).filter(|x| x.abs() < 90.).ok_or((
                    row,
                    0,
                    "needs an angle strictly between −90° and 90°.",
                ))?;
                let weight =
                    number(1)
                        .filter(|w| *w > 0.)
                        .ok_or((row, 1, "needs a positive weight."))?;
                Ok(FieldSpec { angle_deg, weight })
            })
            .collect()
    }

    fn reveal(&mut self, row: usize, col: usize) {
        self.page = row / PAGE;
        self.focus = Some((row, col));
    }

    fn clear_inputs(&self, ctx: &Context) {
        ctx.data_mut(|m| {
            for i in 0..self.rows.len() {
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
        ui.heading("Try different fields");
        ui.add(egui::Label::new(display_text(&study.design().prescription().name, 100)).truncate());
        ui.add_space(5.);
        ui.label(
            "Positive angles point toward +y. Overall RMS uses each field’s weight and transmitted fraction.",
        );
        ui.add_space(6.);
        let busy = self.pending.is_some();
        let composing = !busy && self.input(&ctx);
        // A later Enter must not trace the old number after a rejected paste.
        let blocked = composing || self.error.as_deref() == Some(BAD_PASTE);
        let mut submit = ui.add_enabled_ui(!busy, |ui| self.table(ui)).inner;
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

    fn table(&mut self, ui: &mut Ui) -> bool {
        let ctx = ui.ctx().clone();
        let mut submit = false;
        let mut remove = None;
        let start = self.page * PAGE;
        let end = (start + PAGE).min(self.rows.len());
        let width = (ui.available_width() - 150.) / 2.;
        egui::Grid::new("field-inputs")
            .num_columns(4)
            .min_col_width(22.)
            .spacing([9., 5.])
            .show(ui, |ui| {
                ui.strong("#");
                ui.add_sized(
                    egui::vec2(width, 20.),
                    egui::Label::new(egui::RichText::new("Angle (°)").strong()).halign(Align::Min),
                );
                ui.add_sized(
                    egui::vec2(width, 20.),
                    egui::Label::new(egui::RichText::new("Weight").strong()).halign(Align::Min),
                );
                ui.end_row();
                for i in start..end {
                    let rank = egui::RichText::new((i + 1).to_string()).strong();
                    ui.label(if i == self.selected {
                        rank.color(ui.visuals().hyperlink_color)
                    } else {
                        rank
                    });
                    for (col, label) in ["angle (degrees)", "weight"].iter().enumerate() {
                        let id = self.ids.with((i, col));
                        let response = ui.add_sized(
                            egui::vec2(width, 26.),
                            egui::TextEdit::singleline(&mut self.rows[i][col])
                                .id(id)
                                .font(egui::TextStyle::Monospace)
                                .char_limit(CHARS + 1)
                                .return_key(None)
                                .desired_width(width),
                        );
                        ctx.accesskit_node_builder(id, |node| {
                            node.set_label(format!("Field {} {label}", i + 1));
                        });
                        if self.focus == Some((i, col)) {
                            self.focus = None;
                            response.request_focus();
                        }
                        if response.has_focus() {
                            submit |= ctx
                                .input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter));
                        }
                        if response.changed() {
                            self.error = None;
                        }
                    }
                    let button = ui.add_enabled(self.rows.len() > 1, egui::Button::new("Remove"));
                    ctx.accesskit_node_builder(button.id, |node| {
                        node.set_label(format!("Remove field {}", i + 1))
                    });
                    if button.clicked() {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
            });
        ui.add_space(4.);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(self.rows.len() < self.limit, egui::Button::new("Add field"))
                .on_disabled_hover_text(format!(
                    "At most {} fields with this spectrum and pupil sampling.",
                    self.limit
                ))
                .clicked()
            {
                let row = self.rows.len();
                self.rows.push([String::new(), "1".into()]);
                self.selected = row;
                self.error = None;
                self.reveal(row, 0);
                ctx.request_repaint();
            }
            if self.rows.len() > PAGE {
                if ui
                    .add_enabled(start > 0, egui::Button::new("Previous"))
                    .clicked()
                {
                    self.reveal(start - PAGE, 0);
                }
                ui.label(format!("{}–{} of {}", start + 1, end, self.rows.len()));
                if ui
                    .add_enabled(end < self.rows.len(), egui::Button::new("Next"))
                    .clicked()
                {
                    self.reveal(end, 0);
                }
            }
        });
        if let Some(row) = remove {
            // Shifted rows must not inherit their predecessor's undo history.
            self.clear_inputs(&ctx);
            self.rows.remove(row);
            self.selected =
                (self.selected - usize::from(row < self.selected)).min(self.rows.len() - 1);
            self.error = None;
            self.reveal(row.min(self.rows.len() - 1), 0);
            ctx.request_repaint();
        }
        submit
    }
}
