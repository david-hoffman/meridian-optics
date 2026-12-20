//! U16. Select one project path at a time. The shell owns file access,
//! overwrite confirmation and checks for changes made during selection.

use crate::path_entry::PathEntry;
use eframe::egui::{self, Context};
use std::{
    future::Future,
    path::PathBuf,
    pin::Pin,
    sync::Arc,
    task::{Poll, Wake, Waker},
};

#[derive(Debug, PartialEq, Eq)]
pub enum DialogResult {
    Open(PathBuf),
    SaveAs(PathBuf),
    /// The native chooser uses the same response when no backend is available.
    Cancelled,
}

#[derive(Clone, Copy)]
enum Action {
    Open,
    SaveAs,
}

impl Action {
    fn title(self) -> &'static str {
        match self {
            Self::Open => "Open project",
            Self::SaveAs => "Save project as",
        }
    }

    fn selected(self, path: PathBuf) -> DialogResult {
        match self {
            Self::Open => DialogResult::Open(path),
            Self::SaveAs => DialogResult::SaveAs(path),
        }
    }
}

struct Repaint(Context);

impl Wake for Repaint {
    fn wake(self: Arc<Self>) {
        self.0.request_repaint();
    }
}

enum Picker {
    Native {
        future: Pin<Box<dyn Future<Output = Option<rfd::FileHandle>>>>,
        waker: Waker,
    },
    Typed {
        ctx: Context,
        path: PathEntry,
    },
}

#[derive(Default)]
pub struct Dialogs {
    active: Option<(Action, Picker)>,
}

impl Dialogs {
    pub fn pending(&self) -> bool {
        self.active.is_some()
    }

    pub fn open(&mut self, ctx: &Context) {
        self.native(ctx, Action::Open);
    }

    pub fn save_as(&mut self, ctx: &Context) {
        self.native(ctx, Action::SaveAs);
    }

    fn native(&mut self, ctx: &Context, action: Action) {
        if self.pending() {
            return;
        }
        egui::Popup::close_all(ctx);
        // Create the AppKit sheet on the window thread. The portal backend
        // runs on its own worker. Both wake egui when a decision is ready.
        let dialog = rfd::AsyncFileDialog::new()
            .set_title(action.title())
            .add_filter("Meridian project", &["json"]);
        let picker = Picker::Native {
            future: match action {
                Action::Open => Box::pin(dialog.pick_file()),
                Action::SaveAs => Box::pin(dialog.set_file_name("Meridian.json").save_file()),
            },
            waker: Waker::from(Arc::new(Repaint(ctx.clone()))),
        };
        self.active = Some((action, picker));
        ctx.request_repaint();
    }

    pub fn open_path(&mut self, ctx: &Context) {
        self.typed(ctx, Action::Open);
    }

    pub fn save_as_path(&mut self, ctx: &Context) {
        self.typed(ctx, Action::SaveAs);
    }

    fn typed(&mut self, ctx: &Context, action: Action) {
        if !self.pending() {
            egui::Popup::close_all(ctx);
            let picker = Picker::Typed {
                ctx: ctx.clone(),
                path: PathEntry::new(ctx, String::new()),
            };
            self.active = Some((action, picker));
            ctx.request_repaint();
        }
    }

    /// Call from the egui update after drawing the document panels. Each
    /// completion is delivered once, including cancellation.
    pub fn poll(&mut self) -> Option<DialogResult> {
        let (action, picker) = self.active.as_mut()?;
        let result = match picker {
            Picker::Native { future, waker } => {
                let mut cx = std::task::Context::from_waker(waker);
                match future.as_mut().poll(&mut cx) {
                    Poll::Pending => return None,
                    Poll::Ready(Some(file)) => action.selected(file.into()),
                    Poll::Ready(None) => DialogResult::Cancelled,
                }
            }
            Picker::Typed { ctx, path } => path_modal(ctx, *action, path)?,
        };
        self.active = None;
        Some(result)
    }
}

