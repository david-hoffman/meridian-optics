//! Virtualized prescription grid. The editor owns transactions, including
//! failed rectangular pastes. The grid owns selection and text input state.
use eframe::egui::{
    self, Align, Align2, Color32, Context, Event, FontId, Id, ImeEvent, Key, Rect, RichText,
    ScrollArea, Sense, StrokeKind, Ui, accesskit, pos2,
    text::{CCursor, CCursorRange},
    vec2,
};
use meridian_project::{
    editor::{Column, Diagnostic, Editor},
    schema::{Interface, LengthUnit, Shape},
};
use std::collections::HashSet;

const ROW: f32 = 40.;
const MIN_WIDTH: f32 = 378.;
const HEADINGS: [&str; 5] = ["Surface", "Radius", "Gap", "Medium", "Semi-dia."];
const HELP: [&str; 5] = [
    "Interface ID in propagation order. STOP marks the aperture stop.",
    "Signed radius. A positive radius places the centre to the right.",
    "Distance to the next vertex. The final gap leads to the detector.",
    "Refractive index or glass in the space after this surface.",
    "Clear semi-diameter, measured from the optical axis.",
];

#[derive(Default)]
pub struct Table {
    pub selected_surface: Option<usize>,
    // The pass and revision at which a transferred cell reached Save.
    pub(super) history_save: Option<(u64, u64)>,
    previous: Option<(usize, String)>,
    last_cell_click: Option<(Id, f64)>,
    col: usize,
    reveal: bool,
    offset: f32,
    viewport: Option<(Id, f32)>,
    drawn: Option<(Id, std::ops::Range<usize>)>,
    draft: Option<String>,
    draft_pass: u64,
    // A candidate is display-only. The recoverable draft and TextEdit's
    // selection and undo history contain only confirmed text.
    preedit: String,
    ime_frame: Option<u64>,
    focus_restored: bool,
    save_focus: Option<(u64, Id)>,
    error: Option<String>,
    reorder: Option<RowDrag>,
}

struct RowDrag {
    grip: Id,
    source: usize,
    target: Option<usize>,
    surface: String,
    revision: u64,
}

#[derive(Clone, Copy)]
enum Command {
    Insert,
    Move(usize),
    Stop,
    Delete,
}

#[derive(Clone, Copy, PartialEq)]
enum Finish {
    Cancel,
    Apply,
    Advance(bool),
}

pub(super) fn units(editor: &Editor) -> &'static str {
    match editor.design().prescription().units.length {
        LengthUnit::M => "m",
        LengthUnit::Mm => "mm",
        LengthUnit::Um => "µm",
    }
}

// TextEdit handles these directly, without a corresponding Text event.
// Keep deletion and local history in the same order as pasted or typed text.
fn draft_key(event: &Event) -> bool {
    match event {
        Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } => {
            matches!(key, Key::Backspace | Key::Delete)
                || modifiers.command && matches!(key, Key::Z | Key::Y)
                || modifiers.ctrl && matches!(key, Key::H | Key::K | Key::U | Key::W)
        }
        _ => false,
    }
}

fn accent(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(93, 218, 200)
    } else {
        Color32::from_rgb(6, 82, 78)
    }
}

fn blue(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(114, 189, 255)
    } else {
        Color32::from_rgb(21, 101, 183)
    }
}

fn cell_id(row: usize, col: usize) -> Id {
    Id::new(("prescription-cell", row, col))
}

pub(super) fn detector_gap_id(editor: &Editor) -> Id {
    cell_id(
        editor.design().prescription().surfaces.len() - 1,
        Column::Gap as usize,
    )
}

impl Table {
    fn draft_id(&self) -> Id {
        Id::new(("prescription-draft", self.draft_pass))
    }

    pub fn editing(&self) -> bool {
        self.draft.is_some()
    }

    // Process early navigation, Copy and history keys with the same selection,
    // precision and surface identity as an ordinary grid event. Unfocused
    // cells leave the event for the shell or the active control.
    pub(super) fn cell_command(
        &mut self,
        ctx: &Context,
        editor: &mut Editor,
        event: &Event,
    ) -> bool {
        let mut events = vec![event.clone()];
        self.input(ctx, editor, &mut events, false, &mut Default::default());
        if !events.is_empty() {
            return false;
        }
        // A later arrow can choose the previous index after a row move.
        // sync_selection must follow this selection, not the earlier ID.
        self.previous = self
            .selected_surface
            .map(|row| (row, editor.design().surface_id(row).into()));
        true
    }

    pub fn discard(&mut self, editor: &mut Editor) {
        editor.cancel();
        self.draft = None;
        self.preedit.clear();
        self.error = None;
    }

    fn column(&self) -> Column {
        Column::ALL[self.col]
    }

    fn select(&mut self, row: usize, col: usize) {
        self.selected_surface = Some(row);
        self.col = col;
        self.reveal = true;
        self.error = None;
    }

    // Follow the ID through external undo/redo, unless the diagram picked
    // another row in the meantime. A missing ID falls back to a valid neighbour.
    fn sync_selection(&mut self, editor: &Editor) {
        if self.editing() {
            if let Some(d) = editor.draft() {
                self.selected_surface = Some(d.row);
                self.col = d.column as usize;
                return;
            }
            // The host cancelled or replaced the document between frames.
            // Never apply stale text to a different prescription.
            self.draft = None;
            self.preedit.clear();
            self.error = None;
        }
        let Some(mut row) = self.selected_surface else {
            return;
        };
        let surfaces = &editor.design().prescription().surfaces;
        if let Some((last, id)) = &self.previous
            && row == *last
            && surfaces.get(row).is_none_or(|s| s.id != *id)
        {
            row = surfaces.iter().position(|s| s.id == *id).unwrap_or(row);
        }
        row = row.min(surfaces.len() - 1);
        self.selected_surface = Some(row);
        if self.previous.as_ref().is_none_or(|(last, _)| *last != row) {
            self.reveal = true;
        }
    }

    fn advance(&mut self, row: usize, count: usize, reverse: bool) -> bool {
        let n = Column::ALL.len();
        let index = row * n + self.col;
        let next = if reverse {
            index.saturating_sub(1)
        } else {
            (index + 1).min(count * n - 1)
        };
        self.select(next / n, next % n);
        next != index
    }

    fn structure(&mut self, editor: &mut Editor, row: usize, command: Command) {
        let p = editor.design().prescription();
        let count = p.surfaces.len();
        let (next, result) = match command {
            Command::Insert => {
                let used: HashSet<_> = p.surfaces.iter().map(|s| s.id.as_str()).collect();
                let id = (count + 1..)
                    .map(|n| format!("s{n}"))
                    .find(|id| *id != p.sensor.id && !used.contains(id.as_str()))
                    .unwrap();
                let after = &p.surfaces[row];
                let surface = Interface {
                    id,
                    shape: Shape::Plane {},
                    medium: after.medium.clone(),
                    semi_diameter: after.semi_diameter,
                    gap: 0.005 / p.units.length.metres(),
                };
                (row + 1, editor.insert(row + 1, surface))
            }
            Command::Move(to) => (to, editor.reorder(row, to)),
            Command::Stop => (row, editor.set_stop(row)),
            Command::Delete => (row.min(count.saturating_sub(2)), editor.delete(row)),
        };
        match result {
            Ok(_) => self.select(next, self.col),
            Err(e) => self.error = Some(e.to_string()),
        }
        // Restore cell focus after drawing the grid on either outcome.
        // On rejection keep the original selection and its diagnostic.
        self.focus_restored = true;
    }

    fn start(&mut self, ctx: &Context, editor: &mut Editor, row: usize) {
        let col = self.column();
        let Some(value) = editor.text(row, col) else {
            return;
        };
        if let Err(err) = editor.stage(row, col, &value) {
            self.error = Some(err.to_string());
            return;
        }
        self.begin_text(ctx, value);
        // Send typing or paste to the editor in this very input pass.
        ctx.memory_mut(|m| m.request_focus(self.draft_id()));
    }

    fn other_input(ctx: &Context) -> bool {
        ctx.input(|i| {
            !i.focused
                || i.events.iter().any(|e| {
                    matches!(
                        e,
                        Event::PointerButton { .. }
                            | Event::MouseWheel { .. }
                            | Event::AccessKitActionRequest(_)
                            | Event::Key { pressed: true, .. }
                    )
                })
        })
    }

    // A Save disables the document and egui releases the focused cell.
    // Preserve keyboard ownership only for the lifetime of this table.
    pub(super) fn remember_save_cell(&mut self, ctx: &Context, editor: &Editor) {
        // A history command can already have resolved a transfer in this
        // pass. Otherwise a pending click or Tab may supersede the old cell.
        let revision = editor.design().revision();
        let resolved = self.history_save == Some((ctx.cumulative_pass_nr(), revision));
        self.save_focus = self
            .selected_surface
            .filter(|_| resolved || !Self::other_input(ctx))
            .map(|row| cell_id(row, self.col))
            .filter(|&id| ctx.memory(|m| m.has_focus(id)))
            .map(|id| (revision, id));
    }

    pub(super) fn resume_save_cell(
        &mut self,
        ctx: &Context,
        editor: &Editor,
        writing: bool,
        visible: bool,
    ) {
        let Some((revision, id)) = self.save_focus.take() else {
            return;
        };
        if revision != editor.design().revision()
            || self.selected_surface.map(|row| cell_id(row, self.col)) != Some(id)
            || self.editing()
            || editor.has_draft()
            || ctx.memory(|m| m.focused().is_some_and(|other| other != id))
            || Self::other_input(ctx)
        {
            return;
        }
        if writing {
            self.save_focus = Some((revision, id));
        } else if visible {
            // Defer focus until the end of the first enabled grid pass.
            // No trailing input from the dialog may edit this cell.
            self.return_to_lens();
        }
    }

    pub(super) fn selected_cell_id(&self) -> Option<Id> {
        self.selected_surface.map(|row| cell_id(row, self.col))
    }

    pub(super) fn return_to_lens(&mut self) {
        self.preedit.clear();
        self.focus_restored = true;
        self.reveal = true;
    }

    pub(super) fn resume_edit(&mut self) {
        self.focus_restored = self.editing();
    }

    pub fn restore_draft(
        &mut self,
        ctx: &Context,
        editor: &mut Editor,
        draft: meridian_project::recovery::DraftText,
    ) {
        self.select(draft.row, draft.column as usize);
        self.begin_text(ctx, draft.text);
        // Recompute diagnostics without applying even a valid recovery.
        self.error = self
            .stage(editor)
            .and_then(|()| editor.preview())
            .err()
            .map(|e| e.to_string());
    }

    fn begin_text(&mut self, ctx: &Context, value: String) {
        // Reset undo history when switching anchors. Seed the editor with
        // the original full-precision text even when typing to replace.
        let mut state = egui::text_edit::TextEditState::default();
        state.cursor.set_char_range(Some(CCursorRange::two(
            CCursor::new(0),
            CCursor::new(value.chars().count()),
        )));
        // Orca caches removed entries as defunct. Use a fresh node per edit,
        // keeping the same ID through validation, IME and local undo.
        // Several complete edits may arrive in a single egui pass.
        self.draft_pass = Id::new((ctx.cumulative_pass_nr(), self.draft_pass)).value();
        let id = self.draft_id();
        ctx.data_mut(|data| {
            let key = Id::new("previous-prescription-draft");
            if let Some(last) = data.get_temp::<Id>(key) {
                data.remove::<egui::text_edit::TextEditState>(last);
            }
            data.insert_temp(key, id);
        });
        state.store(ctx, id);
        self.draft = Some(value);
        // A recovery can precede the first draft widget. A pointer click
        // opening the editor can also clear focus as the widget appears.
        self.focus_restored = true;
        self.preedit.clear();
        self.error = None;
        self.reveal = true;
    }

    fn stage(&mut self, editor: &mut Editor) -> Result<(), Diagnostic> {
        let row = self.selected_surface.unwrap();
        editor.stage(row, self.column(), self.draft.as_ref().unwrap())
    }

    fn finish(&mut self, ctx: &Context, editor: &mut Editor, finish: Finish) {
        let row = self.selected_surface.unwrap();
        if finish == Finish::Cancel {
            self.discard(editor);
        } else {
            if let Err(err) = self.stage(editor).and_then(|()| editor.commit()) {
                self.error = Some(err.to_string());
                ctx.memory_mut(|m| m.request_focus(self.draft_id()));
                ctx.request_repaint();
                return;
            }
            self.draft = None;
            self.preedit.clear();
            self.error = None;
            if let Finish::Advance(reverse) = finish {
                self.advance(row, editor.design().prescription().surfaces.len(), reverse);
            }
        }
        let cell = cell_id(self.selected_surface.unwrap(), self.col);
        ctx.memory_mut(|m| m.request_focus(cell));
        self.reveal = true;
        ctx.request_repaint();
    }

    // Before the toolbar runs, distinguish an accessible grid transfer
    // from a request to activate another control. Only the previous pass's
    // visible rows could have been targeted. Confirm the hit again in row().
    fn leading_transfer(&self, ctx: &Context) -> Option<accesskit::NodeId> {
        let (scope, rows) = self.drawn.as_ref()?;
        ctx.input(|i| {
            let first = i.events.iter().find(|e| {
                !matches!(
                    e,
                    Event::PointerMoved(_)
                        | Event::MouseMoved(_)
                        | Event::Key { pressed: false, .. }
                )
            })?;
            let Event::AccessKitActionRequest(request) = first else {
                return None;
            };
            if !i.focused
                || !matches!(
                    request.action,
                    accesskit::Action::Focus | accesskit::Action::Click
                )
            {
                return None;
            }
            let target = |id: Id| accesskit::NodeId(id.value()) == request.target;
            rows.clone()
                .any(|row| {
                    (request.action == accesskit::Action::Click && target(scope.with(("row", row))))
                        || (0..Column::ALL.len()).any(|col| target(cell_id(row, col)))
                })
                .then_some(request.target)
        })
    }

