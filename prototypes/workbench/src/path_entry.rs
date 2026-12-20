//! Typed paths stay local to their dialog, including preedit and undo state.
use eframe::egui::{
    self, Context, Event, Id, ImeEvent, Key, Modifiers, Ui,
    text::{CCursor, CCursorRange},
    text_edit::TextEditState,
};
use std::sync::atomic::{AtomicU64, Ordering};

const LIMIT: usize = 4096;
const TOO_LONG: &str = "Enter a path of at most 4 KiB.";

pub(crate) fn invalid(text: &str) -> Option<&'static str> {
    if text.len() > LIMIT {
        Some(TOO_LONG)
    } else if text.chars().any(|c| {
        c.is_control()
            || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    }) {
        Some("Use one line without control or direction override characters.")
    } else {
        None
    }
}

#[derive(Default)]
pub(crate) struct PathInput {
    /// Safe to use for a folder picker, including an empty starting path.
    pub stable: bool,
    /// A settled, nonblank path. Gate the action button with this flag.
    pub ready: bool,
    pub enter: bool,
    pub changed: bool,
}

pub(crate) struct PathEntry {
    ctx: Context,
    id: Id,
    text: String,
    preedit: String,
    error: Option<&'static str>,
    focus: bool,
    blocked_frame: u64,
}

impl PathEntry {
    pub fn new(ctx: &Context, text: String) -> Self {
        static SERIAL: AtomicU64 = AtomicU64::new(0);
        let mut field = Self {
            ctx: ctx.clone(),
            id: Id::new(("path-entry", SERIAL.fetch_add(1, Ordering::Relaxed))),
            text: String::new(),
            preedit: String::new(),
            error: None,
            focus: false,
            blocked_frame: 0,
        };
        field.replace(text);
        field
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn request_focus(&mut self) {
        self.focus = true;
        self.ctx.request_repaint();
    }

    /// A replacement starts a fresh undo history. Cursor positions count
    /// characters, not the number of bytes in the UTF-8 representation.
    pub fn replace(&mut self, text: String) {
        self.preedit.clear();
        self.error = invalid(&text);
        self.text = if self.error.is_none() {
            text
        } else {
            String::new()
        };
        let mut state = TextEditState::default();
        state
            .cursor
            .set_char_range(Some(CCursorRange::one(CCursor::new(
                self.text.chars().count(),
            ))));
        state.store(&self.ctx, self.id);
        self.blocked_frame = self.ctx.cumulative_frame_nr();
        self.request_focus();
    }

    pub fn show(&mut self, ui: &mut Ui, label: &str, hint: &str) -> PathInput {
        let label = ui.label(label);
        let mut pass = PathInput::default();
        let focused = ui.memory(|m| m.has_focus(self.id));
        let mut composition = !self.preedit.is_empty();
        let mut rejected = None;
        let mut remaining = LIMIT;
        let mut insertion = false;
        let mut button_space = false;
        let mut abort = false;
        ui.input_mut(|input| {
            input.events.retain_mut(|event| {
                // winit sends Space followed by a text event. A button
                // needs the key, while a focused path needs the space.
                if std::mem::take(&mut button_space) && matches!(event, Event::Text(s) if s == " ")
                {
                    return false;
                }
                // A pointer event can focus this field in the same pass.
                // Never let a candidate or a rejected paste reach the undoer.
                if let Event::Ime(ime) = event {
                    // X11 reports Disabled after Tab moves to the next button.
                    // Disabling that button again would clear its new focus.
                    composition |= focused || !matches!(ime, ImeEvent::Disabled);
                    match ime {
                        ImeEvent::Enabled => return false,
                        ImeEvent::Disabled => {
                            self.preedit.clear();
                            return false;
                        }
                        ImeEvent::Preedit(s) => {
                            self.preedit.clear();
                            if let Some(reason) = invalid(s) {
                                rejected = Some(reason);
                            } else {
                                self.preedit = std::mem::take(s);
                            }
                            return false;
                        }
                        ImeEvent::Commit(s) => {
                            self.preedit.clear();
                            *event = Event::Text(std::mem::take(s));
                        }
                    }
                }
                if let Event::Key {
                    key,
                    pressed: true,
                    repeat,
                    modifiers,
                    ..
                } = event
                {
                    // Enter and Space also activate buttons. A held key
                    // must not start another action after focus moves.
                    button_space = !focused && *key == Key::Space;
                    if (*key == Key::Enter || button_space) && (*repeat || !modifiers.is_none()) {
                        return false;
                    }
                    if focused && *key == Key::Enter {
                        pass.enter = true;
                        return false;
                    }
                }
                if let Event::Text(s) | Event::Paste(s) = event {
                    insertion = true;
                    if s.len() > remaining {
                        rejected = Some(TOO_LONG);
                        return false;
                    }
                    if let Some(reason) = invalid(s) {
                        rejected = Some(reason);
                        return false;
                    }
                    remaining -= s.len();
                }
                true
            });
            abort = composition && input.consume_key(Modifiers::NONE, Key::Escape);
        });

        let previous = self.text.clone();
        let input = ui
            .add(
                egui::TextEdit::singleline(&mut self.text)
                    .id(self.id)
                    .return_key(None)
                    .hint_text(hint)
                    .desired_width(f32::INFINITY),
            )
            .labelled_by(label.id);
        if std::mem::take(&mut self.focus) || abort {
            input.request_focus();
        }
        if abort || input.lost_focus() {
            self.preedit.clear();
        }
        if let Some(reason) = invalid(&self.text) {
            self.replace(previous);
            rejected = Some(reason);
            self.ctx
                .request_discard("Restore the bounded path and its cursor");
        }
        pass.changed = input.changed();
        if let Some(reason) = rejected {
            self.error = Some(reason);
        } else if pass.changed {
            self.error = None;
        }
        // The native candidate window opens below the caret. Use the unused
        // label space above it without shifting the modal or later control IDs.
        let mut slot = label.rect;
        slot.min.x = slot.max.x + ui.spacing().item_spacing.x;
        slot.max.x = input.rect.right();
        if slot.is_positive() {
            let mut status = ui.new_child(egui::UiBuilder::new().max_rect(slot));
            if !self.preedit.is_empty() {
                status.shrink_clip_rect(slot);
                status.add(
                    egui::Label::new(format!("Composing  {}", self.preedit))
                        .truncate()
                        .show_tooltip_when_elided(false),
                );
            }
        }
        if let Some(error) = self.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
            self.ctx.accesskit_node_builder(input.id, |node| {
                node.set_invalid(egui::accesskit::Invalid::True);
                node.set_description(error);
            });
        }
        let frame = self.ctx.cumulative_frame_nr();
        if pass.changed || insertion || composition {
            self.blocked_frame = frame;
            if self.preedit.is_empty() {
                self.ctx.request_repaint();
            }
        }
        pass.stable = self.error.is_none() && self.blocked_frame != frame;
        pass.ready = pass.stable && !self.text.trim().is_empty();
        pass.enter &= pass.ready;
        pass
    }
}