fn path_modal(ctx: &Context, action: Action, path: &mut PathEntry) -> Option<DialogResult> {
    let response = egui::Modal::new("project_path".into()).show(ctx, |ui| {
        ui.set_width((ctx.content_rect().width() - 48.).clamp(180., 460.));
        ui.heading(action.title());
        ui.add_space(8.);
        let pass = path.show(ui, "Project path", "Folder/project.json");
        ui.label("Enter a full path or a path relative to the working directory.");
        ui.add_space(8.);
        ui.horizontal(|ui| {
            let accept = ui.add_enabled(pass.ready, egui::Button::new(action.title()));
            let cancel = ui.button("Cancel");
            let result = if cancel.clicked() {
                Some(DialogResult::Cancelled)
            } else if pass.ready && (pass.enter || accept.clicked()) {
                Some(action.selected(PathBuf::from(path.text())))
            } else {
                None
            };
            // Assistive technology can click either button while the other
            // holds keyboard focus. Neither owns the pass after dismissal.
            if result.is_some() {
                accept.surrender_focus();
                cancel.surrender_focus();
            }
            result
        })
        .inner
    });
    if response.should_close() {
        Some(DialogResult::Cancelled)
    } else {
        response.inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, ImeEvent, Key, Modifiers, RawInput};

    fn key(key: Key, modifiers: Modifiers) -> Vec<Event> {
        [true, false]
            .into_iter()
            .map(|pressed| Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            })
            .collect()
    }

    fn frame(ctx: &Context, dialogs: &mut Dialogs, events: Vec<Event>) -> Option<DialogResult> {
        let mut result = None;
        let _ = ctx.run(
            RawInput {
                events,
                // Let egui create real undo checkpoints between test edits.
                predicted_dt: 1.1,
                ..Default::default()
            },
            |_| {
                if let Some(completion) = dialogs.poll() {
                    assert!(result.replace(completion).is_none());
                }
            },
        );
        result
    }

    #[test]
    fn typed_paths_preserve_text_and_cannot_be_replaced_while_pending() {
        let ctx = Context::default();
        let mut dialogs = Dialogs::default();
        dialogs.open_path(&ctx);
        dialogs.save_as_path(&ctx);
        assert_eq!(frame(&ctx, &mut dialogs, vec![]), None);
        assert_eq!(
            frame(&ctx, &mut dialogs, key(Key::Enter, Modifiers::NONE)),
            None
        );
        assert!(dialogs.pending());
        let path = "optics/Étalon 1.json";
        assert_eq!(
            frame(&ctx, &mut dialogs, vec![Event::Text(path.into())]),
            None
        );
        assert_eq!(
            frame(&ctx, &mut dialogs, key(Key::Enter, Modifiers::NONE)),
            Some(DialogResult::Open(path.into()))
        );
        assert!(!dialogs.pending());
        assert_eq!(dialogs.poll(), None);
    }

    #[test]
    fn escape_discards_a_save_path() {
        let ctx = Context::default();
        let mut dialogs = Dialogs::default();
        dialogs.save_as_path(&ctx);
        frame(&ctx, &mut dialogs, vec![]);
        frame(&ctx, &mut dialogs, vec![Event::Paste("copy.json".into())]);
        assert_eq!(
            frame(&ctx, &mut dialogs, key(Key::Escape, Modifiers::NONE)),
            Some(DialogResult::Cancelled)
        );
        assert!(!dialogs.pending());
    }

    #[test]
    fn cancelled_open_history_cannot_reappear_in_save_as() {
        let ctx = Context::default();
        let mut dialogs = Dialogs::default();
        egui::Popup::open_id(&ctx, "stale-selector".into());
        dialogs.open_path(&ctx);
        assert!(!egui::Popup::is_any_open(&ctx));
        frame(&ctx, &mut dialogs, vec![]);
        frame(&ctx, &mut dialogs, vec![Event::Paste("old.json".into())]);
        frame(&ctx, &mut dialogs, vec![]);
        assert_eq!(
            frame(&ctx, &mut dialogs, key(Key::Escape, Modifiers::NONE)),
            Some(DialogResult::Cancelled)
        );
        dialogs.save_as_path(&ctx);
        frame(&ctx, &mut dialogs, vec![]);
        frame(&ctx, &mut dialogs, key(Key::Z, Modifiers::COMMAND));
        assert_eq!(
            frame(&ctx, &mut dialogs, key(Key::Enter, Modifiers::NONE)),
            None
        );
        let name = " 光学/Étalon 1.json ";
        frame(&ctx, &mut dialogs, vec![Event::Paste(name.into())]);
        assert_eq!(
            frame(&ctx, &mut dialogs, key(Key::Enter, Modifiers::NONE)),
            Some(DialogResult::SaveAs(name.into()))
        );
    }

    #[test]
    fn enter_requires_a_separate_confirmation_after_edits_or_composition() {
        for commit in [false, true] {
            let ctx = Context::default();
            let mut dialogs = Dialogs::default();
            dialogs.open_path(&ctx);
            frame(&ctx, &mut dialogs, vec![]);
            let mut paste = vec![Event::Paste("folder".into())];
            paste.extend(key(Key::Enter, Modifiers::NONE));
            assert_eq!(frame(&ctx, &mut dialogs, paste), None);
            let mut edit = key(Key::Enter, Modifiers::NONE);
            edit.push(Event::Text("/".into()));
            assert_eq!(frame(&ctx, &mut dialogs, edit), None);
            frame(
                &ctx,
                &mut dialogs,
                vec![
                    Event::Ime(ImeEvent::Enabled),
                    Event::Ime(ImeEvent::Preedit("候補".into())),
                ],
            );
            assert_eq!(
                frame(&ctx, &mut dialogs, key(Key::Enter, Modifiers::NONE)),
                None
            );
            let mut events = vec![];
            if commit {
                events.push(Event::Ime(ImeEvent::Commit("光学".into())));
            }
            events.push(Event::Ime(ImeEvent::Disabled));
            events.extend(key(Key::Enter, Modifiers::NONE));
            assert_eq!(frame(&ctx, &mut dialogs, events), None);
            let expected = if commit { "folder/光学" } else { "folder/" };
            assert_eq!(
                frame(&ctx, &mut dialogs, key(Key::Enter, Modifiers::NONE)),
                Some(DialogResult::Open(expected.into()))
            );
        }
    }

    #[test]
    fn a_simultaneous_enter_never_overrides_cancel() {
        use egui::accesskit::{Action, ActionRequest};
        for pointer in [false, true] {
            let ctx = Context::default();
            ctx.enable_accesskit();
            let mut dialogs = Dialogs::default();
            dialogs.save_as_path(&ctx);
            frame(&ctx, &mut dialogs, vec![]);
            frame(&ctx, &mut dialogs, vec![Event::Text("do not save".into())]);
            let tree = ctx
                .run(RawInput::default(), |_| assert_eq!(dialogs.poll(), None))
                .platform_output
                .accesskit_update
                .unwrap();
            let (id, button) = tree
                .nodes
                .iter()
                .find(|(_, n)| n.label() == Some("Cancel"))
                .unwrap();
            let mut events = if pointer {
                let r = button.bounds().unwrap();
                let pos = egui::pos2((r.x0 + r.x1) as f32 / 2., (r.y0 + r.y1) as f32 / 2.);
                let click = |pressed| Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                vec![Event::PointerMoved(pos), click(true), click(false)]
            } else {
                vec![Event::AccessKitActionRequest(ActionRequest {
                    action: Action::Click,
                    target: *id,
                    data: None,
                })]
            };
            events.extend(key(Key::Enter, Modifiers::NONE));
            assert_eq!(
                frame(&ctx, &mut dialogs, events),
                Some(DialogResult::Cancelled)
            );
        }
    }
}
