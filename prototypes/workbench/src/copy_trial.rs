//! Pin and compare a glass or detector change. Keep the previous snapshot
//! and selection live until both compilation and tracing succeed.
use super::{Reference, Source, Study, Workspace, display_text, pressed};
use eframe::egui::{self, Align, Context, Key, Layout, Modifiers, Ui, vec2};
use meridian_core::glass::{CATALOG, Glass};
use meridian_project::{comparison::check_sampling, schema::Medium};
use std::sync::Arc;

#[path = "focus_trial.rs"]
mod focus_trial;
use focus_trial::Focus;

pub(super) enum Trial {
    Glass(GlassTrial),
    Focus(Focus),
}

pub(super) struct GlassTrial {
    // One entry per glass interface, independent of catalog size.
    surfaces: Vec<(usize, usize)>,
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
        let mut surfaces = Vec::new();
        for (i, surface) in current.design().prescription().surfaces.iter().enumerate() {
            if let Medium::Glass { name, .. } = &surface.medium
                && let Some(index) = CATALOG.iter().position(|g| g.name == name)
            {
                surfaces.push((i, index));
            }
        }
        egui::Popup::close_all(ctx);
        self.trial = Some(Trial::Glass(GlassTrial {
            surfaces,
            selected: 0,
            focus: true,
            error: None,
        }));
        ctx.request_repaint();
    }

    pub(super) fn open_focus(&mut self, ctx: &Context) {
        egui::Popup::close_all(ctx);
        self.trial = Some(Trial::Focus(Focus::new(self.result.as_ref().unwrap())));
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
        let response = egui::Modal::new("copy-trial".into()).show(ctx, |ui| match &mut trial {
            Trial::Glass(t) => t.content(ui, current, pinned, busy),
            Trial::Focus(t) => t.content(ui, current, pinned, busy),
        });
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
            trial.set_error(None);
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
                    trial.set_error(Some(e.to_string()));
                }
            }
        }
        self.trial = Some(trial);
    }
}

impl Trial {
    fn set_error(&mut self, error: Option<String>) {
        let (focus, message) = match self {
            Self::Glass(t) => (&mut t.focus, &mut t.error),
            Self::Focus(t) => (&mut t.focus, &mut t.error),
        };
        *focus = error.is_some();
        *message = error;
    }

    fn source(&self, current: &Study) -> Source {
        match self {
            Self::Glass(t) => t.source(current),
            Self::Focus(t) => t.source(current),
        }
    }
}

impl GlassTrial {
    fn count(&self) -> usize {
        self.surfaces.len() * (CATALOG.len() - 1)
    }

    // Interleave the alternatives from each interface, skipping its own
    // medium. This keeps both original crown/flint swaps at the top.
    fn choice(&self, row: usize) -> (usize, &'static Glass) {
        let (surface, current) = self.surfaces[row % self.surfaces.len()];
        let slot = row / self.surfaces.len();
        (surface, CATALOG[slot + usize::from(slot >= current)])
    }

    fn source(&self, current: &Study) -> Source {
        let (surface, glass) = self.choice(self.selected);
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
        if pinned == Some(false) || self.surfaces.is_empty() {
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
        let count = self.count();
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
                    let (index, to) = self.choice(i);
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
        trial_buttons(
            ui,
            pinned.is_some(),
            busy,
            &mut self.focus,
            self.error.as_deref(),
            (count > 1).then_some("↑ ↓   Select change"),
        )
    }
}

fn trial_buttons(
    ui: &mut Ui,
    pinned: bool,
    busy: bool,
    focus: &mut bool,
    error: Option<&str>,
    hint: Option<&str>,
) -> Action {
    if let Some(error) = error {
        ui.colored_label(ui.visuals().error_fg_color, display_text(error, 200));
    }
    ui.add_space(10.);
    let mut action = Action::Wait;
    ui.horizontal(|ui| {
        if busy {
            ui.spinner();
            ui.label("Tracing the trial…");
        } else if let Some(hint) = hint {
            ui.label(hint);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if !busy {
                let compare = ui.button(if error.is_some() {
                    "Retry"
                } else if pinned {
                    "Compare"
                } else {
                    "Pin & compare"
                });
                if std::mem::take(focus) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trial_visits_every_substitution_once_without_changing_shortcuts() {
        let trial = GlassTrial {
            surfaces: vec![(1, 0), (2, 1), (5, CATALOG.len() - 1)],
            selected: 0,
            focus: true,
            error: None,
        };
        assert_eq!(trial.choice(0).1.name, "N-F2");
        assert_eq!(trial.choice(1).1.name, "N-BK7");
        let mut seen = std::collections::HashSet::new();
        for row in 0..trial.count() {
            let (surface, to) = trial.choice(row);
            assert!(seen.insert((surface, to.name)));
        }
        for (surface, skip) in trial.surfaces {
            for (index, glass) in CATALOG.iter().enumerate() {
                assert_eq!(seen.contains(&(surface, glass.name)), index != skip);
            }
        }
    }
}
