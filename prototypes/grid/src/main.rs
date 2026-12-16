//! U01. Editable synthetic data for testing a virtualized native grid.
//! No model, worker or persistent files. See README.md for the test protocol.
use eframe::egui::{
    self, Context, Event, Id, Key, Vec2,
    text::{CCursor, CCursorRange},
};

#[path = "../../shared/system_fonts.rs"]
mod system_fonts;
#[cfg(test)]
mod tests;
mod view;

const COLUMNS: [&str; 5] = [
    "Radius (mm)",
    "Gap (mm)",
    "Index",
    "Semi-diam. (mm)",
    "Note",
];
const NOTES: usize = COLUMNS.len() - 1;
const COUNT: usize = 200;

struct Grid {
    rows: Vec<[String; COLUMNS.len()]>,
    row: usize,
    col: usize,
    draft: Option<String>,
    reveal: bool,
    offset: Vec2,
    viewport: Vec2,
    composing: bool,
}

impl Default for Grid {
    fn default() -> Self {
        // Repeated groups stress scrolling and stable edit IDs. No design is inferred.
        let group = [
            ["50", "5", "1.5", "10", "Front element"],
            ["-50", "3", "1", "10", "Air space"],
            ["-75", "2", "1.62", "8", "Rear element"],
            ["95", "12.5", "1", "8", ""],
        ];
        Self {
            rows: (0..COUNT)
                .map(|i| group[i % group.len()].map(String::from))
                .collect(),
            row: 0,
            col: 0,
            draft: None,
            reveal: true,
            offset: Vec2::ZERO,
            viewport: Vec2::ZERO,
            composing: false,
        }
    }
}

impl Grid {
    fn value(&self) -> &str {
        &self.rows[self.row][self.col]
    }

    fn validate(&self, value: &str) -> Result<(), &'static str> {
        if value.contains(['\n', '\r', '\t']) {
            return Err("Paste one cell at a time");
        }
        if self.col == NOTES {
            return Ok(());
        }
        let number = value
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|x| x.is_finite())
            .ok_or("Enter a finite number")?;
        let row = &self.rows[self.row];
        match self.col {
            0 if number.abs() < row[3].parse::<f64>().unwrap() => {
                Err("Radius magnitude must cover the semi-diameter")
            }
            3 if number > row[0].parse::<f64>().unwrap().abs() => {
                Err("Semi-diameter exceeds the radius magnitude")
            }
            1..=3 if number <= 0. => Err("Enter a positive value"),
            _ => Ok(()),
        }
    }

    fn edit(&mut self, ctx: &Context) {
        self.reveal = true;
        self.draft = Some(self.value().to_owned());
        let mut state = egui::text_edit::TextEditState::default();
        state.cursor.set_char_range(Some(CCursorRange::two(
            CCursor::new(0),
            CCursor::new(self.value().chars().count()),
        )));
        state.store(ctx, Id::new("editor"));
    }

    fn advance(&mut self, reverse: bool) {
        let index = self.row * COLUMNS.len() + self.col;
        let next = if reverse {
            index.saturating_sub(1)
        } else {
            (index + 1).min(COUNT * COLUMNS.len() - 1)
        };
        self.row = next / COLUMNS.len();
        self.col = next % COLUMNS.len();
    }

    // Route navigation before drawing. Let TextEdit handle clipboard, cursor,
    // composition and undo in draft mode. Apply commits after the text events.
    fn input(&mut self, ctx: &Context) -> Option<(Key, bool)> {
        let mut finish = None;
        let mut copy = None;
        let events = ctx.input_mut(|i| std::mem::take(&mut i.events));
        let mut unhandled = Vec::new();
        for event in events {
            match event {
                Event::Key {
                    key: Key::Enter | Key::F2,
                    pressed: true,
                    repeat: false,
                    ..
                } if self.draft.is_none() => self.edit(ctx),
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } if self.draft.is_none() => {
                    match key {
                        Key::ArrowUp => self.row = self.row.saturating_sub(1),
                        Key::ArrowDown => self.row = (self.row + 1).min(COUNT - 1),
                        Key::ArrowLeft => self.col = self.col.saturating_sub(1),
                        Key::ArrowRight => self.col = (self.col + 1).min(NOTES),
                        Key::Home => self.row = 0,
                        Key::End => self.row = COUNT - 1,
                        Key::Tab => self.advance(modifiers.shift),
                        _ => {
                            unhandled.push(event);
                            continue;
                        }
                    }
                    self.reveal = true;
                }
                Event::Copy if self.draft.is_none() => copy = Some(self.value().to_owned()),
                Event::Paste(_) if self.draft.is_none() => {
                    self.edit(ctx);
                    unhandled.push(event);
                }
                Event::Ime(ref ime) => {
                    self.composing =
                        matches!(ime, egui::ImeEvent::Preedit(text) if !text.is_empty());
                    unhandled.push(event);
                }
                Event::Key {
                    key: key @ (Key::Enter | Key::Tab | Key::Escape),
                    pressed: true,
                    modifiers,
                    ..
                } if self.draft.is_some() && !self.composing => {
                    finish = Some((key, modifiers.shift))
                }
                _ => unhandled.push(event),
            }
        }
        ctx.input_mut(|i| i.events = unhandled);
        if let Some(value) = copy {
            ctx.copy_text(value);
        }
        // The grid, rather than egui's nearest-widget heuristic, owns navigation.
        ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        finish
    }

    fn show(&mut self, ctx: &Context) {
        let finish = self.input(ctx);
        self.view(ctx);
        if let (Some((key, shift)), Some(draft)) = (finish, &self.draft) {
            if key != Key::Escape {
                if self.validate(draft).is_err() {
                    return;
                }
                self.rows[self.row][self.col] = if self.col == NOTES {
                    draft.clone()
                } else {
                    draft.trim().to_owned()
                };
                if key == Key::Tab {
                    self.advance(shift);
                }
            }
            self.draft = None;
            self.reveal = true;
            ctx.request_repaint();
        }
    }
}

impl eframe::App for Grid {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.show(ctx);
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1000., 680.])
            .with_min_inner_size([520., 360.]),
        ..Default::default()
    };
    eframe::run_native(
        "Meridian Optics · Grid proof",
        options,
        Box::new(|cc| {
            system_fonts::install(&cc.egui_ctx);
            cc.egui_ctx.set_visuals(egui::Visuals::light());
            Ok(Box::new(Grid::default()))
        }),
    )
}
