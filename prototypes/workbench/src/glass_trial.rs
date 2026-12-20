//! A glass change stays provisional until both compilation and tracing succeed.
use super::{Reference, Source, Study, Workspace, display_text, pressed};
use eframe::egui::{self, Align, Context, Key, Layout, Modifiers, Ui, vec2};
use meridian_core::glass::{CATALOG, Glass};
use meridian_project::{comparison::check_sampling, schema::Medium};
use std::sync::Arc;

pub(super) struct Trial {
    choices: Vec<(usize, &'static Glass)>,
    selected: usize,
    focus: bool,
    error: Option<String>,
}

enum Action {
    Wait,
    Cancel,
    Submit,
}

impl Workspace {
    pub(super) fn open_trial(&mut self, ctx: &Context) {
        let current = self.result.as_ref().unwrap();
        let mut choices = Vec::new();
        for (i, surface) in current.design().prescription().surfaces.iter().enumerate() {
            if let Medium::Glass { name, .. } = &surface.medium {
                for glass in CATALOG {
                    if glass.name != name {
                        choices.push((i, glass));
                    }
                }
            }
        }
        egui::Popup::close_all(ctx);
        self.trial = Some(Trial {
            choices,
            selected: 0,
            focus: true,
            error: None,
        });
        ctx.request_repaint();
    }

    pub(super) fn paint_trial(&mut self, ctx: &Context) {
        let mut trial = self.trial.take().unwrap();
        let current = self.result.as_ref().unwrap();
        let pinned = self
            .reference
            .as_ref()
            .map(|r| Arc::ptr_eq(&r.snapshot, current));
        let busy = self.job.phase().is_some();
        let response = egui::Modal::new("glass-trial".into())
            .show(ctx, |ui| trial.content(ui, current, pinned, busy));
        // A cancellation wins even if the reply arrived during this frame.
        if response.should_close() || matches!(response.inner, Action::Cancel) {
            if busy {
                self.job.cancel();
            }
            ctx.request_repaint();
            return;
        }
        if matches!(response.inner, Action::Submit) {
            self.job.start(trial.source(current));
            trial.error = None;
            ctx.request_repaint();
        } else if let Some(reply) = self.job.poll() {
            ctx.request_repaint();
            match reply {
                Ok(loaded) => {
                    // Do not use load(), which intentionally clears the old result
                    // and its selection before opening an unrelated project.
                    self.source = trial.source(current);
                    let reference = self.reference.get_or_insert_with(|| Reference {
                        snapshot: Arc::clone(current),
                        comparison: None,
                    });
                    reference.comparison = Some(check_sampling(
                        reference.snapshot.design(),
                        loaded.current.design(),
                    ));
                    self.result = Some(Arc::new(loaded.current));
                    self.restored = false;
                    self.reset_scroll = [true; 2];
                    return;
                }
                Err(e) => {
                    trial.error = Some(e.to_string());
                    trial.focus = true;
                }
            }
        }
        self.trial = Some(trial);
    }
}

impl Trial {
    fn source(&self, current: &Study) -> Source {
        let (surface, glass) = self.choices[self.selected];
        Source::Trial {
            base: Arc::clone(current.snapshot().design()),
            surface,
            glass,
        }
    }

    fn content(
        &mut self,
        ui: &mut Ui,
        current: &Study,
        pinned: Option<bool>,
        busy: bool,
    ) -> Action {
        ui.set_width((ui.ctx().content_rect().width() - 56.).clamp(220., 420.));
        let design = current.design().prescription();
        ui.heading("Try another glass");
        ui.add(egui::Label::new(display_text(&design.name, 100)).truncate());
        ui.add_space(8.);
        if pinned == Some(false) || self.choices.is_empty() {
            ui.label(if pinned == Some(false) {
                "Unpin the reference before comparing a new glass."
            } else {
                "This design has no catalog glass to replace."
            });
            let close = ui.button("Close");
            if std::mem::take(&mut self.focus) {
                close.request_focus();
            }
            return if close.clicked() {
                Action::Cancel
            } else {
                Action::Wait
            };
        }
        ui.label("Choose the glass immediately after one surface.");
        let count = self.choices.len();
        let previous = self.selected;
        if !busy {
            if pressed(ui.ctx(), Key::ArrowDown, Modifiers::NONE) {
                self.selected = (self.selected + 1) % count;
            } else if pressed(ui.ctx(), Key::ArrowUp, Modifiers::NONE) {
                self.selected = (self.selected + count - 1) % count;
            }
        }
        ui.add_enabled_ui(!busy, |ui| {
            let row = 32.;
            let step = row + ui.spacing().item_spacing.y;
            let mut scroll = egui::ScrollArea::vertical().max_height(5. * step);
            if self.focus || self.selected != previous {
                scroll =
                    scroll.vertical_scroll_offset(self.selected.saturating_sub(2) as f32 * step);
            }
            scroll.show_rows(ui, row, count, |ui, visible| {
                for i in visible {
                    let (index, to) = self.choices[i];
                    let surface = &design.surfaces[index];
                    let Medium::Glass { name, .. } = &surface.medium else {
                        unreachable!()
                    };
                    let id = display_text(&surface.id, 60);
                    let text = format!("S{}   {name} → {}   ·   {id}", index + 1, to.name);
                    let button = egui::Button::selectable(i == self.selected, text).truncate();
                    let response = ui.add_sized(vec2(ui.available_width(), row), button);
                    if response.clicked() {
                        self.selected = i;
                    }
                }
            });
        });
        if previous != self.selected {
            self.error = None;
            self.focus = true;
            ui.ctx().request_repaint();
        }
        ui.add_space(6.);
        ui.label(if pinned.is_some() {
            "The original stays pinned. Only the glass changes in the copy."
        } else {
            "Compare a copy at the same detector. The original will be pinned as the reference."
        });
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, display_text(error, 200));
        }
        ui.add_space(10.);
        let mut action = Action::Wait;
        ui.horizontal(|ui| {
            if busy {
                ui.spinner();
                ui.label("Tracing the trial…");
            } else if count > 1 {
                ui.label("↑ ↓   Select surface");
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !busy {
                    let compare = ui.button(if self.error.is_some() {
                        "Retry"
                    } else if pinned.is_some() {
                        "Compare"
                    } else {
                        "Pin & compare"
                    });
                    if std::mem::take(&mut self.focus) {
                        compare.request_focus();
                    }
                    if compare.clicked() {
                        action = Action::Submit;
                    }
                }
                if ui.button("Cancel").clicked() {
                    action = Action::Cancel;
                }
            });
        });
        action
    }
}
