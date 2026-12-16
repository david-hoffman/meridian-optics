//! Edit the incident collimated beam. Surface clear radii are independent.
//! The modal owns its exact text until the user explicitly commits.
use super::{Bench, prescription};
use eframe::egui::{
    self, Context, Id, Key, RichText,
    text::{CCursor, CCursorRange},
};
use meridian_project::{editor::Editor, recovery::MAX_BEAM_BYTES as INPUT_LIMIT};

const TOO_LONG: &str = "Use a shorter diameter. The field allows 4 KiB.";

pub(super) struct Beam {
    pub(super) text: String,
    id: Id,
    first: bool,
    preedit: String,
    error: Option<String>,
}

#[derive(Default)]
struct Input {
    submit: bool,
    cancel: bool,
    ime: bool,
    abort_ime: bool,
    rejected: Option<&'static str>,
}

impl Beam {
    pub(super) fn new(ctx: &Context, editor: &Editor, text: String) -> Self {
        let id = Id::new(("incident-diameter", ctx.cumulative_pass_nr()));
        let mut state = egui::text_edit::TextEditState::default();
        state.cursor.set_char_range(Some(CCursorRange::two(
            CCursor::new(0),
            CCursor::new(text.chars().count()),
        )));
        state.store(ctx, id);
        let error = editor
            .validate_beam_diameter(&text)
            .err()
            .map(|e| e.to_string());
        Self {
            text,
            id,
            first: true,
            preedit: String::new(),
            error,
        }
    }

    // Enter confirms an IME candidate before it can ever submit the field.
    // Preserve event order even when a backend delivers several edits at once.
    fn input(&mut self, ctx: &Context) -> Input {
        use egui::{Event, ImeEvent};
        let mut pass = Input::default();
        if self.first {
            return pass;
        }
        let focused = ctx.memory(|m| m.has_focus(self.id));
        pass.ime = !self.preedit.is_empty();
        let mut remaining = INPUT_LIMIT;
        ctx.input_mut(|i| {
            i.events.retain_mut(|event| {
                // The field can gain focus from a click within this pass.
                // Check every insertion before handing events to TextEdit.
                // Keep unconfirmed candidates out of the saved text and
                // its undo history, even after several edits in one frame.
                if let Event::Ime(ime) = event {
                    pass.ime = true;
                    match ime {
                        ImeEvent::Enabled => return false,
                        ImeEvent::Disabled => {
                            self.preedit.clear();
                            return false;
                        }
                        ImeEvent::Preedit(s) => {
                            if s.len() <= INPUT_LIMIT {
                                self.preedit = std::mem::take(s);
                            } else {
                                pass.rejected = Some(TOO_LONG);
                            }
                            return false;
                        }
                        ImeEvent::Commit(s) => {
                            self.preedit.clear();
                            *event = Event::Text(std::mem::take(s));
                        }
                    }
                }
                // Consume repeats too so an invalid value retains focus.
                if focused
                    && let Event::Key {
                        key: Key::Enter,
                        pressed: true,
                        repeat,
                        ..
                    } = event
                {
                    pass.submit |= !*repeat;
                    return false;
                }
                if matches!(event, Event::Cut | Event::Key { pressed: true, .. }) {
                    pass.submit = false;
                }
                let insertion = match event {
                    Event::Text(s) | Event::Paste(s) => s,
                    _ => return true,
                };
                pass.submit = false;
                if insertion.len() > remaining {
                    pass.rejected = Some(TOO_LONG);
                    return false;
                }
                if insertion.contains(['\r', '\n', '\t']) {
                    pass.rejected = Some("Paste one diameter without tabs or line breaks.");
                    return false;
                }
                remaining -= insertion.len();
                true
            });
            if i.consume_key(egui::Modifiers::NONE, Key::Escape) {
                pass.cancel = !pass.ime;
                pass.abort_ime = true;
            }
        });
        pass
    }

