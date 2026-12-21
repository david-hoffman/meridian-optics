//! Temporary plotting limits. The modal borrows the completed CPU frame
//! and has no access to any mutation or submission path in the editor.
use super::{Chart, egui};
use crate::Display;
use egui::{Align, Button, Context, Id, Key, Layout, Modifiers, RichText, TextEdit, Ui};

pub(crate) struct Sweep {
    bounds: [String; 2],
    ids: [Id; 2],
    first: bool,
}

fn gap_label(chart: &Chart, mm: f64) -> String {
    let precise = Chart::precision(chart.lo, chart.hi);
    if precise > 7 {
        return chart.gap_text(mm * 1e-3);
    }
    if (0.001..1e5).contains(&mm) {
        format!("{mm:.6}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .into()
    } else {
        format!("{mm:.6e}")
    }
}

fn radius_label(um: f64) -> String {
    if um == 0. || (0.001..1e4).contains(&um) {
        format!("{um:.3}")
    } else {
        format!("{um:.3e}")
    }
}

impl Sweep {
    pub(crate) fn new(ctx: &Context, d: &Display) -> Result<Self, &'static str> {
        let chart = d.curve.chart(&d.design, &d.frame)?;
        let id = Id::new(("through-focus", ctx.cumulative_pass_nr()));
        Ok(Self {
            bounds: Self::automatic(&chart),
            ids: [id.with("near"), id.with("far")],
            first: true,
        })
    }

    fn automatic(chart: &Chart) -> [String; 2] {
        [chart.lo, chart.hi].map(|m| (m * 1e3).to_string())
    }

    fn interval(&self, d: &Display, auto: &Chart) -> Result<Chart, &'static str> {
        if self.bounds.iter().any(|text| text.chars().count() > 128) {
            return Err("Use at most 128 characters for each gap.");
        }
        let [near, far] = self.bounds.each_ref().map(|val| val.trim().parse::<f64>());
        auto.interval(
            &d.design,
            near.map_err(|_| "Enter a near gap in mm.")?,
            far.map_err(|_| "Enter a far gap in mm.")?,
        )
    }

    fn clear_inputs(&self, ctx: &Context) {
        ctx.data_mut(|m| {
            for id in self.ids {
                m.remove::<egui::text_edit::TextEditState>(id);
            }
        });
    }

    fn markers(ui: &mut Ui, chart: &Chart, d: &Display) {
        let spot = &d.frame.report.spot;
        for (name, point) in [("Current", spot.current), ("Best", spot.best)] {
            let Some(point) = point else {
                ui.label("No unique reachable minimum");
                continue;
            };
            let position = if point.gap_m < chart.lo {
                "   ·   below range"
            } else if point.gap_m > chart.hi {
                "   ·   above range"
            } else {
                ""
            };
            ui.label(format!(
                "{name}   {} mm   ·   {} µm{position}",
                gap_label(chart, point.gap_m * 1e3),
                radius_label(point.rms_radius_m * 1e6)
            ));
        }
    }

    fn plot(&mut self, ui: &mut Ui, d: &Display) {
        let Ok(auto) = d.curve.chart(&d.design, &d.frame) else {
            ui.label("No matching detector result");
            return;
        };
        let spectrum = match d.design.wavelengths().len() {
            1 => crate::spectral_plot::wavelength(&d.design, 0),
            n => format!("{n} lines, constant indices"),
        };
        let n = d.frame.report.spot.transmitted;
        ui.label(format!(
            "On axis   ·   {spectrum}   ·   {n} transmitted rays"
        ));
        if let Some(warning) = d.frame.report.sampling_warning() {
            ui.strong(warning);
        }
        ui.add_space(4.);
        ui.columns(2, |cols| {
            for (i, label) in ["Near gap (mm)", "Far gap (mm)"].into_iter().enumerate() {
                let col = &mut cols[i];
                let label = col.label(label);
                let input = col
                    .add(
                        TextEdit::singleline(&mut self.bounds[i])
                            .id(self.ids[i])
                            // Reserve one extra character to reject a truncated paste.
                            .char_limit(129)
                            .desired_width(f32::INFINITY)
                            .return_key(None)
                            .font(egui::TextStyle::Monospace),
                    )
                    .labelled_by(label.id);
                if i == 0 && std::mem::take(&mut self.first) {
                    input.request_focus();
                }
            }
        });
        match self.interval(d, &auto) {
            Ok(chart) => {
                ui.columns(2, |cols| {
                    for (ui, gap) in cols.iter_mut().zip([chart.lo, chart.hi]) {
                        let value = radius_label(chart.fit.um(gap).unwrap());
                        ui.label(RichText::new(format!("RMS radius  {value} µm")).strong());
                    }
                });
                ui.separator();
                chart.draw(ui, &d.design, &d.frame, false);
                Self::markers(ui, &chart, d);
            }
            Err(reason) => {
                ui.colored_label(ui.visuals().error_fg_color, reason);
                // Replace the entire plot, including its readouts. Keep both
                // inputs still while the user corrects an unfinished number.
                ui.separator();
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), 152.),
                    Layout::centered_and_justified(egui::Direction::TopDown),
                    |ui| ui.label("Enter a valid interval to plot RMS radius."),
                );
                let now = gap_label(&auto, d.design.gap_m() * 1e3);
                ui.label(format!("Current gap   {now} mm"));
                ui.label("Use Automatic range to restore the starting limits.");
            }
        }
        ui.separator();
        ui.label(
            RichText::new("Gaps from the last vertex. The detector stays in place.").size(13.),
        );
        ui.add_space(3.);
        if ui.button("Automatic range").clicked() {
            self.bounds = Self::automatic(&auto);
            self.clear_inputs(ui.ctx());
            ui.ctx()
                .request_discard("Restore automatic through-focus limits");
        }
    }

    pub(crate) fn show(&mut self, ctx: &Context, d: &Display) -> bool {
        let mut done = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let frame = egui::Frame::popup(&ctx.style()).inner_margin(14);
        let modal = egui::Modal::new("through-focus".into())
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width((ctx.content_rect().width() - 62.).clamp(330., 575.));
                ui.horizontal(|ui| {
                    ui.heading("Detector sweep");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        done |= ui
                            .add(
                                Button::new(RichText::new("Done").color(egui::Color32::WHITE))
                                    .fill(egui::Color32::from_rgb(8, 119, 109)),
                            )
                            .on_hover_text("Return to the editor (Esc)")
                            .clicked();
                    });
                });
                self.plot(ui, d);
            });
        // egui anchors this frame with the previous pass's width. On a
        // resize the near input can otherwise stay outside the window
        // until the next key or click arrives.
        if (modal.response.rect.center() - ctx.content_rect().center()).length() > 1.5 {
            ctx.request_discard("Recenter through-focus controls");
        }
        if done {
            self.clear_inputs(ctx);
        }
        done
    }
}