    // Global shortcuts run before the table. Once typing has begun, take
    // history commands in order here. A later dialog shortcut and its input
    // must not move the pending text to a different field.
    pub(super) fn ordered_input(&self, ctx: &Context) -> bool {
        let transfer = if self.editing() {
            None
        } else {
            self.leading_transfer(ctx)
        };
        let owner = if let Some(target) = transfer {
            target
        } else {
            let Some(row) = self.selected_surface else {
                return false;
            };
            let id = if self.editing() {
                self.draft_id()
            } else {
                cell_id(row, self.col)
            };
            if !ctx
                .memory(|m| m.has_focus(id) || m.focused().is_none() && m.had_focus_last_frame(id))
            {
                return false;
            }
            accesskit::NodeId(id.value())
        };
        let mut cancelled = false;
        let started = ctx.input_mut(|i| {
            let mut started = false;
            for (n, event) in i.events.iter().enumerate() {
                match event {
                    // A leading activation owns its Enter or Space. After an
                    // edit, keep the request for the toolbar guard and discard
                    // the activation's keystrokes instead.
                    Event::AccessKitActionRequest(request)
                        if request.target != owner
                            && matches!(
                                request.action,
                                accesskit::Action::Focus | accesskit::Action::Click
                            ) =>
                    {
                        if started {
                            i.events.truncate(n + 1);
                        }
                        break;
                    }
                    Event::Copy if transfer.is_some() => started = true,
                    _ if self.editing() && draft_key(event) => started = true,
                    Event::Text(_)
                    | Event::Paste(_)
                    | Event::Cut
                    | Event::Ime(egui::ImeEvent::Commit(_))
                    | Event::Key {
                        key: Key::Enter | Key::F2,
                        pressed: true,
                        ..
                    } => started = true,
                    Event::Key {
                        key: Key::Tab,
                        pressed: true,
                        ..
                    } if self.editing() => started = true,
                    Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    } if self.editing() || started => {
                        cancelled = true;
                        started = true;
                    }
                    Event::Key {
                        key: Key::S | Key::O | Key::N | Key::I | Key::B,
                        pressed: true,
                        modifiers,
                        ..
                    } if modifiers.command => {
                        if started {
                            i.events.truncate(n);
                        }
                        break;
                    }
                    _ => {}
                }
            }
            started
        });
        // egui sees Escape and later Tab before the header is built. Do not
        // let the latter give the header the grid's remaining keystrokes.
        if cancelled {
            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        }
        started
    }

    // Consume only this grid's keys. The native TextEdit keeps its clipboard,
    // caret, selection, IME and local undo/redo until the transaction ends.
    fn input(
        &mut self,
        ctx: &Context,
        editor: &mut Editor,
        events: &mut Vec<Event>,
        after_transfer: bool,
        remaining: &mut std::vec::IntoIter<Event>,
    ) -> Option<Finish> {
        let selected = self.selected_surface?;
        if !after_transfer {
            let target = if self.editing() {
                self.draft_id()
            } else {
                cell_id(selected, self.col)
            };
            // Escape clears focus before widgets receive this pass's input.
            // Only the widget that actually lost focus may claim the cancel
            // and any earlier text. An unfocused draft owns no other keys.
            let owns_input = ctx.memory(|m| match m.focused() {
                Some(id) => id == target,
                None => {
                    m.had_focus_last_frame(target)
                        && events.iter().any(|event| {
                            matches!(
                                event,
                                Event::Key {
                                    key: Key::Escape,
                                    pressed: true,
                                    ..
                                }
                            )
                        })
                }
            });
            if !owns_input || !ctx.input(|i| i.focused) {
                return None;
            }
        }
        let mut count = editor.design().prescription().surfaces.len();
        let mut finish = None;
        let mut handled = false;
        // A shared iterator keeps repeated Tab transitions linear in the
        // number of events, without copying paste payloads.
        let frame = ctx.cumulative_frame_nr();
        // Preserve transaction boundaries. A later cell's candidate
        // must never absorb an earlier Tab in the same packet.
        if !self.preedit.is_empty() {
            self.ime_frame = Some(frame);
        }
        if remaining.len() == 0 {
            *remaining = std::mem::take(events).into_iter();
        }
        let mut stream = std::mem::take(remaining);
        let mut ime_key = false;
        let mut lost_cell = false;
        let mut transferred_history = false;
        for event in stream.by_ref() {
            if transferred_history
                && !self.editing()
                && let Event::Key {
                    key: Key::S,
                    pressed: true,
                    modifiers,
                    ..
                } = &event
                && modifiers.command
            {
                if modifiers.matches_exact(egui::Modifiers::COMMAND) {
                    self.history_save =
                        Some((ctx.cumulative_pass_nr(), editor.design().revision()));
                }
                break;
            }
            // History can delete the cell targeted earlier in this packet.
            // Keep consecutive Undo/Redo, but never copy or edit its neighbour.
            if lost_cell {
                match &event {
                    Event::Key {
                        key: Key::Z | Key::Y,
                        pressed: true,
                        modifiers,
                        ..
                    } if modifiers.command && !modifiers.alt => {}
                    Event::Key { pressed: false, .. } | Event::Copy => continue,
                    _ => break,
                }
            }
            let event = match event {
                Event::Ime(ImeEvent::Enabled) => continue,
                Event::Ime(ImeEvent::Disabled) => {
                    self.preedit.clear();
                    continue;
                }
                Event::Ime(ImeEvent::Preedit(candidate)) => {
                    if !candidate.is_empty() {
                        if !self.editing() {
                            self.start(ctx, editor, self.selected_surface.unwrap());
                        }
                        self.ime_frame = Some(frame);
                    }
                    self.preedit = candidate;
                    continue;
                }
                Event::Ime(ImeEvent::Commit(text)) => {
                    self.ime_frame = Some(frame);
                    self.preedit.clear();
                    Event::Text(text)
                }
                Event::Key {
                    key: key @ (Key::Escape | Key::Enter | Key::Tab),
                    pressed: true,
                    ..
                } if self.editing() && self.ime_frame == Some(frame) => {
                    if key == Key::Escape {
                        self.preedit.clear();
                    }
                    // Consume the confirm key, and keep later cell input
                    // out of this draft. Still deliver IME events above.
                    handled = true;
                    ime_key = true;
                    continue;
                }
                Event::Key { pressed: true, .. }
                | Event::Text(_)
                | Event::Paste(_)
                | Event::Cut
                    if ime_key || !self.preedit.is_empty() =>
                {
                    continue;
                }
                other => other,
            };
            let row = self.selected_surface.unwrap();
            match &event {
                Event::Paste(text) | Event::Text(text)
                    if text.len() > meridian_project::MAX_BYTES =>
                {
                    // Do not let a trailing Enter commit the previous value.
                    self.error = Some("Paste exceeds 8 MiB. Previous text retained.".into());
                    break;
                }
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    repeat,
                    ..
                } if !self.editing() => {
                    let last_col = Column::ALL.len() - 1;
                    match key {
                        Key::ArrowUp => self.select(row.saturating_sub(1), self.col),
                        Key::ArrowDown => self.select((row + 1).min(count - 1), self.col),
                        Key::ArrowLeft => self.select(row, self.col.saturating_sub(1)),
                        Key::ArrowRight => self.select(row, (self.col + 1).min(last_col)),
                        Key::Home => self.select(0, self.col),
                        Key::End => self.select(count - 1, self.col),
                        Key::Tab if self.advance(row, count, modifiers.shift) => (),
                        Key::Tab | Key::Escape => {
                            // The next keyboard target lies outside the grid.
                            events.push(event);
                            break;
                        }
                        Key::Enter | Key::F2 if !repeat => self.start(ctx, editor, row),
                        Key::Z | Key::Y if modifiers.command && !modifiers.alt => {
                            let id = editor.design().surface_id(row).to_owned();
                            let changed = if *key == Key::Y || modifiers.shift {
                                editor.redo()
                            } else {
                                editor.undo()
                            };
                            if let Err(e) = changed {
                                self.error = Some(e.to_string());
                                break;
                            }
                            transferred_history = after_transfer;
                            let surfaces = &editor.design().prescription().surfaces;
                            count = surfaces.len();
                            if let Some(index) = surfaces.iter().position(|s| s.id == id) {
                                self.select(index, self.col);
                            } else {
                                self.select(row.min(count - 1), self.col);
                                lost_cell = true;
                            }
                        }
                        _ => {
                            events.push(event);
                            continue;
                        }
                    }
                }
                Event::Copy if !self.editing() => {
                    ctx.copy_text(editor.text(row, self.column()).unwrap());
                }
                Event::Paste(value) | Event::Text(value)
                    if !self.editing() && !value.is_empty() =>
                {
                    self.start(ctx, editor, row);
                    events.push(event);
                    continue;
                }
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    repeat,
                    ..
                } if self.editing() && (!repeat || *key == Key::Tab) => {
                    finish = Some(match key {
                        Key::Escape => Finish::Cancel,
                        Key::Enter => Finish::Apply,
                        Key::Tab => Finish::Advance(modifiers.shift),
                        _ => {
                            events.push(event);
                            continue;
                        }
                    });
                    handled = true;
                    break;
                }
                _ => {
                    events.push(event);
                    continue;
                }
            }
            handled = true;
        }
        if finish.is_some() {
            if stream.as_slice().iter().any(|e| {
                matches!(
                    e,
                    Event::Key { pressed: true, .. }
                        | Event::Copy
                        | Event::Cut
                        | Event::Paste(_)
                        | Event::Text(_)
                        | Event::Ime(_)
                )
            }) {
                *remaining = stream;
            } else {
                events.extend(stream);
            }
        }
        if handled {
            ctx.memory_mut(|m| {
                m.move_focus(egui::FocusDirection::None);
                if self.editing() {
                    m.request_focus(self.draft_id());
                } else {
                    m.request_focus(cell_id(self.selected_surface.unwrap(), self.col));
                }
            });
        }
        finish
    }

    pub(super) fn height_for_pair(&self) -> f32 {
        2. * ROW + self.overhead(false)
    }

    // Space around the virtual rows for the title, toolbar, column headings
    // and either the cell readout or the draft field with its buttons.
    fn overhead(&self, tight: bool) -> f32 {
        match (tight, self.editing()) {
            (false, false) => 170.,
            (false, true) => 222.,
            (true, false) => 132.,
            (true, true) => 174.,
        }
    }

    pub fn show(&mut self, ui: &mut Ui, editor: &mut Editor) {
        self.sync_selection(editor);
        let enabled = ui.is_enabled() && (!editor.has_draft() || self.editing());
        // Hold later events until egui resolves the new target. In particular,
        // Enter would otherwise synthesize a click on the old focused cell.
        let release = |e: &Event| {
            matches!(
                e,
                Event::PointerButton {
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    ..
                }
            )
        };
        let activation = |e: &Event| {
            matches!(e, Event::AccessKitActionRequest(request)
                if matches!(request.action, accesskit::Action::Focus | accesskit::Action::Click))
        };
        let mut later = Vec::new();
        let mut remaining = std::vec::IntoIter::default();
        let mut finish = None;
        let mut keep_focus = false;
        if enabled {
            let mut events = ui.input_mut(|i| std::mem::take(&mut i.events));
            let transfer = |e: &Event| release(e) || !self.editing() && activation(e);
            let boundary = events.iter().position(transfer).filter(|&i| {
                events[i + 1..].iter().any(release)
                    || !self.editing()
                    || ui
                        .ctx()
                        .interaction_snapshot(|s| s.clicked != Some(self.draft_id()))
            });
            if let Some(i) = boundary {
                later = events.split_off(i + 1);
            }
            // egui records an AccessKit focus request before this pass. Like
            // a pointer release, it can transfer focus while drawing cells,
            // before TextEdit receives the preceding edits.
            let focus = events.iter().position(|e| {
                matches!(e, Event::AccessKitActionRequest(request)
                    if request.action == accesskit::Action::Focus
                        && request.target != accesskit::NodeId(self.draft_id().value()))
            });
            if let Some(i) = focus.or(boundary) {
                keep_focus = events[..i].iter().any(|e| {
                    draft_key(e)
                        || matches!(
                            e,
                            Event::Paste(_)
                                | Event::Text(_)
                                | Event::Copy
                                | Event::Cut
                                | Event::Ime(_)
                        )
                });
            }
            // ordered_input leaves a suffix only when focus moved first.
            // The destination cell is drawn after this call, so the old
            // draft must not consume its Enter, Tab or Escape.
            if !self.editing() || focus.is_none_or(|i| i + 1 == events.len()) {
                finish = self.input(ui.ctx(), editor, &mut events, false, &mut remaining);
            }
            keep_focus &= self.editing() && ui.memory(|m| m.has_focus(self.draft_id()));
            ui.input_mut(|i| i.events = events);
        }
        let size = ui.available_size();
        let tight = size.y < self.height_for_pair();
        ScrollArea::both()
            .id_salt("prescription-pane")
            .min_scrolled_width(0.)
            .min_scrolled_height(0.)
            .show(ui, |ui| {
                ui.set_width(size.x.max(MIN_WIDTH));
                ui.spacing_mut().item_spacing = vec2(5., if tight { 2. } else { 6. });
                ui.spacing_mut().button_padding = vec2(if size.x < 410. { 4. } else { 7. }, 4.);
                ui.spacing_mut().interact_size.y = 26.;
                ui.horizontal(|ui| {
                    ui.heading("Prescription");
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let n = editor.design().prescription().surfaces.len();
                        let noun = if n == 1 { "surface" } else { "surfaces" };
                        ui.label(
                            RichText::new(format!("{n} {noun}   ·   Lengths in {}", units(editor)))
                                .color(muted(ui)),
                        );
                    });
                });
                let edit_clicked = ui
                    .add_enabled_ui(enabled && !self.editing(), |ui| self.toolbar(ui, editor))
                    .inner;

                let height = if tight {
                    (size.y - self.overhead(true)).clamp(ROW, 2. * ROW)
                } else {
                    (size.y - self.overhead(false)).max(ROW)
                };
                let selected = (self.selected_surface, self.col);
                let grid_clicked = self.grid(ui, editor, height);
                let clicked = enabled && (grid_clicked || edit_clicked);
                // Only the resolved control may claim a tail. Multiple
                // transfers in one pass do not identify a unique destination.
                if clicked
                    && finish.is_none()
                    && !later.is_empty()
                    && !later.iter().any(|e| release(e) || activation(e))
                {
                    finish = self.input(ui.ctx(), editor, &mut later, true, &mut remaining);
                    ui.input_mut(|i| i.events.append(&mut later));
                }
                // Earlier rows may already have painted the old selection. Publish
                // keyboard focus and selected state together in the accessibility tree.
                if (self.selected_surface, self.col) != selected {
                    ui.ctx()
                        .request_discard("Synchronize the selected prescription cell");
                }
                // TextEdit consumes all of its input at once. Finish this
                // draft before handing any later keys to the next cell.
                let mut inline_error;
                loop {
                    inline_error = tight && self.editing() && self.error.is_some();
                    if !self.editing() {
                        if self.error.is_none() {
                            self.status(ui, editor);
                        }
                        break;
                    }
                    if remaining.len() == 0 {
                        self.edit_bar(ui, editor, &mut finish, inline_error, keep_focus || clicked);
                        break;
                    }
                    // An intermediate editor must not advance the surrounding
                    // layout or create extra clickable controls mid-packet.
                    let mut slot = ui.new_child(egui::UiBuilder::new().id_salt(self.draft_id()));
                    slot.set_clip_rect(Rect::NOTHING);
                    self.edit_bar(
                        &mut slot,
                        editor,
                        &mut finish,
                        inline_error,
                        keep_focus || clicked,
                    );
                    ui.ctx().request_discard("Show the final prescription edit");
                    let Some(action) = finish.take() else {
                        break;
                    };
                    let anchor = (self.selected_surface, self.col);
                    self.finish(ui.ctx(), editor, action);
                    if self.editing()
                        || (matches!(action, Finish::Advance(_))
                            && anchor == (self.selected_surface, self.col))
                    {
                        break;
                    }
                    let mut events = Vec::new();
                    finish = self.input(ui.ctx(), editor, &mut events, false, &mut remaining);
                    ui.input_mut(|i| i.events = events);
                }
                if let Some(error) = &self.error {
                    if !inline_error {
                        ui.colored_label(ui.visuals().error_fg_color, error);
                    }
                    if let Some(d) = editor.draft()
                        && d.diagnostics.len() > 1
                    {
                        ui.collapsing(format!("{} more errors", d.diagnostics.len() - 1), |ui| {
                            for issue in &d.diagnostics[1..] {
                                ui.colored_label(ui.visuals().error_fg_color, issue.to_string());
                            }
                        });
                    }
                }
            });
        // Leave other controls' input in this pass, never replay it in a later frame.
        if !later.is_empty() {
            ui.input_mut(|i| i.events.append(&mut later));
        }
        // Request focus after cell interactions. A click on Lens or the surface
        // name would otherwise count as an outside click on the target cell.
        if enabled
            && !self.editing()
            && std::mem::take(&mut self.focus_restored)
            && let Some(id) = self.selected_cell_id()
        {
            ui.memory_mut(|m| m.request_focus(id));
        }
        if let Some(action) = finish {
            self.finish(ui.ctx(), editor, action);
        }
        // A click outside an editable cell interrupts a pair.
        if self.editing()
            || !enabled
            || self
                .last_cell_click
                .is_some_and(|(_, at)| ui.input(|i| i.pointer.any_click() && i.time != at))
        {
            self.last_cell_click = None;
        }
        self.remember_selection(editor);
    }

    // Undo and redo can move a surface while only Plots is visible. Record
    // the new row before a diagram click can reuse the old row number.
    pub(super) fn sync_hidden(&mut self, editor: &Editor) {
        self.reorder = None;
        self.sync_selection(editor);
        self.remember_selection(editor);
    }

    pub(super) fn select_from_plot(&mut self, editor: &Editor, row: Option<usize>) {
        self.selected_surface = row;
        self.reveal = true;
        // Undo may arrive before the next paint of the table.
        self.remember_selection(editor);
    }

    fn remember_selection(&mut self, editor: &Editor) {
        self.previous = self
            .selected_surface
            .map(|row| (row, editor.design().surface_id(row).into()));
    }

    fn toolbar(&mut self, ui: &mut Ui, editor: &mut Editor) -> bool {
        let count = editor.design().prescription().surfaces.len();
        let row = self.selected_surface.unwrap_or(count - 1);
        let has = self.selected_surface.is_some();
        ui.horizontal(|ui| {
            let button = |ui: &mut Ui, label: &str, enabled, help: &str| {
                ui.add_enabled(enabled, egui::Button::new(label))
                    .on_disabled_hover_text(help)
                    .on_hover_text(help)
            };
            if button(ui, "+ Insert", true, "Insert a plane after the selection, inheriting the medium and aperture, with a new 5 mm gap.").clicked() {
                self.structure(editor, row, Command::Insert);
            }
            let stop = row == editor.design().stop();
            if button(ui, "Delete", has && !stop, if stop { "Choose another stop before deleting this surface." } else { "Delete this surface and its following gap." }).clicked() {
                self.structure(editor, row, Command::Delete);
            }
            if button(ui, "Move up", has && row > 0, "Move the surface, medium and gap up one row.").clicked() {
                self.structure(editor, row, Command::Move(row - 1));
            }
            if button(ui, "Move down", has && row + 1 < count, "Move the surface, medium and gap down one row.").clicked() {
                self.structure(editor, row, Command::Move(row + 1));
            }
            if button(ui, "Set stop", has && !stop, "Use the selected surface as the aperture stop.").clicked() {
                self.structure(editor, row, Command::Stop);
            }
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                let edit = button(ui, "Edit", has, "Edit the selected cell at full precision (Enter).");
                if edit.clicked() {
                    self.start(ui.ctx(), editor, row);
                }
                edit.clicked_by(egui::PointerButton::Primary)
            }).inner
        }).inner
    }

    fn drop_row(&mut self, ui: &Ui, editor: &mut Editor, target: Option<(usize, Rect)>) -> bool {
        let Some(mut drag) = self.reorder.take() else {
            return false;
        };
        if !ui.is_enabled()
            || self.editing()
            || editor.has_draft()
            || ui.input(|i| {
                !i.focused
                    || i.key_pressed(Key::Escape)
                    || i.raw
                        .events
                        .iter()
                        .any(|e| matches!(e, Event::MouseWheel { .. } | Event::PointerGone))
            })
            || editor.design().revision() != drag.revision
            || editor
                .design()
                .prescription()
                .surfaces
                .get(drag.source)
                .is_none_or(|r| r.id != drag.surface)
        {
            return false;
        }
        if ui.ctx().dragged_id() == Some(drag.grip) && ui.input(|i| i.pointer.primary_down()) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            if let Some((to, rect)) = target
                && to != drag.source
            {
                let y = if to < drag.source {
                    rect.top() + 1.
                } else {
                    rect.bottom() - 1.
                };
                ui.painter().hline(rect.x_range(), y, (2.5, accent(ui)));
            }
            drag.target = target.map(|(index, _)| index).filter(|&i| i != drag.source);
            self.reorder = Some(drag);
            return false;
        }
        if ui.ctx().drag_stopped_id() == Some(drag.grip)
            && ui.input(|i| i.pointer.primary_released())
            && let Some((to, _)) = target
            && to != drag.source
        {
            self.select(drag.source, self.col);
            self.structure(editor, drag.source, Command::Move(to));
            ui.ctx()
                .request_discard("Refresh the reordered prescription");
            return true;
        }
        false
    }

    fn grid(&mut self, ui: &mut Ui, editor: &mut Editor, height: f32) -> bool {
        let mut clicked = false;
        let count = editor.design().prescription().surfaces.len();
        let scrolling = count as f32 * ROW > height;
        let width = ui.available_width() - if scrolling { 12. } else { 0. };
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            // egui also sends nearby clicks to cells just inside the clip.
            // Give the heading and the space below the rows their own direct
            // hits, without adding focusable controls or capturing drags.
            let (r, _) = ui.allocate_exact_size(vec2(width, 29.), Sense::CLICK);
            let p = ui.painter();
            p.rect_filled(r, 3., muted(ui).linear_multiply(0.11));
            for (i, label) in HEADINGS.iter().enumerate() {
                let cell = bounds(r, i);
                let right = i > 0;
                let anchor = if right {
                    cell.right_center() - vec2(7., 0.)
                } else {
                    cell.left_center() + vec2(8., 0.)
                };
                let align = if right {
                    Align2::RIGHT_CENTER
                } else {
                    Align2::LEFT_CENTER
                };
                p.text(anchor, align, label, FontId::proportional(12.5), muted(ui));
                ui.interact(cell, ui.id().with(("header", i)), Sense::hover())
                    .on_hover_text(HELP[i]);
            }
            // The rows abut the column headings. Do not extend painting or
            // drop targets into the headings and the cell readout below.
            ui.visuals_mut().clip_rect_margin = 0.;
            let mut scroll = ScrollArea::vertical()
                .id_salt("prescription-rows")
                .max_height(height)
                .min_scrolled_height(ROW)
                .auto_shrink([false, true]);
            // Keep a visible selection in view across resizes and pane
            // switches. Preserve deliberate scrolling away from that row,
            // even if a footer notice changes the height or the pane ID changes.
            let viewport = (ui.id(), height);
            if let Some((id, old_height)) = self.viewport.replace(viewport)
                && (id, old_height) != viewport
            {
                scroll = scroll.vertical_scroll_offset(self.offset);
                if let Some(row) = self.selected_surface {
                    let top = row as f32 * ROW;
                    self.reveal |= top < self.offset + old_height && top + ROW > self.offset;
                }
            }
            if std::mem::take(&mut self.reveal)
                && let Some(row) = self.selected_surface
            {
                let top = row as f32 * ROW;
                scroll = scroll
                    .vertical_scroll_offset(self.offset.clamp((top + ROW - height).max(0.), top));
            }
            self.offset = scroll
                .show_rows(ui, ROW, count, |ui, rows| {
                    self.drawn = Some((ui.id(), rows.clone()));
                    // A later pointer move may share the release packet. Use the
                    // actual up event for the drop, even when it missed the grid.
                    let pointer = ui
                        .input(|i| {
                            if i.pointer.primary_released() {
                                i.raw.events.iter().find_map(|e| match e {
                                    Event::PointerButton {
                                        pos,
                                        button: egui::PointerButton::Primary,
                                        pressed: false,
                                        ..
                                    } => Some(*pos),
                                    _ => None,
                                })
                            } else {
                                i.pointer.interact_pos()
                            }
                        })
                        .filter(|&pos| {
                            ui.clip_rect().contains(pos)
                                && ui.ctx().layer_id_at(pos) == Some(ui.layer_id())
                        });
                    let mut target = None;
                    for row in rows {
                        let (r, _) = ui.allocate_exact_size(vec2(width, ROW), Sense::hover());
                        if pointer.is_some_and(|pos| r.contains(pos)) {
                            target = Some((row, r));
                        }
                        clicked |= self.row(ui, editor, r, row);
                    }
                    // Publish once after all rows have read the same revision.
                    clicked |= self.drop_row(ui, editor, target);
                })
                .state
                .offset
                .y;
            ui.interact(
                ui.available_rect_before_wrap(),
                ui.id().with("below-rows"),
                Sense::CLICK,
            );
        });
        clicked
    }

    fn row(&mut self, ui: &mut Ui, editor: &mut Editor, rect: Rect, row: usize) -> bool {
        let p = ui.painter();
        let selected = self.selected_surface == Some(row);
        let name = editor.design().surface_id(row).to_owned();
        let stop = editor.design().stop() == row;
        let cell = bounds(rect, 0);
        let response = ui.interact(cell, ui.id().with(("row", row)), Sense::click());
        let number_width = if row < 99 { 32. } else { 40. };
        let movable = ui.is_enabled()
            && !self.editing()
            && !editor.has_draft()
            && editor.design().prescription().surfaces.len() > 1;
        // The existing surface button owns keyboard and accessibility focus.
        // Only the number strip captures pointer drags.
        let grip = ui.interact(
            cell.with_max_x(cell.left() + number_width + 2.),
            ui.id().with(("row-grip", row)),
            if movable {
                Sense::click_and_drag() - Sense::focusable_noninteractive()
            } else {
                Sense::hover()
            },
        );
        if movable
            && grip.drag_started_by(egui::PointerButton::Primary)
            && ui.input(|i| {
                i.pointer
                    .press_origin()
                    .is_some_and(|p| grip.interact_rect.contains(p))
            })
        {
            self.error = None;
            self.last_cell_click = None;
            self.reorder = Some(RowDrag {
                grip: grip.id,
                source: row,
                target: None,
                surface: name.clone(),
                revision: editor.design().revision(),
            });
        }
        let dragging = self.reorder.as_ref().is_some_and(|d| d.grip == grip.id);
        if dragging {
            p.rect_filled(rect, 0., accent(ui).linear_multiply(0.14));
            p.rect_filled(rect.with_max_x(rect.min.x + 3.), 0., accent(ui));
        } else if selected {
            p.rect_filled(rect, 0., blue(ui).linear_multiply(0.11));
            p.rect_filled(rect.with_max_x(rect.min.x + 3.), 0., blue(ui));
        } else if response.hovered() && !self.editing() {
            p.rect_filled(rect, 0., muted(ui).linear_multiply(0.09));
        }
        p.hline(
            rect.x_range(),
            rect.bottom(),
            (1., muted(ui).linear_multiply(0.22)),
        );
        if movable {
            let color = if grip.hovered() || dragging {
                accent(ui)
            } else {
                muted(ui)
            };
            for x in [cell.left() + 7., cell.left() + 11.] {
                for y in [-4., 0., 4.] {
                    p.circle_filled(pos2(x, cell.center().y + y), 1., color);
                }
            }
        }
        let index = cell.left_center() + vec2(number_width, 0.);
        p.text(
            index,
            Align2::RIGHT_CENTER,
            row + 1,
            FontId::monospace(11.5),
            muted(ui),
        );
        let pos = index + vec2(8., 0.);
        let width = cell.right() - pos.x - 3.;
        let label = p.layout_no_wrap(
            name.clone(),
            FontId::proportional(13.5),
            ui.visuals().text_color(),
        );
        let label = if label.size().x <= width {
            label
        } else {
            let mut job = egui::text::LayoutJob::simple_singleline(
                name.clone(),
                FontId::proportional(13.5),
                ui.visuals().text_color(),
            );
            job.wrap.max_width = width;
            job.wrap.max_rows = 1;
            p.layout_job(job)
        };
        p.galley(
            pos - vec2(0., label.size().y * 0.5 + if stop { 6. } else { 0. }),
            label,
            ui.visuals().text_color(),
        );
        if stop {
            p.text(
                pos + vec2(0., 9.),
                Align2::LEFT_CENTER,
                "STOP",
                FontId::proportional(10.5),
                accent(ui),
            );
        }
        let caption = format!(
            "Surface {} · {name}{}",
            row + 1,
            if stop { " · Stop" } else { "" }
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &caption)
        });
        let accessible_click = |id| {
            ui.input(|i| i.focused && i.has_accesskit_action_request(id, accesskit::Action::Click))
        };
        let mut clicked = response.clicked_by(egui::PointerButton::Primary)
            || grip.clicked_by(egui::PointerButton::Primary);
        if response.clicked() || grip.clicked_by(egui::PointerButton::Primary) {
            clicked |= accessible_click(response.id);
            self.last_cell_click = None;
            if self.editing() {
                self.resume_edit();
            } else if !editor.has_draft() {
                self.select(row, self.col);
                self.focus_restored = true;
            }
            ui.ctx().request_repaint();
        }
        if movable && grip.hovered() {
            grip.on_hover_cursor(egui::CursorIcon::Grab).on_hover_text(
                "Drag the row number to move the surface, medium and following gap together.",
            );
        } else {
            response.on_hover_text(&caption);
        }
        for (col, column) in Column::ALL.iter().copied().enumerate() {
            let cell = bounds(rect, col + 1);
            let id = cell_id(row, col);
            let response = ui.interact(cell, id, Sense::click());
            let primary = response.clicked_by(egui::PointerButton::Primary);
            clicked |= primary;
            let value = editor.text(row, column).unwrap();
            let active = selected && col == self.col;
            let failed = editor.draft().is_some_and(|d| {
                d.diagnostics
                    .iter()
                    .any(|e| e.row == Some(row) && e.column == Some(column))
            });
            if active || failed {
                let color = if failed {
                    ui.visuals().error_fg_color
                } else {
                    blue(ui)
                };
                p.rect_filled(cell.shrink(1.), 3., color.linear_multiply(0.09));
                p.rect_stroke(cell.shrink(1.), 3., (1.5, color), StrokeKind::Inside);
            } else if response.hovered() && !self.editing() {
                p.rect_filled(cell.shrink(1.), 3., muted(ui).linear_multiply(0.1));
            }
            let (text, font) = compact(&value, column, cell.width(), ui);
            p.text(
                cell.right_center() - vec2(7., 0.),
                Align2::RIGHT_CENTER,
                text,
                font,
                if !active {
                    ui.visuals().text_color()
                } else if ui.visuals().dark_mode {
                    blue(ui)
                } else {
                    // Keep the number legible over both the selected row
                    // and the blue or red cell highlight.
                    Color32::from_rgb(14, 83, 151)
                },
            );
            let mut title = format!("{caption} · {}", column.label());
            if column != Column::Medium {
                title.push(' ');
                title.push_str(units(editor));
            }
            ui.ctx().accesskit_node_builder(id, |node| {
                node.set_role(accesskit::Role::Cell);
                node.set_row_index(row);
                node.set_column_index(col);
                node.set_label(title.as_str());
                node.set_value(value.as_str());
                node.set_selected(active);
                node.set_description(format!("{value}. Press Enter to edit"));
            });
            if self.editing() && response.clicked() {
                self.resume_edit();
            }
            let focus =
                ui.input(|input| input.has_accesskit_action_request(id, accesskit::Action::Focus));
            if !self.editing()
                && !editor.has_draft()
                && (response.clicked() || focus || response.gained_focus())
            {
                self.select(row, col);
                response.request_focus();
                // Accept a handoff only on the requested cell as it is
                // drawn. A stale or off-screen target cannot claim keys.
                clicked |= response.has_focus() && (focus || accessible_click(id));
                // egui's double/triple-click count spans unrelated widgets.
                if primary {
                    let target = id.with(editor.design().revision());
                    let now = ui.input(|i| i.time);
                    let delay = ui.ctx().options(|o| o.input_options.max_double_click_delay);
                    if let Some((prior, at)) = self.last_cell_click.replace((target, now))
                        && active
                        && prior == target
                        && at < now
                        && now - at < delay
                    {
                        self.start(ui.ctx(), editor, row);
                    }
                }
                ui.ctx().request_repaint();
            }
            response.on_hover_text(format!("{title}\n{}", readout(&value)));
        }
        clicked
    }

    fn status(&self, ui: &mut Ui, editor: &Editor) {
        if let Some(drag) = &self.reorder {
            let from = drag.source + 1;
            let message = match drag.target {
                Some(to) => {
                    let side = if to < drag.source { "before" } else { "after" };
                    format!("Move row {from} {side} row {}", to + 1)
                }
                None => format!("Drag row {from} onto another row"),
            };
            ui.horizontal(|ui| {
                ui.label(RichText::new(message).strong().color(accent(ui)));
            });
            ui.label(
                RichText::new("Medium and gap move with the surface   ·   Esc to cancel")
                    .size(12.)
                    .color(muted(ui)),
            );
            return;
        }
        if let Some(row) = self.selected_surface {
            let col = self.column();
            let value = editor.text(row, col).unwrap();
            let unit = if col == Column::Medium || value == "Plane" {
                ""
            } else {
                units(editor)
            };
            let label =
                if col == Column::Gap && row + 1 == editor.design().prescription().surfaces.len() {
                    "Detector gap"
                } else {
                    col.label()
                };
            ui.horizontal(|ui| {
                ui.label(RichText::new(label).color(muted(ui)));
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("{} {unit}", readout(&value)))
                            .monospace()
                            .color(blue(ui)),
                    )
                    .truncate(),
                );
            });
        }
        ui.label(
            RichText::new("Enter to edit   ·   Tab to advance   ·   Final gap to detector")
                .size(12.)
                .color(muted(ui)),
        );
    }

    fn edit_bar(
        &mut self,
        ui: &mut Ui,
        editor: &mut Editor,
        finish: &mut Option<Finish>,
        inline_error: bool,
        keep_focus: bool,
    ) {
        let row = self.selected_surface.unwrap();
        let col = self.column();
        let has_grid = |s: &str| s.contains(['\n', '\r', '\t']);
        let multiline = has_grid(self.draft.as_ref().unwrap())
            || ui.input(|i| {
                i.events
                    .iter()
                    .any(|e| matches!(e, Event::Paste(s) if has_grid(s)))
            });
        let label = format!("Row {}   ·   {}", row + 1, col.label());
        let composing =
            !self.preedit.is_empty() || self.ime_frame == Some(ui.ctx().cumulative_frame_nr());
        let applicable = !composing && ui.input(|i| i.focused);
        ui.horizontal(|ui| {
            if !self.preedit.is_empty() {
                // Reuse the heading row even in the short layout. Limit
                // display work without truncating the eventual commit.
                let preview: String = self.preedit.chars().take(128).collect();
                ui.label(RichText::new(&label).strong());
                ui.add(
                    egui::Label::new(format!("Composing  {preview}"))
                        .truncate()
                        .show_tooltip_when_elided(false),
                );
                return;
            }
            if inline_error && let Some(error) = &self.error {
                ui.add(
                    egui::Label::new(RichText::new(error).color(ui.visuals().error_fg_color))
                        .wrap(),
                );
                return;
            }
            ui.label(RichText::new(&label).strong());
            let hint = if multiline {
                "Tab-separated paste"
            } else if col == Column::Medium {
                if editor.design().imaging().is_some() {
                    "Air, index or glass"
                } else {
                    "Air or numeric index"
                }
            } else {
                units(editor)
            };
            ui.label(RichText::new(hint).color(muted(ui)));
        });
        let id = self.draft_id();
        // A click outside the text box would normally clear focus before
        // TextEdit reads its input. Keep the native caret, IME and undo.
        // Change this policy for the text widget only.
        let surrender = keep_focus.then(|| {
            ui.memory_mut(|m| m.request_focus(id));
            ui.ctx().options_mut(|o| {
                std::mem::replace(
                    &mut o.input_options.surrender_focus_on,
                    egui::SurrenderFocusOn::Never,
                )
            })
        });
        // egui remembers the focused widget while the window is blurred,
        // and a click can focus the field inside TextEdit. Any raw IME
        // events still here belong to another target. Keep its packet
        // intact and unavailable to the draft, even on a refocus click.
        let suspend = !ui.is_enabled()
            || ui.input(|i| {
                !i.focused || i.events.iter().any(|event| matches!(event, Event::Ime(_)))
            });
        let withheld = suspend.then(|| ui.input_mut(|i| std::mem::take(&mut i.events)));
        let text = self.draft.as_mut().unwrap();
        let response = if multiline {
            // Scroll long pastes inside the text field and keep Apply and Cancel below it.
            let room =
                ui.available_height() - ui.spacing().interact_size.y - ui.spacing().item_spacing.y;
            ScrollArea::vertical()
                .id_salt("paste")
                .max_height(room.clamp(27., 87.))
                .min_scrolled_height(27.)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(text)
                            .id(id)
                            .desired_rows(2)
                            .desired_width(f32::INFINITY)
                            .font(FontId::monospace(14.))
                            .return_key(None),
                    )
                })
                .inner
        } else {
            ui.add(
                egui::TextEdit::singleline(text)
                    .id(id)
                    .desired_width(f32::INFINITY)
                    .margin(6)
                    .font(FontId::monospace(14.))
                    .return_key(None),
            )
        };
        if let Some(events) = withheld {
            ui.input_mut(|i| i.events = events);
        }
        if let Some(saved) = surrender {
            ui.ctx()
                .options_mut(|o| o.input_options.surrender_focus_on = saved);
        }
        if ui.is_enabled() && std::mem::take(&mut self.focus_restored) {
            response.request_focus();
            ui.ctx().request_repaint();
        }
        if !response.has_focus() || !ui.is_enabled() {
            self.preedit.clear();
        }
        if composing && self.preedit.is_empty() {
            ui.ctx().request_repaint();
        }
        let mut changed = response.changed();
        let rejected_paste = multiline && !changed && self.error.is_some() && has_grid(text);
        ui.horizontal(|ui| {
            // The highlighted diagnostic belongs to one cell, but a grid
            // paste is atomic. Keep its outcome beside Apply and Cancel.
            if rejected_paste {
                ui.label(RichText::new("No cells changed").strong());
            }
            if !multiline {
                let options: &[&str] = match col {
                    Column::Radius => &["Plane"],
                    Column::Medium if editor.design().imaging().is_some() => {
                        &["Air", "N-BK7", "N-F2"]
                    }
                    Column::Medium => &["Air"],
                    _ => &[],
                };
                for option in options {
                    if ui
                        .add_enabled(applicable, egui::Button::new(*option))
                        .clicked()
                    {
                        *text = (*option).into();
                        response.request_focus();
                        changed = true;
                    }
                }
            }
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(
                        applicable,
                        egui::Button::new(RichText::new("Apply").color(Color32::WHITE))
                            .fill(Color32::from_rgb(8, 119, 109)),
                    )
                    .on_hover_text("Apply the whole edit (Enter)")
                    .clicked()
                {
                    *finish = Some(Finish::Apply);
                }
                if ui
                    .button("Cancel")
                    .on_hover_text("Discard the edit (Escape)")
                    .clicked()
                {
                    *finish = Some(Finish::Cancel);
                }
            });
        });
        if changed && let Err(e) = self.stage(editor) {
            // A sequence of individually small inputs can also exceed the
            // limit. Keep the visible text and the journal in agreement.
            self.draft = editor.draft().map(|d| d.text.clone());
            self.error = Some(format!("{e}. Previous text retained."));
            *finish = None;
        } else if changed {
            self.error = None;
        }
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_label(label);
            node.clear_invalid();
            node.clear_description();
            if let Some(err) = &self.error {
                node.set_invalid(accesskit::Invalid::True);
                let description = if rejected_paste {
                    format!("{err}. No cells changed.")
                } else {
                    err.clone()
                };
                node.set_description(description);
            }
        });
    }
}

