//! Save a frozen study independently of the editable lens and its file picker.
use crate::{
    path_entry::PathEntry,
    study_export_job::{ExportRequest, StudyExportJob},
};
use eframe::egui::{self, Context, Ui};
use meridian_core::Cancelled;
use meridian_project::worker::ImagingSnapshot;
use std::{
    future::Future,
    io,
    path::{Path, PathBuf},
    pin::Pin,
    sync::Arc,
    task::{Poll, Wake, Waker},
};

struct Repaint(Context);
impl Wake for Repaint {
    fn wake(self: Arc<Self>) {
        self.0.request_repaint();
    }
}

pub(super) struct Export {
    current: ImagingSnapshot,
    reference: Option<ImagingSnapshot>,
    field: usize,
    line: Option<usize>,
    path: PathEntry,
    job: StudyExportJob,
    picker: Option<Pin<Box<dyn Future<Output = Option<rfd::FileHandle>>>>>,
    error: Option<String>,
    success: Option<PathBuf>,
}

#[derive(Default, PartialEq)]
enum Action {
    #[default]
    None,
    Choose,
    Submit,
    Cancel,
}

impl Export {
    pub fn new(
        ctx: &Context,
        current: ImagingSnapshot,
        reference: Option<ImagingSnapshot>,
        field: usize,
        line: Option<usize>,
    ) -> Self {
        Self {
            current,
            reference,
            field,
            line,
            path: PathEntry::new(ctx, String::new()),
            job: StudyExportJob::default(),
            picker: None,
            error: None,
            success: None,
        }
    }

    fn parent(&mut self, folder: &Path) {
        let name = Path::new(self.path.text())
            .file_name()
            .unwrap_or_else(|| std::ffi::OsStr::new("Meridian study"));
        let path = folder.join(name);
        if let Some(text) = path.to_str() {
            self.path.replace(text.to_owned());
            self.error = None;
        } else {
            self.path.replace(String::new());
            self.error = Some("Choose a folder with a Unicode path.".into());
        }
    }

    fn collect(&mut self, ctx: &Context) {
        if let Some(picker) = &mut self.picker {
            let waker = Waker::from(Arc::new(Repaint(ctx.clone())));
            let Poll::Ready(choice) = picker
                .as_mut()
                .poll(&mut std::task::Context::from_waker(&waker))
            else {
                return;
            };
            self.picker = None;
            if let Some(folder) = choice {
                self.parent(folder.path());
            } else {
                self.path.request_focus();
            }
        }
        if let Some(result) = self.job.poll() {
            match result {
                Ok(path) => self.success = Some(path),
                Err(e) => {
                    self.path.request_focus();
                    self.error = Some(if e.is::<Cancelled>() {
                        "Export cancelled.".into()
                    } else if e
                        .downcast_ref::<io::Error>()
                        .is_some_and(|e| e.kind() == io::ErrorKind::AlreadyExists)
                    {
                        "That path already exists. Choose a new folder.".into()
                    } else {
                        format!("Could not export the study. {e}")
                    });
                }
            }
        }
    }

    fn submit(&mut self, ctx: &Context) {
        self.error = None;
        let wake = ctx.clone();
        let request = ExportRequest {
            current: self.current.clone(),
            reference: self.reference.clone(),
            field: self.field,
            line: self.line,
            destination: PathBuf::from(self.path.text()),
        };
        if let Err(e) = self.job.start(request, move || wake.request_repaint()) {
            self.error = Some(format!("Could not start export. {e}"));
            self.path.request_focus();
        }
        ctx.request_repaint();
    }

