use super::{Action, Bench, FocusEdit, Untitled, plots::PlotState};
use eframe::egui::{
    self, Align, Button, Color32 as Color, Context, FontId, Key, Layout, Modifiers, RichText, Ui,
    vec2,
};

pub(super) enum HistoryInput {
    Continue,
    Grid { conflict: bool },
    Redraw,
}

const LOCATION: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::ALT), Key::P);
const STUDY: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::I);
const STUDY_LENS: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::ALT), Key::I);
const DOUBLE_RINGS: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::ALT), Key::R);
const NEW: egui::KeyboardShortcut = egui::KeyboardShortcut::new(Modifiers::COMMAND, Key::N);
const NAVY: Color = Color::from_rgb(20, 41, 63);
const MINT: Color = Color::from_rgb(101, 232, 209);
const TEAL: Color = Color::from_rgb(8, 119, 109);
const INK: Color = Color::from_rgb(23, 46, 67);

pub(super) fn pressed(ctx: &Context, wanted: Key, required: Modifiers) -> bool {
    ctx.input(|i| {
        i.events.iter().any(|event| match event {
            egui::Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } => *key == wanted && modifiers.matches_exact(required),
            _ => false,
        })
    })
}

fn beam_label(metres: f64) -> String {
    let mm = metres * 1e3;
    if !mm.is_finite() {
        format!("Beam {metres:.3e} m…")
    } else if (0.001..10000.).contains(&mm) {
        format!("Beam {mm:.3} mm…")
    } else {
        format!("Beam {mm:.3e} mm…")
    }
}

#[test]
fn beam_labels_stay_compact_and_never_round_positive_widths_to_zero() {
    assert_eq!(beam_label(0.01), "Beam 10.000 mm…");
    assert_eq!(beam_label(2.5e-7), "Beam 2.500e-4 mm…");
    assert_eq!(beam_label(1e40), "Beam 1.000e43 mm…");
    assert_eq!(beam_label(f64::MAX), "Beam 1.798e308 m…");
}

pub(super) fn card(ui: &Ui) -> egui::Frame {
    egui::Frame::new()
        .fill(ui.visuals().panel_fill)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(9)
        .inner_margin(13)
}

// Reserve the line now, then populate it after both detector controls have
// handled input. The status and target gap are live even during a long drag.
fn reserve_row(ui: &mut Ui) -> Ui {
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), ui.spacing().interact_size.y));
    ui.new_child(egui::UiBuilder::new().max_rect(rect))
}

struct DetectorRows {
    readout: Ui,
    controls: Ui,
}

