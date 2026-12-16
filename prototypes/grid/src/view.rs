use super::{COLUMNS, COUNT, Grid, NOTES};
use eframe::egui::{
    self, Align2, Color32, Context, FontId, Id, Rect, ScrollArea, Sense, StrokeKind, Ui, Vec2,
    accesskit, pos2, vec2,
};

const ROW: f32 = 34.;
const INK: Color32 = Color32::from_rgb(20, 41, 63);
const MUTED: Color32 = Color32::from_rgb(82, 101, 121);
const ACCENT: Color32 = Color32::from_rgb(0, 105, 94);
const MINT: Color32 = Color32::from_rgb(116, 236, 206);
const ALERT: Color32 = Color32::from_rgb(177, 40, 25);
const LINE: Color32 = Color32::from_rgb(222, 229, 236);
const INDEX: f32 = 54.;
const COMPACT: f32 = 750.;

fn bounds(row: Rect, col: usize) -> Rect {
    let start = row.left() + INDEX + if row.width() < COMPACT { 0. } else { 99. };
    let available = row.right() - start;
    let cuts = [0., 0.19, 0.37, 0.51, 0.74, 1.];
    Rect::from_x_y_ranges(
        (start + cuts[col] * available)..=(start + cuts[col + 1] * available),
        row.y_range(),
    )
}

fn label(ui: &Ui, r: Rect, text: &str, right: bool, font: FontId, color: Color32) {
    let (point, align) = if right {
        (r.right_center() - vec2(12., 0.), Align2::RIGHT_CENTER)
    } else {
        (r.left_center() + vec2(12., 0.), Align2::LEFT_CENTER)
    };
    ui.painter()
        .with_clip_rect(r.intersect(ui.clip_rect()))
        .text(point, align, text, font, color);
}

fn masthead(ui: &mut Ui) {
    let (_, r) = ui.allocate_space(vec2(ui.available_width(), 50.));
    let p = ui.painter();
    p.rect_filled(r, 0., INK);
    let center = r.left_center() + vec2(28., 0.);
    // A simple biconvex lens section and two incoming rays.
    for side in [-1., 1.] {
        let points = (-12..=12)
            .map(|i| {
                let y = i as f32;
                center + vec2(side * (1. + (144. - y * y) / 27.), y)
            })
            .collect();
        p.add(egui::Shape::line(points, (1.8, MINT)));
        p.line_segment(
            [
                center + vec2(-15., side * 6.),
                center + vec2(-8., side * 6.),
            ],
            (1.5, MINT),
        );
        p.line_segment(
            [center + vec2(9., side * 4.), center + vec2(17., 0.)],
            (1.5, MINT),
        );
    }
    label(
        ui,
        r.translate(vec2(41., 0.)),
        "Meridian Optics",
        false,
        FontId::proportional(19.),
        Color32::WHITE,
    );
    if r.width() > 420. {
        label(
            ui,
            r,
            &format!(
                "GRID PROTOTYPE    /    {:.0}%",
                ui.ctx().zoom_factor() * 100.
            ),
            true,
            FontId::monospace(12.),
            MINT,
        );
    }
}