    fn destination(&mut self, ui: &mut Ui) -> Action {
        let input = self.path.show(ui, "New output folder", "Folder/My study");
        if input.changed {
            self.error = None;
        }
        ui.label("Use a new folder in an existing directory. Relative paths start in the working directory.");
        if let Some(message) = &self.error {
            ui.colored_label(
                ui.visuals().error_fg_color,
                crate::study::display_text(message, 200),
            );
        }
        ui.add_space(8.);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(input.stable, egui::Button::new("Choose parent…"))
                .clicked()
            {
                return Action::Choose;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let export = ui.add_enabled(input.ready, egui::Button::new("Export"));
                if ui.button("Cancel").clicked() {
                    Action::Cancel
                } else if input.ready && (export.clicked() || input.enter) {
                    Action::Submit
                } else {
                    Action::None
                }
            })
            .inner
        })
        .inner
    }

    fn content(&mut self, ui: &mut Ui, transition: bool) -> Action {
        ui.set_width((ui.ctx().content_rect().width() - 56.).clamp(220., 445.));
        if let Some(path) = &self.success {
            ui.heading("Study exported");
            ui.add_space(6.);
            ui.label("Use Open to load study.json and recompute this view. Open metrics.csv in a spreadsheet for the full table.");
            egui::ScrollArea::vertical()
                .max_height(100.)
                .show(ui, |ui| {
                    ui.monospace(path.display().to_string());
                });
            ui.add_space(10.);
            let done = ui.button("Done");
            if transition {
                done.request_focus();
            }
            return if done.clicked() {
                Action::Cancel
            } else {
                Action::None
            };
        }
        ui.heading("Export imaging study");
        ui.label("All fields and wavelengths");
        ui.add_space(6.);
        let name = if let Some(reference) = &self.reference {
            let [a, b] =
                crate::spectral_plot::pair_names(reference.design(), self.current.design());
            ui.add(egui::Label::new(format!("Reference   ·   {a}")).truncate())
                .on_hover_text(a);
            b
        } else {
            let design = self.current.design();
            let title = crate::study::display_text(&design.prescription().name, 100);
            let glass = crate::study::glass_summary(design);
            if glass.is_empty() {
                title
            } else {
                format!("{glass} · {title}")
            }
        };
        ui.add(egui::Label::new(format!("Current   ·   {name}")).truncate())
            .on_hover_text(name);
        ui.add_space(6.);
        ui.label("Includes the full prescriptions, ray coordinates, metrics and diagnostics. Uses the original detector positions.");
        ui.add_space(10.);
        if self.job.is_busy() {
            let stopping = self.job.is_cancelling();
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(if stopping {
                    "Cancelling export…"
                } else {
                    "Writing study…"
                });
            });
            if ui
                .add_enabled(!stopping, egui::Button::new("Cancel"))
                .clicked()
            {
                return Action::Cancel;
            }
        } else if self.picker.is_some() {
            ui.label("Choosing parent folder…");
        } else {
            return self.destination(ui);
        }
        Action::None
    }

    /// A click or Enter that coincides with completion cannot initiate
    /// a second export or dismiss a failure before the user sees it.
    pub fn show(&mut self, ctx: &Context) -> bool {
        let pending = self.picker.is_some() || self.job.is_busy();
        self.collect(ctx);
        let transition = pending && self.picker.is_none() && !self.job.is_busy();
        let response =
            egui::Modal::new("study-export".into()).show(ctx, |ui| self.content(ui, transition));
        if self.picker.is_some() || transition {
            return false;
        }
        if response.inner == Action::Cancel || response.should_close() {
            if self.job.is_busy() {
                self.job.cancel();
                return false;
            }
            return true;
        }
        match response.inner {
            Action::Choose => {
                self.picker = Some(Box::pin(
                    rfd::AsyncFileDialog::new()
                        .set_title("Choose parent folder")
                        .pick_folder(),
                ));
                ctx.request_repaint();
            }
            Action::Submit => self.submit(ctx),
            _ => {}
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, RawInput};
    use meridian_project::Design;
    use std::sync::atomic::AtomicBool;

    fn dialog(ctx: &Context) -> Export {
        let design = Design::load(include_str!("../../../examples/crown.json"), 1).unwrap();
        let snapshot = ImagingSnapshot::compute(Arc::new(design), &AtomicBool::new(false)).unwrap();
        Export::new(ctx, snapshot, None, 0, None)
    }

    fn frame(ctx: &Context, dialog: &mut Export, events: Vec<Event>) {
        let _ = ctx.run(
            RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                assert!(!dialog.show(ctx));
            },
        );
        assert!(!dialog.job.is_busy() && dialog.success.is_none());
    }

    fn key(key: Key) -> Vec<Event> {
        [true, false]
            .map(|pressed| Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Default::default(),
            })
            .into()
    }

    #[test]
    fn picking_a_folder_never_submits_and_preserves_the_committed_leaf() {
        let ctx = Context::default();
        let mut export = dialog(&ctx);
        let parent = std::env::temp_dir().join("新しい");
        for leaf in ["", "Étalon"] {
            export.path.replace(leaf.to_owned());
            frame(&ctx, &mut export, vec![]);
            export.picker = Some(Box::pin(std::future::pending()));
            frame(&ctx, &mut export, key(Key::Escape));
            assert!(export.picker.is_some());
            export.picker = Some(Box::pin(std::future::ready(Some(parent.clone().into()))));
            frame(&ctx, &mut export, key(Key::Enter));
            frame(&ctx, &mut export, vec![Event::Text(" 2".to_owned())]);
            let name = if leaf.is_empty() {
                "Meridian study 2"
            } else {
                "Étalon 2"
            };
            assert_eq!(Path::new(export.path.text()), parent.join(name));
            export.picker = Some(Box::pin(std::future::ready(None)));
            frame(&ctx, &mut export, key(Key::Enter));
            assert_eq!(Path::new(export.path.text()), parent.join(name));
        }
    }

    #[cfg(unix)]
    #[test]
    fn an_unrepresentable_parent_clears_the_previous_destination() {
        use std::os::unix::ffi::OsStrExt;
        let ctx = Context::default();
        let mut export = dialog(&ctx);
        export.path.replace("old".into());
        frame(&ctx, &mut export, vec![]);
        export.parent(Path::new(std::ffi::OsStr::from_bytes(b"\xff")));
        assert!(export.error.is_some() && export.path.text().is_empty());
        frame(&ctx, &mut export, key(Key::Enter));
    }
}
