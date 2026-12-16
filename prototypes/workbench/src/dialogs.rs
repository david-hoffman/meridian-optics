//! U16. Select one project path at a time. The shell owns file access,
//! overwrite confirmation and checks for changes made during selection.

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
        path: String,
        focus: bool,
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
            let picker = Picker::Typed {
                ctx: ctx.clone(),
                path: String::new(),
                focus: true,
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
            Picker::Typed { ctx, path, focus } => path_modal(ctx, *action, path, focus)?,
        };
        self.active = None;
        Some(result)
    }
}

fn path_modal(
    ctx: &Context,
    action: Action,
    path: &mut String,
    focus: &mut bool,
) -> Option<DialogResult> {
    let response = egui::Modal::new("project_path".into()).show(ctx, |ui| {
        ui.set_width((ctx.content_rect().width() - 48.).clamp(180., 460.));
        ui.heading(action.title());
        ui.add_space(8.);
        let label = ui.label("Project path");
        let input = ui
            .add(
                egui::TextEdit::singleline(path)
                    .hint_text("Folder/project.json")
                    .desired_width(f32::INFINITY),
            )
            .labelled_by(label.id);
        if std::mem::take(focus) {
            input.request_focus();
        }
        let valid = !path.trim().is_empty() && !path.chars().any(char::is_control);
        let enter = input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if !valid && enter {
            input.request_focus();
        }
        ui.small("Enter a full path or a path relative to the working directory.");
        ui.add_space(8.);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(valid, egui::Button::new(action.title()))
                .clicked()
                || valid && enter
            {
                Some(action.selected(PathBuf::from(path.as_str())))
            } else if ui.button("Cancel").clicked() {
                Some(DialogResult::Cancelled)
            } else {
                None
            }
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
    use egui::{Event, Key, RawInput};

    fn key(key: Key) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }
    }

    fn frame(ctx: &Context, dialogs: &mut Dialogs, events: Vec<Event>) -> Option<DialogResult> {
        let mut result = None;
        let _ = ctx.run(
            RawInput {
                events,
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
        assert_eq!(frame(&ctx, &mut dialogs, vec![key(Key::Enter)]), None);
        assert!(dialogs.pending());
        let path = "optics/Étalon 1.json";
        assert_eq!(
            frame(&ctx, &mut dialogs, vec![Event::Text(path.into())]),
            None
        );
        assert_eq!(
            frame(&ctx, &mut dialogs, vec![key(Key::Enter)]),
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
            frame(&ctx, &mut dialogs, vec![key(Key::Escape)]),
            Some(DialogResult::Cancelled)
        );
        assert!(!dialogs.pending());
    }
}