impl Grid {
    pub(super) fn view(&mut self, ctx: &Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::WHITE))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                masthead(ui);
                let (_, title) = ui.allocate_space(vec2(ui.available_width(), 55.));
                label(
                    ui,
                    title,
                    "Prescription",
                    false,
                    FontId::proportional(22.),
                    INK,
                );
                if title.width() > 480. {
                    label(
                        ui,
                        title,
                        "200 synthetic surfaces    /    Edits stay in memory",
                        true,
                        FontId::proportional(14.),
                        MUTED,
                    );
                }
                let region = ui.available_rect_before_wrap();
                let footer = region.with_min_y(region.bottom() - 39.);
                let mut table =
                    ui.new_child(egui::UiBuilder::new().max_rect(region.with_max_y(footer.top())));
                table.shrink_clip_rect(table.max_rect());
                self.table(&mut table);

                ui.painter()
                    .rect_filled(footer, 0., Color32::from_rgb(238, 243, 247));
                let status = format!("{}   /   {}", self.row + 1, COLUMNS[self.col]);
                let (hint, color) = match &self.draft {
                    Some(draft) => match self.validate(draft) {
                        Ok(()) => ("Enter  Apply     Tab  Apply & next     Esc  Cancel", ACCENT),
                        Err(message) => (message, ALERT),
                    },
                    None if footer.width() < 670. => ("Enter  Edit    Tab  Next", MUTED),
                    None => (
                        "Arrows  Move     Enter  Edit     Tab  Next     Home / End  Jump",
                        MUTED,
                    ),
                };
                if footer.width() > 520. || (self.draft.is_none() && footer.width() > 355.) {
                    label(ui, footer, &status, false, FontId::monospace(13.), ACCENT);
                }
                label(ui, footer, hint, true, FontId::proportional(14.), color);
            });
    }

    fn table(&mut self, ui: &mut Ui) {
        let viewport = ui.available_size();
        ui.visuals_mut().clip_rect_margin = 0.;
        let width = (viewport.x - 14.).max(600.);
        let header = 36.;
        let mut horizontal = ScrollArea::horizontal().auto_shrink(false);
        let mut vertical = ScrollArea::vertical().auto_shrink(false);
        if self.reveal || self.viewport != viewport || self.draft.is_some() {
            // Before virtualizing, reveal the target even when its old widget
            // no longer exists. Include clearance for both scrollbars.
            let area = bounds(
                Rect::from_min_size(pos2(0., self.row as f32 * ROW), vec2(width, ROW)),
                self.col,
            );
            self.offset.x = self
                .offset
                .x
                .max(area.right() - viewport.x + 14.)
                .min(area.left());
            self.offset.y = self
                .offset
                .y
                .max(area.bottom() - viewport.y + header + 14.)
                .min(area.top());
            horizontal = horizontal.horizontal_scroll_offset(self.offset.x);
            vertical = vertical.vertical_scroll_offset(self.offset.y);
            self.viewport = viewport;
            self.reveal = false;
        }
        if self.draft.is_some() {
            horizontal = horizontal.scroll_source(egui::scroll_area::ScrollSource::NONE);
            vertical = vertical.scroll_source(egui::scroll_area::ScrollSource::NONE);
        }
        let result = horizontal.show(ui, |ui| {
            ui.set_width(width + 14.);
            let (_, bar) = ui.allocate_space(vec2(width, header));
            ui.painter().rect_filled(
                bar.expand2(vec2(14., 0.)),
                0.,
                Color32::from_rgb(233, 239, 244),
            );
            let font = FontId::proportional(14.);
            label(
                ui,
                bar.with_max_x(bar.min.x + INDEX),
                "#",
                true,
                font.clone(),
                MUTED,
            );
            if width >= COMPACT {
                label(
                    ui,
                    bar.translate(vec2(INDEX, 0.)),
                    "Surface",
                    false,
                    font.clone(),
                    MUTED,
                );
            }
            for (col, name) in COLUMNS.iter().enumerate() {
                label(
                    ui,
                    bounds(bar, col),
                    name,
                    col != NOTES,
                    font.clone(),
                    if self.col == col { ACCENT } else { INK },
                );
            }
            vertical
                .show_rows(ui, ROW, COUNT, |ui, range| {
                    for row in range {
                        let (_, rect) = ui.allocate_space(vec2(width, ROW));
                        self.draw_row(ui, row, rect);
                    }
                })
                .state
                .offset
                .y
        });
        self.offset = vec2(result.state.offset.x, result.inner);
    }

    fn draw_row(&mut self, ui: &mut Ui, row: usize, r: Rect) {
        let p = ui.painter().clone();
        if row == self.row {
            p.rect_filled(r, 0., Color32::from_rgb(224, 245, 240));
            p.rect_filled(r.with_max_x(r.min.x + 4.), 0., ACCENT);
        } else if row % 2 == 1 {
            p.rect_filled(r, 0., Color32::from_rgb(248, 250, 252));
        }
        p.hline(r.x_range(), r.bottom(), (1., LINE));
        let font = FontId::monospace(14.);
        label(
            ui,
            r.with_max_x(r.min.x + INDEX),
            &(row + 1).to_string(),
            true,
            font.clone(),
            MUTED,
        );
        if r.width() >= COMPACT {
            label(
                ui,
                r.translate(vec2(INDEX, 0.)),
                "Sphere",
                false,
                FontId::proportional(15.),
                INK,
            );
        }
        for (col, name) in COLUMNS.iter().enumerate() {
            let cell = bounds(r, col);
            p.vline(cell.left(), cell.y_range(), (1., LINE));
            let selected = (row, col) == (self.row, self.col);
            let caption = format!("Surface {}, {}", row + 1, name);
            if selected && self.draft.is_some() {
                self.editor(ui, cell, caption);
                continue;
            }
            let response = ui.interact(cell, Id::new(("cell", row, col)), Sense::click());
            let focus =
                ui.input(|i| i.has_accesskit_action_request(response.id, accesskit::Action::Focus));
            if self.draft.is_none() && (response.clicked() || focus) {
                self.reveal = true;
                self.row = row;
                self.col = col;
                if response.double_clicked() {
                    self.edit(ui.ctx());
                }
                ui.ctx().request_repaint();
            }
            if selected && self.draft.is_none() {
                response.request_focus();
                p.rect_filled(cell, 0., Color32::WHITE);
                p.rect_stroke(cell, 2., (2., ACCENT), StrokeKind::Inside);
            } else if response.hovered() && self.draft.is_none() {
                p.rect_filled(cell.shrink(1.), 0., Color32::from_rgb(235, 241, 250));
            }
            let value = &self.rows[row][col];
            let (style, color) = if col == NOTES {
                (FontId::proportional(14.), MUTED)
            } else {
                (font.clone(), INK)
            };
            // Never silently truncate a sign or exponent at narrow widths.
            let text = p.layout_no_wrap(value.clone(), style.clone(), color);
            if text.size().x > cell.width() - 18. {
                label(ui, cell, "…", false, style, color);
                response.clone().on_hover_text(value);
            } else {
                label(ui, cell, value, col != NOTES, style, color);
            }
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_role(accesskit::Role::Cell);
                node.set_row_index(row);
                node.set_column_index(col);
                node.set_label(caption);
                node.set_value(value.as_str());
                node.set_selected(selected);
                // The Linux adapter exposes a cell description but no Value interface.
                let spoken = if value.is_empty() { "Blank" } else { value };
                node.set_description(format!("{spoken}. Press Enter to edit"));
            });
        }
    }

    fn editor(&mut self, ui: &mut Ui, cell: Rect, caption: String) {
        let id = Id::new("editor");
        ui.memory_mut(|m| m.request_focus(id));
        let draft = self.draft.as_mut().unwrap();
        let edit = egui::TextEdit::singleline(draft)
            .id(id)
            .font(FontId::monospace(14.))
            .frame(false);
        ui.painter().rect_filled(cell, 0., Color32::WHITE);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(cell));
        child.shrink_clip_rect(cell);
        child.place(cell.shrink2(vec2(5., 6.)), edit);
        let error = self.validate(self.draft.as_ref().unwrap()).err();
        ui.painter().rect_stroke(
            cell,
            2.,
            (2., if error.is_some() { ALERT } else { ACCENT }),
            StrokeKind::Inside,
        );
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_label(caption);
            if let Some(message) = error {
                node.set_invalid(accesskit::Invalid::True);
                node.set_description(message);
            }
        });
    }
}