fn bounds(row: Rect, column: usize) -> Rect {
    const SPLIT: [f32; 6] = [0., 0.26, 0.44, 0.64, 0.82, 1.];
    Rect::from_min_max(
        pos2(row.left() + row.width() * SPLIT[column], row.top()),
        pos2(row.left() + row.width() * SPLIT[column + 1], row.bottom()),
    )
}

fn muted(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(173, 193, 211)
    } else {
        Color32::from_rgb(77, 99, 120)
    }
}

// Use a round-trip exponent in the selected readout when a long run of
// zeros would hide the significant digits. Editing and copying use the
// original text in file units.
fn readout(value: &str) -> std::borrow::Cow<'_, str> {
    if value.len() > 24
        && let Ok(x) = value.parse::<f64>()
    {
        return format!("{x:e}").into();
    }
    value.into()
}

fn compact(value: &str, col: Column, width: f32, ui: &Ui) -> (String, FontId) {
    let font = FontId::monospace(if width < 73. { 12. } else { 13. });
    if col == Column::Medium && value == "1" {
        return ("Air".into(), font);
    }
    let fits = |s: &str, font: &FontId| {
        ui.painter()
            .layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE)
            .size()
            .x
            <= width - 10.
    };
    if fits(value, &font) {
        return (value.into(), font);
    }
    let Ok(x) = value.parse::<f64>() else {
        return ("…".into(), font);
    };
    let exact = if (0.001..10000.).contains(&x.abs()) {
        value.to_owned()
    } else {
        format!("{x:e}")
    };
    // Only shrink a label if even the shortest marked prefix would
    // lose the first significant digit, the sign or the exponent.
    for candidate in [font.clone(), FontId::monospace(10.)] {
        if fits(&exact, &candidate) {
            return (exact, candidate);
        }
        if let Some(label) = prefix_label(&exact, |s| fits(s, &candidate)) {
            return (label, candidate);
        }
    }
    ("…".into(), font)
}

