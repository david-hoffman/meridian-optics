//! Pick one detector plane for the entire study, independent of the plot selection.
use super::{Action, Source, Study, display_text, pressed, trial_buttons};
use crate::{spectral_plot, study::number};
use eframe::egui::{self, Align, Key, Layout, Modifiers, Ui};
use meridian_project::{comparison::probe_warning, focus::FocusCriterion};

const CHOICES: [(FocusCriterion, &str); 2] = [
    (FocusCriterion::Rms, "Minimum RMS"),
    (FocusCriterion::Paraxial, "Paraxial"),
];

pub(in crate::study) struct Focus {
    gaps: [Result<f64, String>; 2],
    selected: Option<usize>,
    warn: bool,
    pub(super) focus: bool,
    pub(super) error: Option<String>,
}

impl Focus {
    pub(super) fn new(current: &Study) -> Self {
        let snapshot = current.snapshot();
        let design = current.design().prescription();
        let gaps = CHOICES.map(|(criterion, _)| {
            let gap = snapshot.focus_gap_m(criterion).map_err(|e| e.to_string())?;
            if gap / design.units.length.metres() == design.surfaces.last().unwrap().gap {
                return Err(format!("Already at {} mm", number(gap * 1e3, 6)));
            }
            Ok(gap)
        });
        let warn = snapshot.report().fields.iter().any(|f| {
            f.lines.iter().any(|l| l.valid_flux < 1.) || probe_warning(&f.lines).is_some()
        });
        Self {
            selected: gaps.iter().position(Result::is_ok),
            gaps,
            warn,
            focus: true,
            error: None,
        }
    }

    pub(super) fn source(&self, current: &Study) -> Source {
        let i = self.selected.expect("submit requires an available focus");
        Source::Focus {
            base: current.snapshot().design().clone(),
            criterion: CHOICES[i].0,
            gap_m: *self.gaps[i].as_ref().unwrap(),
        }
    }

    pub(super) fn content(
        &mut self,
        ui: &mut Ui,
        current: &Study,
        pinned: Option<bool>,
        busy: bool,
    ) -> Action {
        ui.set_width((ui.ctx().content_rect().width() - 56.).clamp(220., 430.));
        let design = current.design();
        let reference = design.imaging().unwrap().reference_line;
        ui.heading("Focus a study copy");
        ui.add(egui::Label::new(display_text(&design.prescription().name, 100)).truncate());
        ui.add_space(6.);
        ui.label(format!(
            "Current gap   {} mm from the rear vertex",
            number(design.gap_m() * 1e3, 6)
        ));
        ui.separator();
        let previous = self.selected;
        let both = self.gaps.iter().all(Result::is_ok);
        if !busy
            && both
            && [Key::ArrowDown, Key::ArrowUp]
                .into_iter()
                .any(|k| pressed(ui.ctx(), k, Modifiers::NONE))
        {
            self.selected = previous.map(|i| 1 - i);
        }
        for (i, (criterion, label)) in CHOICES.into_iter().enumerate() {
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!busy && self.gaps[i].is_ok(), |ui| {
                    ui.radio_value(&mut self.selected, Some(i), label);
                });
                if let Ok(gap) = self.gaps[i] {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.monospace(format!("{} mm", number(gap * 1e3, 6)));
                    });
                }
            });
            ui.indent(i, |ui| {
                match criterion {
                    FocusCriterion::Rms => ui.label("Weighted spot radius across all fields and wavelengths, using the sampled pupil."),
                    FocusCriterion::Paraxial => ui.label(format!(
                        "Back focal length at reference {} · {}",
                        spectral_plot::line_label(design, reference),
                        spectral_plot::wavelength(design, reference),
                    )),
                };
                if let Err(why) = &self.gaps[i] {
                    ui.strong(why);
                }
            });
            ui.add_space(6.);
        }
        if self.selected.is_none() {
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
        if previous != self.selected {
            self.error = None;
            self.focus = true;
            ui.ctx().request_repaint();
        }
        if self.warn {
            ui.strong("Some rays are blocked or unresolved. Refine pupil sampling before relying on this focus.");
        }
        ui.separator();
        ui.label(if pinned.is_some() {
            "Keep the pin and move only the detector in the copy."
        } else {
            "Pin the current study and move only the detector in a copy."
        });
        trial_buttons(
            ui,
            pinned.is_some(),
            busy,
            &mut self.focus,
            self.error.as_deref(),
            both.then_some("↑ ↓   Select focus"),
        )
    }
}