impl Bench {
    pub(super) fn theme(&self, ctx: &Context) {
        let mut v = if self.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        v.panel_fill = if self.dark {
            Color::from_rgb(23, 41, 58)
        } else {
            Color::WHITE
        };
        v.widgets.noninteractive.fg_stroke.color = if self.dark {
            Color::from_rgb(224, 236, 245)
        } else {
            INK
        };
        v.widgets.noninteractive.bg_stroke.color = if self.dark {
            Color::from_rgb(58, 78, 94)
        } else {
            Color::from_rgb(208, 221, 231)
        };
        v.widgets.inactive.weak_bg_fill = if self.dark {
            Color::from_rgb(38, 61, 80)
        } else {
            Color::from_rgb(236, 242, 247)
        };
        v.widgets.inactive.fg_stroke.color = v.widgets.noninteractive.fg_stroke.color;
        v.selection.bg_fill = if self.dark {
            Color::from_rgb(36, 79, 101)
        } else {
            Color::from_rgb(194, 225, 244)
        };
        v.selection.stroke.color = if self.dark {
            MINT
        } else {
            Color::from_rgb(6, 94, 86)
        };
        v.error_fg_color = if self.dark {
            Color::from_rgb(255, 158, 143)
        } else {
            Color::from_rgb(172, 43, 27)
        };
        // Keep the insertion point visible without scheduling idle redraws.
        v.text_cursor.blink = false;
        // The toolbar owns the appearance. Keep the chosen palette,
        // spacing and caret across desktop theme changes.
        ctx.set_theme(if self.dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        });
        ctx.set_visuals(v);
        ctx.style_mut(|s| {
            s.spacing.item_spacing = vec2(7., 7.);
            s.spacing.button_padding = vec2(11., 5.);
            s.spacing.interact_size.y = 27.;
            s.text_styles
                .insert(egui::TextStyle::Heading, FontId::proportional(20.));
            s.text_styles
                .insert(egui::TextStyle::Body, FontId::proportional(14.));
            s.text_styles
                .insert(egui::TextStyle::Button, FontId::proportional(14.));
        });
    }

    fn history(&mut self, redo: bool) {
        if self.table.editing() || self.editor.has_draft() {
            return;
        }
        let result = if redo {
            self.editor.redo()
        } else {
            self.editor.undo()
        };
        if let Err(e) = result {
            self.message(e.to_string(), true);
        }
    }

    fn double_rings(&mut self) {
        if self.blocked()
            || self.preview.is_some()
            || self.table.editing()
            || self.editor.has_draft()
        {
            return;
        }
        match self.editor.double_rings() {
            Ok(true) => {
                self.message("", false);
                self.refined = Some(self.editor.design().revision());
                self.submit();
            }
            Ok(false) => {}
            Err(e) => self.message(e.to_string(), true),
        }
    }

    fn refinement_status(&self, ui: &mut Ui) {
        if self.refined != Some(self.editor.design().revision()) || !self.grid_traced() {
            return;
        }
        let a = self.editor.design().prescription().analysis;
        let result = format!(
            "{} rings × {} azimuths   ·   Detector unchanged",
            a.rings, a.azimuths
        );
        let response = ui.label(RichText::new(&result).size(13.));
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_live(egui::accesskit::Live::Polite);
            #[cfg(target_os = "macos")]
            node.set_value(result);
        });
    }

    fn ring_button(&self, ui: &mut Ui) -> bool {
        let a = self.editor.design().prescription().analysis;
        let rays = a.rings * a.azimuths;
        let action = if rays > meridian_core::spot::MAX_SAMPLES / 2 {
            "Doubling would exceed the limit of 1,048,576 rays.".to_owned()
        } else {
            format!(
                "Double to {} rings and {} rays. Keep the detector in place.",
                2 * a.rings,
                2 * rays
            )
        };
        let hint = format!("{action} ({})", ui.ctx().format_shortcut(&DOUBLE_RINGS));
        let button = ui
            .add_enabled(
                !self.editor.has_draft() && !self.table.editing(),
                Button::new("2× rings"),
            )
            .on_hover_text(&hint);
        ui.ctx().accesskit_node_builder(button.id, |node| {
            node.set_label("Double pupil rings");
            node.set_description(hint);
        });
        button.clicked()
    }

    fn best(&self) -> Option<f64> {
        if !self.current()
            || self.editor.has_draft()
            || self.table.editing()
            || self.editor.design().revision() != self.requested
        {
            return None;
        }
        self.display
            .as_ref()?
            .frame
            .report
            .spot
            .best
            .map(|b| b.gap_m * 1000.)
    }

    fn paraxial(&self) -> Result<f64, &str> {
        if self.preview.is_some() || self.table.editing() || self.editor.has_draft() {
            return Err("Finish the current edit before changing focus");
        }
        if self.blocked()
            || self.ignore_pointer
            || !self.current()
            || self.editor.design().revision() != self.requested
        {
            return Err("A current CPU result is required for paraxial focus");
        }
        let display = self.display.as_ref().unwrap();
        let gap = display
            .paraxial_gap_m
            .as_ref()
            .copied()
            .map_err(|e| e.message.as_str())?;
        // SI can represent detector positions beyond this plot's mm range.
        // Check the actual position after conversion through the document unit.
        let unit = display.design.prescription().units.length.metres();
        let stored = gap / unit * unit;
        if !((display.design.rear_z_m() + stored) * 1e3).is_finite() {
            return Err("Paraxial focus is outside the layout's millimetre range");
        }
        Ok(gap)
    }

    fn set_paraxial(&mut self) {
        if let Err(reason) = self.paraxial() {
            self.message(reason.to_owned(), true);
            return;
        }
        // Recalculate from the current document on activation. Never commit
        // a rounded display value or a result from the previous document.
        match self.editor.set_paraxial_focus() {
            Ok(true) => {
                self.announced_gap = Some(self.editor.design().revision());
                self.message("", false);
                self.submit();
            }
            Ok(false) => self.message("The detector is already at paraxial focus", false),
            Err(e) => self.message(e.to_string(), true),
        }
    }

    fn surface_ids(&self) -> impl Iterator<Item = &str> {
        self.editor
            .design()
            .prescription()
            .surfaces
            .iter()
            .map(|s| s.id.as_str())
    }

    // consume_key removes every matching press, and checking Save first
    // can write the model from before a queued Undo. Deliver each leading
    // history or Copy command once, leaving later input to its own control.
    pub(super) fn history_commands(&mut self, ctx: &Context, queued_save: bool) -> HistoryInput {
        use egui::Event;
        if self.blocked()
            || self.preview.is_some()
            || self.table.editing()
            || self.editor.has_draft()
        {
            return HistoryInput::Continue;
        }
        let history = |event: &Event| match event {
            Event::Key {
                key: key @ (Key::Z | Key::Y),
                pressed: true,
                modifiers,
                ..
            } if modifiers.command && !modifiers.alt => Some(*key == Key::Y || modifiers.shift),
            _ => None,
        };
        let transfer = |event: &Event| {
            matches!(
                event,
                Event::PointerButton { pressed: false, .. } | Event::AccessKitActionRequest(_)
            )
        };
        let Some(mut events) = ctx.input_mut(|i| {
            (i.focused
                && i.events
                    .iter()
                    .any(|e| history(e).is_some() || matches!(e, Event::Copy)))
            .then(|| std::mem::take(&mut i.events))
        }) else {
            return HistoryInput::Continue;
        };
        let rows = events
            .iter()
            .any(transfer)
            .then(|| self.surface_ids().map(str::to_owned).collect::<Vec<_>>());
        let mut leading = true;
        let mut lost_cell = false;
        events.retain(|event| {
            if !leading {
                return true;
            }
            if let Some(redo) = history(event) {
                let anchor = self
                    .table
                    .selected_surface
                    .and_then(|row| self.surface_ids().nth(row))
                    .map(str::to_owned);
                if self.table.cell_command(ctx, &mut self.editor, event) {
                    lost_cell |= anchor.is_some_and(|id| !self.surface_ids().any(|s| s == id));
                } else {
                    self.history(redo);
                }
                return false;
            }
            match event {
                Event::Copy => {
                    return !lost_cell && !self.table.cell_command(ctx, &mut self.editor, event);
                }
                Event::Key {
                    key:
                        Key::ArrowUp
                        | Key::ArrowDown
                        | Key::ArrowLeft
                        | Key::ArrowRight
                        | Key::Home
                        | Key::End
                        | Key::Tab,
                    pressed: true,
                    ..
                } => {
                    if self.table.cell_command(ctx, &mut self.editor, event) {
                        return false;
                    }
                    // An unclaimed Tab moves focus to a different control.
                    leading = !matches!(event, Event::Key { key: Key::Tab, .. });
                }
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    use egui::Key::*;
                    // A non-editing shortcut such as Select All in a bare
                    // cell cannot fence off Undo and let Save overtake it.
                    leading = !(matches!(key, Enter | F2 | Escape | Space)
                        || modifiers.command && matches!(key, D | N | I | O | S | B | P | F));
                }
                Event::Cut
                | Event::Paste(_)
                | Event::Text(_)
                | Event::Ime(egui::ImeEvent::Commit(_) | egui::ImeEvent::Preedit(_)) => {
                    leading = false
                }
                _ if transfer(event) => leading = false,
                _ => {}
            }
            true
        });
        // Coordinates refer to the old order. A replacement edit also
        // cannot safely fall through to a removed cell's neighbour.
        let orphan_edit = lost_cell
            && events.iter().any(|e| {
                matches!(
                    e,
                    Event::Paste(_)
                        | Event::Text(_)
                        | Event::Cut
                        | Event::Ime(egui::ImeEvent::Commit(_))
                        | Event::Key {
                            key: Key::Enter | Key::F2,
                            pressed: true,
                            ..
                        }
                )
            });
        if orphan_edit
            || rows.is_some_and(|old| old.iter().map(String::as_str).ne(self.surface_ids()))
        {
            return HistoryInput::Redraw;
        }
        // A later shortcut cannot jump ahead of a history key belonging
        // to the next control (e.g. after a click).
        // When a Save is pending, compare it directly to unresolved
        // history. Another command (even Select All) cannot let Save
        // overtake Undo or identify the intended document.
        let mut grid_first = false;
        let mut conflict = false;
        for event in &events {
            if let Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
                && modifiers.command
            {
                if *key == Key::S {
                    break;
                }
                if history(event).is_some() {
                    grid_first = true;
                } else {
                    conflict = true;
                }
                if !queued_save {
                    break;
                }
            }
        }
        ctx.input_mut(|i| i.events = events);
        if grid_first {
            HistoryInput::Grid { conflict }
        } else {
            HistoryInput::Continue
        }
    }

    pub(super) fn shortcuts(&mut self, ctx: &Context) {
        if self.blocked() || self.preview.is_some() || !ctx.input(|i| i.focused) {
            return;
        }
        let hit = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
        let cmd = Modifiers::COMMAND;
        let shift = cmd | Modifiers::SHIFT;
        let alt = cmd | Modifiers::ALT;
        if hit(alt, Key::D) {
            self.dark = !self.dark;
            self.theme(ctx);
        } else if pressed(ctx, NEW.logical_key, NEW.modifiers) {
            self.ask(ctx, Action::New);
        } else if pressed(ctx, STUDY.logical_key, STUDY.modifiers) && !Self::queued_edit(ctx) {
            self.open_study(ctx);
        } else if pressed(ctx, STUDY_LENS.logical_key, STUDY_LENS.modifiers)
            && !Self::queued_edit(ctx)
        {
            self.study_lens(ctx);
        } else if hit(alt, Key::O) {
            self.ask(ctx, Action::Open(true));
        } else if hit(cmd, Key::O) {
            self.ask(ctx, Action::Open(false));
        } else if hit(alt, Key::S) {
            self.keyboard_save(ctx, true, true);
        } else if hit(shift, Key::S) {
            self.keyboard_save(ctx, true, false);
        } else if hit(cmd, Key::S) {
            self.keyboard_save(ctx, false, false);
        } else if !self.table.editing() && !self.editor.has_draft() {
            if pressed(ctx, LOCATION.logical_key, LOCATION.modifiers)
                && !Self::queued_edit(ctx)
                && ctx.input_mut(|i| i.consume_shortcut(&LOCATION))
            {
                self.dialogs.location(ctx, self.files.path());
                self.table.remember_save_cell(ctx, &self.editor);
            } else if pressed(ctx, DOUBLE_RINGS.logical_key, DOUBLE_RINGS.modifiers)
                && !Self::queued_edit(ctx)
                && ctx.input_mut(|i| i.consume_shortcut(&DOUBLE_RINGS))
            {
                self.double_rings();
            } else if pressed(ctx, Key::T, shift) && !Self::queued_edit(ctx) {
                self.begin_sweep(ctx);
            } else if hit(shift, Key::B) {
                self.begin_beam(ctx);
            } else if pressed(ctx, Key::P, shift) && !Self::queued_edit(ctx) {
                self.set_paraxial();
            } else if hit(shift, Key::F)
                && !Self::queued_edit(ctx)
                && let Some(gap) = self.best()
            {
                self.focus(FocusEdit::Commit(gap));
            }
        }
    }

    fn header(&mut self, ctx: &Context, narrow: bool, skip_actions: bool) {
        // A cancelled draft can leave the revision unchanged. Retire
        // the save confirmation the first time we show Unsaved.
        let dirty = self.dirty();
        if dirty && self.save_confirmation {
            self.message("", false);
        }
        egui::TopBottomPanel::top("title")
            .frame(
                egui::Frame::new()
                    .fill(NAVY)
                    .inner_margin(egui::Margin::symmetric(17, 9)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(32., 31.), egui::Sense::hover());
                    let p = ui.painter();
                    let c = r.center();
                    for side in [-1., 1.] {
                        let points = (0..=24)
                            .map(|i| {
                                let t = i as f32 / 12. - 1.;
                                c + vec2(side * (1. - t * t) * 6.4, 13. * t)
                            })
                            .collect();
                        p.add(egui::Shape::line(points, (1.7, MINT)));
                        for y in [-5., 5.] {
                            p.line_segment(
                                [
                                    c + vec2(8. * side, y),
                                    c + vec2(15. * side, if side > 0. { y * 0.45 } else { y }),
                                ],
                                (1.5, MINT),
                            );
                        }
                    }
                    ui.label(
                        RichText::new("Meridian Optics")
                            .color(Color::WHITE)
                            .size(20.),
                    );
                    if !narrow {
                        ui.add_space(14.);
                        ui.label(RichText::new("/").color(Color::LIGHT_GRAY));
                        let path = self
                            .files
                            .path()
                            .and_then(|p| p.file_name())
                            .map(|n| n.to_string_lossy());
                        let title = path.as_deref().unwrap_or(match self.untitled {
                            Untitled::Recovered => "Recovered copy",
                            Untitled::Starter => "Untitled",
                            Untitled::Example => "Singlet example",
                        });
                        ui.add_sized(
                            [260., 26.],
                            egui::Label::new(RichText::new(title).size(15.).color(Color::WHITE))
                                .truncate(),
                        )
                        .on_hover_text(title);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                Button::new(
                                    RichText::new(if self.dark { "Light" } else { "Dark" })
                                        .color(Color::WHITE),
                                )
                                .fill(Color::from_rgb(42, 68, 90)),
                            )
                            .on_hover_text("Switch theme")
                            .clicked()
                        {
                            self.dark = !self.dark;
                            self.theme(ctx);
                        }
                        ui.label(
                            RichText::new(if dirty {
                                "Unsaved"
                            } else if self.files.path().is_some() {
                                "Saved"
                            } else if self.untitled == Untitled::Starter {
                                "New"
                            } else {
                                "Example"
                            })
                            .color(MINT),
                        );
                    });
                });
            });
        egui::TopBottomPanel::top("actions")
            .frame(
                egui::Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(egui::Margin::symmetric(15, 7)),
            )
            .show(ctx, |ui| {
                if skip_actions {
                    ui.disable();
                }
                ui.add_enabled_ui(!self.blocked() && self.preview.is_none(), |ui| {
                    ui.horizontal(|ui| {
                        if ui.available_width() < 535. {
                            ui.spacing_mut().button_padding.x = 6.;
                        }
                        ui.menu_button("File", |ui| {
                            if ui
                                .add(Button::new("New").shortcut_text(ctx.format_shortcut(&NEW)))
                                .clicked()
                            {
                                ui.close();
                                self.ask(ctx, Action::New);
                            }
                            if ui.button("Open project…").clicked() {
                                ui.close();
                                self.ask(ctx, Action::Open(false));
                            }
                            if ui
                                .add_enabled(
                                    !self.table.editing() && !self.editor.has_draft(),
                                    Button::new("Crown and achromat examples")
                                        .shortcut_text(ctx.format_shortcut(&STUDY)),
                                )
                                .on_hover_text("Start with the crown singlet. Pin it and choose Achromat to compare, or use Open to inspect a saved study.")
                                .clicked()
                            {
                                ui.close();
                                self.open_study(ctx);
                            }
                            if ui
                                .add_enabled(
                                    !self.table.editing() && !self.editor.has_draft(),
                                    Button::new("Study this lens")
                                        .shortcut_text(ctx.format_shortcut(&STUDY_LENS)),
                                )
                                .on_hover_text("Check a read-only study copy at the current detector without saving")
                                .clicked()
                            {
                                ui.close();
                                self.study_lens(ctx);
                            }
                            if ui.button("Save as…").clicked() {
                                ui.close();
                                self.save(ctx, true, false);
                            }
                            if ui.button("Open by path…").clicked() {
                                ui.close();
                                self.ask(ctx, Action::Open(true));
                            }
                            if ui.button("Save as by path…").clicked() {
                                ui.close();
                                self.save(ctx, true, true);
                            }
                            if ui
                                .add_enabled(
                                    self.files.path().is_some()
                                        && !self.editor.has_draft()
                                        && !self.table.editing(),
                                    Button::new("Save recovery copy"),
                                )
                                .clicked()
                            {
                                ui.close();
                                self.files.recover(ctx, self.editor.design());
                            }
                            if let Some(r) = &mut self.recovery
                                && ui.button("Recover a session…").clicked()
                            {
                                ui.close();
                                r.scan();
                            }
                            ui.separator();
                            if ui.button("Reset to singlet example").clicked() {
                                ui.close();
                                self.ask(ctx, Action::Reset);
                            }
                            if ui.add_enabled(
                                !self.editor.has_draft() && !self.table.editing(),
                                Button::new("Show project path").shortcut_text(ctx.format_shortcut(&LOCATION)),
                            ).clicked() {
                                ui.close();
                                self.dialogs.location(ctx, self.files.path());
                            }
                            if ui.add_enabled(!self.table.editing() && !self.editor.has_draft(),
                                Button::new("Design studio…").shortcut_text(ctx.format_shortcut(&egui::KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::D)))
                            ).clicked() {
                                ui.close();
                                self.enter_studio(ctx);
                            }
                            if let Some(report) = self.files.report() {
                                ui.separator();
                                ui.set_min_width(260.);
                                ui.label("Last file error");
                                ui.monospace(&report);
                                if ui.button("Copy file report").clicked() {
                                    ctx.copy_text(report);
                                    ui.close();
                                }
                            }
                        });
                        if !narrow && ui.button("Open").clicked() {
                            self.ask(ctx, Action::Open(false));
                        }
                        if ui.button("Save").clicked() {
                            self.save(ctx, false, false);
                        }
                        ui.separator();
                        if ui
                            .add_enabled(
                                self.editor.can_undo() && !self.table.editing(),
                                Button::new("Undo"),
                            )
                            .clicked()
                        {
                            self.history(false);
                        }
                        if ui
                            .add_enabled(
                                self.editor.can_redo() && !self.table.editing(),
                                Button::new("Redo"),
                            )
                            .clicked()
                        {
                            self.history(true);
                        }
                        if narrow {
                            ui.separator();
                            if ui
                                .selectable_value(&mut self.show_plots, false, "Lens")
                                .changed()
                            {
                                self.table.return_to_lens();
                            }
                            ui.selectable_value(&mut self.show_plots, true, "Plots");
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let d = self.editor.design();
                            let name = if narrow {
                                "Beam…".to_owned()
                            } else {
                                beam_label(d.beam_diameter_m())
                            };
                            let edit = ui
                                .add_enabled(
                                    !self.editor.has_draft() && !self.table.editing(),
                                    Button::new(name),
                                )
                                .on_hover_text(
                                    "Edit incident beam diameter (Command/Control + Shift + B)",
                                )
                                .clicked();
                            let refine = self.ring_button(ui);
                            if !narrow {
                                ui.label(format!(
                                    "{} rays    ·    {:.3} nm",
                                    d.prescription().analysis.rings
                                        * d.prescription().analysis.azimuths,
                                    d.wavelengths()[0].value * 1e9
                                ));
                            }
                            if edit {
                                self.begin_beam(ctx);
                            } else if refine && !Self::queued_text(ctx) {
                                self.double_rings();
                            }
                        });
                    });
                });
            });
    }

    fn footer(&mut self, ctx: &Context) -> Ui {
        egui::TopBottomPanel::bottom("status")
            .frame(
                egui::Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(egui::Margin::symmetric(15, 5)),
            )
            .show(ctx, |ui| {
                let warning = self.warning_color();

                if let Some(err) = self.recovery_warning() {
                    err.show(ui, warning);
                }
                // A new drag can start while the previous aperture's plot
                // is still visible. Wait for the requested preview itself.
                let preview_ready = self.preview.is_some() && self.current();
                if (self.grid_traced() || preview_ready) && let Some(d) = &self.display {
                    if let Some(message) = d.frame.report.sampling_warning() {
                        ui.colored_label(warning, RichText::new(message).size(13.).strong());
                    } else if let Some(revision) = self.plots.single_ring_pin() {
                        let text = format!("Pinned revision {revision} uses only one sampled radius. Check focus with more rings.");
                        ui.colored_label(warning, RichText::new(text).size(13.).strong());
                    }
                }
                if !self.notice.is_empty() || self.failed.is_some() {
                    let message = match &self.failed {
                        Some(reason) if self.error && !self.notice.is_empty() => {
                            format!("{}  ·  {reason}", self.notice)
                        }
                        Some(reason) => reason.clone(),
                        None => self.notice.clone(),
                    };
                    ui.horizontal(|ui| {
                        let color = if self.error || self.failed.is_some() {
                            warning
                        } else {
                            ui.visuals().text_color()
                        };
                        ui.add_sized(
                            [ui.available_width() - 60., 23.],
                            egui::Label::new(RichText::new(&message).color(color)).truncate(),
                        )
                        .on_hover_text(message);
                        if self.failed.is_none() && ui.small_button("Hide").clicked() {
                            self.message("", false);
                        }
                    });
                }
                if Self::narrow(ctx) {
                    self.refinement_status(ui);
                }
                let row = reserve_row(ui);
                // A completed trace can add a sampling warning above the
                // readout. The bottom panel starts with its previous height.
                if row.max_rect().bottom() > ctx.content_rect().bottom() {
                    ctx.request_discard("Fit the result and its sampling warning");
                }
                row
            })
            .inner
    }

    fn warning_color(&self) -> Color {
        if self.dark {
            Color::from_rgb(255, 182, 137)
        } else {
            Color::from_rgb(165, 61, 25)
        }
    }

    // A completed preview belongs to the drag, not the committed grid.
    fn grid_traced(&self) -> bool {
        self.current()
            && self.editor.design().revision() == self.requested
            && !self.editor.has_draft()
            && !self.table.editing()
            && self.beam.is_none()
    }

    fn status(&mut self, ui: &mut Ui, narrow: bool) {
        let warning = self.warning_color();
        ui.horizontal(|ui| {
            let good = if self.dark { MINT } else { TEAL };
            let (label, alert) = if self.recovery.as_ref().is_some_and(|r| r.loading) {
                ("Restoring a copy…", true)
            } else if self.files.busy() {
                ("File operation…", true)
            } else if self.display.is_none() {
                let state = if self.cancelled {
                    "Cancelled  ·  no plots"
                } else if self.failed.is_some() {
                    "Failed  ·  no plots"
                } else {
                    "Tracing…"
                };
                (state, true)
            } else if self.table.editing() || self.beam.is_some() {
                ("Draft  ·  previous plots", true)
            } else if self.cancelled {
                ("Cancelled  ·  previous plots", true)
            } else if self.failed.is_some() {
                ("Failed  ·  previous plots", true)
            } else if !self.current() {
                ("Tracing  ·  previous plots", true)
            } else if self.preview.is_some() {
                ("Preview", true)
            } else {
                ("CPU  ·  f64", false)
            };
            ui.colored_label(
                if alert { warning } else { good },
                RichText::new(label).strong(),
            );
            if self.worker.is_busy() {
                if ui.small_button("Cancel").clicked() {
                    self.worker.cancel();
                    self.cancelled = true;
                }
            } else if (self.cancelled || self.failed.is_some())
                && ui.small_button("Retry").clicked()
            {
                if self.preview.is_some() {
                    self.focus(FocusEdit::Cancel);
                } else {
                    self.submit();
                }
            }
            if let Some(d) = &self.display {
                if !self.grid_traced() {
                    let pair = format!(
                        "Lens revision {}  ·  Plot revision {}",
                        self.editor.design().revision(),
                        d.design.revision()
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(&pair)
                                .size(if narrow { 12. } else { 14. })
                                .color(warning),
                        )
                        .truncate(),
                    )
                    .on_hover_text(pair);
                    // In compact windows keep the displayed RMS if it fits
                    // beside the revision pair. Never wrap or hide the pair.
                    if narrow {
                        if let Some(spot) = d.frame.report.spot.current {
                            let text = format!(
                                "RMS {} µm",
                                super::plots::concise(spot.rms_radius_m * 1e6, 3)
                            );
                            let font = egui::TextStyle::Monospace.resolve(ui.style());
                            let width = ui
                                .painter()
                                .layout_no_wrap(text.clone(), font, warning)
                                .size()
                                .x;
                            if width + 4. <= ui.available_width() {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.monospace(text).on_hover_text("RMS of the shown trace");
                                });
                            }
                        }
                        return;
                    }
                }
                // Reuse the wide status line so refinement leaves room
                // for the through-focus curve above it.
                if !narrow {
                    self.refinement_status(ui);
                }
                let s = &d.frame.report.spot;
                let count = d.frame.exits.results.len();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(current) = s.current {
                        ui.monospace(format!(
                            "RMS {} µm",
                            super::plots::concise(current.rms_radius_m * 1e6, 3)
                        ));
                    } else {
                        ui.colored_label(warning, "No rays reached the detector");
                    }
                    if !narrow || !alert {
                        ui.separator();
                        ui.colored_label(
                            if s.transmitted < count {
                                warning
                            } else {
                                ui.visuals().text_color()
                            },
                            format!("{} / {} rays", s.transmitted, count),
                        );
                    }
                    if !narrow {
                        ui.separator();
                        ui.label(format!("Revision {}", d.design.revision()));
                    }
                });
            }
        });
    }

    fn begin_sweep(&mut self, ctx: &Context) {
        if self.blocked() || self.preview.is_some() || !self.grid_traced() {
            return;
        }
        match super::focus_curve::Sweep::new(ctx, self.display.as_ref().unwrap()) {
            Ok(sweep) => {
                self.sweep = Some(sweep);
                ctx.request_repaint();
            }
            Err(message) => self.message(message, true),
        }
    }

    fn focus_panel(&mut self, ui: &mut Ui) -> DetectorRows {
        const GAP: &str = "Gap from the last surface vertex";
        // At short heights, put the legend beside the heading and skip
        // the divider. Preserve every control and its hit target.
        let compact = ui.available_height() < 148.;
        let lines = 4. * ui.spacing().interact_size.y;
        let (content, gaps) = if compact {
            (lines, 3.)
        } else {
            (lines + 22., 5.)
        };
        ui.spacing_mut().item_spacing.y = ((ui.available_height() - content) / gaps).clamp(2., 7.);
        let best = self.best();
        let accent = if self.dark { MINT } else { TEAL };
        ui.horizontal(|ui| {
            ui.heading("Detector");
            if compact {
                ui.label("Rear gap").on_hover_text(GAP);
                ui.spacing_mut().button_padding.x = 6.;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let apply = Button::new(RichText::new("Best RMS").color(Color::WHITE)).fill(TEAL);
                if ui
                    .add_enabled(best.is_some(), apply)
                    .on_hover_text("Move the detector to the predicted minimum RMS radius\nCommand/Control + Shift + F")
                    .clicked()
                    && let Some(gap) = best
                {
                    self.focus(FocusEdit::Commit(gap));
                }
                let target = self.paraxial();
                let tooltip = match target {
                    Ok(m) => format!("Set the gap to the paraxial back focal distance ({m} m)\nCommand/Control + Shift + P"),
                    Err(reason) => reason.to_owned(),
                };
                if ui.add_enabled(target.is_ok(), Button::new("Paraxial"))
                    .on_hover_text(&tooltip).on_disabled_hover_text(tooltip).clicked()
                {
                    self.set_paraxial();
                }
                if ui.add_enabled(self.grid_traced() && self.preview.is_none(), Button::new("Sweep…"))
                    .on_hover_text("Inspect through focus over your own range of gaps\nCommand/Control + Shift + T")
                    .on_disabled_hover_text("Finish the edit and wait for a current result")
                    .clicked()
                {
                    self.begin_sweep(ui.ctx());
                }
            });
        });
        if !compact {
            ui.label(GAP);
        }
        let rows = DetectorRows {
            readout: reserve_row(ui),
            controls: reserve_row(ui),
        };
        if let Some(d) = &self.display {
            let s = &d.frame.report.spot;
            if !compact {
                ui.separator();
            }
            ui.horizontal(|ui| {
                if !self.grid_traced() {
                    ui.colored_label(self.warning_color(), super::plots::shown_gap(&d.design));
                    return;
                }
                let full = s.total_flux;
                let accepted = 100. * s.valid_flux / full;
                let color = if s.transmitted < d.frame.exits.results.len() {
                    if self.dark {
                        Color::LIGHT_RED
                    } else {
                        Color::from_rgb(169, 64, 24)
                    }
                } else {
                    accent
                };
                ui.label("Transmission");
                ui.label(
                    RichText::new(format!("{accepted:.2}%"))
                        .monospace()
                        .color(color),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(b) = s.best {
                        let prediction = format!(
                            "Min RMS {} µm at {} mm",
                            super::plots::concise(b.rms_radius_m * 1e6, 3),
                            super::plots::concise(b.gap_m * 1e3, 6),
                        );
                        ui.add(egui::Label::new(RichText::new(&prediction).size(13.)).truncate())
                            .on_hover_text(format!(
                                "Predicted for the current pupil\n{prediction}"
                            ));
                    } else {
                        ui.label("No valid minimum");
                    }
                });
            });
        }
        rows
    }

    fn gap_controls(&mut self, ui: &mut Ui) {
        let can_edit = !self.table.editing();
        let value = self.detector_gap_mm();
        ui.add_enabled_ui(can_edit, |ui| {
            let span = (self.focus_origin * 0.055).max(1.);
            let center = self.focus_origin;
            let lo = (center - span).min(value).max(1e-8);
            let hi = (center + span).max(value);
            let mut gap = value;
            ui.horizontal(|ui| {
                if ui
                    .button("−")
                    .on_hover_text("Decrease gap by 1 µm")
                    .clicked()
                {
                    self.focus(FocusEdit::Commit(value - 0.001));
                }
                ui.spacing_mut().slider_width = (ui.available_width() - 45.).max(120.);
                let drag = ui.add(
                    egui::Slider::new(&mut gap, lo..=hi)
                        .show_value(false)
                        .smart_aim(false)
                        .clamping(egui::SliderClamping::Edits),
                );
                if (drag.drag_stopped() && self.preview.is_some())
                    || (drag.changed() && !drag.dragged())
                {
                    self.focus(FocusEdit::Commit(gap));
                } else if drag.changed() {
                    self.focus(FocusEdit::Preview(gap));
                }
                if ui
                    .button("+")
                    .on_hover_text("Increase gap by 1 µm")
                    .clicked()
                {
                    self.focus(FocusEdit::Commit(value + 0.001));
                }
            });
        });
    }

    fn detector_gap_mm(&self) -> f64 {
        self.preview
            .unwrap_or_else(|| self.editor.design().gap_m() * 1e3)
    }

    fn gap_labels(&self, ui: &mut Ui) {
        let value = self.detector_gap_mm();
        let accent = if self.dark { MINT } else { TEAL };
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{value:.6} mm"))
                    .monospace()
                    .size(20.)
                    .color(accent),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.monospace(format!("{:+.4} mm from open", value - self.focus_origin));
            });
        });
    }

    fn left(&mut self, ui: &mut Ui) -> DetectorRows {
        let prev = self.table.selected_surface;
        // Keep the usual 216 pt detector allowance in tall windows. In
        // short ones, reserve four lines, three gaps, padding and the gutter.
        let available = ui.available_height();
        let limit = available - 134.;
        let frame = card(ui);
        let tight = frame.inner_margin(egui::Margin::symmetric(13, 5));
        let pair = self.table.height_for_pair() + frame.total_margin().sum().y;
        let frame = if limit < pair { tight } else { frame };
        let height = (available - 216.).max(pair).min(limit);
        frame.show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let inner = (height - frame.total_margin().sum().y).max(180.);
            ui.allocate_ui(vec2(ui.available_width(), inner), |ui| {
                self.table.show(ui, &mut self.editor);
            });
        });
        if self.table.selected_surface != prev
            && self
                .display
                .as_ref()
                .is_some_and(|d| d.design.revision() == self.editor.design().revision())
        {
            self.plots.selected_ray = None;
        }
        let detector = if ui.available_height() < 158. {
            tight
        } else {
            card(ui)
        }
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            self.focus_panel(ui)
        })
        .inner;
        if ui.available_height() >= 181. && self.display.is_some() {
            let enabled = self.grid_traced();
            let d = self.display.as_ref().unwrap();
            let choice = card(ui)
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.add_enabled_ui(enabled, |ui| d.curve.show(ui, &d.design, &d.frame))
                        .inner
                })
                .inner;
            if enabled && let Some(mm) = choice {
                self.focus(FocusEdit::Commit(mm));
            }
        }
        detector
    }

    fn right(&mut self, ui: &mut Ui) {
        if let Some(d) = &self.display {
            // Previous plots remain inspectable. Both row numbers and
            // surface IDs can be reused after deleting and inserting rows.
            let linked = d.design.revision() == self.editor.design().revision();
            // Ignore the press itself while a previous result is visible.
            // Ignoring edits only until collection could commit its old gap.
            let continuing = self.preview.is_some() && self.plots.dragging_detector();
            let focusable = (linked && self.current() || continuing)
                && !self.table.editing()
                && !self.ignore_pointer
                && !self.blocked();
            self.plots.state = if self.grid_traced() {
                PlotState::Current
            } else if self.current() && (linked || self.preview.is_some()) {
                PlotState::Uncommitted
            } else {
                let action = if self.cancelled || self.failed.is_some() {
                    "Retry below"
                } else {
                    "tracing"
                };
                PlotState::Previous(if self.preview.is_some() {
                    format!("Preview · {action}")
                } else {
                    format!("Lens {} · {action}", self.editor.design().revision())
                })
            };
            self.plots.bind(&d.frame, focusable);
            if linked && (!self.table.editing() || self.plots.selected_ray.is_none()) {
                self.plots.selected_surface = self.table.selected_surface;
            }
            let prev = self.plots.selected_surface;
            let edit = self.plots.show(ui, &d.design, &d.frame, &d.views);
            if let Some(act) = edit {
                self.focus(act);
            }
            if linked && self.plots.selected_surface != prev && !self.table.editing() {
                self.table
                    .select_from_plot(&self.editor, self.plots.selected_surface);
            }
        } else {
            ui.centered_and_justified(|ui| {
                ui.label(if self.worker.is_busy() {
                    "Tracing the pupil…"
                } else {
                    "No result available"
                });
            });
        }
    }

    pub(super) fn narrow(ctx: &Context) -> bool {
        ctx.content_rect().width() < 955.
    }

    pub(super) fn panels(&mut self, ctx: &Context, skip_actions: bool) {
        let narrow = Self::narrow(ctx);
        self.header(ctx, narrow, skip_actions);
        if ((narrow && !self.show_plots) || self.blocked())
            && self.plots.cancel_drag()
            && self.preview.is_some()
        {
            self.ignore_pointer = true;
            self.focus(FocusEdit::Cancel);
        }
        let mut status = self.footer(ctx);
        let mut detector = None;
        let bg = if self.dark {
            Color::from_rgb(16, 27, 40)
        } else {
            Color::from_rgb(237, 242, 246)
        };
        if !narrow {
            egui::SidePanel::left("editor")
                .resizable(true)
                .default_width(488.)
                .width_range(426.0..=(ctx.content_rect().width() - 475.).max(426.))
                .frame(egui::Frame::new().fill(bg).inner_margin(egui::Margin {
                    left: 12,
                    right: 6,
                    top: 12,
                    bottom: 12,
                }))
                .show(ctx, |ui| {
                    if self.blocked() {
                        ui.disable();
                    }
                    detector = Some(self.left(ui));
                });
        }
        // Process the moving control first. A held slider can invalidate
        // a settled preview in this same pass. A held layout handle must
        // instead update the target before the slider thumb is painted.
        let layout_drag = self.plots.dragging_detector();
        if !layout_drag && let Some(rows) = &mut detector {
            self.gap_controls(&mut rows.controls);
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(bg).inner_margin(egui::Margin {
                left: if narrow { 12 } else { 6 },
                right: 12,
                top: 12,
                bottom: 12,
            }))
            .show(ctx, |ui| {
                if self.blocked() {
                    ui.disable();
                }
                if narrow && !self.show_plots {
                    detector = Some(self.left(ui));
                } else {
                    if narrow {
                        self.table.sync_hidden(&self.editor);
                    }
                    self.right(ui);
                }
            });
        if let Some(mut rows) = detector {
            if layout_drag || narrow {
                self.gap_controls(&mut rows.controls);
            }
            self.gap_labels(&mut rows.readout);
        }
        self.status(&mut status, narrow);
        // Keep the status node alive across undo. The focused gap cell
        // announces its own value, so avoid repeating it there.
        let design = self.editor.design();
        let gap_id = super::prescription::detector_gap_id(&self.editor);
        if ctx.memory(|m| m.has_focus(gap_id)) {
            self.announced_gap = None;
        }
        let announce = self.announced_gap == Some(design.revision());
        ctx.accesskit_node_builder(egui::Id::new("detector-gap-status"), |node| {
            node.set_role(egui::accesskit::Role::Status);
            // Read the stored decimal in the same units as the cell. An SI
            // conversion here would turn e.g. 51 mm into 51.00000000000001.
            let gap = design.prescription().surfaces.last().unwrap().gap;
            let unit = super::prescription::units(&self.editor);
            let text = format!("Detector gap {gap} {unit}");
            // AT-SPI announces the label. AccessKit's macOS adapter
            // requires a value to generate its live-region event.
            #[cfg(target_os = "macos")]
            node.set_value(text.clone());
            node.set_label(text);
            if announce {
                node.set_live(egui::accesskit::Live::Polite);
            }
        });
    }

    pub(super) fn confirm_discard(&mut self, ctx: &Context) {
        let Some(action) = self.confirm else {
            return;
        };
        let warning = action.discard_warning();
        let response = egui::Modal::new("discard".into()).show(ctx, |ui| {
            ui.set_width(365.);
            ui.heading("Unsaved changes");
            ui.label("Continuing will discard the current edits. Go back to save a copy first.");
            // A reader can cache a dismissed button. Give each prompt fresh
            // identities, but keep them stable during keyboard navigation.
            ui.push_id(self.confirm_id, |ui| {
                ui.horizontal(|ui| {
                    let keep = ui.button("Keep editing");
                    let discard = ui.button("Discard and continue");
                    for button in [&keep, &discard] {
                        ctx.accesskit_node_builder(button.id, |node| node.set_description(warning));
                    }
                    if std::mem::take(&mut self.focus_keep) {
                        keep.request_focus();
                    }
                    (keep, discard)
                })
                .inner
            })
            .inner
        });
        let (keep, discard) = &response.inner;
        if discard.clicked() {
            self.execute(ctx, action);
        } else if keep.clicked() || response.should_close() {
            self.confirm = None;
            self.table.resume_edit();
            ctx.request_repaint();
        }
    }
}