// Keep a prefix of the shortest decimal representation. Rounding
// 1.49999999 and 1.50000001 to the same number hides which side of
// a critical angle the lens is on. The mantissa is ASCII and the
// width increases with each digit in the monospaced grid.
fn prefix_label(exact: &str, fits: impl Fn(&str) -> bool) -> Option<String> {
    let (mantissa, exponent) = exact.split_at(exact.find('e').unwrap_or(exact.len()));
    let mut lo = mantissa.find('.')? + 1;
    let mut hi = mantissa.len();
    let mut best = None;
    while lo < hi {
        let end = lo + (hi - lo) / 2;
        let prefix = &mantissa[..end];
        let label = format!("{prefix}…{exponent}");
        if fits(&label) {
            if prefix.bytes().any(|b| matches!(b, b'1'..=b'9')) {
                best = Some(label);
            }
            lo = end + 1;
        } else {
            hi = end;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Modifiers, Pos2, RawInput};
    use meridian_project::Design;

    fn key(key: Key) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }

    fn primary(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    fn command(k: Key) -> Event {
        let mut event = key(k);
        if let Event::Key { modifiers, .. } = &mut event {
            *modifiers = Modifiers::COMMAND;
        }
        event
    }

    fn copied(out: &egui::FullOutput) -> Vec<&str> {
        out.platform_output
            .commands
            .iter()
            .filter_map(|cmd| match cmd {
                egui::OutputCommand::CopyText(t) => Some(t.as_str()),
                _ => None,
            })
            .collect()
    }

    struct Probe {
        ctx: Context,
        editor: Editor,
        table: Table,
        size: egui::Vec2,
    }

    impl Probe {
        fn new() -> Self {
            let ctx = Context::default();
            ctx.enable_accesskit();
            let mut probe = Self {
                ctx,
                editor: Editor::load(include_str!("../../../examples/singlet.json"), 1).unwrap(),
                table: Table::default(),
                size: vec2(445., 395.),
            };
            probe.frame(vec![]);
            probe.click_cell(0, 0);
            assert_eq!(probe.table.selected_surface, Some(0));
            probe
        }

        fn click_cell(&mut self, row: usize, col: usize) {
            let pos = self
                .ctx
                .read_response(cell_id(row, col))
                .unwrap()
                .rect
                .center();
            self.click(pos);
        }

        fn button(&mut self, label: &str) -> (accesskit::NodeId, Pos2) {
            let tree = self.frame(vec![]).platform_output.accesskit_update.unwrap();
            let (id, node) = tree
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label))
                .unwrap();
            assert_eq!(node.role(), accesskit::Role::Button);
            let bounds = node.bounds().unwrap();
            (
                *id,
                pos2(
                    (bounds.x0 + bounds.x1) as f32 / 2.,
                    (bounds.y0 + bounds.y1) as f32 / 2.,
                ),
            )
        }

        fn activate_button(&mut self, label: &str, accessible: bool) -> egui::FullOutput {
            let (target, position) = self.button(label);
            if accessible {
                self.frame(vec![Event::AccessKitActionRequest(
                    accesskit::ActionRequest {
                        action: accesskit::Action::Click,
                        target,
                        data: None,
                    },
                )])
            } else {
                self.click(position)
            }
        }

        fn click(&mut self, pos: Pos2) -> egui::FullOutput {
            self.frame(vec![Event::PointerMoved(pos), primary(pos, true)]);
            self.frame(vec![primary(pos, false)])
        }

        fn frame(&mut self, events: Vec<Event>) -> egui::FullOutput {
            self.window(true, events)
        }

        fn window(&mut self, focused: bool, mut events: Vec<Event>) -> egui::FullOutput {
            // Release after each synthetic key press, as winit does.
            for i in 0..events.len() {
                let mut event = events[i].clone();
                if let Event::Key { pressed, .. } = &mut event {
                    *pressed = false;
                    events.push(event);
                }
            }
            let input = RawInput {
                focused,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                events,
                ..Default::default()
            };
            self.ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    self.table.show(ui, &mut self.editor);
                });
            })
        }
    }

    fn movable_lens() -> Probe {
        let mut p = Probe::new();
        // The original rear cap would cross the launch plane if moved first.
        p.editor.stage(1, Column::Radius, "-51").unwrap();
        p.editor.commit().unwrap();
        p.editor = Editor::load(p.editor.design().to_json(), 2).unwrap();
        p.frame(vec![]);
        p
    }

    fn number(p: &Probe, row: usize) -> Pos2 {
        let first = p.ctx.read_response(cell_id(row, 0)).unwrap().rect;
        // The first numeric cell spans fractions 0.26 to 0.44 of the row.
        pos2(
            first.left() - first.width() * (0.26 / 0.18) + 15.,
            first.center().y,
        )
    }

    fn start_move(p: &mut Probe, row: usize) -> Pos2 {
        let from = number(p, row);
        let to = number(p, 1 - row);
        p.frame(vec![Event::PointerMoved(from), primary(from, true)]);
        p.frame(vec![Event::PointerMoved(to)]);
        to
    }

    #[test]
    fn drag_number_reorders_only_on_release_and_keeps_column() {
        for row in [0, 1] {
            let mut p = movable_lens();
            let before = p.editor.design().to_json().to_owned();
            let mut expected = p.editor.design().prescription().surfaces.clone();
            expected.reverse();
            p.click_cell(row, 1);
            let to = start_move(&mut p, row);
            assert_eq!(p.editor.design().to_json(), before);
            assert!(!p.editor.can_undo());
            p.frame(vec![primary(to, false)]);
            assert_eq!(p.editor.design().revision(), 3);
            assert_eq!(p.editor.design().prescription().surfaces, expected);
            assert_eq!(p.editor.design().stop(), 1);
            assert_eq!(p.table.selected_surface, Some(1 - row));
            assert!(p.ctx.memory(|m| m.has_focus(cell_id(1 - row, 1))));
            assert!(p.editor.undo().unwrap());
            assert_eq!(p.editor.design().to_json(), before);
            assert!(!p.editor.can_undo());
            assert!(p.editor.redo().unwrap());
            assert_eq!(p.editor.design().prescription().surfaces, expected);
        }
    }

    #[test]
    fn drag_number_uses_release_position_even_when_pointer_moves_again() {
        for landed in [false, true] {
            let mut p = movable_lens();
            let valid = start_move(&mut p, 0);
            let outside = pos2(valid.x, p.size.y - 4.);
            let (release, after) = if landed {
                (valid, outside)
            } else {
                (outside, valid)
            };
            p.frame(vec![primary(release, false), Event::PointerMoved(after)]);
            assert_eq!(p.editor.design().stop(), usize::from(landed));
        }
    }

    fn long_lens() -> Probe {
        let mut p = movable_lens();
        let mut model = p.editor.design().prescription().clone();
        for i in 2..200 {
            let mut plane = model.surfaces[1].clone();
            plane.id = format!("s{i}");
            plane.shape = Shape::Plane {};
            model.surfaces.push(plane);
        }
        p.editor = Editor::new(Design::compile(model, 3).unwrap());
        p.frame(vec![]);
        p
    }

    // Show part of s10 above the first full row and part of s15 below
    // the last one. Measure the viewport independently of egui's clip.
    fn partial_rows() -> (Probe, f32, f32) {
        let mut p = long_lens();
        p.table.select(12, 1);
        p.table.offset = 10. * ROW + 17.;
        p.table.viewport = Some((Id::NULL, -1.));
        let out = p.frame(vec![]);
        let top = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Rect(r) if r.rect.height() == 29. => Some(r.rect.bottom()),
                _ => None,
            })
            .expect("column heading");
        let bottom = top + p.table.viewport.unwrap().1;
        for (row, edge) in [(10, top), (15, bottom)] {
            let cell = p.ctx.read_response(cell_id(row, 1)).unwrap();
            assert!(cell.rect.top() < edge && edge < cell.rect.bottom());
        }
        (p, top, bottom)
    }

    #[test]
    fn partial_row_paint_and_hit_boxes_stop_at_both_edges() {
        let (mut p, top, bottom) = partial_rows();
        let out = p.frame(vec![]);
        for row in [10, 15] {
            let name = format!("s{row}");
            let label = out
                .shapes
                .iter()
                .find(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == name))
                .unwrap();
            let cell = p.ctx.read_response(cell_id(row, 1)).unwrap();
            for r in [label.clip_rect, cell.interact_rect] {
                assert!(
                    r.top() >= top && r.bottom() <= bottom,
                    "{name}: {r:?} vs {top}..{bottom}"
                );
            }
        }
    }

    #[test]
    fn partial_row_clicks_distinguish_both_sides_of_the_edge() {
        for (row, dy) in [(10, 1.), (15, -1.)] {
            for strip in [false, true] {
                let (mut p, top, bottom) = partial_rows();
                let edge = if row == 10 { top } else { bottom };
                let x = if strip {
                    number(&p, row).x
                } else {
                    p.ctx
                        .read_response(cell_id(row, 1))
                        .unwrap()
                        .rect
                        .center()
                        .x
                };
                p.click(pos2(x, edge - dy));
                assert_eq!(
                    p.table.selected_surface,
                    Some(12),
                    "outside row {row}, strip {strip}"
                );
                p.click(pos2(x, edge + dy));
                assert_eq!(
                    p.table.selected_surface,
                    Some(row),
                    "inside row {row}, strip {strip}"
                );
            }
        }
    }

    #[test]
    fn partial_row_drops_respect_the_viewport() {
        for (row, dy) in [(10, 1.), (15, -1.)] {
            for inside in [false, true] {
                let (mut p, top, bottom) = partial_rows();
                let edge = if row == 10 { top } else { bottom };
                let from = number(&p, 12);
                let to = pos2(from.x, edge + if inside { dy } else { -dy });
                p.frame(vec![Event::PointerMoved(from), primary(from, true)]);
                p.frame(vec![Event::PointerMoved(to)]);
                assert_eq!(
                    p.table.reorder.as_ref().unwrap().target,
                    inside.then_some(row)
                );
                p.frame(vec![primary(to, false)]);
                assert_eq!(p.editor.can_undo(), inside);
                let dest = if inside { row } else { 12 };
                assert_eq!(p.editor.design().surface_id(dest), "s12");
            }
        }
    }

    #[test]
    fn drag_number_scroll_cancels_and_the_grip_adds_no_tab_stop() {
        let mut p = long_lens();
        let to = start_move(&mut p, 0);
        let handle = p.ctx.dragged_id().unwrap();
        assert!(!p.ctx.read_response(handle).unwrap().sense.is_focusable());
        p.frame(vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0., -320.),
            modifiers: Modifiers::NONE,
        }]);
        p.frame(vec![primary(to, false)]);
        for _ in 0..30 {
            p.frame(vec![]);
        }
        assert!(p.table.offset > ROW);
        assert_eq!(p.editor.design().revision(), 3);
        assert!(!p.editor.can_undo());
    }

    #[test]
    fn drag_number_never_overrides_a_newer_revision() {
        let mut p = movable_lens();
        let to = start_move(&mut p, 0);
        p.editor.stage(1, Column::Radius, "-52").unwrap();
        p.editor.commit().unwrap();
        let newer = p.editor.design().to_json().to_owned();
        p.frame(vec![primary(to, false)]);
        assert_eq!(p.editor.design().to_json(), newer);
    }

    #[test]
    fn drag_number_rejection_keeps_source_ready_for_repair() {
        let mut p = Probe::new();
        p.click_cell(1, 0);
        let to = start_move(&mut p, 1);
        p.frame(vec![primary(to, false)]);
        assert_eq!(p.editor.design().revision(), 1);
        assert!(!p.editor.can_undo());
        assert!(
            p.table
                .error
                .as_ref()
                .is_some_and(|e| e.contains("launch before"))
        );
        assert_eq!(copied(&p.frame(vec![Event::Copy])), ["-50"]);
    }

    #[test]
    fn drag_number_cancellation_and_missed_targets_leave_no_history() {
        for cause in [
            "escape", "window", "hidden", "outside", "same", "draft", "name", "click",
        ] {
            let mut p = movable_lens();
            let mut from = number(&p, 1);
            let mut to = number(&p, 0);
            if cause == "draft" {
                p.frame(vec![Event::Paste("1e".into()), key(Key::Enter)]);
            }
            if cause == "name" {
                from.x += 40.;
            }
            p.frame(vec![Event::PointerMoved(from), primary(from, true)]);
            if cause != "click" {
                p.frame(vec![Event::PointerMoved(to)]);
            }
            match cause {
                "escape" => {
                    p.frame(vec![key(Key::Escape)]);
                }
                "window" => {
                    p.window(false, vec![]);
                }
                "hidden" => p.table.sync_hidden(&p.editor),
                "outside" => to.y = p.size.y - 4.,
                "same" | "click" => to = from,
                _ => {}
            }
            p.frame(vec![Event::PointerMoved(to), primary(to, false)]);
            assert_eq!(p.editor.design().revision(), 2, "{cause}");
            assert!(!p.editor.can_undo(), "{cause}");
            if cause == "draft" {
                assert_eq!(p.editor.draft().unwrap().text, "1e");
            }
            if cause == "click" {
                assert_eq!(p.table.selected_surface, Some(1));
                assert!(!p.table.editing());
            }
        }
    }

    #[test]
    fn surface_name_keeps_the_column_and_moves_keyboard_focus() {
        let mut p = Probe::new();
        p.click_cell(0, Column::Gap as usize);
        let (_, rear) = p.button("Surface 2 · rear");
        let tree = p.click(rear).platform_output.accesskit_update.unwrap();
        let gap = detector_gap_id(&p.editor);
        assert_eq!(tree.focus, accesskit::NodeId(gap.value()));
        let mut selected = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.is_selected() == Some(true));
        let (id, cell) = selected.next().unwrap();
        assert_eq!(*id, tree.focus);
        assert_eq!(cell.role(), accesskit::Role::Cell);
        assert!(selected.next().is_none());
        let copied = p.frame(vec![Event::Copy]);
        assert!(copied.platform_output.commands.iter().any(
            |c| matches!(c, egui::OutputCommand::CopyText(value) if value == "49.152542372881356")
        ));
        p.frame(vec![key(Key::ArrowUp), key(Key::Enter)]);
        let draft = p.editor.draft().unwrap();
        assert_eq!((draft.row, draft.column), (0, Column::Gap));
    }

    #[test]
    fn accessible_surface_activation_interrupts_a_pointer_click_pair() {
        let mut p = Probe::new();
        let (front, _) = p.button("Surface 1 · front · Stop");
        // Probe::new clicked the front radius. A row activation by assistive
        // technology counts as a separate interaction even without a pointer.
        p.frame(vec![Event::AccessKitActionRequest(
            accesskit::ActionRequest {
                action: accesskit::Action::Click,
                target: front,
                data: None,
            },
        )]);
        assert!(p.ctx.memory(|m| m.has_focus(cell_id(0, 0))));
        p.click_cell(0, 0);
        assert!(!p.table.editing());
    }

    #[test]
    fn other_surface_and_cell_clicks_leave_the_draft_ready_for_typing() {
        let mut p = Probe::new();
        p.frame(vec![Event::Paste("bad".into())]);
        p.frame(vec![key(Key::Enter)]);
        let (_, rear) = p.button("Surface 2 · rear");
        p.click(rear);
        assert!(p.ctx.memory(|m| m.has_focus(p.table.draft_id())));
        p.click_cell(1, 1);
        let draft = p.editor.draft().unwrap();
        assert_eq!(p.table.selected_surface, Some(0));
        assert_eq!(draft.diagnostics.len(), 1);
        p.frame(vec![Event::Text("5".into())]);
        assert_eq!(p.editor.draft().unwrap().text, "bad5");
        p.frame(vec![key(Key::Escape)]);
        assert!(p.ctx.memory(|m| m.has_focus(cell_id(0, 0))));
    }

    #[test]
    fn pointer_opened_drafts_accept_the_first_keystroke() {
        for toolbar in [false, true] {
            let mut p = Probe::new();
            if toolbar {
                let (_, edit) = p.button("Edit");
                p.click(edit);
            } else {
                p.click_cell(0, 0);
            }
            assert!(p.table.editing());
            assert!(
                p.ctx.memory(|m| m.has_focus(p.table.draft_id())),
                "toolbar={toolbar}"
            );
            p.frame(vec![Event::Text("51.125".into())]);
            p.frame(vec![key(Key::Enter)]);
            assert_eq!(p.editor.text(0, Column::Radius).unwrap(), "51.125");
        }
    }

    #[test]
    fn structure_buttons_return_keyboard_focus_to_the_resulting_cell() {
        for accessible in [false, true] {
            let mut p = Probe::new();
            p.frame(vec![Event::Paste("55".into()), key(Key::Enter)]);
            for (label, row, name, value) in [
                ("+ Insert", 1, "s3", "Plane"),
                ("Move up", 0, "s3", "Plane"),
                ("Move down", 1, "s3", "Plane"),
                ("Delete", 1, "rear", "-50"),
                ("Set stop", 1, "rear", "-50"),
            ] {
                let result = p.activate_button(label, accessible);
                let tree = result.platform_output.accesskit_update.unwrap();
                assert_eq!(p.editor.design().surface_id(row), name);
                assert_eq!(p.table.selected_surface, Some(row));
                assert_eq!(
                    tree.focus,
                    accesskit::NodeId(cell_id(row, 0).value()),
                    "{label}"
                );
                assert_eq!(copied(&p.frame(vec![Event::Copy])), [value], "{label}");
            }
            assert_eq!(p.editor.design().stop(), 1);
            p.frame(vec![key(Key::Enter)]);
            let d = p.editor.draft().unwrap();
            assert_eq!((d.row, d.column), (1, Column::Radius));
        }
    }

    #[test]
    fn rejected_move_keeps_the_diagnostic_and_focus_for_correction() {
        for accessible in [false, true] {
            let mut p = Probe::new();
            p.click_cell(1, 0);
            let result = p.activate_button("Move up", accessible);
            assert_eq!(p.editor.design().revision(), 1);
            assert_eq!(p.editor.design().surface_id(1), "rear");
            assert_eq!(p.editor.design().stop(), 0);
            assert_eq!(p.table.selected_surface, Some(1));
            assert_eq!(
                p.table.error.as_deref(),
                Some("object.launch_z: launch before the clear edge of row 1")
            );
            assert_eq!(
                result.platform_output.accesskit_update.unwrap().focus,
                accesskit::NodeId(cell_id(1, 0).value())
            );
            assert_eq!(copied(&p.frame(vec![Event::Copy])), ["-50"]);
            // Correct the clear edge without clicking the row again.
            p.frame(vec![Event::Paste("-51".into()), key(Key::Enter)]);
            assert_eq!(p.editor.text(1, Column::Radius).unwrap(), "-51");
            p.activate_button("Move up", accessible);
            assert!(p.table.error.is_none());
            assert_eq!(p.editor.design().revision(), 3);
            assert_eq!(p.editor.design().surface_id(0), "rear");
            assert_eq!(p.editor.design().stop(), 1);
            assert_eq!(copied(&p.frame(vec![Event::Copy])), ["-51"]);
        }
    }

    #[test]
    fn tab_to_insert_and_activate_does_not_repeat_the_command_on_enter() {
        for activate in [Key::Space, Key::Enter] {
            let mut p = Probe::new();
            let mut back = key(Key::Tab);
            if let Event::Key { modifiers, .. } = &mut back {
                modifiers.shift = true;
            }
            let target = p.button("+ Insert").0;
            for _ in 0..10 {
                p.frame(vec![back.clone()]);
                if p.frame(vec![])
                    .platform_output
                    .accesskit_update
                    .unwrap()
                    .focus
                    == target
                {
                    break;
                }
            }
            assert_eq!(
                p.frame(vec![])
                    .platform_output
                    .accesskit_update
                    .unwrap()
                    .focus,
                target
            );
            let out = p.frame(vec![key(activate)]);
            assert_eq!(p.editor.design().surface_id(1), "s3");
            assert_eq!(
                out.platform_output.accesskit_update.unwrap().focus,
                accesskit::NodeId(cell_id(1, 0).value())
            );
            p.frame(vec![key(Key::Enter)]);
            assert_eq!(p.editor.design().prescription().surfaces.len(), 3);
            assert_eq!(p.editor.draft().unwrap().row, 1);
        }
    }

    #[test]
    fn only_the_toolbar_edit_button_claims_coalesced_input() {
        for label in ["Edit", "+ Insert"] {
            let mut p = Probe::new();
            let pos = p.button(label).1;
            p.frame(vec![Event::PointerMoved(pos), primary(pos, true)]);
            p.frame(vec![primary(pos, false), Event::Paste("47".into())]);
            if label == "Edit" {
                let d = p.editor.draft().unwrap();
                assert_eq!(
                    (d.row, d.column, d.text.as_str()),
                    (0, Column::Radius, "47")
                );
            } else {
                assert!(!p.editor.has_draft());
                assert_eq!(p.editor.design().prescription().surfaces.len(), 3);
            }
        }
    }

    #[test]
    fn rapid_clicks_only_start_an_edit_for_the_same_cell_twice() {
        // Probe starts with a real pointer click on the front radius.
        let mut p = Probe::new();
        for (row, col) in [(0, 1), (1, 1), (0, 1)] {
            p.click_cell(row, col);
            assert_eq!((p.table.selected_surface, p.table.col), (Some(row), col));
            assert!(!p.table.editing() && !p.editor.has_draft());
        }
        // egui counts this as a triple-click because of the previous cells.
        p.click_cell(0, 1);
        let draft = p.editor.draft().unwrap();
        assert_eq!((draft.row, draft.column), (0, Column::Gap));
        p.frame(vec![key(Key::Escape)]);
        assert!(!p.table.editing() && !p.editor.has_draft());
    }

    #[test]
    fn a_double_click_uses_the_configured_interval() {
        let mut p = Probe::new();
        p.click_cell(0, 0);
        assert!(p.table.editing());
        p.frame(vec![key(Key::Escape)]);
        p.ctx
            .options_mut(|o| o.input_options.max_double_click_delay = 0.001);
        p.click_cell(0, 0);
        p.click_cell(0, 0);
        assert!(!p.table.editing());
        p.frame(vec![key(Key::Enter)]);
        assert!(p.table.editing());
    }

    #[test]
    fn each_edit_has_a_fresh_accessible_entry_and_releases_old_undo_state() {
        let mut p = Probe::new();
        let enter = |p: &mut Probe, label: &str| {
            let tree = p
                .frame(vec![key(Key::Enter)])
                .platform_output
                .accesskit_update
                .unwrap();
            let (_, node) = tree.nodes.iter().find(|(id, _)| *id == tree.focus).unwrap();
            assert!(node.label().unwrap().contains(label));
            assert_eq!(
                p.ctx.data(|d| d.count::<egui::text_edit::TextEditState>()),
                1
            );
            tree.focus
        };
        let radius = enter(&mut p, "Radius");
        p.frame(vec![Event::Text("0".into()), key(Key::Enter)]);
        assert_eq!(
            p.frame(vec![])
                .platform_output
                .accesskit_update
                .unwrap()
                .focus,
            radius
        );
        p.frame(vec![key(Key::Escape)]);
        p.frame(vec![key(Key::ArrowRight); 3]);
        let aperture = enter(&mut p, "Clear semi-diameter");
        assert_ne!(radius, aperture);
        p.frame(vec![key(Key::Escape)]);
        assert_ne!(aperture, enter(&mut p, "Clear semi-diameter"));
    }

    #[test]
    fn oversized_paste_preserves_the_recoverable_text() {
        let mut p = Probe::new();
        let oversized = || Event::Paste("x".repeat(meridian_project::MAX_BYTES + 1));
        p.frame(vec![oversized()]);
        assert!(!p.table.editing() && !p.editor.has_draft());
        p.frame(vec![Event::Paste("33 mm".into())]);
        p.frame(vec![
            oversized(),
            key(Key::Tab),
            Event::Text("7".into()),
            key(Key::Enter),
        ]);
        assert_eq!(p.table.draft.as_deref(), Some("33 mm"));
        assert_eq!(p.editor.draft().unwrap().text, "33 mm");
        assert!(p.table.error.as_ref().unwrap().contains("8 MiB"));
        assert_eq!(p.editor.design().revision(), 1);
    }

    #[test]
    fn narrow_numeric_cells_retain_sign_and_order_of_magnitude() {
        for scale in [1., 1.25, 1.5, 2.] {
            let ctx = Context::default();
            let mut input = RawInput::default();
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(scale);
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let width = (MIN_WIDTH - 12.) * 0.18; // include the row scrollbar
                    assert_eq!(ctx.pixels_per_point(), scale);
                    let label = |s: &str| {
                        let (text, font) = compact(s, Column::Radius, width, ui);
                        let galley =
                            ui.painter()
                                .layout_no_wrap(text.clone(), font, Color32::WHITE);
                        assert!(galley.size().x <= width - 10., "{text} at {scale}");
                        text
                    };
                    assert_eq!(label("Plane"), "Plane");
                    assert_eq!(compact("1", Column::Medium, width, ui).0, "Air");
                    for x in [
                        -f64::MAX,
                        -f64::MIN_POSITIVE,
                        -f64::from_bits(1),
                        -0.00100000001,
                        -1.999999999,
                        -9999.9999999,
                        1e-40,
                        1.234567891234567e100,
                        1e50,
                    ] {
                        let exact = x.to_string();
                        assert_eq!(readout(&exact).parse::<f64>(), Ok(x));
                        let shown = label(&exact);
                        assert_eq!(shown.starts_with('-'), x < 0., "{x:e} shown as {shown}");
                        if let Some((prefix, suffix)) = shown.split_once('…') {
                            let expected = if (0.001..10000.).contains(&x.abs()) {
                                exact
                            } else {
                                format!("{x:e}")
                            };
                            assert!(
                                prefix.contains('.') && expected.starts_with(prefix),
                                "{x:e} shown as {shown}"
                            );
                            assert!(prefix.bytes().any(|b| matches!(b, b'1'..=b'9')));
                            assert_eq!(
                                suffix,
                                &expected[expected.find('e').unwrap_or(expected.len())..]
                            );
                        } else {
                            assert_eq!(shown.parse::<f64>(), Ok(x));
                        }
                    }
                });
            });
        }
    }

    #[test]
    fn medium_cells_distinguish_the_two_sides_of_the_critical_angle() {
        for width in [MIN_WIDTH, 445., 725.] {
            let mut p = Probe::new();
            p.size.x = width;
            p.editor = Editor::load(
                include_str!("../../../data/validation/critical-angle.json"),
                1,
            )
            .unwrap();
            p.frame(vec![]);
            p.frame(vec![key(Key::ArrowRight), key(Key::ArrowRight)]);
            assert_eq!(p.table.column(), Column::Medium);
            for (index, prefix) in [("1.49999999", "1.49"), ("1.50000001", "1.50")] {
                p.frame(vec![Event::Paste(index.into()), key(Key::Enter)]);
                assert_eq!(
                    p.editor.text(0, Column::Medium).as_deref(),
                    Some(index),
                    "draft {:?}, error {:?}",
                    p.table.draft,
                    p.table.error
                );
                let output = p.frame(vec![Event::Copy]);
                assert_eq!(copied(&output), [index]);
                let rect = p.ctx.read_response(cell_id(0, 2)).unwrap().rect;
                let shown = output
                    .shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        egui::Shape::Text(t) if rect.contains(t.pos) => {
                            assert!(rect.contains_rect(t.galley.rect.translate(t.pos.to_vec2())));
                            Some(t.galley.text())
                        }
                        _ => None,
                    })
                    .expect("painted medium");
                if width < 500. {
                    assert!(
                        shown.starts_with(prefix) && shown.ends_with('…'),
                        "{index} displayed as {shown}"
                    );
                    assert!(index.starts_with(shown.trim_end_matches('…')));
                } else {
                    assert_eq!(shown, index);
                }
                let tree = output.platform_output.accesskit_update.unwrap();
                let (_, cell) = tree.nodes.iter().find(|(id, _)| *id == tree.focus).unwrap();
                assert_eq!(cell.role(), accesskit::Role::Cell);
                assert_eq!(cell.value(), Some(index));
            }
        }
    }

    #[test]
    fn edit_and_copy_full_precision_then_undo_the_draft_first() {
        let mut p = Probe::new();
        p.frame(vec![key(Key::End), key(Key::ArrowRight)]);
        let output = p.frame(vec![Event::Copy]);
        assert!(output.platform_output.commands.iter().any(|cmd| matches!(
            cmd, egui::OutputCommand::CopyText(value) if value == "49.152542372881356"
        )));
        p.frame(vec![Event::Text("0.048 m".into())]);
        assert_eq!(p.editor.draft().unwrap().text, "0.048 m");
        p.frame(vec![command(Key::Z)]);
        assert_eq!(p.editor.draft().unwrap().text, "49.152542372881356");
        p.frame(vec![key(Key::Escape)]);
        assert!(!p.editor.has_draft());
        p.frame(vec![Event::Paste("48000 µm".into()), key(Key::Tab)]);
        assert_eq!(p.editor.text(1, Column::Gap).unwrap(), "48");
        assert_eq!(p.table.column(), Column::Medium);
        assert!(p.editor.undo().unwrap());
        assert_eq!(p.editor.text(1, Column::Gap).unwrap(), "49.152542372881356");
    }

    #[test]
    fn plane_aliases_copy_as_plane_and_keep_the_radius_focused() {
        for event in [Event::Text("Infinity".into()), Event::Paste("∞".into())] {
            let mut p = Probe::new();
            p.frame(vec![event]);
            let output = p.frame(vec![key(Key::Enter)]);
            assert!(!p.editor.has_draft());
            assert_eq!(
                output.platform_output.accesskit_update.unwrap().focus,
                accesskit::NodeId(cell_id(0, 0).value())
            );
            assert_eq!(copied(&p.frame(vec![Event::Copy])), ["Plane"]);
            assert_eq!(p.editor.design().stop(), 0);
            assert!(p.editor.undo().unwrap());
            assert_eq!(copied(&p.frame(vec![Event::Copy])), ["50"]);
        }
    }

    #[test]
    fn plane_repair_and_document_replacement_do_not_leak_drafts() {
        let mut p = Probe::new();
        p.frame(vec![key(Key::F2)]);
        p.frame(vec![Event::Text("0".into()), key(Key::Enter)]);
        assert!(p.table.error.as_ref().unwrap().contains("Plane"));
        let output = p.frame(vec![]);
        let tree = output.platform_output.accesskit_update.unwrap();
        let (_, button) = tree
            .nodes
            .iter()
            .find(|(_, n)| n.role() == accesskit::Role::Button && n.label() == Some("Plane"))
            .unwrap();
        let b = button.bounds().unwrap();
        let pos = pos2((b.x0 + b.x1) as f32 * 0.5, (b.y0 + b.y1) as f32 * 0.5);
        for pressed in [true, false] {
            p.frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]);
        }
        assert_eq!(p.editor.draft().unwrap().text, "Plane");
        p.frame(vec![key(Key::Enter)]);
        assert_eq!(p.editor.text(0, Column::Radius).unwrap(), "Plane");
        p.frame(vec![Event::Paste("45".into())]);
        assert!(p.table.editing());
        p.editor = Editor::load(include_str!("../../../examples/singlet.json"), 99).unwrap();
        p.table.selected_surface = None;
        p.frame(vec![]);
        assert!(!p.table.editing());
        assert_eq!(p.editor.text(0, Column::Radius).unwrap(), "50");
    }

    #[test]
    fn rectangular_paste_reports_the_specific_bad_cell_and_preserves_the_model() {
        let mut p = Probe::new();
        let original = p.editor.design().to_json().to_owned();
        let bad = "51\t5\t1.51\t10\r\n-49\t0\tAir\t10";
        let error = "row 2, Gap — expected a positive length";
        let description = |out: &egui::FullOutput| {
            let update = out.platform_output.accesskit_update.as_ref().unwrap();
            let (_, node) = update
                .nodes
                .iter()
                .find(|(id, _)| *id == update.focus)
                .expect("focused AccessKit node");
            assert_eq!(node.role(), accesskit::Role::MultilineTextInput);
            assert_eq!(node.label(), Some("Row 1   ·   Radius"));
            node.description().map(str::to_owned)
        };
        p.frame(vec![Event::Paste(bad.into())]);
        let has_notice = |out: &egui::FullOutput| {
            out.shapes.iter().any(|s| {
                matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == "No cells changed"
                    && !t.galley.elided && t.galley.rows.len() == 1
                    && s.clip_rect.expand(1.).contains_rect(t.visual_bounding_rect()))
            })
        };
        assert!(!has_notice(&p.frame(vec![])));
        p.frame(vec![key(Key::Enter)]);
        let rejected = p.frame(vec![]);
        assert!(has_notice(&rejected));
        assert_eq!(
            description(&rejected),
            Some(format!("{error}. No cells changed."))
        );
        p.size = vec2(400., 246.);
        let compact = p.frame(vec![]);
        assert!(has_notice(&compact));
        assert_eq!(
            description(&compact),
            Some(format!("{error}. No cells changed."))
        );
        let draft = p.editor.draft().unwrap();
        assert_eq!(draft.text, bad);
        assert_eq!(draft.diagnostics[0].row, Some(1));
        assert_eq!(draft.diagnostics[0].column, Some(Column::Gap));
        assert_eq!(p.editor.design().to_json(), original);
        assert!(p.table.editing());
        p.frame(vec![key(Key::Escape)]);
        assert!(!p.table.editing());
        p.frame(vec![Event::Paste(bad.replace("-49\t0", "-49\t42"))]);
        let corrected = p.frame(vec![]);
        assert!(!has_notice(&corrected));
        assert_eq!(description(&corrected), None);
        p.frame(vec![key(Key::Enter)]);
        assert_eq!(p.editor.text(1, Column::Gap).unwrap(), "42");
        assert!(p.editor.undo().unwrap());
        assert_eq!(p.editor.design().to_json(), original);
    }

    #[test]
    fn rectangular_paste_converts_mixed_units_and_commits_as_one_undo_step() {
        let mut p = Probe::new();
        let original = p.editor.design().to_json().to_owned();
        let pasted = "0.052 m\t6250 µm\r\n−51 mm\t0.048125 m";

        p.frame(vec![Event::Paste(pasted.into())]);
        assert_eq!(p.editor.design().to_json(), original);
        assert_eq!(p.editor.design().revision(), 1);
        assert!(!p.editor.can_undo());

        p.frame(vec![key(Key::Enter)]);
        assert_eq!(p.editor.text(0, Column::Radius).unwrap(), "52");
        assert_eq!(p.editor.text(0, Column::Gap).unwrap(), "6.25");
        assert_eq!(p.editor.text(1, Column::Radius).unwrap(), "-51");
        assert_eq!(p.editor.text(1, Column::Gap).unwrap(), "48.125");
        let committed = p.editor.design().to_json().to_owned();
        assert_eq!(p.editor.design().revision(), 2);
        assert!(p.editor.undo().unwrap());
        assert_eq!(p.editor.design().to_json(), original);
        assert!(!p.editor.can_undo());
        assert!(p.editor.redo().unwrap());
        assert_eq!(p.editor.design().to_json(), committed);
    }

    #[test]
    fn inserting_moving_and_deleting_respects_the_stop_and_selected_id() {
        let mut p = Probe::new();
        p.table.structure(&mut p.editor, 0, Command::Insert);
        assert_eq!(p.table.selected_surface, Some(1));
        assert_eq!(p.editor.text(1, Column::Radius).unwrap(), "Plane");
        let id = p.editor.design().surface_id(1).to_owned();
        p.frame(vec![]);
        p.table.structure(&mut p.editor, 1, Command::Move(0));
        p.frame(vec![]);
        assert_eq!(p.editor.design().surface_id(0), id);
        assert_eq!(p.editor.design().stop(), 1);
        assert!(p.editor.undo().unwrap());
        p.frame(vec![]);
        assert_eq!(p.table.selected_surface, Some(1));
        p.table.structure(&mut p.editor, 1, Command::Stop);
        p.table.structure(&mut p.editor, 1, Command::Delete);
        assert!(p.table.error.as_ref().unwrap().contains("different stop"));
        p.table.structure(&mut p.editor, 0, Command::Stop);
        p.table.structure(&mut p.editor, 1, Command::Delete);
        assert_eq!(p.editor.design().surface_id(1), "rear");
        assert_eq!(p.editor.design().stop(), 0);
    }

    #[test]
    fn returning_from_a_study_reveals_the_selected_cell_after_plots_only() {
        for (width, button) in [(510., true), (770., false), (1280., true), (1280., false)] {
            let ctx = Context::default();
            ctx.enable_accesskit();
            let mut bench = crate::Bench::new(&ctx).unwrap();
            let draw = |bench: &mut crate::Bench, width, events| {
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 570.))),
                    events,
                    ..Default::default()
                };
                ctx.run(input, |ctx| bench.paint(ctx))
                    .platform_output
                    .accesskit_update
                    .unwrap()
            };
            bench.editor.stage(1, Column::Radius, "-51").unwrap();
            bench.editor.commit().unwrap();
            bench.submit();
            let data = bench.editor.design().to_json().to_owned();
            bench.table.select(1, Column::Gap as usize);
            bench.show_plots = true;
            draw(&mut bench, 510., vec![]);
            if button {
                bench.study_lens(&ctx);
            } else {
                bench.open_study(&ctx);
            }
            let tree = draw(&mut bench, width, vec![]);
            let event = if button {
                let back = tree
                    .nodes
                    .iter()
                    .find(|(_, n)| n.label() == Some("Back to editor"))
                    .unwrap();
                let bounds = back.1.bounds().unwrap();
                let x_range = |label| {
                    tree.nodes
                        .iter()
                        .find(|(_, n)| n.label() == Some(label) || n.value() == Some(label))
                        .unwrap_or_else(|| panic!("missing {label} at {width}"))
                        .1
                        .bounds()
                        .unwrap()
                };
                let export = x_range("Export…");
                assert!(x_range("Read-only").x1 < export.x0 && export.x1 < bounds.x0);
                Event::AccessKitActionRequest(accesskit::ActionRequest {
                    action: accesskit::Action::Click,
                    target: back.0,
                    data: None,
                })
            } else {
                key(Key::Escape)
            };
            draw(&mut bench, width, vec![event]);
            assert!(!bench.study.as_ref().unwrap().open);
            draw(&mut bench, width, vec![]);
            let tree = draw(&mut bench, width, vec![]);
            let label = tree
                .nodes
                .iter()
                .find(|(id, _)| *id == tree.focus)
                .and_then(|(_, n)| n.label());
            assert_eq!(
                label,
                Some("Surface 2 · rear · Gap mm"),
                "width {width}, button {button}"
            );
            assert_eq!(bench.editor.design().to_json(), data);
            assert!(bench.editor.can_undo() && bench.dirty());
            draw(&mut bench, width, vec![key(Key::Enter)]);
            assert!(bench.table.editing());
        }
    }

    #[test]
    fn short_windows_show_both_surfaces_and_keep_the_detector_reachable() {
        let ctx = Context::default();
        ctx.enable_accesskit();
        let mut bench = crate::Bench::new(&ctx).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !bench.current() {
            bench.collect();
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        let frame = |bench: &mut crate::Bench, size, scale, events| {
            let mut input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                events,
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(scale);
            ctx.run(input, |ctx| bench.paint(ctx))
        };
        let small = vec2(510., 570.);
        for (size, scale, dark) in [
            (vec2(1280., 820.), 1., false),
            (vec2(1024., 642.), 1.25, true),
            (vec2(770., 600.), 2., true),
            (vec2(955., 570.), 1.25, true),
            (small, 1.5, false),
        ] {
            bench.dark = dark;
            bench.theme(&ctx);
            if size.x == 955. {
                // A saved minimum-width split leaves less space than the Lens tab.
                let rect = Rect::from_min_size(Pos2::ZERO, vec2(426., 419.));
                ctx.data_mut(|d| {
                    d.insert_persisted(
                        Id::new("editor"),
                        egui::containers::panel::PanelState { rect },
                    )
                });
            }
            if size == small {
                bench.message("Project saved", false);
                bench.recovery_start_error =
                    Some(crate::restore::Warning::Unavailable("Disk full".into()));
            }
            frame(&mut bench, size, scale, vec![]);
            let out = frame(&mut bench, size, scale, vec![]);
            for row in 0..2 {
                for col in 0..4 {
                    let cell = ctx.read_response(cell_id(row, col)).unwrap();
                    assert!(
                        cell.interact_rect.expand(0.5).contains_rect(cell.rect),
                        "{size} {row} {col}"
                    );
                }
            }
            let text = |label: &str| {
                let (bounds, clip) = out
                    .shapes
                    .iter()
                    .find_map(|s| {
                        let egui::Shape::Text(t) = &s.shape else {
                            return None;
                        };
                        // A right-aligned label starts to the left of its anchor.
                        (t.galley.text() == label && t.galley.rows.len() == 1 && !t.galley.elided)
                            .then(|| (t.galley.rect.translate(t.pos.to_vec2()), s.clip_rect))
                    })
                    .unwrap_or_else(|| panic!("Missing or wrapped {label} at {size}"));
                assert!(clip.contains_rect(bounds), "{label} clipped at {size}");
                bounds
            };
            assert!(text("Set stop").right() + 8. < text("Edit").left());
            let paraxial = text("Paraxial");
            let sweep = text("Sweep…");
            assert!(sweep.right() + 8. < paraxial.left(), "{size} {sweep:?}");
            assert!(paraxial.right() < text("Best RMS").left());
            assert!(paraxial.bottom() < text("Transmission").top());
            let prediction = text("Min RMS 13.108 µm at 48.625408 mm");
            assert!(text("100.00%").right() < prediction.left());
            if size.y == 570. {
                assert!(
                    text("Rear gap").right() + 11. < sweep.left(),
                    "{size} {sweep:?}"
                );
            }
        }
        let show = |b: &mut crate::Bench, events| {
            frame(b, small, 1.5, events)
                .platform_output
                .accesskit_update
                .unwrap()
        };
        bench.table.select(1, Column::Gap as usize);
        bench.show_plots = true;
        let tree = show(&mut bench, vec![]);
        let lens = tree
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some("Lens"))
            .unwrap()
            .0;
        show(
            &mut bench,
            vec![Event::AccessKitActionRequest(accesskit::ActionRequest {
                action: accesskit::Action::Click,
                target: lens,
                data: None,
            })],
        );
        assert!(!bench.show_plots);
        let tree = show(&mut bench, vec![]);
        let (_, cell) = tree.nodes.iter().find(|(id, _)| *id == tree.focus).unwrap();
        assert_eq!(cell.role(), accesskit::Role::Cell);
        assert_eq!(cell.value(), Some("49.152542372881356"));
        show(&mut bench, vec![key(Key::Enter)]);
        assert!(bench.table.editing());
        show(&mut bench, vec![key(Key::Escape)]);
        show(&mut bench, vec![]);
        assert!(
            ctx.read_response(detector_gap_id(&bench.editor))
                .unwrap()
                .has_focus()
        );
    }

    #[test]
    fn keyboard_reveals_the_virtualized_last_row_and_defers_to_other_fields() {
        let mut p = Probe::new();
        let mut model = p.editor.design().prescription().clone();
        for i in 2..200 {
            let mut plane = model.surfaces[1].clone();
            plane.id = format!("s{i}");
            plane.shape = Shape::Plane {};
            model.surfaces.push(plane);
        }
        p.editor = Editor::new(Design::compile(model, 2).unwrap());
        // Releasing the already selected name does not itself change the
        // selection. Later keys must still publish the new row this frame.
        let (_, front) = p.button("Surface 1 · front · Stop");
        p.frame(vec![Event::PointerMoved(front), primary(front, true)]);
        let tree = p
            .frame(vec![
                primary(front, false),
                key(Key::End),
                key(Key::ArrowRight),
            ])
            .platform_output
            .accesskit_update
            .unwrap();
        assert_eq!(tree.focus, accesskit::NodeId(cell_id(199, 1).value()));
        assert!(
            tree.nodes
                .iter()
                .any(|(id, n)| *id == tree.focus && n.is_selected() == Some(true))
        );
        p.frame(vec![key(Key::Home), key(Key::ArrowLeft)]);
        let (_, name) = p.button("Surface 2 · rear");
        p.click(name);
        for dark in [false, true] {
            p.ctx.set_visuals(if dark {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            });
            p.frame(vec![key(Key::Home)]);
            p.frame(vec![key(Key::End)]);
            assert_eq!(p.table.selected_surface, Some(199));
            let tree = p.frame(vec![]).platform_output.accesskit_update.unwrap();
            let cells: Vec<_> = tree
                .nodes
                .iter()
                .filter(|(_, n)| n.role() == accesskit::Role::Cell)
                .collect();
            assert!(cells.len() < 40);
            let (_, focused) = cells.into_iter().find(|(id, _)| *id == tree.focus).unwrap();
            assert!(focused.label().unwrap().contains("Surface 200"));
            assert!(focused.bounds().unwrap().y1 <= p.size.y as f64);
        }
        // The workbench alternates between a side panel and central
        // panel. Check both a new scroll area and a shorter existing one.
        let resized = |p: &mut Probe, pane: &str, height| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(445., height))),
                ..Default::default()
            };
            let _ = p.ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.push_id(pane, |ui| p.table.show(ui, &mut p.editor));
                });
            });
        };
        for (pane, height) in [
            ("wide", 395.),
            ("compact", 395.),
            ("compact", 245.),
            ("compact", 230.),
        ] {
            resized(&mut p, pane, height);
            let cell = p.ctx.read_response(cell_id(199, 0)).unwrap();
            assert!(cell.has_focus());
            assert!(cell.interact_rect.expand(0.5).contains_rect(cell.rect));
        }
        // Deliberate scrolling away survives a height change and a pane switch.
        p.frame(vec![]);
        let pos = p.ctx.read_response(cell_id(199, 0)).unwrap().rect.center();
        let before = p.table.offset;
        p.frame(vec![
            Event::PointerMoved(pos),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0., 320.),
                modifiers: Modifiers::NONE,
            },
        ]);
        for _ in 0..30 {
            p.frame(vec![]);
        }
        let away = p.table.offset;
        assert!(away < before - ROW);
        p.size.y -= 34.;
        p.frame(vec![]);
        assert!((p.table.offset - away).abs() < 1.);
        resized(&mut p, "compact", 245.);
        assert!((p.table.offset - away).abs() < 1.);
        p.ctx
            .memory_mut(|m| m.request_focus(Id::new("other-input")));
        p.frame(vec![Event::Paste("7".into())]);
        assert!(!p.table.editing());
    }

    #[test]
    fn preedit_keeps_invalid_recovery_and_selection_even_in_compact_mode() {
        use egui::ImeEvent::*;
        let mut p = Probe::new();
        p.size = vec2(400., 246.);
        p.frame(vec![Event::Text("0".into()), key(Key::Enter)]);
        p.frame(vec![command(Key::A)]);
        let out = p.frame(vec![
            Event::Ime(Enabled),
            Event::Ime(Preedit("55".into())),
            key(Key::Backspace),
            key(Key::Enter),
        ]);
        let draft = p.editor.draft().unwrap();
        assert_eq!(draft.text, "0");
        assert!(!draft.diagnostics.is_empty());
        assert_eq!(p.table.draft.as_deref(), Some("0"));
        assert_eq!(p.editor.design().revision(), 1);
        let tree = out.platform_output.accesskit_update.unwrap();
        let status = tree
            .nodes
            .iter()
            .find(|(_, n)| n.role() == accesskit::Role::Label && n.value() == Some("Composing  55"))
            .unwrap()
            .1
            .bounds()
            .unwrap();
        assert!(status.y0 >= 0. && status.y1 <= p.size.y as f64 && status.x1 <= p.size.x as f64);
        assert_eq!(copied(&p.frame(vec![Event::Copy])), ["0"]);
        p.frame(vec![key(Key::Escape), Event::Ime(Disabled)]);
        assert_eq!(p.editor.draft().unwrap().text, "0");
        assert!(p.ctx.memory(|m| m.has_focus(p.table.draft_id())));
        p.frame(vec![Event::Text("56".into()), key(Key::Enter)]);
        assert_eq!(p.editor.text(0, Column::Radius).unwrap(), "56");
    }

    #[test]
    fn ime_commit_needs_separate_confirmation_and_supports_local_undo() {
        use egui::ImeEvent::*;
        let mut p = Probe::new();
        p.frame(vec![key(Key::F2)]);
        p.frame(vec![Event::Ime(Enabled), Event::Ime(Preedit("56".into()))]);
        p.frame(vec![
            Event::Ime(Preedit(String::new())),
            Event::Ime(Commit("55000 µm".into())),
            Event::Ime(Disabled),
            key(Key::Tab),
            Event::Text("6".into()),
            key(Key::Enter),
        ]);
        assert_eq!(p.editor.draft().unwrap().text, "55000 µm");
        assert_eq!(p.editor.design().revision(), 1);
        assert_eq!(p.table.column(), Column::Radius);
        p.frame(vec![command(Key::Z)]);
        assert_eq!(p.editor.draft().unwrap().text, "50");
        p.frame(vec![command(Key::Y)]);
        assert_eq!(p.editor.draft().unwrap().text, "55000 µm");
        p.frame(vec![key(Key::Enter)]);
        assert_eq!(p.editor.text(0, Column::Radius).unwrap(), "55");
        assert!(p.editor.undo().unwrap());
        assert_eq!(p.editor.text(0, Column::Radius).unwrap(), "50");
    }

    #[test]
    fn disabled_or_cancelled_candidate_never_submits_the_original_edit() {
        use egui::ImeEvent::*;
        for keypress in [Key::Escape, Key::Enter, Key::Tab] {
            let mut p = Probe::new();
            p.frame(vec![Event::Text("51".into()), command(Key::A)]);
            p.frame(vec![Event::Ime(Preedit("55".into()))]);
            p.frame(vec![Event::Ime(Disabled), key(keypress)]);
            assert_eq!(p.editor.draft().unwrap().text, "51");
            assert_eq!(p.editor.design().revision(), 1);
            assert!(p.ctx.memory(|m| m.has_focus(p.table.draft_id())));
            p.frame(vec![key(Key::Escape)]);
            assert!(!p.table.editing());
        }
    }

    #[test]
    fn apply_ignores_unconfirmed_preedit_and_a_coalesced_commit() {
        use egui::ImeEvent::*;
        for commit in [false, true] {
            let mut p = Probe::new();
            p.frame(vec![Event::Text("51".into()), command(Key::A)]);
            let pos = p.button("Apply").1;
            p.frame(vec![Event::Ime(Preedit("55".into()))]);
            let mut events = vec![Event::PointerMoved(pos), primary(pos, true)];
            if commit {
                events.push(Event::Ime(Commit("56".into())));
            }
            events.push(primary(pos, false));
            p.frame(events);
            let expected = if commit { "56" } else { "51" };
            assert_eq!(p.editor.draft().unwrap().text, expected);
            assert_eq!(p.editor.design().revision(), 1);
            p.frame(vec![Event::Ime(Disabled)]);
            let pos = p.button("Apply").1;
            p.click(pos);
            assert_eq!(p.editor.text(0, Column::Radius).unwrap(), expected);
        }
    }

    #[test]
    fn blur_and_refocus_never_send_unowned_input_to_a_draft() {
        use egui::ImeEvent::*;
        let mut p = Probe::new();
        p.frame(vec![Event::Text("51".into()), command(Key::A)]);
        p.frame(vec![Event::Ime(Preedit("55".into()))]);
        for event in [
            Event::Paste("59".into()),
            Event::Text("58".into()),
            key(Key::Backspace),
            Event::Cut,
            Event::Ime(Preedit("57".into())),
            Event::Ime(Commit("56".into())),
        ] {
            p.window(false, vec![event]);
            assert_eq!(p.editor.draft().unwrap().text, "51");
        }
        let id = p.table.draft_id();
        p.ctx.memory_mut(|m| m.surrender_focus(id));
        let pos = p.ctx.read_response(id).unwrap().rect.center();
        p.frame(vec![
            Event::Ime(Enabled),
            Event::Ime(Preedit("62".into())),
            Event::PointerMoved(pos),
            primary(pos, true),
            primary(pos, false),
        ]);
        assert_eq!(p.editor.draft().unwrap().text, "51");
        assert!(p.ctx.memory(|m| m.has_focus(id)));
        p.frame(vec![key(Key::Escape)]);
        assert!(!p.table.editing());
        assert_eq!(p.editor.design().revision(), 1);
    }

    #[test]
    fn later_composition_never_swallows_an_earlier_tab() {
        use egui::ImeEvent::*;
        for commit in [true, false] {
            let mut p = Probe::new();
            let mut events = vec![Event::Text("55".into()), key(Key::Tab)];
            if !commit {
                events.push(Event::Text("6".into()));
            }
            events.extend([Event::Ime(Enabled), Event::Ime(Preedit("7".into()))]);
            if commit {
                events.push(Event::Ime(Commit("6".into())));
            }
            events.extend([Event::Ime(Disabled), key(Key::Enter)]);
            p.frame(events);
            assert_eq!(p.editor.text(0, Column::Radius).unwrap(), "55");
            assert_eq!(p.editor.text(0, Column::Gap).unwrap(), "5");
            let d = p.editor.draft().unwrap();
            assert_eq!((d.column, d.text.as_str()), (Column::Gap, "6"));
            p.frame(vec![key(Key::Enter)]);
            assert_eq!(p.editor.text(0, Column::Gap).unwrap(), "6");
        }
    }

    #[test]
    fn every_packet_split_keeps_radius_and_gap_transactions_separate() {
        for split in 0..16 {
            let mut p = Probe::new();
            let mut packet = Vec::new();
            for (i, event) in [
                Event::Text("5".into()),
                Event::Text("5".into()),
                key(Key::Tab),
                Event::Text("6".into()),
                key(Key::Enter),
            ]
            .into_iter()
            .enumerate()
            {
                packet.push(event);
                if split & (1 << i) != 0 {
                    p.frame(std::mem::take(&mut packet));
                }
            }
            p.frame(packet);
            assert_eq!(p.editor.design().revision(), 3, "split {split}");
            assert_eq!(p.editor.text(0, Column::Radius).unwrap(), "55");
            assert_eq!(p.editor.text(0, Column::Gap).unwrap(), "6");
            assert_eq!(p.table.column(), Column::Gap);
            assert!(p.ctx.memory(|m| m.has_focus(cell_id(0, 1))));
            assert!(p.editor.undo().unwrap());
            assert_eq!(p.editor.text(0, Column::Gap).unwrap(), "5");
            assert_eq!(p.editor.text(0, Column::Radius).unwrap(), "55");
            assert!(p.editor.undo().unwrap());
            assert_eq!(p.editor.text(0, Column::Radius).unwrap(), "50");
            assert!(!p.editor.can_undo());
        }
    }

    #[test]
    fn rejected_edits_stop_the_packet_without_replaying_the_tail() {
        for bad in ["0", "51\t5\t1.51\t10\r\n-49\t0\tAir\t10"] {
            let mut p = Probe::new();
            p.frame(vec![
                Event::Paste(bad.into()),
                key(Key::Tab),
                Event::Text("60".into()),
                key(Key::Enter),
            ]);
            p.frame(vec![]);
            let d = p.editor.draft().unwrap();
            assert_eq!((d.row, d.column, d.text.as_str()), (0, Column::Radius, bad));
            assert!(!d.diagnostics.is_empty());
            assert_eq!(p.editor.design().revision(), 1);
            assert!(!p.editor.can_undo());
            p.frame(vec![command(Key::Z)]);
            assert_eq!(p.editor.draft().unwrap().text, "50");
        }
    }

    #[test]
    fn successive_edits_keep_native_undo_copy_and_rectangular_paste() {
        let mut p = Probe::new();
        let pos = p.button("Surface 2 · rear").1;
        p.frame(vec![Event::PointerMoved(pos), primary(pos, true)]);
        let output = p.frame(vec![
            primary(pos, false),
            Event::Paste("-0.055 m".into()),
            key(Key::Tab),
            Event::Copy,
            Event::Paste("42000 µm".into()),
        ]);
        assert_eq!(copied(&output), ["49.152542372881356"]);
        let d = p.editor.draft().unwrap();
        assert_eq!(
            (d.row, d.column, d.text.as_str()),
            (1, Column::Gap, "42000 µm")
        );
        p.frame(vec![command(Key::Z)]);
        assert_eq!(p.editor.draft().unwrap().text, "49.152542372881356");
        let mut reverse = key(Key::Tab);
        if let Event::Key { modifiers, .. } = &mut reverse {
            *modifiers = Modifiers::SHIFT;
        }
        p.frame(vec![
            reverse,
            Event::Paste("-56\t48".into()),
            key(Key::Enter),
        ]);
        assert_eq!(p.editor.text(1, Column::Radius).unwrap(), "-56");
        assert_eq!(p.editor.text(1, Column::Gap).unwrap(), "48");
        assert!(p.editor.undo().unwrap());
        assert_eq!(p.editor.text(1, Column::Radius).unwrap(), "-55");
        assert_eq!(p.editor.text(1, Column::Gap).unwrap(), "49.152542372881356");
    }

    fn focus_cell(row: usize, col: usize) -> Event {
        Event::AccessKitActionRequest(accesskit::ActionRequest {
            action: accesskit::Action::Focus,
            target: accesskit::NodeId(cell_id(row, col).value()),
            data: None,
        })
    }

    #[test]
    fn accessible_focus_routes_paste_to_the_new_cell_at_every_frame_split() {
        for split in 0..4 {
            let mut p = Probe::new();
            let mut packet = Vec::new();
            let sequence = [
                focus_cell(1, 0),
                Event::Paste("-57".into()),
                key(Key::Enter),
            ];
            for (i, event) in sequence.into_iter().enumerate() {
                packet.push(event);
                if split & (1 << i) != 0 {
                    p.frame(std::mem::take(&mut packet));
                }
            }
            p.frame(packet);
            assert_eq!(p.editor.text(0, Column::Radius).unwrap(), "50", "{split}");
            assert_eq!(p.editor.text(1, Column::Radius).unwrap(), "-57", "{split}");
            assert_eq!(p.editor.design().revision(), 2);
            assert!(!p.editor.has_draft());
            assert_eq!(p.table.selected_surface, Some(1));
            assert!(p.ctx.memory(|m| m.has_focus(cell_id(1, 0))));
            p.frame(vec![command(Key::Z)]);
            assert_eq!(p.editor.text(1, Column::Radius).unwrap(), "-50");
            assert!(!p.editor.can_undo());
        }
    }

    #[test]
    fn accessible_focus_routes_copy_in_event_order() {
        let mut p = Probe::new();
        let out = p.frame(vec![Event::Copy, focus_cell(1, 0), Event::Copy]);
        assert_eq!(copied(&out), ["50", "-50"]);
        let out = p.frame(vec![focus_cell(1, 0), Event::Copy]);
        assert_eq!(copied(&out), ["-50"]);
        assert!(!p.editor.has_draft());
        assert!(!p.editor.can_undo());
    }

    #[test]
    fn ambiguous_or_absent_accessible_targets_cannot_receive_paste() {
        for target in [None, Some((0, 0)), Some((0, 1))] {
            let mut p = Probe::new();
            let mut events = vec![focus_cell(99, 0)];
            if let Some((row, col)) = target {
                events = vec![focus_cell(1, 0), focus_cell(row, col)];
            }
            events.extend([Event::Paste("-57".into()), key(Key::Enter)]);
            p.frame(events);
            p.frame(vec![]);
            assert!(!p.editor.has_draft());
            assert_eq!(p.editor.design().revision(), 1);
            assert!(!p.editor.can_undo());
        }
    }

    #[test]
    fn accessible_input_precedes_history_and_dialog_shortcuts() {
        for (prior, input, shortcut) in [
            (true, vec![Event::Paste("-57".into())], Key::Z),
            (true, vec![Event::Paste("-57".into())], Key::S),
            (false, vec![Event::Paste("-57".into())], Key::S),
            (
                true,
                vec![key(Key::Minus), Event::Text("-57".into())],
                Key::S,
            ),
            (true, vec![Event::Copy], Key::S),
        ] {
            let ctx = Context::default();
            ctx.enable_accesskit();
            let mut b = crate::Bench::new(&ctx).unwrap();
            let mut paint = |events| {
                let raw = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 820.))),
                    events,
                    ..Default::default()
                };
                ctx.run(raw, |ctx| b.paint(ctx))
            };
            paint(vec![]);
            if prior {
                paint(vec![focus_cell(0, 0)]);
            }
            let mut last = command(shortcut);
            if let Event::Key { modifiers, .. } = &mut last {
                modifiers.alt = shortcut == Key::S;
            }
            let copy = matches!(input[0], Event::Copy);
            let mut packet = vec![focus_cell(1, 0)];
            packet.extend(input);
            if !copy {
                packet.push(key(Key::Enter));
            }
            packet.push(last);
            let out = paint(packet);
            paint(vec![]);
            assert_eq!(b.editor.text(0, Column::Radius).unwrap(), "50");
            let undo = shortcut == Key::Z;
            let expected = if undo || copy { "-50" } else { "-57" };
            assert_eq!(b.editor.text(1, Column::Radius).unwrap(), expected);
            assert_eq!(b.editor.can_redo(), undo);
            assert_eq!(b.editor.can_undo(), !undo && !copy);
            if copy {
                assert_eq!(copied(&out), ["-50"]);
            }
            assert!(!b.editor.has_draft() && !b.dialogs.pending());
        }
    }

    #[test]
    fn accessible_name_click_transfers_the_column_but_focus_alone_does_not() {
        for action in [accesskit::Action::Click, accesskit::Action::Focus] {
            let mut p = Probe::new();
            p.frame(vec![key(Key::ArrowRight)]);
            let target = p.button("Surface 2 · rear").0;
            p.frame(vec![
                Event::AccessKitActionRequest(accesskit::ActionRequest {
                    action,
                    target,
                    data: None,
                }),
                Event::Paste("45".into()),
                key(Key::Enter),
            ]);
            let clicked = action == accesskit::Action::Click;
            assert_eq!(p.editor.text(0, Column::Gap).unwrap(), "5");
            assert_eq!(
                p.editor.text(1, Column::Gap).unwrap(),
                if clicked { "45" } else { "49.152542372881356" }
            );
            assert_eq!(p.table.selected_surface, Some(usize::from(clicked)));
            assert_eq!(p.table.column(), Column::Gap);
            assert_eq!(p.editor.can_undo(), clicked);
            assert!(!p.editor.has_draft());
        }
    }

    #[test]
    fn clipboard_order_uses_the_cell_selected_at_the_command() {
        for name in [true, false] {
            for after in [true, false] {
                for paste in [true, false] {
                    let mut p = Probe::new();
                    let pos = if name {
                        p.button("Surface 2 · rear").1
                    } else {
                        p.ctx.read_response(cell_id(1, 1)).unwrap().rect.center()
                    };
                    let (row, column, value, input) = match (after, name) {
                        (false, _) => (0, Column::Radius, "50", "57"),
                        (true, true) => (1, Column::Radius, "-50", "-77"),
                        (true, false) => (1, Column::Gap, "49.152542372881356", "48"),
                    };
                    let command = if paste {
                        Event::Paste(input.into())
                    } else {
                        Event::Copy
                    };
                    let mut events = vec![Event::PointerMoved(pos), primary(pos, true)];
                    if name {
                        p.frame(std::mem::take(&mut events));
                    }
                    let up = primary(pos, false);
                    events.extend(if after { [up, command] } else { [command, up] });
                    let out = p.frame(events);
                    if paste {
                        let d = p.editor.draft().unwrap();
                        assert_eq!((d.row, d.column, d.text.as_str()), (row, column, input));
                        p.frame(vec![key(Key::Enter)]);
                        assert_eq!(p.editor.text(row, column).unwrap(), input);
                        assert_eq!(p.editor.design().revision(), 2);
                        assert!(p.editor.undo().unwrap());
                        assert!(!p.editor.can_undo());
                        assert_eq!(p.editor.text(row, column).unwrap(), value);
                    } else {
                        assert_eq!(p.table.selected_surface, Some(1));
                        assert_eq!(
                            p.table.column(),
                            if name { Column::Radius } else { Column::Gap }
                        );
                        assert_eq!(copied(&out), [value]);
                    }
                }
            }
        }
    }

    #[test]
    fn release_and_sign_start_one_edit_on_the_clicked_surface() {
        let mut p = Probe::new();
        let pos = p.button("Surface 2 · rear").1;
        p.frame(vec![Event::PointerMoved(pos), primary(pos, true)]);
        p.frame(vec![primary(pos, false), Event::Text("-".into())]);
        p.frame(vec![Event::Text("29".into())]);
        p.frame(vec![key(Key::Enter)]);
        assert_eq!(p.editor.text(0, Column::Radius).unwrap(), "50");
        assert_eq!(p.editor.text(1, Column::Radius).unwrap(), "-29");

        // Front renders first. Enter must not synthesize another activation
        // of the previously focused rear cell while visiting it later.
        let pos = p.button("Surface 1 · front · Stop").1;
        p.frame(vec![Event::PointerMoved(pos), primary(pos, true)]);
        p.frame(vec![
            primary(pos, false),
            Event::Paste("62".into()),
            key(Key::Enter),
        ]);
        assert_eq!(p.editor.text(0, Column::Radius).unwrap(), "62");
        assert_eq!(p.editor.text(1, Column::Radius).unwrap(), "-29");
    }

    #[test]
    fn released_cell_cannot_redirect_an_invalid_draft_or_its_undo() {
        let mut p = Probe::new();
        p.frame(vec![Event::Paste("0".into()), key(Key::Enter)]);
        let draft_id = p.table.draft_id();
        let pos = p.button("Surface 2 · rear").1;
        p.frame(vec![command(Key::A)]);
        p.frame(vec![
            Event::PointerMoved(pos),
            primary(pos, true),
            primary(pos, false),
            Event::Paste("55".into()),
        ]);
        let draft = p.editor.draft().unwrap();
        assert_eq!(
            (draft.row, draft.column, draft.text.as_str()),
            (0, Column::Radius, "55")
        );
        assert_eq!(p.table.draft_id(), draft_id);
        // Both immediate changes share TextEdit's native local undo point.
        p.frame(vec![command(Key::Z)]);
        assert_eq!(p.editor.draft().unwrap().text, "50");
        p.frame(vec![key(Key::Escape)]);
        assert!(!p.editor.can_undo());
        assert_eq!(p.editor.design().revision(), 1);
    }

    #[test]
    fn another_control_or_header_cannot_paste_into_the_grid() {
        for (overlay, disabled) in [(false, false), (true, false), (true, true)] {
            let mut p = Probe::new();
            let mut pos = p.button("Surface 2 · rear").1;
            if !overlay {
                pos.y -= 1.5 * ROW + 14.;
            }
            let mut text = String::new();
            for events in [
                vec![],
                vec![],
                vec![Event::PointerMoved(pos), primary(pos, true)],
                vec![primary(pos, false), Event::Paste("77".into())],
            ] {
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, p.size)),
                    events,
                    ..Default::default()
                };
                let _ = p.ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        if disabled {
                            ui.disable();
                        }
                        p.table.show(ui, &mut p.editor);
                    });
                    if overlay {
                        egui::Area::new(Id::new("over-grid"))
                            .order(egui::Order::Foreground)
                            .fixed_pos(pos - vec2(8., 8.))
                            .show(ctx, |ui| {
                                ui.text_edit_singleline(&mut text);
                            });
                    }
                });
            }
            assert_eq!(text, if overlay { "77" } else { "" });
            assert!(!p.editor.has_draft());
            assert_eq!(p.editor.design().revision(), 1);
            assert_eq!(p.table.selected_surface, Some(0));
        }
    }

    #[test]
    fn ambiguous_releases_never_send_intervening_input_to_the_last_click() {
        let mut p = Probe::new();
        let rear = p.button("Surface 2 · rear").1;
        let front = p.button("Surface 1 · front · Stop").1;
        p.frame(vec![
            Event::PointerMoved(rear),
            primary(rear, true),
            primary(rear, false),
            Event::Paste("-77".into()),
            key(Key::Enter),
            Event::PointerMoved(front),
            primary(front, true),
            primary(front, false),
        ]);
        assert!(!p.editor.has_draft());
        assert_eq!(p.editor.design().revision(), 1);

        p.frame(vec![key(Key::Enter)]);
        let entry = p
            .ctx
            .read_response(p.table.draft_id())
            .unwrap()
            .rect
            .center();
        p.frame(vec![
            Event::PointerMoved(rear),
            primary(rear, true),
            primary(rear, false),
            command(Key::A),
            Event::Paste("66".into()),
            key(Key::Enter),
            Event::PointerMoved(entry),
            primary(entry, true),
            primary(entry, false),
        ]);
        assert_eq!(p.editor.draft().unwrap().text, "50");
        assert_eq!(p.editor.design().revision(), 1);
    }
}