    // The document is disabled throughout the modal. The revision cannot
    // change while the cached validation result is displayed.
    fn show(&mut self, ctx: &Context, editor: &mut Editor) -> bool {
        let unit = prescription::units(editor);
        let mut close = false;
        egui::Modal::new("beam-diameter".into()).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 64.).clamp(220., 380.));
            ui.heading("Incident beam");
            ui.add_space(6.);
            ui.label("The diameter sets the width of the incoming parallel beam. Surface apertures stay fixed.");
            ui.add_space(7.);
            let label = ui.label(RichText::new(format!("Beam diameter ({unit})")).strong());
            let mut pass = self.input(ctx);
            let previous = self.text.clone();
            let input = ui.add(
                egui::TextEdit::singleline(&mut self.text)
                    .id(self.id)
                    .return_key(None)
                    .desired_width(f32::INFINITY)
                    .font(egui::TextStyle::Monospace)
            ).labelled_by(label.id);
            if std::mem::take(&mut self.first) {
                // Request focus only after the accessibility node exists.
                input.request_focus();
            }
            if pass.abort_ime || input.lost_focus() {
                self.preedit.clear();
                if pass.abort_ime && pass.ime {
                    input.request_focus();
                }
            }
            // Check the actual UTF-8 length after replacing any selection.
            if self.text.len() > INPUT_LIMIT {
                self.text = previous;
                pass.rejected = Some(TOO_LONG);
                ctx.request_discard("Reject an overlong beam edit");
            }
            if let Some(message) = pass.rejected {
                self.error = Some(message.into());
            } else if input.changed() {
                self.error = editor.validate_beam_diameter(&self.text).err().map(|e| e.to_string());
            }
            if !self.preedit.is_empty() {
                ui.add(egui::Label::new(format!("Composing  {}", self.preedit)).truncate());
            }
            if let Some(error) = &self.error {
                ui.colored_label(ui.visuals().error_fg_color, error);
                ctx.accesskit_node_builder(input.id, |node| {
                    node.set_invalid(egui::accesskit::Invalid::True);
                    node.set_description(error.clone());
                });
            } else {
                ui.small(format!("Use {unit} or include a unit, for example 0.008 m."));
            }
            ui.add_space(10.);
            ui.horizontal(|ui| {
                pass.submit |= ui.add_enabled(self.error.is_none() && !pass.ime,
                    egui::Button::new("Apply diameter")).clicked();
                pass.cancel |= ui.button("Cancel").clicked();
            });
            if pass.cancel {
                close = true;
            } else if pass.submit && !pass.ime && self.error.is_none() {
                match editor.set_beam_diameter(&self.text) {
                    Ok(_) => close = true,
                    Err(e) => {
                        self.error = Some(e.to_string());
                        input.request_focus();
                    }
                }
            }
        });
        close
    }
}

impl Bench {
    pub(super) fn begin_beam(&mut self, ctx: &Context) {
        if self.blocked()
            || self.preview.is_some()
            || self.editor.has_draft()
            || self.table.editing()
        {
            return;
        }
        self.beam = Some(Beam::new(
            ctx,
            &self.editor,
            self.editor.beam_diameter_text(),
        ));
        ctx.request_repaint();
    }