impl Drop for PathEntry {
    fn drop(&mut self) {
        self.ctx.memory_mut(|m| m.surrender_focus(self.id));
        self.ctx.data_mut(|m| m.remove::<TextEditState>(self.id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(field: &mut PathEntry, events: Vec<Event>) -> (PathInput, egui::Response) {
        let ctx = field.ctx.clone();
        let mut result = None;
        let _ = ctx.run(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let pass = field.show(ui, "Folder", "Example");
                    let action = ui.add_enabled(pass.ready, egui::Button::new("Export"));
                    result = Some((pass, action));
                });
            },
        );
        result.unwrap()
    }

    fn key(key: Key) -> Vec<Event> {
        [true, false]
            .into_iter()
            .map(|pressed| Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::COMMAND,
            })
            .collect()
    }

    #[test]
    fn replacing_a_folder_resets_undo_and_leaves_a_unicode_insertion_cursor() {
        let ctx = Context::default();
        let mut field = PathEntry::new(&ctx, "old".into());
        frame(&mut field, vec![]);
        frame(&mut field, vec![Event::Text(" path".into())]);
        let folder = "É/光学/👩‍🔬/";
        field.replace(folder.into());
        let state = TextEditState::load(&ctx, field.id).unwrap();
        assert_eq!(
            state.cursor.char_range().unwrap().primary.index,
            folder.chars().count()
        );
        assert!(!frame(&mut field, vec![]).0.ready);
        assert!(frame(&mut field, key(Key::Z)).0.ready);
        assert_eq!(field.text(), folder);
        frame(&mut field, vec![Event::Text("new".into())]);
        assert_eq!(field.text(), format!("{folder}new"));
        ctx.memory_mut(|m| m.surrender_focus(field.id));
        field.request_focus();
        frame(&mut field, vec![]);
        assert!(ctx.memory(|m| m.has_focus(field.id)));
        let id = field.id;
        drop(field);
        assert!(TextEditState::load(&ctx, id).is_none());
    }

    #[test]
    fn unsafe_insertions_never_turn_into_a_different_filename() {
        let ctx = Context::default();
        let mut field = PathEntry::new(&ctx, "safe".into());
        frame(&mut field, vec![]);
        for text in [
            "copy\nname",
            "a\0b",
            "a\tb",
            "a\u{202e}b",
            "a\u{2028}b",
            &"x".repeat(LIMIT + 1),
        ] {
            let pass = frame(&mut field, vec![Event::Paste(text.into())]).0;
            assert!(!pass.ready && !pass.stable);
            assert_eq!(field.text(), "safe");
        }
        assert!(!frame(&mut field, vec![]).0.ready);
        frame(&mut field, key(Key::A));
        let full = "é".repeat(LIMIT / 2);
        frame(&mut field, vec![Event::Paste(full.clone())]);
        assert!(frame(&mut field, vec![]).0.ready);
        frame(&mut field, vec![Event::Text("a".into())]);
        assert_eq!(field.text(), full);
        assert!(!frame(&mut field, vec![]).0.stable);
    }

    #[test]
    fn button_release_cannot_submit_an_edit_or_an_unconfirmed_candidate() {
        let ctx = Context::default();
        for event in [
            Event::Paste("more".into()),
            Event::Ime(ImeEvent::Preedit("候補".into())),
            Event::Ime(ImeEvent::Commit("確定".into())),
        ] {
            let mut field = PathEntry::new(&ctx, "before".into());
            frame(&mut field, vec![]);
            let pos = frame(&mut field, vec![]).1.rect.center();
            let pointer = |pressed| Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(&mut field, vec![Event::PointerMoved(pos), pointer(true)]);
            let (pass, action) = frame(&mut field, vec![event, pointer(false)]);
            assert!(!action.clicked() && !pass.ready && !pass.stable);
            assert!(!field.text().contains("候補"));
        }
    }

    #[test]
    fn plain_space_types_in_the_field_and_activates_a_focused_button() {
        let mut field = PathEntry::new(&Context::default(), "new".into());
        frame(&mut field, vec![]);
        let space = |modifiers| {
            vec![
                Event::Key {
                    key: Key::Space,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                },
                Event::Text(" ".into()),
            ]
        };
        let release = Event::Key {
            key: Key::Space,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        assert!(!frame(&mut field, space(Modifiers::NONE)).1.clicked());
        assert_eq!(field.text(), "new ");
        let action = frame(&mut field, vec![]).1;
        action.request_focus();
        assert!(
            frame(&mut field, vec![Event::Ime(ImeEvent::Disabled)])
                .1
                .has_focus()
        );
        let held = frame(&mut field, space(Modifiers::NONE)).1;
        assert!(held.has_focus() && !held.clicked());
        for extra in [
            Event::Paste(" ".into()),
            Event::Ime(ImeEvent::Preedit(" ".into())),
            Event::Ime(ImeEvent::Commit(" ".into())),
        ] {
            frame(&mut field, vec![release.clone()]).1.request_focus();
            let mut keys = space(Modifiers::NONE);
            keys.push(extra);
            assert!(!frame(&mut field, keys).1.clicked());
        }
        frame(&mut field, vec![release.clone()]).1.request_focus();
        assert!(!frame(&mut field, space(Modifiers::SHIFT)).1.clicked());
        frame(&mut field, vec![release]).1.request_focus();
        assert!(frame(&mut field, space(Modifiers::NONE)).1.clicked());
        assert_eq!(field.text(), "new ");
    }

    #[test]
    fn composing_beside_the_label_keeps_the_field_and_buttons_fixed() {
        use egui::accesskit::Role;
        for (caption, width) in [
            ("Project path", 180.),
            ("New output folder", 220.),
            ("Project path", 460.),
        ] {
            let ctx = Context::default();
            ctx.enable_accesskit();
            let mut field = PathEntry::new(&ctx, "lens".into());
            let mut show = |candidate: Option<&str>| {
                let events = candidate
                    .map(|s| Event::Ime(ImeEvent::Preedit(s.into())))
                    .into_iter()
                    .collect();
                let output = ctx.run(
                    egui::RawInput {
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::Modal::new("path".into()).show(ctx, |ui| {
                            ui.set_width(width);
                            ui.heading("Title");
                            let input = field.show(ui, caption, "Path");
                            assert_eq!(input.ready, candidate.is_none());
                            assert!(!input.enter);
                            let _ = ui.button("Cancel");
                        });
                    },
                );
                let tree = output.platform_output.accesskit_update.unwrap();
                let (_, entry) = tree.nodes.iter().find(|(id, _)| *id == tree.focus).unwrap();
                assert_eq!(entry.role(), Role::TextInput);
                assert_eq!(entry.value(), Some("lens"));
                let (label_id, label) = tree
                    .nodes
                    .iter()
                    .find(|(_, n)| n.role() == Role::Label && n.value() == Some(caption))
                    .unwrap();
                assert_eq!(entry.labelled_by(), &[*label_id]);
                let area = entry.bounds().unwrap();
                let mut hints = tree.nodes.iter().filter(|(_, n)| {
                    n.role() == Role::Label && n.value().is_some_and(|s| s.starts_with("Composing"))
                });
                if let Some(text) = candidate.filter(|s| !s.is_empty()) {
                    let (_, hint) = hints.next().unwrap();
                    assert_eq!(hint.value(), Some(format!("Composing  {text}").as_str()));
                    let rect = hint.bounds().unwrap();
                    let label = label.bounds().unwrap();
                    // The galley width rounds to the nearest pixel before clipping.
                    assert!(rect.x0 > label.x1 && rect.x1 <= area.x1 + 0.5);
                    assert!(rect.y0 >= label.y0 && rect.y1 < area.y0);
                }
                assert!(hints.next().is_none());
                let (id, button) = tree
                    .nodes
                    .iter()
                    .find(|(_, n)| n.label() == Some("Cancel"))
                    .unwrap();
                (tree.focus, area, *id, button.bounds().unwrap())
            };
            show(Some("")); // Let the modal measure itself before centering.
            let original = show(None);
            for candidate in ["g", "guangxue", &"光学".repeat(680), "guang", ""] {
                assert_eq!(show(Some(candidate)), original);
            }
            assert_eq!(show(None), original);
        }
    }
}