    pub(super) fn show_beam(&mut self, ctx: &Context) {
        if let Some(field) = &mut self.beam
            && field.show(ctx, &mut self.editor)
        {
            ctx.data_mut(|m| m.remove::<egui::text_edit::TextEditState>(field.id));
            self.beam = None;
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, RawInput};

    fn key(code: Key, modifiers: Modifiers) -> Vec<Event> {
        [true, false]
            .into_iter()
            .map(|pressed| Event::Key {
                key: code,
                physical_key: None,
                modifiers,
                pressed,
                repeat: false,
            })
            .collect()
    }

    fn frame(bench: &mut Bench, ctx: &Context, events: Vec<Event>) {
        let _ = ctx.run(
            RawInput {
                events,
                ..Default::default()
            },
            |ctx| bench.paint(ctx),
        );
    }

    fn open(bench: &mut Bench, ctx: &Context) {
        frame(
            bench,
            ctx,
            key(Key::B, Modifiers::COMMAND | Modifiers::SHIFT),
        );
        frame(bench, ctx, vec![]);
        let beam = bench.beam.as_ref().unwrap();
        assert!(ctx.memory(|m| m.has_focus(beam.id)));
    }

    #[test]
    fn invalid_or_oversized_beam_paste_preserves_the_previous_draft() {
        let ctx = Context::default();
        ctx.enable_accesskit();
        let mut b = Bench::new(&ctx).unwrap();
        frame(&mut b, &ctx, vec![]);
        open(&mut b, &ctx);
        frame(&mut b, &ctx, vec![Event::Paste("25 mm".into())]);
        for rejected in [
            "1".repeat(INPUT_LIMIT + 1),
            "1".repeat(INPUT_LIMIT - 4),
            "2\t3".into(),
            "10\n12".into(),
        ] {
            frame(&mut b, &ctx, vec![Event::Paste(rejected)]);
            frame(&mut b, &ctx, key(Key::Enter, Modifiers::NONE));
            let beam = b.beam.as_ref().unwrap();
            assert_eq!(beam.text, "25 mm");
            assert!(beam.error.is_some());
            assert!(!b.editor.can_undo());
        }
        frame(&mut b, &ctx, key(Key::A, Modifiers::COMMAND));
        frame(&mut b, &ctx, vec![Event::Paste("0.008 m".into())]);
        frame(&mut b, &ctx, key(Key::Enter, Modifiers::NONE));
        assert!(b.beam.is_none());
        assert_eq!(b.editor.beam_diameter_text(), "8");
        assert_eq!(b.editor.design().revision(), b.requested);
        frame(&mut b, &ctx, key(Key::Z, Modifiers::COMMAND));
        assert_eq!(b.editor.beam_diameter_text(), "10");
        assert!(!b.dirty());
    }

    #[test]
    fn beam_cancel_and_validation_cannot_modify_grid_or_history() {
        let ctx = Context::default();
        let mut b = Bench::new(&ctx).unwrap();
        frame(&mut b, &ctx, vec![]);
        let original = b.editor.design().to_json().to_owned();
        open(&mut b, &ctx);
        frame(&mut b, &ctx, vec![Event::Text("0".into())]);
        frame(&mut b, &ctx, key(Key::Enter, Modifiers::NONE));
        let beam = b.beam.as_ref().unwrap();
        assert!(beam.error.as_ref().unwrap().contains("positive"));
        assert_eq!(beam.text, "0");
        frame(&mut b, &ctx, key(Key::S, Modifiers::COMMAND));
        assert!(!b.dialogs.pending());
        frame(&mut b, &ctx, key(Key::Escape, Modifiers::NONE));
        assert!(!b.dirty());
        assert!(!b.editor.can_undo());
        assert_eq!(b.editor.design().to_json(), original);
    }
    #[test]
    fn enter_needs_one_complete_valid_input_pass() {
        for events in [
            vec![Event::Text("25".into()), Event::Paste("0\t1".into())],
            vec![Event::Paste("99\n12".into()), Event::Text("24".into())],
            vec![
                Event::Text("23".into()),
                Event::Text("1".repeat(INPUT_LIMIT + 1)),
            ],
        ] {
            let ctx = Context::default();
            let mut b = Bench::new(&ctx).unwrap();
            frame(&mut b, &ctx, vec![]);
            open(&mut b, &ctx);
            let mut events = events;
            events.extend(key(Key::Enter, Modifiers::NONE));
            frame(&mut b, &ctx, events);
            assert_eq!(b.editor.beam_diameter_text(), "10");
            assert!(!b.editor.can_undo());
            let beam = b.beam.as_ref().unwrap();
            assert!(beam.error.is_some() && ctx.memory(|m| m.has_focus(beam.id)));
        }
    }

    #[test]
    fn ime_confirmation_does_not_apply_a_beam_edit() {
        use egui::ImeEvent;
        for same_frame in [true, false] {
            let ctx = Context::default();
            let mut b = Bench::new(&ctx).unwrap();
            frame(&mut b, &ctx, vec![]);
            open(&mut b, &ctx);
            frame(
                &mut b,
                &ctx,
                vec![
                    Event::Ime(ImeEvent::Enabled),
                    Event::Ime(ImeEvent::Preedit("25".into())),
                ],
            );
            let mut events = vec![
                Event::Ime(ImeEvent::Commit("25".into())),
                Event::Ime(ImeEvent::Disabled),
            ];
            if same_frame {
                events.extend(key(Key::Enter, Modifiers::NONE));
            } else {
                frame(&mut b, &ctx, key(Key::Enter, Modifiers::NONE));
            }
            frame(&mut b, &ctx, events);
            assert_eq!(b.editor.beam_diameter_text(), "10");
            let beam = b.beam.as_ref().unwrap();
            assert_eq!(beam.text, "25");
            assert!(beam.preedit.is_empty() && ctx.memory(|m| m.has_focus(beam.id)));
            frame(&mut b, &ctx, key(Key::Enter, Modifiers::NONE));
            assert_eq!(b.editor.beam_diameter_text(), "25");
        }
    }

    #[test]
    fn keyboard_edits_after_enter_and_abandoned_ime_never_submit() {
        use egui::ImeEvent;
        for leave in [Key::Escape, Key::Tab] {
            let ctx = Context::default();
            let mut b = Bench::new(&ctx).unwrap();
            frame(&mut b, &ctx, vec![]);
            open(&mut b, &ctx);
            let mut events = vec![Event::Text("0".into())];
            events.extend(key(Key::Enter, Modifiers::NONE));
            events.push(Event::Text("9".into()));
            frame(&mut b, &ctx, events);
            assert_eq!(b.beam.as_ref().unwrap().text, "09");
            frame(&mut b, &ctx, key(Key::A, Modifiers::COMMAND));
            frame(
                &mut b,
                &ctx,
                vec![
                    Event::Ime(ImeEvent::Enabled),
                    Event::Ime(ImeEvent::Preedit("25".into())),
                ],
            );
            frame(&mut b, &ctx, key(leave, Modifiers::NONE));
            frame(&mut b, &ctx, vec![Event::Ime(ImeEvent::Disabled)]);
            assert_eq!(b.beam.as_ref().unwrap().text, "09");
            frame(&mut b, &ctx, key(Key::Escape, Modifiers::NONE));
            assert!(b.beam.is_none());
            assert!(!b.editor.can_undo());
        }
    }
    #[test]
    fn a_click_and_paste_cannot_bypass_the_diameter_limit() {
        let ctx = Context::default();
        let mut b = Bench::new(&ctx).unwrap();
        frame(&mut b, &ctx, vec![]);
        open(&mut b, &ctx);
        let id = b.beam.as_ref().unwrap().id;
        frame(&mut b, &ctx, key(Key::Tab, Modifiers::NONE));
        frame(&mut b, &ctx, vec![]);
        assert!(!ctx.memory(|m| m.has_focus(id)));
        let pos = ctx.read_response(id).unwrap().rect.center();
        frame(
            &mut b,
            &ctx,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
                Event::Paste("1".repeat(INPUT_LIMIT + 1)),
            ],
        );
        let field = b.beam.as_ref().unwrap();
        assert!(ctx.memory(|m| m.has_focus(id)));
        assert_eq!(field.text.len(), 2);
        assert_eq!(field.text, "10");
        assert!(field.error.is_some());
    }

    #[test]
    fn select_all_can_replace_a_full_draft_and_preedit_cannot_erase_an_earlier_edit() {
        use egui::ImeEvent;
        let ctx = Context::default();
        let mut b = Bench::new(&ctx).unwrap();
        frame(&mut b, &ctx, vec![]);
        open(&mut b, &ctx);
        frame(&mut b, &ctx, vec![Event::Paste("x".repeat(INPUT_LIMIT))]);
        assert_eq!(b.beam.as_ref().unwrap().text.len(), INPUT_LIMIT);
        frame(&mut b, &ctx, key(Key::A, Modifiers::COMMAND));
        frame(
            &mut b,
            &ctx,
            vec![
                Event::Text("28".into()),
                Event::Ime(ImeEvent::Enabled),
                Event::Ime(ImeEvent::Preedit("25".into())),
            ],
        );
        frame(&mut b, &ctx, key(Key::Escape, Modifiers::NONE));
        let field = b.beam.as_ref().unwrap();
        assert_eq!(field.text, "28");
        assert!(field.preedit.is_empty() && field.error.is_none());
        assert!(!b.editor.can_undo());
    }
}
