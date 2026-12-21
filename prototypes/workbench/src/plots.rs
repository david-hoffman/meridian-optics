//! Linked plots for one complete CPU result. Geometry remains in physical
//! units until the final projection into egui points. See docs/workbench.md.
use crate::optics::{self, Bounds, GRID_SIDE, Transform, Views};
use eframe::egui::{
    self, Align, Align2, Button, Color32 as Color, CursorIcon, FontId, Layout, Painter, Pos2, Rect,
    RichText, Sense, Shape, Ui, Vec2, pos2, vec2,
};
use meridian_project::{
    Design,
    worker::{Exits, Frame},
};
use std::sync::{Arc, Weak};

/// Gaps are millimetres from the last vertex. One release ends one gesture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FocusEdit {
    Preview(f64),
    Commit(f64),
    Cancel,
}

struct Drag {
    start_x: f32,
    gap_mm: f64,
    scale: f64,
    layout: Bounds,
    moved: bool,
}

struct Outside {
    shown: usize,
    pinned: Option<usize>,
}

struct Reference {
    revision: u64,
    single_ring: bool,
    gap_mm: f64,
    radius_um: Option<f64>,
    centroid_um: Option<[f64; 2]>,
    points: Arc<optics::Spots>,
    layer: Layer,
    extent: f64,
}

#[derive(Default)]
pub(super) enum PlotState {
    #[default]
    Current,
    // A draft or a settled focus preview still needs revision labels.
    Uncommitted,
    Previous(String),
}

#[derive(Default)]
pub struct Plots {
    pub selected_surface: Option<usize>,
    pub selected_ray: Option<u64>,
    pub(super) state: PlotState,
    selection_exits: Option<Weak<Exits>>,
    first_pass: Option<u64>,
    focus_blocked: bool,
    drag: Option<Drag>,
    // View-only controls. Resetting the view never changes the prescription.
    zoom_steps: f32,
    spot_steps: f32,
    chart_scrolling: bool,
    pan: Vec2,
    range_um: Option<f64>,
    sweep_range_um: Option<f64>,
    reference: Option<Reference>,
    live: Layer,
    details: bool,
    tab: usize,
    detail_list: DetailList,
}

#[derive(Clone, Copy)]
struct Theme {
    card: Color,
    line: Color,
    text: Color,
    muted: Color,
    background: Color,
    accent: Color,
    blue: Color,
    amber: Color,
    error: Color,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb(r, g, b)
}

const MINT: Color = rgb(105, 242, 209);
const MARK_SIDE: f32 = 2.1;
const GOLD: Color = rgb(255, 192, 101);
const SKY: Color = rgb(199, 222, 240);
const SCOPE: Color = rgb(13, 34, 52);

impl Theme {
    fn new(dark: bool) -> Self {
        if dark {
            Self {
                card: rgb(23, 41, 58),
                line: rgb(48, 71, 89),
                text: rgb(233, 244, 252),
                muted: rgb(174, 195, 212),
                background: rgb(15, 32, 48),
                accent: MINT,
                blue: rgb(124, 191, 255),
                amber: GOLD,
                error: rgb(255, 147, 119),
            }
        } else {
            Self {
                card: Color::WHITE,
                line: rgb(214, 226, 233),
                text: rgb(23, 46, 67),
                muted: rgb(75, 100, 120),
                background: rgb(245, 249, 251),
                accent: rgb(8, 119, 109),
                blue: rgb(21, 101, 183),
                amber: rgb(150, 80, 0),
                error: rgb(180, 52, 39),
            }
        }
    }
}

fn project(t: &Transform, point: [f64; 2]) -> Pos2 {
    let [x, y] = t.project(point);
    pos2(x as f32, y as f32)
}

fn fit(bounds: &Bounds, rect: Rect) -> Transform {
    bounds.fit(
        [rect.left() as f64, rect.top() as f64],
        [rect.width().max(1.) as f64, rect.height().max(1.) as f64],
    )
}

fn control(ui: &mut Ui, label: &str, selected: bool, tip: &str) -> bool {
    control_response(ui, label, selected, tip).clicked()
}

fn control_response(ui: &mut Ui, label: &str, selected: bool, tip: &str) -> egui::Response {
    ui.add(
        Button::new(RichText::new(label).size(13.))
            .min_size(vec2(25., 24.))
            .corner_radius(5)
            .selected(selected),
    )
    .on_hover_text(tip)
}

fn text(p: &Painter, at: Pos2, align: Align2, label: impl ToString, color: Color) {
    p.text(at, align, label.to_string(), FontId::monospace(11.), color);
}

pub(super) fn concise(x: f64, decimals: usize) -> String {
    if x == 0. || (0.000001..100_000.).contains(&x.abs()) {
        // Keep at least two significant digits when a range below one
        // micrometre would round to zero at the requested precision.
        let digits = if x == 0. {
            decimals
        } else {
            decimals.max((1. - x.abs().log10().floor()) as usize)
        };
        format!("{x:.digits$}")
    } else {
        format!("{x:.2e}")
    }
}

pub(super) fn shown_gap(d: &Design) -> String {
    format!(
        "Shown revision {}  ·  Gap {} mm",
        d.revision(),
        concise(d.gap_m() * 1e3, 6)
    )
}

fn layout_bounds(mut base: Bounds, selected: Option<&optics::RayPath>) -> Bounds {
    // A path outside the sparse layout sample may clip well beyond the rim.
    if let Some(path) = selected {
        for point in &path.points_mm {
            for (i, &x) in point.iter().enumerate() {
                base.min[i] = base.min[i].min(x);
                base.max[i] = base.max[i].max(x);
            }
        }
    }
    base
}

/// Round a length down to a convenient 1, 2, 5 scale bar.
fn interval(max: f64) -> f64 {
    let power = 10f64.powf(max.log10().floor());
    [5., 2., 1.]
        .into_iter()
        .map(|a| a * power)
        .find(|&a| a <= max && a > 0.)
        .unwrap_or(max)
}

fn scale_bar(p: &Painter, r: Rect, t: &Transform, unit: &str, ink: Color) {
    let unit_len = interval((r.width() * 0.26).min(94.) as f64 / t.px_per_unit);
    let start = r.left_bottom() + vec2(13., -12.);
    let end = start + vec2((unit_len * t.px_per_unit) as f32, 0.);
    let cap = vec2(0., 3.);
    for line in [
        [start, end],
        [start - cap, start + cap],
        [end - cap, end + cap],
    ] {
        p.line_segment(line, (1.4, ink));
    }
    let n = if (0.001..10000.).contains(&unit_len) {
        format!("{}", (unit_len * 1000.).round() / 1000.)
    } else {
        format!("{unit_len:.0e}")
    };
    text(
        p,
        end + vec2(6., 0.),
        Align2::LEFT_CENTER,
        format!("{n} {unit}"),
        ink,
    );
}

/// The sparse grid uses physical units and stays attached to the origin
/// while panning. The same transform is used for both axes and picking.
fn grid(p: &Painter, r: Rect, t: &Transform, step: f64, faint: Color, axis: Color) {
    let origin = project(t, [0., 0.]);
    let pitch = (step * t.px_per_unit) as f32;
    if !pitch.is_finite() || pitch < 1. {
        return;
    }
    for (o, start, end, horizontal) in [
        (origin.x, r.left(), r.right(), false),
        (origin.y, r.top(), r.bottom(), true),
    ] {
        let first = start + (o - start).rem_euclid(pitch);
        for j in 0..=((end - start) / pitch).ceil() as usize {
            let point = first + j as f32 * pitch;
            if point > end {
                break;
            }
            let line = if horizontal {
                [pos2(r.left(), point), pos2(r.right(), point)]
            } else {
                [pos2(point, r.top()), pos2(point, r.bottom())]
            };
            p.line_segment(
                line,
                (1., if (point - o).abs() < 0.4 { axis } else { faint }),
            );
        }
    }
}

fn cross(p: &Painter, at: Pos2, color: Color) {
    for delta in [vec2(3.5, 3.5), vec2(3.5, -3.5)] {
        p.line_segment([at - delta, at + delta], (1.9, color));
    }
}

// Measure from the saved centroid, even when the live trace is off-center.
fn pinned_rms(
    p: &Painter,
    view: Rect,
    t: &Transform,
    center: [f64; 2],
    radius_um: f64,
) -> &'static str {
    let at = project(t, center);
    let radius = (radius_um * t.px_per_unit) as f32;
    let p = p.with_clip_rect(view);
    let far = (at - view.center()).abs() + view.size() * 0.5;
    if !at.is_finite()
        || !radius.is_finite()
        || (radius < 2.5 && !view.contains(at))
        || radius > far.length()
        || radius < view.distance_to_pos(at)
        || radius > 2. * view.width().max(view.height())
    {
        return "Pinned RMS beyond view";
    }
    if radius < 2.5 {
        // A fixed dot marks the centroid. Never inflate a subpixel RMS.
        p.circle_filled(at, 5., SCOPE);
        p.circle_filled(at, 4., GOLD);
        return "Pinned centroid · gold dot";
    }
    // CircleShape strokes extend outward. Center both strokes on the
    // measured radius using the same angles as the live RMS dashes.
    let ring: Vec<_> = (0..96)
        .map(|i| at + Vec2::angled(i as f32 * std::f32::consts::TAU / 96.) * radius)
        .collect();
    p.add(Shape::closed_line(ring.clone(), (4.5, SCOPE)));
    p.add(Shape::closed_line(ring, (2.5, GOLD)));
    "Solid gold · pinned RMS"
}

fn extent(v: &Views) -> f64 {
    v.spot
        .min
        .into_iter()
        .chain(v.spot.max)
        .map(f64::abs)
        .fold(0., f64::max)
}

fn range(extent: f64) -> f64 {
    if extent <= 0. {
        return 1.;
    }
    let step = interval(extent / 3.);
    if step == 0. {
        return extent;
    }
    (extent / step).ceil() * step
}

impl Plots {
    // A new trace can reuse both the launch ID and the failed row for
    // different optics. Reprojecting a gap keeps the same exit bundle.
    pub(super) fn bind(&mut self, frame: &Frame, focusable: bool) {
        self.focus_blocked = !focusable;
        if self.focus_blocked {
            self.cancel_drag();
        }
        let exits = Arc::downgrade(&frame.exits);
        if self
            .selection_exits
            .as_ref()
            .is_some_and(|old| !old.ptr_eq(&exits))
        {
            self.selected_surface = None;
            self.selected_ray = None;
        }
        self.selection_exits = Some(exits);
    }

    pub(super) fn dragging_detector(&self) -> bool {
        self.drag.is_some()
    }

    /// A hidden viewport cannot receive the matching pointer-up event.
    pub fn cancel_drag(&mut self) -> bool {
        self.drag.take().is_some()
    }

    #[cfg(test)]
    pub(super) fn lock_range_for_test(&mut self, limit: f64) {
        self.range_um = Some(limit);
    }

    pub(super) fn single_ring_pin(&self) -> Option<u64> {
        self.reference
            .as_ref()
            .filter(|p| p.single_ring)
            .map(|p| p.revision)
    }

    // The gesture owns the automatic scale until release or cancellation.
    // Explicit Lock scale still wins and survives the end of the gesture.
    pub(super) fn set_sweep_range(&mut self, initial: Option<&Views>) {
        self.sweep_range_um = initial.map(|v| self.fit_limit(v));
    }

    // Count the original wheel events once. egui also generates a smoothed
    // tail over later frames for ScrollArea, even if the pointer has moved.
    fn wheel(&mut self, ui: &Ui, canvas: Rect) -> Option<(Pos2, f32)> {
        if !ui.rect_contains_pointer(canvas) || !ui.is_enabled() {
            return None;
        }
        ui.input(|i| {
            let pos = i.pointer.hover_pos()?;
            if !i.focused || !i.modifiers.is_none() {
                return None;
            }
            let mut steps = 0.;
            for event in &i.events {
                if let egui::Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                } = event
                    && modifiers.is_none()
                    && delta.y.abs() > delta.x.abs()
                {
                    steps += match unit {
                        egui::MouseWheelUnit::Point => delta.y / 40.,
                        egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => delta.y,
                    };
                }
            }
            if !steps.is_finite() || steps == 0. {
                return None;
            }
            self.chart_scrolling = true;
            if self.drag.is_some()
                || self.sweep_range_um.is_some()
                || i.pointer.any_down()
                || i.pointer.any_released()
            {
                return None;
            }
            Some((pos, steps))
        })
    }

    fn fit_limit(&self, v: &Views) -> f64 {
        let active = extent(v);
        range(
            self.reference
                .as_ref()
                .map_or(active, |b| b.extent.max(active)),
        )
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        design: &Design,
        run: &Frame,
        views: &Views,
    ) -> Option<FocusEdit> {
        if views.revision != design.revision() || run.report.revision != views.revision {
            ui.label("Waiting for a matching optical result");
            return self.drag.take().map(|_| FocusEdit::Cancel);
        }
        // Documents can share a revision. Give each new Plots instance
        // its own pointer targets, even when opened between press and lift.
        self.first_pass
            .get_or_insert_with(|| ui.ctx().cumulative_pass_nr());
        // A new result can reject the same launch at another surface. Drop
        // the stale ray instead of moving the selected prescription cell.
        if let Some(failed) = self.selected_ray.and_then(|id| views.failed_by_id(id))
            && self.selected_surface != Some(failed.surface)
        {
            self.selected_ray = None;
        }
        let previous = (self.selected_ray, self.selected_surface);
        let theme = Theme::new(ui.visuals().dark_mode);
        if ui.input(|i| i.raw_scroll_delta != Vec2::ZERO || i.smooth_scroll_delta.y == 0.) {
            self.chart_scrolling = false;
        }
        let height = ui.available_height();
        let mut edit = None;
        let mut paint = |ui: &mut Ui| {
            ui.spacing_mut().item_spacing = vec2(6., 6.);
            ui.spacing_mut().button_padding = vec2(8., 3.);
            let visuals = ui.visuals_mut();
            visuals.widgets.inactive.weak_bg_fill = theme.background;
            visuals.widgets.inactive.bg_stroke = (1., theme.line).into();
            visuals.widgets.inactive.fg_stroke.color = theme.text;
            visuals.widgets.hovered.weak_bg_fill = theme.line;
            visuals.widgets.hovered.bg_stroke = (1., theme.blue).into();
            visuals.widgets.hovered.fg_stroke.color = theme.blue;
            visuals.selection.bg_fill = theme.accent.gamma_multiply(0.16);
            visuals.selection.stroke = (1., theme.accent).into();
            let frame = egui::Frame::new()
                .fill(theme.card)
                .stroke((1., theme.line))
                .corner_radius(9)
                .inner_margin(11);
            let total = height.max(488.) - 6.;
            let upper = (total * 0.46).round();
            frame.show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                edit = self.layout(ui, design, run, views, upper - 24., theme);
            });
            // The layout returns its new target to the bench after the spot
            // is painted. The displayed result already belongs to the old one.
            if matches!(edit, Some(FocusEdit::Preview(_))) {
                self.state = PlotState::Previous("Preview · tracing".into());
            }
            frame.show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                self.spot(ui, design, run, views, total - upper - 24., theme);
            });
            // Consume only the chart's wheel and its tail before the
            // compact outer ScrollArea processes this frame.
            if self.chart_scrolling {
                ui.input_mut(|i| i.smooth_scroll_delta.y = 0.);
            }
        };
        ui.scope(|ui| {
            if height < 488. {
                egui::ScrollArea::vertical().show(ui, paint);
            } else {
                paint(ui);
            }
        });
        self.show_details(ui, design, run, views);
        if previous != (self.selected_ray, self.selected_surface) {
            // The linked chart may have been painted before the selection.
            ui.ctx().request_repaint();
        }
        edit
    }

    fn heading(&self, title: &str, short: &str, revision: u64, c: Theme) -> RichText {
        if !matches!(self.state, PlotState::Current) {
            RichText::new(format!("{short} · revision {revision}"))
                .size(15.)
                .strong()
                .color(c.amber)
        } else {
            RichText::new(title).size(17.).strong().color(c.text)
        }
    }

    fn layout(
        &mut self,
        ui: &mut Ui,
        d: &Design,
        run: &Frame,
        v: &Views,
        height: f32,
        c: Theme,
    ) -> Option<FocusEdit> {
        let top = ui.cursor().top();
        ui.horizontal(|ui| {
            ui.label(self.heading("Optical layout", "Layout", v.revision, c));
            if ui.available_width() > 387. {
                ui.label(
                    RichText::new(format!("{} paths", v.rays.len()))
                        .color(c.muted)
                        .size(12.),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if control(
                    ui,
                    "Fit",
                    false,
                    "Reset pan and zoom. Wheel over the layout to zoom at the pointer.",
                ) {
                    self.zoom_steps = 0.;
                    self.pan = Vec2::ZERO;
                }
                if control(ui, "+", false, "Zoom in") {
                    self.zoom_steps = (self.zoom_steps + 1.).min(10.);
                }
                if control(ui, "−", false, "Zoom out") {
                    self.zoom_steps = (self.zoom_steps - 1.).max(-3.);
                }
                if ui.available_width() > 161. {
                    ui.label(
                        RichText::new(format!("Gap {} mm", concise(d.gap_m() * 1e3, 3)))
                            .monospace()
                            .color(c.accent),
                    );
                }
            });
        });
        let h = (height - (ui.cursor().top() - top) - 24.).max(104.);
        // Clicks belong to the displayed layout. A valid drag already
        // captured below owns its own geometry across preview arrivals.
        let (id, r) = ui.allocate_space(vec2(ui.available_width(), h));
        let response = ui.interact(
            r,
            id.with((self.first_pass, v.revision)),
            Sense::click_and_drag(),
        );
        let p = ui.painter_at(r);
        p.rect_filled(r, 6., c.background);
        let selected = self
            .selected_ray
            .and_then(|id| optics::ray_path(d, run, id).ok());
        let bounds = self
            .drag
            .as_ref()
            .map_or_else(|| layout_bounds(v.layout, selected.as_ref()), |g| g.layout);
        let frame = r.shrink2(vec2(29., 24.));
        if let Some((pointer, steps)) = self.wheel(ui, r) {
            let next = (self.zoom_steps + steps).clamp(-3., 10.);
            let ratio = 2f32.powf((next - self.zoom_steps) / 2.);
            let anchor = pointer - frame.center();
            self.pan = anchor + (self.pan - anchor) * ratio;
            self.zoom_steps = next;
        }
        let size = frame.size() * 2f32.powf(self.zoom_steps / 2.);
        let t = fit(
            &bounds,
            Rect::from_center_size(frame.center() + self.pan, size),
        );
        let detector_x = project(&t, [v.sensor_z_mm, 0.]).x;
        let pointer = response
            .interact_pointer_pos()
            .or_else(|| response.hover_pos());
        let hit = pointer
            .filter(|pos| r.contains(*pos))
            .map(|pos| t.unproject([pos.x as f64, pos.y as f64]));
        let sensor_hover =
            !self.focus_blocked && pointer.is_some_and(|pos| (pos.x - detector_x).abs() <= 9.);
        let surface = hit.and_then(|xy| v.nearest_surface(xy, 6. / t.px_per_unit));
        let ray = hit.and_then(|xy| v.nearest_ray(xy, 5. / t.px_per_unit));
        if response.hovered() {
            ui.ctx().set_cursor_icon(if sensor_hover {
                CursorIcon::ResizeHorizontal
            } else if surface.is_some() || ray.is_some() {
                CursorIcon::PointingHand
            } else {
                CursorIcon::Grab
            });
        }
        if response.hovered() && self.drag.is_none() {
            if let Some(i) = surface {
                response
                    .clone()
                    .on_hover_text(format!("Surface {} · {}", i + 1, v.surfaces[i].id));
            } else if let Some(id) = ray
                && !sensor_hover
            {
                response.clone().on_hover_text(format!("Select ray {id}"));
            }
        }
        if response.clicked() && !sensor_hover && self.drag.is_none() {
            if surface.is_some() {
                self.selected_surface = surface;
                self.selected_ray = None;
            } else {
                self.selected_ray = ray;
                if let Some(failed) = ray.and_then(|id| v.failed_by_id(id)) {
                    self.selected_surface = Some(failed.surface);
                } else if ray.is_none() {
                    self.selected_surface = None;
                }
            }
        }
        // A half-millimetre focus correction is often smaller than egui's
        // click threshold. Capture the handle on press, independent of pan.
        let press = ui.input(|i| i.pointer.press_origin());
        if !self.focus_blocked
            && self.drag.is_none()
            && response.enabled()
            && response.contains_pointer()
            && ui.input(|i| i.pointer.primary_pressed())
            && let Some(origin) = press
            && (origin.x - detector_x).abs() <= 9.
        {
            self.drag = Some(Drag {
                start_x: origin.x,
                gap_mm: d.gap_m() * 1000.,
                scale: t.px_per_unit,
                layout: bounds,
                moved: false,
            });
        }
        let mut edit = None;
        let mut detector_guide = detector_x;
        let mut valid = true;
        if let Some(g) = &mut self.drag {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
            let (pos, down, cancel, dx) = ui.input(|i| {
                (
                    i.pointer.latest_pos(),
                    i.pointer.primary_down(),
                    !i.focused || i.key_pressed(egui::Key::Escape),
                    i.pointer.delta().x,
                )
            });
            if let Some(pos) = pos
                && !cancel
            {
                let mm = g.gap_mm + f64::from(pos.x - g.start_x) / g.scale;
                valid = d.clears_optics(mm * 1e-3);
                detector_guide = project(&t, [d.rear_z_m() * 1e3 + mm, 0.]).x;
                if down {
                    if valid && dx != 0. && (g.moved || pos.x != g.start_x) {
                        g.moved = true;
                        edit = Some(FocusEdit::Preview(mm));
                    }
                } else {
                    if pos.x != g.start_x && valid {
                        edit = Some(FocusEdit::Commit(mm));
                    } else if g.moved {
                        edit = Some(FocusEdit::Cancel);
                    }
                    self.drag = None;
                }
            } else {
                self.drag = None;
                edit = Some(FocusEdit::Cancel);
            }
        } else if response.dragged() {
            self.pan += response.drag_delta();
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }

        grid(
            &p,
            r,
            &t,
            interval(69. / t.px_per_unit),
            c.line,
            c.muted.gamma_multiply(0.65),
        );
        self.draw_layout(&p, &t, d, selected.as_ref(), v, c);
        let stroke = if valid { c.accent } else { c.error };
        p.line_segment(
            [
                pos2(detector_guide, r.top() + 18.),
                pos2(detector_guide, r.bottom() - 20.),
            ],
            (2., stroke),
        );
        let grip = pos2(detector_guide, r.top() + 19.);
        p.circle_filled(
            grip,
            if sensor_hover || self.drag.is_some() {
                7.
            } else {
                5.
            },
            stroke,
        );
        p.line_segment([grip - vec2(3., 0.), grip + vec2(3., 0.)], (1.5, c.card));
        // Prefer the empty side of the sensor. At short gaps a label to
        // its left can sit directly above the last optical interface.
        if r.contains(grip) {
            let caption = if valid { "Detector" } else { "Inside optics" };
            let galley = p.layout_no_wrap(caption.into(), FontId::monospace(11.), stroke);
            let size = galley.size();
            let x = if grip.x + 11. + size.x + 4. <= r.right() {
                grip.x + 11.
            } else {
                grip.x - 11. - size.x
            };
            p.galley(pos2(x, grip.y - 7. - size.y / 2.), galley, stroke);
        }
        scale_bar(&p, r, &t, "mm", c.muted);
        text(
            &p,
            r.right_bottom() - vec2(11., 12.),
            Align2::RIGHT_CENTER,
            "+z →",
            c.muted,
        );
        text(
            &p,
            r.left_top() + vec2(11., 12.),
            Align2::LEFT_CENTER,
            "+y",
            c.muted,
        );
        ui.horizontal(|ui| {
            let msg = run.report.first_order.focal.map_or_else(
                || "Afocal".to_owned(),
                |l| {
                    format!(
                        "EFL {} mm    BFL {} mm",
                        concise(l.efl_m * 1e3, 3),
                        concise(l.bfl_m * 1e3, 3)
                    )
                },
            );
            ui.label(RichText::new(msg).monospace().size(12.).color(c.muted))
                .on_hover_text("Effective focal length and paraxial back focal length");
            let label = if let Some(id) = self.selected_ray {
                // The editor may have moved or replaced this row since the trace.
                if matches!(self.state, PlotState::Previous(_))
                    && let Some(f) = v.failed_by_id(id)
                {
                    format!("Ray {id} · S{} {}", f.surface + 1, d.surface_id(f.surface))
                } else {
                    format!("Ray {id}")
                }
            } else if let Some(i) = self.selected_surface.filter(|&i| i < v.surfaces.len()) {
                format!(
                    "S{}  {}{}",
                    i + 1,
                    v.surfaces[i].id,
                    if v.surfaces[i].stop { " · stop" } else { "" }
                )
            } else if !self.focus_blocked && ui.available_width() > 225. {
                "Drag the detector to refocus".to_owned()
            } else {
                format!("{} paths", v.rays.len())
            };
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add(egui::Label::new(RichText::new(label).size(12.).color(c.blue)).truncate());
            });
        });
        edit
    }

    fn draw_layout(
        &self,
        p: &Painter,
        t: &Transform,
        d: &Design,
        selected_path: Option<&optics::RayPath>,
        v: &Views,
        c: Theme,
    ) {
        // Fill strips only up to the common clear diameter. Concave sections
        // can't be passed to a convex polygon tessellator as one large face.
        let mut glass = egui::Mesh::default();
        for (i, pair) in d.system().surfaces().windows(2).enumerate() {
            if v.surfaces[i].n_after == 1. {
                continue;
            }
            let aperture = pair[0].semi_diameter.min(pair[1].semi_diameter);
            let steps = v.surfaces[i]
                .points_mm
                .len()
                .max(v.surfaces[i + 1].points_mm.len())
                - 1;
            let radius = pair
                .iter()
                .filter_map(|face| face.radius.map(f64::abs))
                .reduce(f64::min);
            let theta = radius.map_or(0., |r| (aperture / r).asin());
            for k in 0..=steps {
                let fraction = k as f64 / steps as f64 * 2. - 1.;
                // Use polar spacing on the steeper face to resolve a nearly
                // hemispherical rim, keeping both aperture endpoints exact.
                let y = match radius {
                    Some(r) if k > 0 && k < steps && theta > 0. => {
                        (r * (fraction * theta).sin()).clamp(-aperture, aperture)
                    }
                    _ => aperture * fraction,
                };
                let id = glass.vertices.len() as u32;
                let points = [0, 1].map(|j| project(t, [pair[j].z_at(y) * 1000., y * 1000.]));
                for pt in points {
                    glass.colored_vertex(pt, c.accent.gamma_multiply(0.16));
                }
                if k > 0 {
                    glass.add_triangle(id - 2, id - 1, id);
                    glass.add_triangle(id, id - 1, id + 1);
                }
                if k == 0 || k == steps {
                    p.line_segment(points, (1., c.accent));
                }
            }
        }
        if !glass.indices.is_empty() {
            p.add(glass);
        }
        for (i, face) in v.surfaces.iter().enumerate() {
            let selected = self.selected_surface == Some(i);
            let stroke = if selected {
                (3., c.blue)
            } else {
                (1.8, c.accent)
            };
            let points: Vec<_> = face.points_mm.iter().map(|&a| project(t, a)).collect();
            if face.stop {
                for a in [points[0], *points.last().unwrap()] {
                    p.line_segment([a - vec2(5., 0.), a + vec2(5., 0.)], (2.6, c.text));
                }
            }
            p.add(Shape::line(points, stroke));
        }
        let line = |path: &optics::RayPath, selected: bool| {
            let points: Vec<_> = path.points_mm.iter().map(|&a| project(t, a)).collect();
            if path.failed_surface.is_some() {
                cross(p, *points.last().unwrap(), c.error);
            }
            let stroke = if selected {
                (2.5, c.amber)
            } else if path.failed_surface.is_some() {
                (1.5, c.error)
            } else {
                (1.25, c.blue.gamma_multiply(0.8))
            };
            if points.len() > 1 {
                p.add(Shape::line(points, stroke));
            }
        };
        for path in &v.rays {
            line(path, false);
        }
        if let Some(path) = selected_path {
            line(path, true);
        }
    }

    // Wheel and button input share the same limits for both layers.
    fn zoom_spot(&mut self, steps: f32) {
        self.spot_steps = (self.spot_steps + steps).clamp(-3., 10.);
    }

    fn scale_mode(&self) -> &'static str {
        if self.range_um.is_some() {
            "Locked"
        } else if self.sweep_range_um.is_some() {
            "Sweep"
        } else {
            "Auto"
        }
    }

    fn spot(&mut self, ui: &mut Ui, d: &Design, run: &Frame, v: &Views, height: f32, c: Theme) {
        let top = ui.cursor().top();
        let narrow = ui.available_width() < 485.;
        let rms = run.report.spot.current.map(|s| s.rms_radius_m * 1e6);
        let zoom_buttons = ui.horizontal(|ui| {
            // At the split-pane breakpoint a pinned, cancelled trace needs
            // room for both the plot revision and all six controls.
            if narrow {
                ui.spacing_mut().button_padding.x = 4.;
                ui.spacing_mut().item_spacing.x = 4.;
            }
            let title = if narrow { "Spot" } else { "Detector spot" };
            ui.label(self.heading(title, "Spot", v.revision, c));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if control(
                    ui,
                    "Details",
                    self.details,
                    "Inspect samples and failed paths",
                ) {
                    self.details = !self.details;
                    self.detail_list.enter = self.details && self.tab != 3;
                }
                let pin = self.reference.is_some();
                if control(
                    ui,
                    if pin {
                        "Unpin"
                    } else if narrow {
                        "Pin"
                    } else {
                        "Pin baseline"
                    },
                    pin,
                    if pin {
                        "Remove the pinned trace"
                    } else {
                        "Pin the displayed trace in gold"
                    },
                ) {
                    self.reference = if pin {
                        None
                    } else {
                        Some(Reference {
                            revision: v.revision,
                            single_ring: run.report.sampling_warning().is_some(),
                            gap_mm: d.gap_m() * 1000.,
                            radius_um: rms,
                            centroid_um: v.centroid_um,
                            points: v.spots.clone(),
                            layer: Layer::default(),
                            extent: extent(v),
                        })
                    }
                }
                let auto = self.fit_limit(v);
                if control(
                    ui,
                    if self.reference.is_some() {
                        "Fit both"
                    } else {
                        "Fit"
                    },
                    false,
                    "Reset zoom and fit all points. Keep the lock setting.",
                ) {
                    self.spot_steps = 0.;
                    self.range_um = self.range_um.map(|_| auto);
                }
                if control(
                    ui,
                    if self.range_um.is_some() {
                        "Locked"
                    } else {
                        "Lock scale"
                    },
                    self.range_um.is_some(),
                    "Keep the same physical range during focus changes",
                ) {
                    self.range_um = if self.range_um.is_some() {
                        None
                    } else {
                        Some(auto)
                    };
                }
                [("+", "Zoom in on spot", 1.), ("−", "Zoom out of spot", -1.)].map(
                    |(symbol, name, steps)| {
                        let button = control_response(ui, symbol, false, name);
                        if button.clicked() {
                            self.zoom_spot(steps);
                        }
                        (button.id, name)
                    },
                )
            })
            .inner
        });
        let h = (height - (ui.cursor().top() - top)).max(157.);
        let (body, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
        let metrics = (body.width() * 0.32).clamp(165., 236.);
        let chart = body.with_max_x(body.right() - metrics);
        let side = body.with_min_x(chart.right() + 12.);
        if let Some((_, steps)) = self.wheel(ui, chart) {
            self.zoom_spot(steps);
        }
        // Keep the detector origin fixed and apply one magnification to
        // both layers without overwriting the locked or automatic base.
        let limit = self
            .range_um
            .or(self.sweep_range_um)
            .unwrap_or_else(|| self.fit_limit(v))
            / 2f64.powf(f64::from(self.spot_steps) / 2.);
        let (outside, legend) = self.scatter(ui, v, chart, limit, rms);
        // Use the displayed projection, including a wheel event in this frame.
        if let Some(frame) = &self.live.frame {
            for (id, name) in zoom_buttons.inner {
                ui.ctx().accesskit_node_builder(id, |node| {
                    node.set_label(name);
                    node.set_description(format!("{} {}", self.scale_mode(), frame.axis_range()));
                });
            }
        }
        let mut data = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(side)
                .layout(Layout::top_down(Align::Min)),
        );
        data.shrink_clip_rect(side);
        let clipped = outside.shown > 0 || outside.pinned.is_some_and(|n| n > 0);
        let tight = clipped && outside.pinned.is_some() && h < 235.;
        data.spacing_mut().item_spacing.y = if tight {
            1.
        } else if h < 215. {
            2.
        } else {
            5.
        };
        let previous = matches!(self.state, PlotState::Previous(_));
        if previous {
            let label = if rms.is_some() {
                format!("Previous RMS · plot {}", v.revision)
            } else {
                format!("Previous plot {}", v.revision)
            };
            data.label(RichText::new(label).size(12.).strong().color(c.error))
                .on_hover_text("The plot describes an earlier trace. RMS radius is measured about its centroid.");
        } else if !tight {
            data.label(
                RichText::new("RMS radius about centroid")
                    .size(12.)
                    .color(c.muted),
            );
        }
        if rms.is_none() && (legend.is_some() || previous) {
            // Keep the no-hit warning off the pinned image.
            data.label(
                RichText::new("Shown trace · no hits")
                    .size(12.)
                    .color(c.error),
            );
        } else {
            let value = rms.map_or_else(|| "—".to_owned(), |r| format!("{} µm", concise(r, 3)));
            data.label(
                RichText::new(if tight && !previous {
                    format!("RMS {value}")
                } else {
                    value
                })
                .size(if tight {
                    16.
                } else if narrow || h < 215. {
                    21.
                } else {
                    29.
                })
                .strong()
                .color(if previous { c.error } else { c.accent }),
            );
        }
        if let Some(b) = &self.reference {
            let value = b
                .radius_um
                .map_or_else(|| "—".to_owned(), |r| format!("{} µm", concise(r, 3)));
            data.label(
                RichText::new(format!("Pinned {} · {value}", b.revision))
                    .size(if side.width() < 180. { 12. } else { 13. })
                    .color(c.amber),
            )
            .on_hover_text(format!("Revision {} · Gap {:.5} mm", b.revision, b.gap_mm));
            if let Some(label) = legend {
                data.label(RichText::new(label).size(12.).color(c.amber));
            }
        }
        // A delta would compare the pin to the old plot, even after the
        // prescription changed. Use the same space for the outstanding lens.
        if let PlotState::Previous(action) = &self.state {
            data.label(RichText::new(action).size(12.).color(c.error));
        } else if let Some(b) = &self.reference {
            if let (Some(now), Some(before)) = (rms, b.radius_um) {
                let delta = now - before;
                let sign = if delta.is_sign_negative() { "" } else { "+" };
                data.label(
                    RichText::new(format!("Δ RMS  {sign}{} µm", concise(delta, 3)))
                        .size(13.)
                        .color(c.muted),
                )
                .on_hover_text("Shown RMS minus pinned RMS");
            }
        } else if matches!(self.state, PlotState::Current)
            && let Some(best) = run.report.spot.best
        {
            // Keep the prediction on one line so it cannot push the
            // rejected-ray button down when a new result arrives.
            let radius = format!("Min RMS {} µm", concise(best.rms_radius_m * 1e6, 3));
            let both = format!("{radius} at {} mm", concise(best.gap_m * 1e3, 3));
            let font = FontId::proportional(13.);
            let width = data
                .painter()
                .layout_no_wrap(both.clone(), font.clone(), c.muted)
                .size()
                .x;
            let label = if width <= data.available_width() {
                both
            } else {
                radius
            };
            data.add(egui::Label::new(RichText::new(label).font(font).color(c.muted)).truncate())
                .on_hover_text(format!("Best gap {} mm", concise(best.gap_m * 1e3, 6)));
        }
        if !tight {
            data.separator();
        }
        let flux = run.report.spot.valid_flux / run.report.spot.total_flux;
        data.label(
            RichText::new(format!("Throughput  {:.2}%", 100. * flux))
                .color(c.text)
                .size(13.),
        );
        if !v.failed.is_empty() {
            if data
                .button(RichText::new(format!("{} rejected", v.failed.len())).color(c.error))
                .clicked()
            {
                self.tab = 1;
                self.detail_list.enter = true;
                self.details = true;
            }
        } else {
            data.label(
                RichText::new(format!("{} sensor hits", v.spots.len()))
                    .color(c.muted)
                    .size(12.),
            );
        }
        // The received count belongs to the shown trace. Never compare
        // it with offscreen hits from two different detector tables.
        if clipped {
            if let Some(pinned) = outside.pinned {
                for (role, count) in [("Shown", outside.shown), ("Pinned", pinned)] {
                    data.label(
                        RichText::new(format!("{role} · {count} outside"))
                            .color(if count > 0 { c.error } else { c.muted })
                            .size(12.),
                    );
                }
            } else {
                data.label(
                    RichText::new(format!("{} outside view", outside.shown))
                        .color(c.error)
                        .size(12.),
                );
            }
        } else if h > 231. && rms.is_some() {
            data.label(
                RichText::new(if legend.is_some() {
                    "White dashes · shown RMS"
                } else {
                    "Dashed circle = RMS radius"
                })
                .color(c.muted)
                .size(12.),
            );
        }
        if data.available_height() > 74. {
            data.separator();
            if let Some(id) = self.selected_ray {
                data.label(RichText::new(format!("Ray {id}")).color(c.blue).strong());
                if let Some(s) = v.spot_by_id(id) {
                    for (axis, value) in ["x", "y"].into_iter().zip(s.xy_um) {
                        data.label(
                            RichText::new(format!("{axis}   {value:+.4} µm"))
                                .monospace()
                                .size(12.)
                                .color(c.text),
                        );
                    }
                } else if let Some(f) = v.failed_by_id(id) {
                    data.label(
                        RichText::new(format!("S{}   {}", f.surface + 1, f.status)).color(c.error),
                    );
                }
            } else {
                let a = d.prescription().analysis;
                data.label(RichText::new("Equal-area pupil").color(c.text).size(13.));
                let rings = if a.rings == 1 { "ring" } else { "rings" };
                data.label(
                    RichText::new(format!("{} {rings} × {} azimuths", a.rings, a.azimuths))
                        .color(c.muted)
                        .size(12.),
                );
                data.label(
                    RichText::new(if v.spots.is_empty() {
                        "Inspect a rejected ray"
                    } else {
                        "Select a point to trace its path"
                    })
                    .color(c.blue)
                    .size(12.),
                );
            }
        }
    }

    fn scatter(
        &mut self,
        ui: &mut Ui,
        v: &Views,
        r: Rect,
        limit: f64,
        rms: Option<f64>,
    ) -> (Outside, Option<&'static str>) {
        let response = ui.interact(
            r,
            ui.id().with(("scatter", self.first_pass, v.revision)),
            Sense::click(),
        );
        let p = ui.painter_at(r);
        p.rect_filled(r, 6., SCOPE);
        let viewport = r.shrink2(vec2(13., 24.));
        let t = fit(
            &Bounds {
                min: [-limit; 2],
                max: [limit; 2],
            },
            viewport,
        );
        grid(&p, r, &t, limit / 2., rgb(30, 59, 78), rgb(66, 97, 117));
        let mode = self.scale_mode();
        let (frame, pin) = self.live.prepare_pair(
            self.reference.as_mut(),
            (&v.spots, extent(v)),
            limit,
            viewport,
            &t,
        );
        let outside = Outside {
            shown: frame.outside,
            pinned: pin.map(|p| p.outside),
        };
        let mut sampled = frame.sampled;
        if let Some(pin) = pin {
            sampled |= pin.sampled;
            pin.paint(&p);
        }
        let axis_range = frame.axis_range();
        response.widget_info(|| {
            let status = match self.state {
                PlotState::Previous(_) => "Previous plot",
                PlotState::Uncommitted => "Edit or preview pending. Displayed plot",
                PlotState::Current => "Plot",
            };
            let mut name = format!(
                "Detector spot. {status} revision {}. {mode} {axis_range}. Shown {} hits, {} outside.",
                v.revision, v.spots.len(), outside.shown
            );
            if let (Some(pin), Some(n)) = (&self.reference, outside.pinned) {
                name.push_str(&format!(" Pinned revision {}, {} hits, {n} outside.", pin.revision, pin.points.len()));
            }
            if sampled {
                name.push_str(" Plot sampled. Counts include all hits.");
            }
            egui::WidgetInfo::labeled(egui::WidgetType::Image, ui.is_enabled(), name)
        });
        // Dense clouds can hide the entire pin. Sparse hits can instead
        // disappear under both outlines when they lie on a single ring.
        // Prefer live hits on top if their combined diagonal lengths
        // would cover less than half the circumference of the pin.
        let coverage = frame.marks.len() as f32 * MARK_SIDE * std::f32::consts::SQRT_2;
        let hits_on_top = self
            .reference
            .as_ref()
            .and_then(|b| b.radius_um)
            .is_some_and(|r| {
                let radius = (r * t.px_per_unit) as f32;
                radius >= 2.5 && coverage < std::f32::consts::PI * radius
            });
        if !hits_on_top {
            frame.paint(&p);
        }
        let legend = self
            .reference
            .as_ref()
            .and_then(|b| Some(pinned_rms(&p, viewport, &t, b.centroid_um?, b.radius_um?)));
        if let (Some(center), Some(radius)) = (v.centroid_um, rms) {
            // Keep the dashes, their backing and the centroid off the scale and labels.
            let p = p.with_clip_rect(viewport);
            let at = project(&t, center);
            let size = (radius * t.px_per_unit) as f32;
            if size < r.width().max(r.height()) * 2. {
                let ring: Vec<_> = (0..=96)
                    .map(|i| at + Vec2::angled(i as f32 * std::f32::consts::TAU / 96.) * size)
                    .collect();
                if legend.is_some() {
                    // White dashes cut across an overlapping solid gold ring.
                    p.extend(Shape::dashed_line(&ring, (3., SCOPE), 4., 3.));
                }
                p.extend(Shape::dashed_line(&ring, (1.25, Color::WHITE), 4., 3.));
            }
            p.circle_filled(at, 2.1, Color::WHITE);
        }
        if hits_on_top {
            frame.paint(&p);
        }
        if v.spots.is_empty() && legend.is_none() {
            p.rect_filled(
                Rect::from_center_size(r.center(), vec2(196., 32.)),
                6.,
                rgb(27, 54, 75),
            );
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                "No rays reached the detector",
                FontId::proportional(13.),
                SKY,
            );
        }
        if let Some(pos) = response.hover_pos().filter(|&p| visible(viewport, p)) {
            let id = if frame.sampled || frame.outside != 0 {
                // Pick only a visible mark. Every other ID is available in Details.
                frame.nearest(pos)
            } else {
                let [x, y] = t.unproject([pos.x as f64, pos.y as f64]);
                v.nearest_spot([x, y], 6. / t.px_per_unit)
            };
            if response.clicked() {
                self.selected_ray = id;
            }
            if let Some(id) = id {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                response.on_hover_text(format!("Select ray {id}"));
            }
        }
        if let Some(id) = self.selected_ray
            && let Some(s) = v.spot_by_id(id)
            && visible(viewport, project(&t, s.xy_um))
        {
            if legend.is_some() {
                p.circle_stroke(project(&t, s.xy_um), 5., (4., SCOPE));
            }
            p.circle_stroke(project(&t, s.xy_um), 5., (2., GOLD));
        }
        text(
            &p,
            r.left_top() + vec2(11., 12.),
            Align2::LEFT_CENTER,
            "+y",
            SKY,
        );
        if sampled {
            let offset = if r.width() < 230. {
                vec2(11., 28.)
            } else {
                vec2(42., 12.)
            };
            text(
                &p,
                r.left_top() + offset,
                Align2::LEFT_CENTER,
                "Sampled",
                SKY,
            );
        }
        text(
            &p,
            r.right_top() + vec2(-11., 12.),
            Align2::RIGHT_CENTER,
            if self.spot_steps == 0. || r.width() < 300. {
                axis_range
            } else {
                format!("{mode} · {axis_range}")
            },
            SKY,
        );
        text(
            &p,
            r.right_bottom() - vec2(11., 12.),
            Align2::RIGHT_CENTER,
            "+x →",
            SKY,
        );
        scale_bar(&p, r, &t, "µm", SKY);
        (outside, legend)
    }

    fn show_details(&mut self, ui: &mut Ui, d: &Design, run: &Frame, v: &Views) {
        egui::Window::new("Trace details")
            .enabled(ui.is_enabled())
            .open(&mut self.details)
            .default_width(422.)
            .vscroll(true)
            .show(ui.ctx(), |ui| {
                let a = d.prescription().analysis;
                ui.label(shown_gap(d));
                let current = self.live.frame.as_ref();
                let pinned = self.reference.as_ref().and_then(|b| b.layer.frame.as_ref());
                if current.is_some_and(|f| f.sampled) || pinned.is_some_and(|f| f.sampled) {
                    ui.label("Dense plots show a sample of actual rays. Metrics and coordinate tables use every ray.");
                    for (label, layer) in [("Shown", current), ("Pinned", pinned)] {
                        if let Some(f) = layer {
                            ui.label(format!(
                                "{label}   {} marks   ·   {} hits outside",
                                f.marks.len(), f.outside
                            ));
                        }
                    }
                }
                ui.label("CPU f64   ·   On axis");
                ui.label(format!(
                    "Equal pupil area   ·   {} {} × {} azimuths",
                    a.rings, if a.rings == 1 { "ring" } else { "rings" }, a.azimuths
                ));
                ui.label(format!(
                    "{} layout paths   ·   {} transmitted of {}",
                    v.rays.len(),
                    v.spots.len(),
                    run.exits.results.len()
                ));
                ui.label(format!(
                    "Weight per ray   {:.8}",
                    run.exits.pupil.weights[0]
                ));
                if let [w] = d.wavelengths() {
                    ui.label(format!("{:.4} nm    weight {}", w.value * 1e9, w.weight));
                } else {
                    ui.collapsing(format!("{} wavelengths", d.wavelengths().len()), |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("wavelengths")
                            .max_height(84.)
                            .show_rows(ui, 19., d.wavelengths().len(), |ui, rows| {
                                for i in rows {
                                    let w = d.wavelengths()[i];
                                    ui.label(format!(
                                        "{:.4} nm    weight {}",
                                        w.value * 1e9,
                                        w.weight
                                    ));
                                }
                            });
                    });
                }
                for (status, count) in &run.report.status_counts {
                    if *status != "transmitted" {
                        ui.label(format!("{status}  {count}"));
                    }
                }
                if let Some([x, y]) = v.centroid_um {
                    ui.label(format!("Centroid  ({x:.5}, {y:.5}) µm"));
                }
                if let Some(r) = self.reference.as_ref() {
                    ui.label(format!(
                        "Pinned revision {}   ·   Gap {:.5} mm   ·   Δ gap {:+.5} mm",
                        r.revision,
                        r.gap_mm,
                        d.gap_m() * 1e3 - r.gap_mm
                    ));
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    for (i, title) in ["Detector (µm)", "Rejected", "Layout (mm)", "Ray path"]
                        .iter()
                        .enumerate()
                    {
                        if ui.selectable_value(&mut self.tab, i, *title).clicked() {
                            self.detail_list.enter = i != 3;
                        }
                    }
                });
                if self.tab == 3 {
                    // Preserve the actual interaction sequence. A miss can
                    // have no hit at its failed surface and no sensor point.
                    let Some(id) = self.selected_ray else {
                        ui.label("Select a ray in Detector or Rejected to inspect its path.");
                        return;
                    };
                    let Ok(path) = optics::ray_path(d, run, id) else {
                        ui.label("Select a ray from this run.");
                        return;
                    };
                    let status = path.failed_surface.map_or_else(
                        || "transmitted".to_owned(),
                        |i| {
                            if matches!(self.state, PlotState::Previous(_)) {
                                format!("failed at S{} ({})", i + 1, d.surface_id(i))
                            } else {
                                format!("failed at S{}", i + 1)
                            }
                        },
                    );
                    ui.label(format!(
                        "Ray {id}   ·   {status}   ·   Projected layout coordinates"
                    ));
                    ui.monospace("Point             z (mm)         y (mm)");
                    egui::ScrollArea::vertical()
                        .id_salt(("path", id))
                        .max_height(280.)
                        .show_rows(ui, 20., path.points_mm.len(), |ui, rows| {
                            for i in rows {
                                let name = if i == 0 {
                                    "Launch".to_owned()
                                } else if i > v.surfaces.len() {
                                    "Sensor".to_owned()
                                } else {
                                    format!("S{i}")
                                };
                                let [z, y] = path.points_mm[i];
                                ui.monospace(format!("{name:<10} {z:>13.6}  {y:>13.6}"));
                            }
                        });
                    return;
                }
                match self.tab {
                    0 => {
                        if let Some(id) = self.detail_list.detector(
                            ui, v.revision, &v.spots, self.selected_ray,
                        ) {
                            self.selected_ray = Some(id);
                        }
                    }
                    1 => {
                        if let Some(ray) = self.detail_list.rejected(
                            ui, v.revision, &v.failed, self.selected_ray,
                        ) {
                            self.selected_ray = Some(ray.id);
                            self.selected_surface = Some(ray.surface);
                        }
                    }
                    _ => {
                        if let Some(row) = self.detail_list.layout(
                            ui, v.revision, &v.surfaces, self.selected_surface,
                        ) {
                            self.selected_surface = Some(row);
                            self.selected_ray = None;
                        }
                    }
                }
            });
    }
}

#[derive(Default)]
struct DetailList {
    enter: bool,
    focus: Option<(usize, egui::Id)>,
    offset: f32,
}

impl DetailList {
    fn detector(
        &mut self,
        ui: &mut Ui,
        revision: u64,
        rows: &[optics::Spot],
        selected: Option<u64>,
    ) -> Option<u64> {
        self.show(
            ui,
            revision,
            "Ray ID           x             y",
            rows.len(),
            |i| (rows[i].id, rows[i].xy_um.map(f64::to_bits)),
            |i| {
                let optics::Spot { id, xy_um: [x, y] } = rows[i];
                (
                    format!("{id:<8} {x:>12.5} {y:>12.5}"),
                    format!("Ray {id} · x {x:.5} µm · y {y:.5} µm"),
                    Some(id) == selected,
                )
            },
        )
        .map(|i| rows[i].id)
    }

    fn layout(
        &mut self,
        ui: &mut Ui,
        revision: u64,
        rows: &[optics::Face],
        selected: Option<usize>,
    ) -> Option<usize> {
        self.show(
            ui,
            revision,
            "Surface    Vertex z     Clear radius",
            rows.len(),
            |i| &rows[i].id,
            |i| {
                let face = &rows[i];
                let z = face.points_mm[face.points_mm.len() / 2][0];
                let h = -face.points_mm[0][1];
                let n = i + 1;
                (
                    format!("S{n:<5} {z:>11.5} {h:>13.5}  {}", face.id),
                    format!(
                        "S{n} · {} · Vertex z {z:.5} mm · Clear radius {h:.5} mm",
                        face.id
                    ),
                    Some(i) == selected,
                )
            },
        )
    }

    fn rejected(
        &mut self,
        ui: &mut Ui,
        revision: u64,
        rows: &[optics::Rejected],
        selected: Option<u64>,
    ) -> Option<optics::Rejected> {
        self.show(
            ui,
            revision,
            "Ray ID    Surface    Status",
            rows.len(),
            |i| (rows[i].id, rows[i].surface, rows[i].status),
            |i| {
                let ray = rows[i];
                (
                    format!("{:<8} S{:<8} {}", ray.id, ray.surface + 1, ray.status),
                    format!("Ray {} · S{} · {}", ray.id, ray.surface + 1, ray.status),
                    Some(ray.id) == selected,
                )
            },
        )
        .map(|i| rows[i])
    }

    // Only format visible rows. The key distinguishes replacements at the
    // same index, including a new detector preview at the same revision.
    fn show<K: std::hash::Hash>(
        &mut self,
        ui: &mut Ui,
        revision: u64,
        heading: &str,
        count: usize,
        key: impl Fn(usize) -> K,
        row: impl Fn(usize) -> (String, String, bool),
    ) -> Option<usize> {
        if count == 0 {
            if let Some((_, id)) = self.focus {
                ui.memory_mut(|m| m.surrender_focus(id));
            }
            *self = Self::default();
            ui.label("No samples in this table");
            return None;
        }
        ui.monospace(heading);
        ui.small(
            "↑ ↓   Home / End   PgUp / PgDn   ·   Enter or Space selects   ·   End then Tab exits",
        );
        // An even pitch stays representable through the millionth row.
        const PITCH: f32 = 28.;
        let height = ui.available_height().clamp(64., 280.);
        let row_height = PITCH - ui.spacing().item_spacing.y;
        let base = ui.make_persistent_id((heading, revision));
        let id = |i: usize| base.with((i, key(i)));
        let mut target = std::mem::take(&mut self.enter).then_some(0);
        let mut activation = None;
        if target.is_none()
            && let Some((i, old)) = self.focus
            && ui.is_enabled()
            && ui.input(|s| s.focused)
            && ui.memory(|m| m.has_focus(old) && m.allows_interaction(ui.layer_id()))
        {
            if i >= count || id(i) != old {
                // A replacement at this index must not inherit an activation.
                ui.memory_mut(|m| m.surrender_focus(old));
                target = Some(0);
            } else {
                let page = (height / PITCH).floor() as usize - 1;
                let last = count - 1;
                (target, activation) = Self::navigate(ui, last, i, page);
                // A wheel or scrollbar can move the old widget outside the
                // virtual range. Move focus to the nearest complete row.
                if target.is_none() {
                    let first = (self.offset / PITCH).ceil() as usize;
                    let end =
                        (((self.offset + height - row_height) / PITCH).floor() as usize).min(last);
                    let visible = i.clamp(first.min(end), end);
                    if visible != i {
                        target = Some(visible);
                    }
                }
            }
        }
        if let Some(i) = target {
            ui.memory_mut(|m| {
                m.move_focus(egui::FocusDirection::None);
                if let Some((old, key)) = self.focus
                    && old != i
                {
                    m.surrender_focus(key);
                }
            });
            let y = i as f32 * PITCH;
            self.offset = self.offset.clamp((y + PITCH - height).max(0.), y);
        }
        // Own the offset even on return from an empty result. ScrollArea
        // otherwise remembers the previous table's last position.
        let maximum = (count as f32 * PITCH - height).max(0.);
        let area = egui::ScrollArea::vertical()
            .id_salt(heading)
            .max_height(height)
            .animated(false)
            .vertical_scroll_offset(self.offset.min(maximum));
        let mut reveal = None;
        let out = area.show_rows(ui, row_height, count, |ui, range| {
            for i in range {
                let key = id(i);
                let (_, rect) = ui.allocate_space(vec2(ui.available_width(), row_height));
                let response = ui.interact(rect, key, Sense::click());
                if response.clicked() {
                    activation = Some(i);
                }
                if response.clicked() || target == Some(i) {
                    response.request_focus();
                }
                if response.has_focus() {
                    self.focus = Some((i, key));
                    if target.is_some() || response.gained_focus() || response.clicked() {
                        response.scroll_to_me(None);
                        reveal = Some(rect);
                    }
                }
                let (value, title, active) = row(i);
                let caption = format!("{title} · {} of {count}", i + 1);
                Self::paint_row(ui, response, value, caption, active);
            }
        });
        self.offset = out.state.offset.y;
        if let Some(rect) = reveal {
            // The floating details window can itself be shorter than the table.
            ui.scroll_to_rect(rect, None);
        }
        activation
    }

    fn navigate(
        ui: &Ui,
        last: usize,
        current: usize,
        page: usize,
    ) -> (Option<usize>, Option<usize>) {
        let mut target = None;
        let mut activation = None;
        // Preserve event order, including End and Enter in one frame.
        ui.input_mut(|s| {
            s.events.retain(|event| {
                use egui::Key;
                let egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } = event
                else {
                    return true;
                };
                if !modifiers.is_none() {
                    return true;
                }
                let at = target.unwrap_or(current);
                target = Some(match key {
                    Key::ArrowUp => at.saturating_sub(1),
                    Key::ArrowDown => (at + 1).min(last),
                    Key::Home => 0,
                    Key::End => last,
                    Key::PageUp => at.saturating_sub(page),
                    Key::PageDown => (at + page).min(last),
                    Key::Enter | Key::Space => {
                        activation = Some(at);
                        at
                    }
                    _ => return true,
                });
                false
            })
        });

        (target, activation)
    }

    fn paint_row(ui: &Ui, response: egui::Response, value: String, caption: String, active: bool) {
        let rect = response.rect;
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &caption)
        });
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_selected(active);
            node.set_description(
                "Move with arrows, Home, End or Page Up and Down. Press Enter or Space to select. \
                 To leave the list, press End then Tab, or Home then Shift+Tab.",
            );
        });
        let paint = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        if response.hovered() || active {
            paint.rect_filled(
                rect,
                3.,
                ui.style()
                    .interact_selectable(&response, active)
                    .weak_bg_fill,
            );
        }
        if response.has_focus() {
            let blue = Theme::new(ui.visuals().dark_mode).blue;
            paint.rect_stroke(rect, 3., (1.5, blue), egui::StrokeKind::Inside);
        }
        paint.text(
            rect.left_center() + vec2(6., 0.),
            Align2::LEFT_CENTER,
            value,
            FontId::monospace(13.),
            ui.visuals().text_color(),
        );
        response.on_hover_text(caption);
    }
}

// Only the final projection rounds to f32. Keep the same subpixel edge
// allowance for painting, selection marks and hit testing.
fn visible_area(viewport: Rect) -> Rect {
    viewport.expand(0.01)
}

fn visible(viewport: Rect, p: Pos2) -> bool {
    visible_area(viewport).contains(p)
}

// Dense plots keep one actual launch per occupied cell. The physical grid
// stays fixed across resizes. Clipped views use the screen grid directly,
// preserving detail and the first visible launch in each cell.
struct ScreenGrid {
    viewport: Rect,
    width: usize,
    rows: Vec<[u64; GRID_SIDE.div_ceil(64)]>,
}

impl ScreenGrid {
    fn new(viewport: Rect) -> Self {
        let count = |span: f32| span.ceil().clamp(1., GRID_SIDE as f32) as usize;
        Self {
            viewport,
            width: count(viewport.width()),
            rows: vec![[0; GRID_SIDE.div_ceil(64)]; count(viewport.height())],
        }
    }

    fn cell(&self, at: Pos2) -> [usize; 2] {
        let xy = at - self.viewport.min;
        let x = (xy.x * self.width as f32 / self.viewport.width()) as usize;
        let y = (xy.y * self.rows.len() as f32 / self.viewport.height()) as usize;
        [x.min(self.width - 1), y.min(self.rows.len() - 1)]
    }

    fn first(&mut self, at: Pos2) -> bool {
        let [x, y] = self.cell(at);
        let word = &mut self.rows[y][x / 64];
        let bit = 1 << (x % 64);
        let first = *word & bit == 0;
        *word |= bit;
        first
    }

    /// Conservative fast path for a fully visible block. If the columns
    /// don't fit in one word, fall back to visiting the hits individually.
    fn covered(&self, rect: Rect) -> bool {
        let [x0, y0] = self.cell(rect.min);
        let [x1, y1] = self.cell(rect.max);
        if x0 / 64 != x1 / 64 {
            return false;
        }
        let mask = (u64::MAX << (x0 % 64)) & (u64::MAX >> (63 - x1 % 64));
        self.rows[y0..=y1]
            .iter()
            .all(|row| row[x0 / 64] & mask == mask)
    }
}

#[derive(Default)]
struct Layer {
    source: Weak<optics::Spots>,
    frame: Option<Projected>,
}

struct Projected {
    // Adjacent ranges can round to the same scale but choose different
    // sampling rules on either side of the detector extent.
    limit: f64,
    viewport: Rect,
    transform: Transform,
    mesh: Arc<egui::Mesh>,
    marks: Vec<(Pos2, u64)>,
    sampled: bool,
    outside: usize,
}

impl Projected {
    // The longer direction has a wider field of view at equal physical scale.
    fn axis_range(&self) -> String {
        let axis = if self.viewport.width() < self.viewport.height() {
            "x"
        } else {
            "y"
        };
        format!("{axis} ±{} µm", concise(self.limit, 1))
    }

    fn nearest(&self, pos: Pos2) -> Option<u64> {
        self.marks
            .iter()
            .filter_map(|&(p, id)| {
                let d = p.distance_sq(pos);
                (d <= 36.).then_some((d, id))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| id)
    }

    fn paint(&self, p: &Painter) {
        if !self.marks.is_empty() {
            p.add(Shape::Mesh(self.mesh.clone()));
        }
    }
}

impl Reference {
    fn project(&mut self, limit: f64, viewport: Rect, t: &Transform) -> &Projected {
        self.layer.prepare(
            &self.points,
            self.extent,
            limit,
            viewport,
            t,
            GOLD.gamma_multiply(0.8),
        )
    }
}

// The smallest paired workload measured for concurrent clipped scans.
const PARALLEL_HITS: usize = 512 * 512;

impl Layer {
    fn prepare_pair<'a, 'b>(
        &'a mut self,
        pin: Option<&'b mut Reference>,
        (spots, extent): (&Arc<optics::Spots>, f64),
        limit: f64,
        viewport: Rect,
        t: &Transform,
    ) -> (&'a Projected, Option<&'b Projected>) {
        let current = |live: &'a mut Layer| live.prepare(spots, extent, limit, viewport, t, MINT);
        let Some(pin) = pin else {
            return (current(self), None);
        };

        // Only independent, uncached, clipped scans can overlap. Each layer
        // still visits its own table in launch order. Neither scan calls egui
        // context methods or touches the trace worker.
        let live = if limit < pin.extent.min(extent)
            && pin.points.len().min(spots.len()) >= PARALLEL_HITS
            && !pin.layer.cached(&pin.points, limit, viewport, t)
            && !self.cached(spots, limit, viewport, t)
            && std::thread::available_parallelism().is_ok_and(|n| n.get() > 1)
        {
            std::thread::scope(|scope| {
                // The scope joins before paint. If thread creation failed,
                // the same lookup below computes the missing frame inline.
                let _ = std::thread::Builder::new().spawn_scoped(scope, || {
                    pin.project(limit, viewport, t);
                });
                current(self)
            })
        } else {
            current(self)
        };
        (live, Some(pin.project(limit, viewport, t)))
    }

    fn cached(
        &self,
        spots: &Arc<optics::Spots>,
        limit: f64,
        viewport: Rect,
        t: &Transform,
    ) -> bool {
        self.source.as_ptr() == Arc::as_ptr(spots)
            && self
                .frame
                .as_ref()
                .is_some_and(|f| f.limit == limit && f.viewport == viewport && f.transform == *t)
    }

    fn prepare(
        &mut self,
        spots: &Arc<optics::Spots>,
        extent: f64,
        limit: f64,
        viewport: Rect,
        t: &Transform,
        color: Color,
    ) -> &Projected {
        // Results can share a revision and even the same exit bundle after
        // refocusing. Weak pointer identity distinguishes detector tables.
        if !self.cached(spots, limit, viewport, t) {
            self.frame = None;
            self.source = Arc::downgrade(spots);
            let mut grid = ScreenGrid::new(viewport);
            let mut mesh = egui::Mesh::default();
            let mut outside = 0;
            let mut marks = Vec::new();
            let mut add = |s: &optics::Spot, grid: &mut ScreenGrid| {
                let at = project(t, s.xy_um);
                if !visible(viewport, at) {
                    outside += 1;
                    return;
                }
                if spots.len() <= 4096 || grid.first(at) {
                    mesh.add_colored_rect(
                        Rect::from_center_size(at, Vec2::splat(MARK_SIDE)),
                        color,
                    );
                    marks.push((at, s.id));
                }
            };
            if spots.overview.is_empty() {
                for spot in spots.iter() {
                    add(spot, &mut grid);
                }
            } else if limit >= extent
                && visible(viewport, project(t, [-extent; 2]))
                && visible(viewport, project(t, [extent; 2]))
            {
                for spot in &spots.overview {
                    add(spot, &mut grid);
                }
            } else {
                let area = visible_area(viewport);
                let mut hidden = 0;
                for (chunk, bounds) in spots.blocks() {
                    // The transform is monotone on each axis, including
                    // the f32 cast. Reuse exactly the same edge and cell
                    // rules as for individual hits.
                    let rect = Rect::from_two_pos(project(t, bounds.min), project(t, bounds.max));
                    if !area.intersects(rect) {
                        hidden += chunk.len();
                        continue;
                    }
                    if area.contains_rect(rect) && grid.covered(rect) {
                        continue;
                    }
                    for spot in chunk {
                        add(spot, &mut grid);
                    }
                }
                outside += hidden;
            }
            self.frame = Some(Projected {
                limit,
                viewport,
                transform: *t,
                mesh: Arc::new(mesh),
                sampled: marks.len() + outside < spots.len(),
                marks,
                outside,
            });
        }
        self.frame.as_ref().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, RawInput};
    use meridian_project::worker::SpotWorker;
    use std::{sync::mpsc, time::Duration};

    fn detail_keys(keys: &[egui::Key]) -> Vec<Event> {
        keys.iter()
            .map(|&key| Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            })
            .collect()
    }

    fn navigation_bench(layout: bool) -> (crate::Bench, egui::Context) {
        use meridian_project::schema::{Medium::Constant, Shape::Plane};
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut b = crate::Bench::new(&ctx).unwrap();
        if layout {
            let mut p = b.editor.design().prescription().clone();
            p.analysis.rings = 2;
            let mut air = p.surfaces[0].clone();
            air.shape = Plane {};
            air.medium = Constant { index: 1. };
            air.gap = 0.125;
            p.surfaces.splice(
                ..0,
                (1..=198).map(|i| {
                    air.id = format!("air{i:03}");
                    air.clone()
                }),
            );
            b.load(Design::compile(p, 2).unwrap());
        }
        ready(&mut b);
        (b, ctx)
    }

    fn ready(b: &mut crate::Bench) {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !b.current() {
            b.collect();
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
    }

    #[test]
    fn compact_layout_follows_hidden_prescription_after_undo() {
        use egui::Key::{ArrowDown, Enter};
        let (mut b, ctx) = navigation_bench(true);
        let paint = |b: &mut crate::Bench, events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(905., 770.))),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| b.paint(ctx));
        };
        b.editor.delete(0).unwrap();
        b.submit();
        ready(&mut b);
        b.table.selected_surface = Some(1);
        paint(&mut b, vec![]);
        assert_eq!(b.editor.design().surface_id(1), "air003");

        b.show_plots = true;
        b.editor.undo().unwrap();
        b.submit();
        ready(&mut b);
        b.plots.details = true;
        b.plots.tab = 2;
        b.plots.detail_list.enter = true;
        paint(&mut b, vec![]);
        assert_eq!(b.editor.design().surface_id(2), "air003");
        assert_eq!(b.plots.selected_surface, Some(2));

        // Pick the old numeric row, now a different surface.
        paint(&mut b, detail_keys(&[ArrowDown, Enter]));
        assert_eq!(b.plots.selected_surface, Some(1));
        // Redo before the next repaint. The choice already belongs to
        // air002, which now moves to the front.
        b.editor.redo().unwrap();
        b.submit();
        ready(&mut b);
        b.show_plots = false;
        paint(&mut b, vec![]);
        assert_eq!(b.table.selected_surface, Some(0));
        assert_eq!(b.editor.design().surface_id(0), "air002");
    }

    #[test]
    fn coordinate_tables_focus_scroll_and_link_only_on_activation() {
        use egui::Key::{ArrowDown, End, Enter, Home, PageDown, Space, Tab};
        use egui::accesskit::{Action, ActionRequest};
        for layout in [false, true] {
            let (mut b, ctx) = navigation_bench(layout);
            let paint = |b: &mut crate::Bench, events| {
                ctx.run(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 820.))),
                        events,
                        ..Default::default()
                    },
                    |ctx| b.paint(ctx),
                )
                .platform_output
                .accesskit_update
                .unwrap()
            };
            let open = |b: &mut crate::Bench, label| {
                let target = paint(b, vec![])
                    .nodes
                    .into_iter()
                    .find(|(_, n)| n.label() == Some(label))
                    .unwrap()
                    .0;
                let focused = paint(
                    b,
                    vec![Event::AccessKitActionRequest(ActionRequest {
                        target,
                        action: Action::Focus,
                        data: None,
                    })],
                );
                assert_eq!(focused.focus, target);
                paint(b, detail_keys(&[Enter]));
            };
            let focus = |b: &mut crate::Bench, events| {
                paint(b, events);
                let tree = paint(b, vec![]);
                let (_, n) = tree.nodes.iter().find(|(id, _)| *id == tree.focus).unwrap();
                let bounds = n.bounds().unwrap();
                assert!(bounds.y0 >= 0. && bounds.y1 <= 820.);
                (n.label().unwrap_or_default().to_string(), n.is_selected())
            };
            open(&mut b, "Details");
            assert!(focus(&mut b, vec![]).0.starts_with("Ray 0 · "));
            if layout {
                open(&mut b, "Layout (mm)");
                assert!(focus(&mut b, vec![]).0.starts_with("S1 · "));
            }
            let tab = |b: &mut crate::Bench, direction| {
                // Scroll areas can themselves receive focus between named controls.
                for _ in 0..4 {
                    let mut key = detail_keys(&[Tab]);
                    if let Event::Key { modifiers, .. } = &mut key[0] {
                        *modifiers = direction;
                    }
                    let label = focus(b, key).0;
                    if !label.is_empty() {
                        return label;
                    }
                }
                panic!("no named tab stop");
            };
            assert_eq!(tab(&mut b, Modifiers::SHIFT), "Ray path");
            assert!(tab(&mut b, Modifiers::NONE).contains(" of "));
            let next = focus(&mut b, detail_keys(&[ArrowDown]));
            let page = focus(&mut b, detail_keys(&[PageDown]));
            assert_ne!(next.0, page.0);
            let last = if layout {
                "S200 · rear"
            } else {
                "Ray 2047 · "
            };
            let (caption, selected) = focus(&mut b, detail_keys(&[End]));
            assert!(caption.starts_with(last));
            assert_eq!(selected, Some(false));
            assert_eq!(b.table.selected_surface, Some(0));
            assert_eq!(b.plots.selected_ray, None);
            assert_eq!(focus(&mut b, detail_keys(&[Enter])), (caption, Some(true)));
            if layout {
                assert_eq!(b.plots.selected_surface, Some(199));
                assert_eq!(b.table.selected_surface, Some(199));
            } else {
                assert_eq!(b.plots.selected_ray, Some(2047));
                assert_eq!(b.table.selected_surface, Some(0));
            }
            assert!(!tab(&mut b, Modifiers::NONE).contains(" of "));
            assert!(tab(&mut b, Modifiers::SHIFT).starts_with(last));
            let second = focus(&mut b, detail_keys(&[Home, ArrowDown, Space]));
            assert!(
                second
                    .0
                    .starts_with(if layout { "S2 · " } else { "Ray 1 · " })
            );
            assert_eq!(second.1, Some(true));
        }
    }

    #[test]
    fn rejected_navigation_keeps_the_real_ray_in_view_and_activates_only_on_request() {
        use egui::Key::{ArrowDown, ArrowUp, End, Enter, Home, PageDown, PageUp, Space};
        let rows = (0..65_536)
            .map(|i| optics::Rejected {
                // Trace callers can supply non-contiguous, unordered IDs.
                id: 1_000_000 - i * 3,
                surface: 1,
                status: "clipped",
            })
            .collect::<Vec<_>>();
        for size in [vec2(422., 350.), vec2(258., 163.)] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            let mut list = DetailList {
                enter: true,
                ..Default::default()
            };
            let mut paint = |keys: &[egui::Key]| {
                let mut activated = None;
                let events = detail_keys(keys);
                let output = ctx.run(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            activated = list.rejected(ui, 2, &rows, None).or(activated);
                        });
                    },
                );
                let tree = output.platform_output.accesskit_update.unwrap();
                assert!(tree.nodes.len() < 64, "offscreen rows must stay virtual");
                let (_, node) = tree.nodes.iter().find(|(id, _)| *id == tree.focus).unwrap();
                let index = list.focus.unwrap().0;
                let ray = rows[index];
                let expected = format!(
                    "Ray {} · S2 · clipped · {} of {}",
                    ray.id,
                    index + 1,
                    rows.len()
                );
                assert_eq!(node.label(), Some(expected.as_str()));
                let bounds = node.bounds().unwrap();
                assert!(bounds.y0 >= 0. && bounds.y1 <= size.y as f64);
                assert!(
                    output.shapes.iter().any(|s| {
                        let Shape::Text(t) = &s.shape else {
                            return false;
                        };
                        t.galley.text().starts_with(&ray.id.to_string())
                            && s.clip_rect
                                .contains_rect(Rect::from_min_size(t.pos, t.galley.size()))
                    }),
                    "focused ray {} must be visible",
                    ray.id
                );
                (index, activated)
            };
            assert_eq!(paint(&[]), (0, None));
            for i in 1..25 {
                assert_eq!(paint(&[ArrowDown]), (i, None));
            }
            let (page, _) = paint(&[PageDown]);
            assert!(page > 25);
            assert_eq!(paint(&[PageUp]), (24, None));
            let last = rows.len() - 1;
            assert_eq!(paint(&[End]), (last, None));
            assert_eq!(paint(&[]), (last, None));
            assert_eq!(paint(&[Enter]), (last, Some(rows[last])));
            assert_eq!(paint(&[ArrowUp, Space]), (last - 1, Some(rows[last - 1])));
            assert_eq!(paint(&[Home]), (0, None));
            assert_eq!(paint(&[End, Enter]), (last, Some(rows[last])));
        }
    }

    #[test]
    fn rejected_replacement_does_not_retarget_enter_or_claim_other_controls_keys() {
        let ctx = egui::Context::default();
        let mut list = DetailList {
            enter: true,
            ..Default::default()
        };
        let row = optics::Rejected {
            id: 31,
            surface: 0,
            status: "clipped",
        };
        let lens = egui::Id::new("lens");
        let paint = |list: &mut DetailList, rows: &[optics::Rejected], key| {
            let mut pending = false;
            let _ = ctx.run(
                RawInput {
                    events: detail_keys(&[key]),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        assert!(list.rejected(ui, 7, rows, None).is_none());
                        pending = ui.input(|s| s.key_pressed(key));
                        ui.interact(ui.available_rect_before_wrap(), lens, Sense::click());
                    });
                },
            );
            pending
        };
        paint(&mut list, &[row], egui::Key::Enter);
        let old = list.focus.unwrap();
        let replacement = optics::Rejected { id: 39, ..row };
        paint(&mut list, &[replacement], egui::Key::Enter);
        assert_ne!(old, list.focus.unwrap());
        let many = vec![replacement; 80];
        paint(&mut list, &many, egui::Key::End);
        assert!(list.offset > 0.);
        ctx.memory_mut(|m| m.request_focus(lens));
        assert!(paint(&mut list, &many, egui::Key::End));
        assert!(ctx.memory(|m| m.has_focus(lens)));
        assert!(paint(&mut list, &[], egui::Key::End));
        assert!(list.focus.is_none());
        assert!(paint(&mut list, &many, egui::Key::End));
        assert!(ctx.memory(|m| m.has_focus(lens)));
        assert_eq!(list.offset, 0.);
    }

    #[test]
    fn opening_a_path_dialog_blocks_rejected_ray_keys_in_the_same_frame() {
        use egui::Key;
        let ctx = egui::Context::default();
        let mut bench = crate::Bench::new(&ctx).unwrap();
        let mut p = bench.editor.design().prescription().clone();
        p.surfaces[0].semi_diameter = 4.;
        bench.load(Design::compile(p, 2).unwrap());
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !bench.current() {
            bench.collect();
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        let paint = |b: &mut crate::Bench, events| {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(770., 600.))),
                    events,
                    ..Default::default()
                },
                |ctx| b.paint(ctx),
            );
        };
        bench.show_plots = true;
        bench.plots.details = true;
        bench.plots.tab = 1;
        bench.plots.detail_list.enter = true;
        for _ in 0..3 {
            paint(&mut bench, vec![]);
        }
        let (_, id) = bench.plots.detail_list.focus.unwrap();
        assert!(ctx.memory(|m| m.has_focus(id)));
        let mut events = detail_keys(&[Key::O, Key::End, Key::Enter]);
        if let Event::Key { modifiers, .. } = &mut events[0] {
            *modifiers = Modifiers::COMMAND | Modifiers::ALT;
        }
        paint(&mut bench, events);
        assert!(bench.dialogs.pending());
        assert!(bench.plots.selected_ray.is_none());
    }

    #[test]
    fn paired_resizes_match_independent_layers_including_cached_hits_and_picks() {
        let table = |offset: u64| {
            let rows = (0..512 * 512)
                .map(|i| optics::Spot {
                    id: 2 * i + offset,
                    xy_um: [
                        (i % 512) as f64 - 256. + offset as f64 * 0.25,
                        (i / 512) as f64 - 256.,
                    ],
                })
                .collect();
            Arc::new(optics::Spots::new(rows, 256., &|| Ok(())).unwrap())
        };
        let current = table(0);
        let original = table(1);
        let mut pin = Reference {
            revision: 1,
            single_ring: false,
            gap_mm: 49.,
            points: original.clone(),
            layer: Layer::default(),
            extent: 256.,
            radius_um: None,
            centroid_um: None,
        };
        let mut live = Layer::default();
        for (width, limit) in [(400., 128.), (401.5, 128.), (410., 8.), (410., 256.)] {
            let rect = Rect::from_min_size(pos2(20.5, 35.), vec2(width, 309.25));
            let t = fit(
                &Bounds {
                    min: [-limit; 2],
                    max: [limit; 2],
                },
                rect,
            );
            let (a, b) = live.prepare_pair(Some(&mut pin), (&current, 256.), limit, rect, &t);
            let (a, b) = (a.mesh.clone(), b.unwrap().mesh.clone());
            let (now, baseline) =
                live.prepare_pair(Some(&mut pin), (&current, 256.), limit, rect, &t);
            let baseline = baseline.unwrap();
            assert!(Arc::ptr_eq(&now.mesh, &a));
            assert!(Arc::ptr_eq(&baseline.mesh, &b));
            for (table, color, actual) in [
                (&current, MINT, now),
                (&original, GOLD.gamma_multiply(0.8), baseline),
            ] {
                let mut serial = Layer::default();
                let expected = serial.prepare(table, 256., limit, rect, &t, color);
                assert_eq!(actual.outside, expected.outside);
                assert_eq!(actual.sampled, expected.sampled);
                assert_eq!(actual.marks, expected.marks);
                assert_eq!(actual.mesh, expected.mesh);
                assert_eq!(
                    actual.nearest(rect.center()),
                    expected.nearest(rect.center())
                );
            }
        }
    }

    #[test]
    fn dense_border_counts_and_marks_match_a_launch_order_scan() {
        // A hidden first launch and its successor share a cell at the exact
        // accepted edge. Isolate those two IDs from the pseudo-random cloud.
        let square = Rect::from_min_size(Pos2::ZERO, vec2(512., 512.));
        let edge = square.right() + 0.01;
        let mut rows = vec![
            optics::Spot {
                id: 91,
                xy_um: [(edge.next_up() as f64 - 256.) / 256., 0.],
            },
            optics::Spot {
                id: 75,
                xy_um: [(edge as f64 - 256.) / 256., 0.],
            },
        ];
        // A zoomed view separates two hits from the *same* overview cell.
        rows.push(optics::Spot {
            id: 24,
            xy_um: [0.2, 0.5],
        });
        rows.push(optics::Spot {
            id: 83,
            xy_um: [0.8, 0.5],
        });
        let mut seed = 123456789_u32;
        let mut coordinate = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed as f64 / u32::MAX as f64 * 254. - 127.
        };
        // Unstructured positions, then clusters with repeated cells and
        // entire blocks both inside and outside. Leave a partial last block.
        let mut center = [0.; 2];
        for id in 100_u64..70001 {
            if id < 4096 || id.is_multiple_of(64) {
                center = [coordinate(), coordinate()];
            }
            rows.push(optics::Spot {
                id: id * 3,
                xy_um: [center[0] + (id % 4) as f64 * 0.001, center[1]],
            });
        }
        let spots = Arc::new(optics::Spots::new(rows, 128., &|| Ok(())).unwrap());
        let mut layer = Layer::default();
        for (viewport, limit) in [
            (square, 1.),
            (square, 64.),
            (square, 0.125),
            (
                Rect::from_min_size(pos2(-13.25, 12.5), vec2(383.75, 170.25)),
                47.75,
            ),
            (
                Rect::from_min_size(pos2(77.25, -4.), vec2(109.5, 411.)),
                81.25,
            ),
        ] {
            let t = fit(
                &Bounds {
                    min: [-limit; 2],
                    max: [limit; 2],
                },
                viewport,
            );
            let mut outside = 0;
            let mut screen = std::collections::HashSet::new();
            let mut expected = Vec::new();
            for hit in spots.iter() {
                let [x, y] = t.project(hit.xy_um).map(|x| x as f32);
                if x < viewport.left() - 0.01
                    || x > viewport.right() + 0.01
                    || y < viewport.top() - 0.01
                    || y > viewport.bottom() + 0.01
                {
                    outside += 1;
                    continue;
                }
                let cell = |offset: f32, span: f32| {
                    let size = span.ceil().min(256.);
                    ((offset * size / span) as usize).min(size as usize - 1)
                };
                if screen.insert((
                    cell(x - viewport.left(), viewport.width()),
                    cell(y - viewport.top(), viewport.height()),
                )) {
                    expected.push((pos2(x, y), hit.id));
                }
            }
            let actual = layer.prepare(&spots, 128., limit, viewport, &t, MINT);
            assert_eq!(actual.outside, outside);
            assert_eq!(actual.marks, expected);
            if limit == 1. {
                assert_eq!(actual.marks.first(), Some(&(pos2(edge, 256.), 75)));
                assert_eq!(actual.marks[1].1, 24);
                assert_eq!(actual.marks[2].1, 83);
            }
        }
    }

    #[test]
    fn adjacent_ranges_with_the_same_projection_refresh_the_sampling_rule() {
        let viewport = Rect::from_min_size(Pos2::ZERO, vec2(224., 300.));
        let extent = 3.0_f64;
        let clipped = extent.next_down();
        let transform = |limit: f64| {
            fit(
                &Bounds {
                    min: [-limit; 2],
                    max: [limit; 2],
                },
                viewport,
            )
        };
        let t = transform(extent);
        assert_eq!(t, transform(clipped));

        // Hits 0 and 1 share a physical cell but straddle a screen-cell edge.
        let mut rows: Vec<_> = (0..65_537)
            .map(|id| optics::Spot {
                id,
                xy_um: [extent; 2],
            })
            .collect();
        rows[0].xy_um = [0., 0.024];
        rows[1].xy_um = [0., 0.036];
        let spots = Arc::new(optics::Spots::new(rows, extent, &|| Ok(())).unwrap());
        let mut layer = Layer::default();
        let mut ids = |limit| {
            layer
                .prepare(&spots, extent, limit, viewport, &t, MINT)
                .marks
                .iter()
                .map(|(_, id)| *id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(extent), [0, 2]);
        assert_eq!(ids(clipped), [0, 1, 2]);
        assert_eq!(ids(extent), [0, 2]);
    }

    #[test]
    fn dense_plot_shares_actual_hits_and_invalidates_on_focus_or_scale_changes() {
        let side = 257;
        let raw = Arc::new(
            optics::Spots::new(
                (0..side * side)
                    .map(|i| optics::Spot {
                        id: i as u64,
                        xy_um: [(i % side) as f64 - 128., (i / side) as f64 - 128.],
                    })
                    .collect::<Vec<_>>(),
                128.,
                &|| Ok(()),
            )
            .unwrap(),
        );
        let pin = raw.clone();
        let rect = Rect::from_min_size(pos2(32., 20.), vec2(600., 600.));
        let mut layer = Layer::default();
        let t = |limit: f64| {
            fit(
                &Bounds {
                    min: [-limit; 2],
                    max: [limit; 2],
                },
                rect,
            )
        };
        let mesh = {
            let view = layer.prepare(&raw, 128., 128., rect, &t(128.), MINT);
            assert_eq!(view.outside, 0);
            assert!(view.marks.len() <= GRID_SIDE * GRID_SIDE);
            assert!(view.marks.len() < raw.len());
            for &(pos, id) in &view.marks {
                assert_eq!(pos, project(&t(128.), raw[id as usize].xy_um));
            }
            view.mesh.clone()
        };
        let same = layer.prepare(&pin, 128., 128., rect, &t(128.), MINT);
        assert!(Arc::ptr_eq(&mesh, &same.mesh));
        let clipped = layer.prepare(&raw, 128., 64., rect, &t(64.), MINT);
        assert_eq!(clipped.outside, raw.len() - 129 * 129);
        assert!(!Arc::ptr_eq(&mesh, &clipped.mesh));
        assert_eq!(
            clipped.nearest(rect.center()),
            Some((side * side / 2) as u64)
        );
        let new = Arc::new(
            optics::Spots::new(
                vec![optics::Spot {
                    id: 91,
                    xy_um: [0., 0.],
                }],
                1.,
                &|| Ok(()),
            )
            .unwrap(),
        );
        let changed = layer.prepare(&new, 1., 64., rect, &t(64.), MINT);
        assert_eq!(changed.marks.len(), 1);
        assert!(!changed.sampled);
        assert_eq!(changed.nearest(rect.center()), Some(91));
        assert_eq!(changed.outside, 0);
    }

    #[test]
    fn dense_table_can_select_an_unplotted_real_sample() {
        let mut p = Design::load(include_str!("../../../examples/singlet.json"), 7)
            .unwrap()
            .prescription()
            .clone();
        p.analysis.rings = 257;
        p.analysis.azimuths = 257;
        let d = Design::compile(p, 7).unwrap();
        let run = d
            .analyze(&[], &std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let v = Views::new(&d, &run).unwrap();
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(400., 270.));
        let mut plots = Plots::default();
        let ctx = egui::Context::default();
        let paint = |p: &mut Plots| {
            ctx.run(
                RawInput {
                    screen_rect: Some(rect),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            assert_eq!(p.scatter(ui, &v, rect, extent(&v), None).0.shown, 0);
                        });
                },
            )
        };
        let out = paint(&mut plots);
        assert!(
            out.shapes
                .iter()
                .any(|s| matches!(&s.shape,Shape::Text(t) if t.galley.text().contains("Sampled")))
        );
        let display = plots.live.frame.as_ref().unwrap();
        let drawn = display
            .marks
            .iter()
            .map(|&(_, id)| id)
            .collect::<std::collections::HashSet<_>>();
        let omitted = v.spots.iter().find(|s| !drawn.contains(&s.id)).unwrap();
        assert_eq!(v.spots.len(), 257 * 257);
        assert_eq!(v.spot_by_id(omitted.id), Some(omitted));
        plots.selected_ray = Some(omitted.id);
        let out = paint(&mut plots);
        assert!(
            out.shapes.iter().any(
                |s| matches!(&s.shape, Shape::Circle(c) if c.radius==5. && c.stroke.color==GOLD)
            )
        );
        assert_eq!(
            optics::ray_path(&d, &run, omitted.id).unwrap().id,
            omitted.id
        );
        // A selected ray outside the clipped range remains a table selection.
        // It never gets a marker at the plot margin or on a nearby substitute.
        let edge = v
            .spots
            .iter()
            .max_by(|a, b| a.xy_um[0].abs().total_cmp(&b.xy_um[0].abs()))
            .unwrap();
        plots.selected_ray = Some(edge.id);
        let clipped_output = ctx.run(
            RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        assert!(plots.scatter(ui, &v, rect, extent(&v) / 4., None).0.shown > 0);
                    });
            },
        );
        assert_eq!(plots.selected_ray, Some(edge.id));
        assert!(
            !clipped_output.shapes.iter().any(
                |s| matches!(&s.shape, Shape::Circle(c) if c.radius==5. && c.stroke.color==GOLD)
            )
        );
    }

    // Paint the real panels but choose the collection frame independently
    // of CPU speed. The app normally polls just before this call.
    fn panels(b: &mut crate::Bench, ctx: &egui::Context, events: Vec<Event>) -> egui::FullOutput {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 820.))),
            events,
            ..Default::default()
        };
        ctx.run(input, |ctx| b.panels(ctx, false))
    }

    fn primary(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    fn visible_text(frame: &egui::FullOutput, value: &str) -> Rect {
        frame
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == value => {
                    let rect = t.visual_bounding_rect();
                    assert!(!t.galley.elided && t.galley.rows.len() == 1, "{value}");
                    assert!(
                        s.clip_rect.expand(1.).contains_rect(rect),
                        "{value}: {rect:?} outside {:?}",
                        s.clip_rect
                    );
                    Some(rect)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing {value}"))
    }

    #[test]
    fn dense_pinned_rms_survives_coincident_spots_and_refocus() {
        let (mut b, ctx) = navigation_bench(false);
        let mut lens = b.editor.design().prescription().clone();
        lens.analysis.rings = 257;
        lens.analysis.azimuths = 257;
        b.load(Design::compile(lens, 5).unwrap());
        ready(&mut b);
        let shown = b.display.as_ref().unwrap();
        let centroid = shown.views.centroid_um.unwrap();
        let radius = shown.frame.report.spot.current.unwrap().rms_radius_m * 1e6;
        let pin = visible_text(&panels(&mut b, &ctx, vec![]), "Pin baseline").center();
        let _ = panels(
            &mut b,
            &ctx,
            vec![Event::PointerMoved(pin), primary(pin, true)],
        );
        let _ = panels(&mut b, &ctx, vec![primary(pin, false)]);

        for refocus in [false, true] {
            if refocus {
                b.focus(FocusEdit::Commit(54.152542));
                ready(&mut b);
            }
            let out = panels(&mut b, &ctx, vec![]);
            let live = b.plots.live.frame.as_ref().unwrap();
            assert!(live.sampled);
            let mesh = out
                .shapes
                .iter()
                .position(|s| matches!(&s.shape, Shape::Mesh(m) if Arc::ptr_eq(m, &live.mesh)))
                .unwrap();
            let expected = (radius * live.transform.px_per_unit) as f32;
            let center = project(&live.transform, centroid);
            let ring = out
                .shapes
                .iter()
                .position(|s| {
                    matches!(&s.shape, Shape::Path(c) if c.closed && c.stroke.color == egui::epaint::ColorMode::Solid(GOLD)
                    && c.stroke.kind == egui::StrokeKind::Middle && c.points.len() >= 96 && c.points.iter().all(|pt| (pt.distance(center) - expected).abs() < 0.001))
                })
                .expect("the pin needs its own calibrated RMS ring");
            assert!(ring > mesh);
            assert!(out.shapes[ring + 1..].iter().any(
                |s| matches!(&s.shape, Shape::LineSegment{stroke, ..} if stroke.color == Color::WHITE)
            ));
            visible_text(&out, "Solid gold · pinned RMS");
        }
        let live = b.plots.live.frame.as_ref().unwrap();
        let hit = live.marks[0].0;
        let expected = live.nearest(hit).unwrap();
        let _ = panels(
            &mut b,
            &ctx,
            vec![Event::PointerMoved(hit), primary(hit, true)],
        );
        let _ = panels(&mut b, &ctx, vec![primary(hit, false)]);
        assert_eq!(b.plots.selected_ray, Some(expected));
        let out = panels(&mut b, &ctx, vec![]);
        visible_text(&out, &format!("Ray {expected}"));
        assert!(out.shapes.iter().any(|s| {
            matches!(&s.shape, Shape::Circle(c) if c.center == hit && c.radius == 5. && c.stroke.color == GOLD)
        }));
    }

    #[test]
    fn refining_the_pupil_replaces_ray_ids_but_keeps_the_pin() {
        let (mut b, ctx) = navigation_bench(false);
        let mut lens = b.editor.design().prescription().clone();
        lens.analysis.rings = 1;
        lens.surfaces.last_mut().unwrap().gap = 48.759503063471434;
        b.load(Design::compile(lens.clone(), 5).unwrap());
        ready(&mut b);
        let click = |b: &mut crate::Bench, label| {
            let pos = visible_text(&panels(b, &ctx, vec![]), label).center();
            let _ = panels(b, &ctx, vec![Event::PointerMoved(pos), primary(pos, true)]);
            let _ = panels(b, &ctx, vec![primary(pos, false)]);
        };
        click(&mut b, "Pin baseline");
        let previous = b.display.as_ref().unwrap().frame.exits.clone();
        b.plots.selected_ray = Some(7);
        click(&mut b, "2× rings");
        lens.analysis.rings = 2;
        assert_eq!(b.editor.design().prescription(), &lens);
        let old = panels(&mut b, &ctx, vec![]);
        visible_text(&old, "Lens revision 6  ·  Plot revision 5");
        assert_eq!(b.plots.selected_ray, Some(7));
        b.worker.cancel();
        b.cancelled = true;
        let cancelled = panels(&mut b, &ctx, vec![]);
        visible_text(&cancelled, "Cancelled  ·  previous plots");
        assert_eq!(b.plots.selected_ray, Some(7));
        click(&mut b, "Retry");
        ready(&mut b);
        let frame = panels(&mut b, &ctx, vec![]);
        visible_text(&frame, "RMS 13.907 µm");
        visible_text(&frame, "2 rings × 16 azimuths   ·   Detector unchanged");
        visible_text(&frame, "Through focus");
        visible_text(
            &frame,
            "Pinned revision 5 uses only one sampled radius. Check focus with more rings.",
        );
        assert_eq!(b.plots.selected_ray, None);
        assert_eq!(b.plots.selected_surface, Some(0));
        assert_eq!(b.plots.reference.as_ref().unwrap().points.len(), 16);
        // The worker can finish the new trace before cancellation reaches
        // it. Retry may reuse those exits, but never the one-ring exits.
        let refined = &b.display.as_ref().unwrap().frame.exits;
        assert!(!Arc::ptr_eq(&previous, refined));
        assert_eq!((previous.results.len(), refined.results.len()), (16, 32));
    }

    #[test]
    fn ring_control_is_visible_and_accessible_at_minimum_width() {
        let (mut b, ctx) = navigation_bench(false);
        ready(&mut b);
        for width in [510., 954., 955., 1280.] {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(width, 570.));
            let mut paint = || {
                ctx.run(
                    RawInput {
                        screen_rect: Some(screen),
                        ..Default::default()
                    },
                    |ctx| b.panels(ctx, false),
                )
            };
            let _ = paint();
            let frame = paint();
            let rings = visible_text(&frame, "2× rings");
            let beam = visible_text(
                &frame,
                if width < 955. {
                    "Beam…"
                } else {
                    "Beam 10.000 mm…"
                },
            );
            assert!(beam.left() > rings.right() && screen.contains_rect(beam));
            if width < 955. {
                assert!(visible_text(&frame, "Plots").right() < rings.left());
            }
            assert!(
                frame
                    .platform_output
                    .accesskit_update
                    .unwrap()
                    .nodes
                    .iter()
                    .any(|(_, n)| n.label() == Some("Double pupil rings")
                        && n.description()
                            .is_some_and(|s| s.contains("256 rings") && s.contains("4096 rays")))
            );
        }
    }

    #[test]
    fn one_radius_warning_follows_the_live_trace_on_both_tabs() {
        let (mut b, ctx) = navigation_bench(false);
        let mut lens = b.editor.design().prescription().clone();
        lens.analysis.rings = 4;
        lens.surfaces[0].semi_diameter = 2.5;
        b.load(Design::compile(lens.clone(), 2).unwrap());
        ready(&mut b);
        let warning = b
            .display
            .as_ref()
            .unwrap()
            .frame
            .report
            .sampling_warning()
            .unwrap();
        for (size, plots) in [
            (vec2(1280., 820.), false),
            (vec2(510., 570.), false),
            (vec2(510., 570.), true),
        ] {
            b.show_plots = plots;
            let paint = |b: &mut crate::Bench| {
                ctx.run(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        ..Default::default()
                    },
                    |ctx| b.panels(ctx, false),
                )
            };
            let _ = paint(&mut b);
            let frame = paint(&mut b);
            let rect = visible_text(&frame, warning);
            assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(rect));
            assert!(frame.platform_output.accesskit_update.unwrap().nodes.iter()
                .any(|(_, node)| node.label() == Some(warning) || node.value() == Some(warning)));
        }
        b.focus(FocusEdit::Commit(49.));
        // Keep the last plot during the job, without a current-grid warning.
        let stale = panels(&mut b, &ctx, vec![]);
        assert!(
            !stale
                .shapes
                .iter()
                .any(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text() == warning))
        );
        ready(&mut b);
        assert!(b.display.as_ref().unwrap().frame.reprojected);
        visible_text(&panels(&mut b, &ctx, vec![]), warning);
        b.focus(FocusEdit::Preview(48.9));
        ready(&mut b);
        visible_text(&panels(&mut b, &ctx, vec![]), warning);
        b.focus(FocusEdit::Cancel);
        ready(&mut b);

        // Begin a detector drag before collecting a different aperture.
        // The old plot still has one transmitting ring. The new one has four.
        b.editor
            .stage(0, meridian_project::editor::Column::SemiDiameter, "10")
            .unwrap();
        b.editor.commit().unwrap();
        b.submit();
        b.focus(FocusEdit::Preview(48.8));
        assert!(b.preview.is_some());
        let pending = panels(&mut b, &ctx, vec![]);
        assert!(
            !pending
                .shapes
                .iter()
                .any(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text() == warning))
        );
        ready(&mut b);
        assert_eq!(
            b.display.as_ref().unwrap().frame.report.transmitted_rings,
            4
        );
        let fine = panels(&mut b, &ctx, vec![]);
        assert!(
            !fine
                .shapes
                .iter()
                .any(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text() == warning))
        );
    }

    #[test]
    fn a_refined_lens_keeps_the_sampling_caution_on_the_pin() {
        let (mut b, ctx) = navigation_bench(false);
        let mut lens = b.editor.design().prescription().clone();
        lens.analysis.rings = 4;
        lens.surfaces[0].semi_diameter = 2.5;
        b.load(Design::compile(lens, 5).unwrap());
        ready(&mut b);
        let pin = visible_text(&panels(&mut b, &ctx, vec![]), "Pin baseline").center();
        let _ = panels(
            &mut b,
            &ctx,
            vec![Event::PointerMoved(pin), primary(pin, true)],
        );
        let _ = panels(&mut b, &ctx, vec![primary(pin, false)]);
        assert_eq!(b.plots.single_ring_pin(), Some(5));
        let gap = b.editor.design().gap_m() * 1000.;
        for step in [-1e-6, 1e-6] {
            b.focus(FocusEdit::Preview(gap + step));
            ready(&mut b);
            let frame = panels(&mut b, &ctx, vec![]);
            let label = if step > 0. {
                "Δ RMS  +0.000035 µm"
            } else {
                "Δ RMS  -0.000035 µm"
            };
            visible_text(&frame, label);
        }
        b.focus(FocusEdit::Cancel);
        ready(&mut b);
        b.editor
            .stage(0, meridian_project::editor::Column::SemiDiameter, "10")
            .unwrap();
        b.editor.commit().unwrap();
        b.submit();
        ready(&mut b);
        let frame = panels(&mut b, &ctx, vec![]);
        visible_text(
            &frame,
            "Pinned revision 5 uses only one sampled radius. Check focus with more rings.",
        );
        assert_eq!(
            b.display.as_ref().unwrap().frame.report.transmitted_rings,
            4
        );
    }

    #[test]
    fn one_pupil_ring_keeps_the_live_hits_visible_on_both_rms_outlines() {
        let (mut b, ctx) = navigation_bench(false);
        let mut lens = b.editor.design().prescription().clone();
        lens.analysis.rings = 1;
        lens.analysis.azimuths = 16;
        b.load(Design::compile(lens, 5).unwrap());
        ready(&mut b);
        let pin = visible_text(&panels(&mut b, &ctx, vec![]), "Pin baseline").center();
        let _ = panels(
            &mut b,
            &ctx,
            vec![Event::PointerMoved(pin), primary(pin, true)],
        );
        let _ = panels(&mut b, &ctx, vec![primary(pin, false)]);
        let out = panels(&mut b, &ctx, vec![]);
        let live = b.plots.live.frame.as_ref().unwrap();
        assert_eq!(live.marks.len(), 16);
        let ring = out
            .shapes
            .iter()
            .position(|s| matches!(&s.shape, Shape::Path(c) if c.closed && c.stroke.color == egui::epaint::ColorMode::Solid(GOLD)))
            .unwrap();
        let mesh = out
            .shapes
            .iter()
            .position(|s| matches!(&s.shape, Shape::Mesh(m) if Arc::ptr_eq(m, &live.mesh)))
            .unwrap();
        assert!(ring < mesh);
        assert!(out.shapes[ring + 1..mesh].iter().any(
            |s| matches!(&s.shape, Shape::LineSegment{stroke, ..} if stroke.color == Color::WHITE)
        ));
        let (hit, id) = live.marks[0];
        let _ = panels(
            &mut b,
            &ctx,
            vec![Event::PointerMoved(hit), primary(hit, true)],
        );
        let _ = panels(&mut b, &ctx, vec![primary(hit, false)]);
        assert_eq!(b.plots.selected_ray, Some(id));
    }

    #[test]
    fn shown_rms_stays_out_of_the_scale_and_label_margins() {
        let (mut b, ctx) = navigation_bench(false);
        let v = &mut b.display.as_mut().unwrap().views;
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(400., 270.));
        let view = rect.shrink2(vec2(13., 24.));
        for (pin, center) in [(false, [0., 0.]), (true, [0., 29.9])] {
            v.centroid_um = Some(center);
            b.plots.reference = pin.then(|| Reference {
                revision: 1,
                single_ring: false,
                gap_mm: 49.,
                points: v.spots.clone(),
                layer: Layer::default(),
                extent: extent(v),
                radius_um: Some(35.),
                centroid_um: Some(center),
            });
            let out = ctx.run(
                RawInput {
                    screen_rect: Some(rect),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            b.plots.scatter(ui, v, rect, 30., Some(35.));
                        });
                },
            );
            let t = &b.plots.live.frame.as_ref().unwrap().transform;
            let at = project(t, center);
            let radius = (35. * t.px_per_unit) as f32;
            let (mut dashes, mut backing, mut dot) = (0, 0, false);
            let mut crosses_edge = false;
            for s in &out.shapes {
                match &s.shape {
                    Shape::LineSegment { points, stroke } if stroke.color == Color::WHITE => {
                        dashes += 1;
                        for point in points {
                            // Chords of the calibrated 96-sided outline.
                            assert!((point.distance(at) - radius).abs() < 0.1);
                            crosses_edge |= !view.contains(*point);
                        }
                    }
                    Shape::LineSegment { stroke, .. } if stroke.color == SCOPE => backing += 1,
                    Shape::Circle(c) if c.fill == Color::WHITE && c.center == at => dot = true,
                    _ => continue,
                }
                assert_eq!(s.clip_rect, view);
            }
            assert!(dot && crosses_edge && dashes > 0);
            assert_eq!(backing, if pin { dashes } else { 0 });
        }
    }

    #[test]
    fn clipped_counts_distinguish_a_hidden_pin_from_the_shown_trace() {
        let (mut b, ctx) = navigation_bench(false);
        b.show_plots = true;
        let hits = [1, 2].map(|id| optics::Spot {
            id,
            xy_um: [1000., 1000.],
        });
        b.plots.reference = Some(Reference {
            revision: 1,
            single_ring: false,
            gap_mm: 49.,
            points: Arc::new(optics::Spots::new(hits.to_vec(), 1000., &|| Ok(())).unwrap()),
            layer: Layer::default(),
            extent: 1000.,
            radius_um: Some(0.),
            centroid_um: Some([1000., 1000.]),
        });
        for (limit, count) in [(100., 0), (0.001, 2048)] {
            b.plots.lock_range_for_test(limit);
            for size in [vec2(510., 570.), vec2(1280., 820.)] {
                let out = ctx.run(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        ..Default::default()
                    },
                    |ctx| b.panels(ctx, false),
                );
                let shown = format!("Shown · {count} outside");
                let pinned = "Pinned · 2 outside";
                let a = visible_text(&out, &shown);
                let z = visible_text(&out, pinned);
                assert!(a.bottom() <= z.top());
                let nodes = out.platform_output.accesskit_update.unwrap().nodes;
                for label in [shown.as_str(), pinned] {
                    assert!(nodes.iter().any(|(_, n)| n.value() == Some(label)));
                }
            }
        }
        b.plots.reference = None;
        let out = panels(&mut b, &ctx, vec![]);
        visible_text(&out, "2048 outside view");
    }

    #[test]
    fn pin_preserves_offset_and_handles_tiny_clipped_or_missing_rms() {
        let (mut b, ctx) = navigation_bench(false);
        b.show_plots = true;
        let points = b.display.as_ref().unwrap().views.spots.clone();
        b.plots.reference = Some(Reference {
            revision: 1,
            single_ring: false,
            gap_mm: 49.,
            points,
            layer: Layer::default(),
            extent: 100.,
            radius_um: None,
            centroid_um: None,
        });
        b.plots.lock_range_for_test(100.);
        let center = [20., 90.];
        for (radius, label) in [
            (None, "Pinned 1 · —"),
            (Some(0.), "Pinned centroid · gold dot"),
            (Some(1e-12), "Pinned centroid · gold dot"),
            (Some(2000.), "Pinned RMS beyond view"),
            (Some(35.), "Solid gold · pinned RMS"),
        ] {
            let pin = b.plots.reference.as_mut().unwrap();
            pin.radius_um = radius;
            pin.centroid_um = radius.map(|_| center);
            let out = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(510., 570.))),
                    ..Default::default()
                },
                |ctx| b.panels(ctx, false),
            );
            visible_text(&out, label);
            let frame = b.plots.live.frame.as_ref().unwrap();
            let at = project(&frame.transform, center);
            let ring = out.shapes.iter().find_map(|s| match &s.shape {
                Shape::Path(c)
                    if c.closed && c.stroke.color == egui::epaint::ColorMode::Solid(GOLD) =>
                {
                    Some((c, s.clip_rect))
                }
                _ => None,
            });
            if radius == Some(35.) {
                let (circle, clip) = ring.unwrap();
                assert!(frame.viewport.contains_rect(clip));
                assert_eq!(clip.top(), frame.viewport.top());
                let radius = (35. * frame.transform.px_per_unit) as f32;
                assert!(
                    circle
                        .points
                        .iter()
                        .all(|pt| (pt.distance(at) - radius).abs() < 0.001)
                );
                assert!(at.y - radius < clip.top());
            } else {
                assert!(ring.is_none());
            }
            assert_eq!(
                out.shapes.iter().any(
                    |s| matches!(&s.shape, Shape::Circle(c) if c.fill == GOLD && c.center == at)
                ),
                radius.is_some_and(|r| r < 1.)
            );
        }

        b.editor
            .stage(0, crate::Column::SemiDiameter, "0.01")
            .unwrap();
        b.editor.commit().unwrap();
        b.submit();
        ready(&mut b);
        let dark = panels(&mut b, &ctx, vec![]);
        let message = visible_text(&dark, "Shown trace · no hits");
        assert!(message.left() > b.plots.live.frame.as_ref().unwrap().viewport.right());
        visible_text(&dark, "Solid gold · pinned RMS");
        b.submit();
        b.worker.cancel();
        b.cancelled = true;
        let previous = panels(&mut b, &ctx, vec![]);
        visible_text(&previous, "Shown trace · no hits");
        visible_text(&previous, "Previous plot 2");
        let tree = previous.platform_output.accesskit_update.as_ref().unwrap();
        assert!(tree.nodes.iter().any(|(_, node)| {
            node.role() == egui::accesskit::Role::Image
                && node.label().is_some_and(|name| {
                    name.starts_with("Detector spot. Previous plot revision 2. Locked ")
                        && name.contains("Shown 0 hits, 0 outside. Pinned revision 1, 2048 hits, ")
                })
        }));
        visible_text(&previous, "Lens 2 · Retry below");
    }

    #[test]
    fn best_rms_moves_only_the_detector_to_the_predicted_minimum() {
        let (mut b, ctx) = navigation_bench(false);
        let initial = b.editor.design().to_json().to_owned();
        let mut expected = b.editor.design().prescription().clone();
        let prediction = b.display.as_ref().unwrap().frame.report.spot.best.unwrap();
        expected.surfaces[1].gap = prediction.gap_m * 1e3;
        assert!((expected.surfaces[1].gap - 48.625407767).abs() < 1e-9);
        assert!((prediction.rms_radius_m * 1e6 - 13.108175889).abs() < 1e-6);
        let frame = panels(&mut b, &ctx, vec![]);
        visible_text(&frame, "39.263 µm");
        visible_text(&frame, "Min RMS 13.108 µm at 48.625408 mm");
        let button = visible_text(&frame, "Best RMS").center();
        let _ = panels(
            &mut b,
            &ctx,
            vec![Event::PointerMoved(button), primary(button, true)],
        );
        let _ = panels(&mut b, &ctx, vec![primary(button, false)]);
        ready(&mut b);
        let updated = b.editor.design();
        assert_eq!(
            updated.to_json(),
            Design::compile(expected, updated.revision())
                .unwrap()
                .to_json()
        );
        let settled = panels(&mut b, &ctx, vec![]);
        visible_text(&settled, "13.108 µm");
        visible_text(&settled, "2048 / 2048 rays");
        assert!(b.editor.undo().unwrap());
        assert_eq!(b.editor.design().to_json(), initial);
    }

    #[test]
    fn cancelled_trace_names_both_revisions_and_pins_the_displayed_gap() {
        let (mut b, ctx) = navigation_bench(false);
        b.load(Design::load(crate::EXAMPLE, 98765).unwrap());
        ready(&mut b);
        let initial = panels(&mut b, &ctx, vec![]);
        visible_text(&initial, "Transmission");
        let prediction = "Min RMS 13.108 µm at 48.625408 mm";
        visible_text(&initial, prediction);
        visible_text(&initial, "Min RMS 13.108 µm at 48.625 mm");
        let mut last = b.editor.design().prescription().surfaces[1].clone();
        last.id = "inserted".into();
        last.shape = meridian_project::schema::Shape::Plane {};
        last.gap = 5.;
        b.editor.insert(2, last).unwrap();
        b.submit();
        b.worker.cancel();
        b.cancelled = true;

        let shown = "Shown revision 98765  ·  Gap 49.152542 mm";
        let pair = "Lens revision 98766  ·  Plot revision 98765";
        let frame = panels(&mut b, &ctx, vec![]);
        visible_text(&frame, "5.000000 mm");
        let previous = "Previous RMS · plot 98765";
        let retry_hint = "Lens 98766 · Retry below";
        assert!(!frame.shapes.iter().any(|s| {
            matches!(&s.shape, Shape::Text(t) if t.galley.text().starts_with("Min RMS"))
        }));
        visible_text(&frame, previous);
        visible_text(&frame, retry_hint);
        visible_text(&frame, shown);
        visible_text(&frame, pair);
        let ax = frame.platform_output.accesskit_update.as_ref().unwrap();
        for label in [pair, shown, previous, retry_hint] {
            assert!(
                ax.nodes
                    .iter()
                    .any(|(_, n)| n.value() == Some(label) || n.label() == Some(label))
            );
        }
        assert!(
            !frame
                .shapes
                .iter()
                .any(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text() == "Transmission"))
        );
        visible_text(&frame, "Layout · revision 98765");
        visible_text(&frame, "Spot · revision 98765");
        let pin = visible_text(&frame, "Pin baseline").center();
        let _ = panels(
            &mut b,
            &ctx,
            vec![Event::PointerMoved(pin), primary(pin, true)],
        );
        let _ = panels(&mut b, &ctx, vec![primary(pin, false)]);
        let pinned = b.plots.reference.as_ref().unwrap();
        assert_eq!(pinned.revision, 98765);
        assert_eq!(
            pinned.gap_mm,
            b.display.as_ref().unwrap().design.gap_m() * 1e3
        );

        for (width, plots) in [
            (510., false),
            (510., true),
            (770., false),
            (955., true),
            (1280., true),
        ] {
            b.show_plots = plots;
            let frame = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 570.))),
                    ..Default::default()
                },
                |ctx| b.panels(ctx, false),
            );
            let retry = visible_text(&frame, "Retry");
            let versions = visible_text(&frame, pair);
            assert!(retry.right() < versions.left());
            if width == 770. {
                assert!(versions.right() < visible_text(&frame, "RMS 39.263 µm").left());
            }
            if plots {
                let radius = visible_text(&frame, "39.263 µm");
                assert!(visible_text(&frame, previous).bottom() <= radius.top());
                assert!(visible_text(&frame, retry_hint).top() >= radius.bottom());
                assert!(!frame.shapes.iter().any(|s| {
                    matches!(&s.shape, Shape::Text(t) if t.galley.text().starts_with("Δ RMS"))
                }));
                visible_text(&frame, "Layout · revision 98765");
                visible_text(&frame, "Pinned 98765 · 39.263 µm");
                let title = visible_text(&frame, "Spot · revision 98765");
                let tree = frame.platform_output.accesskit_update.as_ref().unwrap();
                let bounds = |label| {
                    tree.nodes
                        .iter()
                        .find(|(_, n)| n.label() == Some(label))
                        .unwrap_or_else(|| panic!("missing {label} at {width}"))
                        .1
                        .bounds()
                        .unwrap()
                };
                let out = bounds("Zoom out of spot");
                let inside = bounds("Zoom in on spot");
                assert!(
                    f64::from(title.right()) < out.x0
                        && out.x1 < inside.x0
                        && inside.x1 < bounds("Lock scale").x0,
                    "overlapping controls at {width}: {title:?}, {out:?}, {inside:?}"
                );
            } else {
                visible_text(&frame, shown);
            }
        }
        // In the shortest pinned layout keep both clipping counts below
        // the previous result and the retry hint.
        b.plots.lock_range_for_test(0.001);
        let clipped = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(510., 570.))),
                ..Default::default()
            },
            |ctx| b.panels(ctx, false),
        );
        visible_text(&clipped, previous);
        visible_text(&clipped, retry_hint);
        visible_text(&clipped, "Shown · 2048 outside");
        visible_text(&clipped, "Pinned · 2048 outside");
        b.plots.range_um = None;

        let button = visible_text(&panels(&mut b, &ctx, vec![]), "Retry").center();
        let _ = panels(
            &mut b,
            &ctx,
            vec![Event::PointerMoved(button), primary(button, true)],
        );
        let _ = panels(&mut b, &ctx, vec![primary(button, false)]);
        assert!(!b.cancelled && b.worker.is_busy());
        let tracing = panels(&mut b, &ctx, vec![]);
        visible_text(&tracing, previous);
        visible_text(&tracing, "Lens 98766 · tracing");
        ready(&mut b);
        let frame = panels(&mut b, &ctx, vec![]);
        visible_text(&frame, "Transmission");
        visible_text(&frame, "Revision 98766");
        visible_text(&frame, "No valid minimum");
        visible_text(&frame, "Pinned 98765 · 39.263 µm");
        visible_text(&frame, "RMS radius about centroid");
        // U113 uses 128 equal-area annuli. See docs/linked-views.md for
        // the independent meridional projection past the neutral plane.
        let spot = &b.display.as_ref().unwrap().frame.report.spot;
        let rms = spot.current.unwrap().rms_radius_m * 1e6;
        let delta = rms - b.plots.reference.as_ref().unwrap().radius_um.unwrap();
        assert!((rms - 388.280768967).abs() < 1e-6);
        assert!((delta - 349.017955479).abs() < 1e-6);
        visible_text(&frame, "388.281 µm");
        visible_text(&frame, "Δ RMS  +349.018 µm");
        assert!(!frame.shapes.iter().any(|s| {
            matches!(&s.shape, Shape::Text(t) if t.galley.text() == previous || t.galley.text() == retry_hint)
        }));
        b.plots.details = true;
        let _ = panels(&mut b, &ctx, vec![]);
        let detail = panels(&mut b, &ctx, vec![]);
        visible_text(&detail, "Shown revision 98766  ·  Gap 5.000000 mm");
    }

    fn wheel(pos: Pos2, lines: f32) -> Vec<Event> {
        vec![
            Event::PointerMoved(pos),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: vec2(0., lines),
                modifiers: Modifiers::NONE,
            },
        ]
    }

    #[test]
    fn wheel_layout_targets_the_cursor_and_never_edits_the_lens() {
        let (mut b, ctx) = navigation_bench(false);
        let before = b.editor.design().to_json().to_owned();
        let revision = b.requested;
        let detector = |out: &egui::FullOutput| {
            out.shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Circle(c) if c.radius == 5. || c.radius == 7. => Some(c.center),
                    _ => None,
                })
                .expect("detector grip")
        };
        let initial = panels(&mut b, &ctx, vec![]);
        let start = detector(&initial);
        let limit = b.plots.live.frame.as_ref().unwrap().limit;
        let pointer = start - vec2(80., 0.);
        let zoom = panels(&mut b, &ctx, wheel(pointer, 2.));
        assert!((detector(&zoom).x - pointer.x - 160.).abs() < 0.1);
        let shrink = panels(&mut b, &ctx, wheel(pointer, -2.));
        assert!(detector(&shrink).distance(start) < 0.01);
        for pos in [pos2(1110., 571.), pos2(1160., 132.), pos2(183., 230.)] {
            panels(&mut b, &ctx, wheel(pos, 1.));
        }
        assert_eq!(b.plots.zoom_steps, 0.);
        assert_eq!(b.plots.live.frame.as_ref().unwrap().limit, limit);
        assert_eq!(b.requested, revision);
        assert_eq!(b.editor.design().to_json(), before);
        assert!(!b.editor.can_undo() && !b.editor.can_redo());
    }

    #[test]
    fn wheel_spot_shares_a_locked_range_and_keeps_pick_and_fit_in_sync() {
        let (mut b, ctx) = navigation_bench(false);
        let click = |b: &mut crate::Bench, name| {
            let pos = visible_text(&panels(b, &ctx, vec![]), name).center();
            panels(b, &ctx, vec![Event::PointerMoved(pos), primary(pos, true)]);
            panels(b, &ctx, vec![primary(pos, false)]);
        };
        click(&mut b, "Pin baseline");
        click(&mut b, "Lock scale");
        let range = b.plots.range_um.unwrap();
        let pos = b.plots.live.frame.as_ref().unwrap().viewport.center();
        let before = b.editor.design().to_json().to_owned();
        let revision = b.requested;
        let out = panels(&mut b, &ctx, wheel(pos, 2.));
        visible_text(&out, "Locked");
        visible_text(&out, "39.263 µm");
        let live = b.plots.live.frame.as_ref().unwrap();
        assert_eq!(live.limit, range / 2.);
        let pinned = b
            .plots
            .reference
            .as_ref()
            .unwrap()
            .layer
            .frame
            .as_ref()
            .unwrap();
        assert!(live.outside > 0 && live.outside == pinned.outside);
        assert_eq!(live.transform, pinned.transform);
        assert_eq!(b.plots.range_um, Some(range));
        assert_eq!(b.plots.zoom_steps, 0.);
        let mark = live.marks[0].0;
        let id = live.nearest(mark).unwrap();
        panels(
            &mut b,
            &ctx,
            vec![Event::PointerMoved(mark), primary(mark, true)],
        );
        panels(&mut b, &ctx, vec![primary(mark, false)]);
        assert_eq!(b.plots.selected_ray, Some(id));
        panels(&mut b, &ctx, wheel(pos, 1.));
        assert_eq!(b.plots.selected_ray, Some(id));
        assert_eq!(b.requested, revision);
        assert_eq!(b.editor.design().to_json(), before);
        assert!(!b.editor.can_undo() && !b.editor.can_redo());
        b.focus(FocusEdit::Commit(54.152542));
        ready(&mut b);
        panels(&mut b, &ctx, vec![]);
        let live = b.plots.live.frame.as_ref().unwrap();
        let pinned = b
            .plots
            .reference
            .as_ref()
            .unwrap()
            .layer
            .frame
            .as_ref()
            .unwrap();
        assert_eq!(live.transform, pinned.transform);
        assert!((live.limit - range / 2f64.powf(1.5)).abs() < 1e-12);
        click(&mut b, "Fit both");
        panels(&mut b, &ctx, vec![]);
        let fitted = b.plots.fit_limit(&b.display.as_ref().unwrap().views);
        assert!(fitted > range);
        assert_eq!(b.plots.range_um, Some(fitted));
        assert_eq!(b.plots.live.frame.as_ref().unwrap().limit, fitted);
    }

    #[test]
    fn keyboard_spot_zoom_reports_the_same_range_and_never_edits() {
        use egui::Key::{Enter, Space, Tab};
        use egui::accesskit::{Action, ActionRequest, Role};
        let (mut b, ctx) = navigation_bench(false);
        let before = b.editor.design().to_json().to_owned();
        let revision = b.requested;
        let tree = |b: &mut crate::Bench, events| {
            panels(b, &ctx, events)
                .platform_output
                .accesskit_update
                .unwrap()
        };
        let initial = tree(&mut b, vec![]);
        let button = |name| {
            initial
                .nodes
                .iter()
                .find(|(_, n)| n.role() == Role::Button && n.label() == Some(name))
                .unwrap_or_else(|| panic!("Missing {name}"))
                .0
        };
        let zoom_in = button("Zoom in on spot");
        let zoom_out = button("Zoom out of spot");
        let focus = |target| {
            vec![Event::AccessKitActionRequest(ActionRequest {
                target,
                action: Action::Focus,
                data: None,
            })]
        };
        assert_eq!(tree(&mut b, focus(zoom_in)).focus, zoom_in);
        let pos = b.plots.live.frame.as_ref().unwrap().viewport.center();
        b.plots.selected_ray = Some(20);
        for _ in 0..2 {
            tree(&mut b, detail_keys(&[Enter]));
        }
        let enlarged = tree(&mut b, vec![]);
        let frame = b.plots.live.frame.as_ref().unwrap();
        let outside = frame.outside;
        assert!(outside > 0);
        assert_eq!(frame.limit, 40.);
        let focused = enlarged
            .nodes
            .iter()
            .find(|(id, _)| *id == zoom_in)
            .unwrap();
        assert_eq!(focused.1.description(), Some("Auto y ±40.0 µm"));
        let name = format!(
            "Detector spot. Plot revision {revision}. Auto y ±40.0 µm. Shown 2048 hits, {outside} outside."
        );
        assert!(
            enlarged
                .nodes
                .iter()
                .any(|(_, n)| n.role() == Role::Image && n.label() == Some(&name))
        );
        tree(&mut b, detail_keys(&[Tab]));
        assert_eq!(tree(&mut b, vec![]).focus, zoom_out);
        tree(&mut b, detail_keys(&[Space]));
        tree(&mut b, wheel(pos, -1.));
        assert_eq!(b.plots.live.frame.as_ref().unwrap().limit, 80.);
        assert_eq!(b.plots.zoom_steps, 0.);
        assert_eq!(b.plots.selected_ray, Some(20));
        assert_eq!(b.requested, revision);
        assert_eq!(b.editor.design().to_json(), before);
        assert!(!b.editor.can_undo() && !b.editor.can_redo());
    }

    #[test]
    fn wheel_in_short_panels_leaves_scroll_to_the_margins_and_respects_modifiers() {
        let (mut b, ctx) = navigation_bench(false);
        let display = b.display.as_ref().unwrap();
        let paint = |plots: &mut Plots, events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600., 403.))),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    plots.show(ui, &display.design, &display.frame, &display.views);
                });
            });
            plots.live.frame.as_ref().unwrap().viewport.top()
        };
        paint(&mut b.plots, vec![]);
        let top = paint(&mut b.plots, vec![]);
        let chart = pos2(221., 335.);
        let side = pos2(495., 335.);
        for modifiers in [
            Modifiers::COMMAND,
            Modifiers::CTRL,
            Modifiers::SHIFT,
            Modifiers::ALT,
        ] {
            let mut events = wheel(chart, 1.);
            if let Event::MouseWheel { modifiers: m, .. } = &mut events[1] {
                *m = modifiers;
            }
            paint(&mut b.plots, events);
        }
        assert_eq!(b.plots.spot_steps, 0.);
        paint(&mut b.plots, wheel(chart, -50.));
        assert_eq!(b.plots.spot_steps, -3.);
        for _ in 0..12 {
            assert_eq!(paint(&mut b.plots, vec![Event::PointerMoved(side)]), top);
        }
        paint(&mut b.plots, wheel(chart, 50.));
        assert_eq!(b.plots.spot_steps, 10.);
        paint(
            &mut b.plots,
            vec![
                Event::PointerMoved(chart),
                Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: vec2(0., -10.),
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        assert_eq!(b.plots.spot_steps, 9.75);
        assert!(b.plots.range_um.is_none());
        paint(&mut b.plots, wheel(side, -100.));
        for _ in 0..5 {
            paint(&mut b.plots, vec![]);
        }
        assert!(b.plots.live.frame.as_ref().unwrap().viewport.top() < top);
        assert_eq!(b.plots.spot_steps, 9.75);
    }

    #[test]
    fn wheel_during_a_detector_drag_never_changes_the_conversion_to_mm() {
        let (mut b, ctx) = navigation_bench(false);
        let start = pos2(1124., 166.);
        let next = start + vec2(10., 0.);
        panels(&mut b, &ctx, vec![]);
        panels(
            &mut b,
            &ctx,
            vec![Event::PointerMoved(start), primary(start, true)],
        );
        panels(&mut b, &ctx, vec![Event::PointerMoved(next)]);
        assert!(b.plots.dragging_detector());
        panels(&mut b, &ctx, wheel(next, 2.));
        assert_eq!(b.plots.zoom_steps, 0.);
        assert_eq!(b.plots.pan, Vec2::ZERO);
        panels(&mut b, &ctx, detail_keys(&[egui::Key::Escape]));
        panels(&mut b, &ctx, vec![primary(next, false)]);
        assert!(!b.editor.can_undo());
        b.focus(FocusEdit::Preview(51.));
        ready(&mut b);
        assert!(b.plots.sweep_range_um.is_some());
        panels(&mut b, &ctx, wheel(pos2(710., 594.), 1.));
        assert_eq!(b.plots.spot_steps, 0.);
    }

    fn check_sweep(start: Pos2, dx: f32, locked: bool, cancel: bool) {
        let (mut b, ctx) = navigation_bench(false);
        let paint = |b: &mut crate::Bench, events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 820.))),
                events,
                ..Default::default()
            };
            ctx.run(input, |ctx| b.paint(ctx))
        };
        let scale = |frame: &egui::FullOutput| {
            frame
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Text(t)
                        if t.galley.text().contains(" ±") && t.galley.text().ends_with(" µm") =>
                    {
                        Some(t.galley.text().to_owned())
                    }
                    _ => None,
                })
                .expect("spot chart scale")
        };
        let delta = |frame: &egui::FullOutput| {
            frame
                .shapes
                .iter()
                .any(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text().starts_with("Δ RMS")))
        };
        let click = |b: &mut crate::Bench, name| {
            let pos = visible_text(&paint(b, vec![]), name).center();
            paint(b, vec![Event::PointerMoved(pos), primary(pos, true)]);
            paint(b, vec![primary(pos, false)]);
        };
        paint(&mut b, vec![]);
        click(&mut b, "Pin baseline");
        if locked {
            click(&mut b, "Lock scale");
        }
        let pinned = paint(&mut b, vec![]);
        assert!(delta(&pinned));
        let range = scale(&pinned);
        let before = b.editor.design().to_json().to_owned();
        let a = start + vec2(dx, 0.);
        let target = a + vec2(dx, 0.);
        paint(
            &mut b,
            vec![Event::PointerMoved(start), primary(start, true)],
        );
        paint(&mut b, vec![Event::PointerMoved(a)]);
        ready(&mut b);
        let settled = paint(&mut b, vec![]);
        visible_text(&settled, "Preview");
        assert!(delta(&settled));
        let shown = b.requested;
        let moved = paint(&mut b, vec![Event::PointerMoved(target)]);
        assert_ne!(shown, b.requested);
        assert_eq!(moved.platform_output.num_completed_passes, 1);
        visible_text(&moved, "Tracing  ·  previous plots");
        visible_text(&moved, &format!("Previous RMS · plot {shown}"));
        visible_text(&moved, "Preview · tracing");
        assert!(!delta(&moved));
        ready(&mut b);
        let updated = paint(&mut b, vec![]);
        assert!(delta(&updated));
        for frame in [&settled, &moved, &updated] {
            assert_eq!(scale(frame), range);
        }
        if cancel {
            paint(&mut b, detail_keys(&[egui::Key::Escape]));
        }
        paint(&mut b, vec![primary(target, false)]);
        ready(&mut b);
        let final_frame = paint(&mut b, vec![]);
        assert!(b.preview.is_none());
        assert_eq!(scale(&final_frame) == range, locked || cancel);
        assert_eq!(b.editor.undo().unwrap(), !cancel);
        assert_eq!(b.editor.design().to_json(), before);
        assert!(!b.editor.can_undo());
    }

    #[test]
    fn slider_sweep_freezes_scale_and_hides_stale_deltas() {
        check_sweep(pos2(243., 480.), 46., false, false);
        check_sweep(pos2(243., 480.), 46., true, false);
        check_sweep(pos2(243., 480.), 46., false, true);
    }

    #[test]
    fn layout_sweep_freezes_scale_and_hides_stale_deltas() {
        check_sweep(pos2(1124., 166.), 10., false, false);
        check_sweep(pos2(1124., 166.), 10., true, false);
        check_sweep(pos2(1124., 166.), 10., false, true);
    }

    #[test]
    fn a_sweep_started_before_the_first_trace_uses_its_first_completed_range() {
        let (mut b, ctx) = navigation_bench(false);
        b.display = None;
        b.focus(FocusEdit::Preview(49.15));
        ready(&mut b);
        let initial = b.plots.fit_limit(&b.display.as_ref().unwrap().views);
        b.focus(FocusEdit::Preview(51.));
        ready(&mut b);
        assert!(b.plots.fit_limit(&b.display.as_ref().unwrap().views) > initial);
        let frame = panels(&mut b, &ctx, vec![]);
        visible_text(&frame, &format!("y ±{} µm", concise(initial, 1)));
        b.focus(FocusEdit::Cancel);
        assert!(b.plots.sweep_range_um.is_none());
    }

    #[test]
    fn preview_draft_and_no_result_do_not_claim_a_computed_grid() {
        let (mut b, ctx) = navigation_bench(false);
        b.focus(FocusEdit::Preview(46.));
        let tracing = panels(&mut b, &ctx, vec![]);
        visible_text(&tracing, "Preview · tracing");
        ready(&mut b);
        let preview = panels(&mut b, &ctx, vec![]);
        visible_text(&preview, "Preview");
        visible_text(&preview, "Lens revision 1  ·  Plot revision 2");
        visible_text(&preview, "Shown revision 2  ·  Gap 46.000000 mm");
        b.focus(FocusEdit::Commit(47.));
        b.worker.cancel();
        b.cancelled = true;
        b.table.restore_draft(
            &ctx,
            &mut b.editor,
            meridian_project::recovery::DraftText {
                row: 0,
                column: crate::Column::Radius,
                text: "bad".into(),
            },
        );
        let draft = panels(&mut b, &ctx, vec![]);
        visible_text(&draft, "Draft  ·  previous plots");
        visible_text(&draft, "Lens revision 3  ·  Plot revision 2");
        for state in [&tracing, &preview, &draft] {
            assert!(!state.shapes.iter().any(|s| {
                matches!(&s.shape, Shape::Text(t) if t.galley.text().starts_with("Min RMS") || t.galley.text().starts_with("Best gap"))
            }));
        }
        b.load(Design::load(crate::EXAMPLE, 1).unwrap());
        let pending = panels(&mut b, &ctx, vec![]);
        visible_text(&pending, "Tracing…");
        b.worker.cancel();
        b.cancelled = true;
        visible_text(&panels(&mut b, &ctx, vec![]), "Cancelled  ·  no plots");
    }

    #[test]
    fn a_layout_click_cannot_cross_documents_with_equal_revisions() {
        let (mut b, ctx) = navigation_bench(false);
        let frame = panels(&mut b, &ctx, vec![]);
        let rear = frame
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Path(q) if q.stroke.width == 1.8 && q.points[0].x > 500. => {
                    Some(q.points[q.points.len() / 2])
                }
                _ => None,
            })
            .unwrap();
        let _ = panels(
            &mut b,
            &ctx,
            vec![Event::PointerMoved(rear), primary(rear, true)],
        );
        let design = b.editor.design();
        let mut p = design.prescription().clone();
        p.surfaces[1].id = "another".into();
        b.load(Design::compile(p, design.revision()).unwrap());
        ready(&mut b);
        let _ = panels(&mut b, &ctx, vec![primary(rear, false)]);
        assert_eq!(b.table.selected_surface, Some(0));
    }

    #[test]
    fn previous_detector_press_cannot_commit_after_collection() {
        let (mut b, ctx) = navigation_bench(false);
        let paint = |b: &mut crate::Bench, events| panels(b, &ctx, events);
        let _ = paint(&mut b, vec![]);
        b.focus(FocusEdit::Commit(45.));
        let revision = b.editor.design().revision();
        let previous = paint(&mut b, vec![]);
        let handle = |output: &egui::FullOutput| {
            output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Circle(c) if c.radius == 5. => Some(c.center),
                    _ => None,
                })
                .unwrap()
        };
        let start = handle(&previous);
        let _ = paint(
            &mut b,
            vec![Event::PointerMoved(start), primary(start, true)],
        );
        ready(&mut b);
        let end = start - vec2(4., 0.);
        let _ = paint(&mut b, vec![Event::PointerMoved(end)]);
        let _ = paint(&mut b, vec![primary(end, false)]);
        assert_eq!(b.editor.design().revision(), revision);
        assert!(b.preview.is_none());

        // A pending slider preview cannot start a layout gesture either.
        b.focus(FocusEdit::Preview(46.));
        let frame = paint(&mut b, vec![Event::PointerMoved(pos2(100., 100.))]);
        let start = handle(&frame);
        let _ = paint(
            &mut b,
            vec![Event::PointerMoved(start), primary(start, true)],
        );
        assert!(b.plots.drag.is_none());
    }

    #[test]
    fn reorder_keeps_the_clipped_ray_on_the_shown_surface_until_retry() {
        use meridian_project::schema::{Medium::Constant, Shape::Plane};

        let (mut b, ctx) = navigation_bench(false);
        let mut p = b.editor.design().prescription().clone();
        p.object.launch_z = -20.;
        for s in &mut p.surfaces {
            s.shape = Plane {};
            s.medium = Constant { index: 1. };
            s.gap = 20.;
        }
        p.surfaces[1].semi_diameter = 4.;
        b.load(Design::compile(p, 1).unwrap());
        ready(&mut b);
        let paint = |b: &mut crate::Bench| panels(b, &ctx, vec![]);
        let click = |b: &mut crate::Bench, pos| {
            let _ = panels(b, &ctx, vec![Event::PointerMoved(pos), primary(pos, true)]);
            let _ = panels(b, &ctx, vec![primary(pos, false)]);
        };
        let pick = |b: &mut crate::Bench| {
            // The incoming segment remains at the same height after a reorder.
            let pos = paint(b)
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Path(q) if q.stroke.width == 1.5 && q.points.len() >= 2 => {
                        Some(q.points[0].lerp(q.points[1], 0.5))
                    }
                    _ => None,
                })
                .unwrap();
            click(b, pos);
            b.plots.selected_ray.unwrap()
        };
        let _ = paint(&mut b);
        let id = pick(&mut b);
        assert_eq!(id, 1412);
        // Ring 88 of 128, azimuth 4 of 16. In air the positive launch
        // height is constant. Only the 4 mm plane can clip this ray.
        let check_hit = |b: &crate::Bench, surface: usize, z_mm: f64| {
            let shown = b.display.as_ref().unwrap();
            assert_eq!(shown.views.spots.len(), 82 * 16);
            let path = optics::ray_path(&shown.design, shown.frame.as_ref(), id).unwrap();
            assert_eq!(path.failed_surface, Some(surface));
            let &[z, y] = path.points_mm.last().unwrap();
            assert!((z - z_mm).abs() < 1e-10);
            assert!((y - 5. * (88.5_f64 / 128.).sqrt()).abs() < 1e-10);
        };
        check_hit(&b, 1, 20.);
        assert_eq!(b.table.selected_surface, Some(1));
        let up = visible_text(&paint(&mut b), "Move up").center();
        click(&mut b, up);
        b.submit();
        let check_old = |b: &mut crate::Bench| {
            assert_eq!(b.table.selected_surface, Some(0));
            assert_eq!(b.editor.design().surface_id(0), "rear");
            assert_eq!(b.editor.design().surface_id(1), "front");
            let frame = paint(b);
            assert_eq!(b.plots.selected_ray, Some(id));
            assert_eq!(b.plots.selected_surface, Some(1));
            visible_text(&frame, "Lens revision 2  ·  Plot revision 1");
            visible_text(&frame, "S2   clipped");
            let label = format!("Ray {id} · S2 rear");
            visible_text(&frame, &label);
            let ax = frame.platform_output.accesskit_update.as_ref().unwrap();
            assert!(
                ax.nodes
                    .iter()
                    .any(|(_, n)| n.value() == Some(&label) || n.label() == Some(&label))
            );
            frame
        };
        let cancel = visible_text(&check_old(&mut b), "Cancel").center();
        click(&mut b, cancel);
        assert!(b.cancelled);
        b.plots.details = true;
        b.plots.tab = 3;
        let _ = paint(&mut b);
        visible_text(
            &paint(&mut b),
            "Ray 1412   ·   failed at S2 (rear)   ·   Projected layout coordinates",
        );
        b.plots.details = false;
        b.show_plots = true;
        let compact = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(510., 570.))),
                ..Default::default()
            },
            |ctx| b.panels(ctx, false),
        );
        visible_text(&compact, "Ray 1412 · S2 rear");
        let _ = paint(&mut b);
        let retry = visible_text(&check_old(&mut b), "Retry").center();
        click(&mut b, retry);
        assert!(b.worker.is_busy() && !b.cancelled);
        check_old(&mut b);
        ready(&mut b);
        let settled = paint(&mut b);
        check_hit(&b, 0, 0.);
        assert!(b.plots.selected_ray.is_none());
        assert_eq!(b.table.selected_surface, Some(0));
        visible_text(&settled, "S1  rear");
        assert_eq!(pick(&mut b), id);
        visible_text(&paint(&mut b), "S1   clipped");
        assert!(b.editor.undo().unwrap());
        b.submit();
        visible_text(&paint(&mut b), &format!("Ray {id} · S1 rear"));
        ready(&mut b);
        let restored = paint(&mut b);
        visible_text(&restored, "S2  rear");
        assert_eq!(b.table.selected_surface, Some(1));
        assert!(b.plots.selected_ray.is_none());
        check_hit(&b, 1, 20.);
    }

    #[test]
    fn layout_and_rejected_rows_link_the_selected_ray_to_its_failed_surface() {
        use meridian_project::schema::{Medium::Constant, Shape::Plane};
        let ctx = egui::Context::default();
        let mut b = crate::Bench::new(&ctx).unwrap();
        let mut p = b.editor.design().prescription().clone();
        // Parallel bundles give distinct paths clipping at S2 and S3.
        p.object.launch_z = -20.;
        for s in &mut p.surfaces {
            s.shape = Plane {};
            s.medium = Constant { index: 1. };
            s.gap = 20.;
        }
        p.surfaces[1].semi_diameter = 4.5;
        let mut last = p.surfaces[1].clone();
        last.id = "last".into();
        last.semi_diameter = 4.;
        p.surfaces.push(last);
        b.load(Design::compile(p, 2).unwrap());
        ready(&mut b);
        let paint = |b: &mut crate::Bench, events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 820.))),
                events,
                ..Default::default()
            };
            ctx.run(input, |ctx| b.paint(ctx))
        };
        let click = |b: &mut crate::Bench, pos| {
            let _ = paint(b, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                let button = Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                let _ = paint(b, vec![button]);
            }
            let _ = paint(b, vec![]);
        };
        let _ = paint(&mut b, vec![]);
        // Pick the segment between S1 and S2. Three or four vertices end
        // at S2 or S3. A transmitted path (five vertices) keeps the last cell.
        for (n, row) in [(4, 2), (3, 1), (3, 1), (5, 1)] {
            let width = if n == 5 { 1.25 } else { 1.5 };
            let frame = paint(&mut b, vec![]);
            let pos = frame.shapes.iter().find_map(|s| match &s.shape {
                Shape::Path(q) if q.points.len() == n && q.stroke.width == width => {
                    Some(q.points[1].lerp(q.points[2], 0.5))
                }
                _ => None,
            });
            click(&mut b, pos.unwrap());
            let id = b.plots.selected_ray.unwrap();
            let views = &b.display.as_ref().unwrap().views;
            let failure = views.failed_by_id(id).map(|f| f.surface);
            assert_eq!(failure, (n < 5).then_some(row));
            assert_eq!(b.plots.selected_surface, Some(row));
            assert_eq!(b.table.selected_surface, Some(row));
        }
        // The rejected table links even a ray omitted from the sparse layout.
        let first = b.display.as_ref().unwrap().views.failed[0];
        assert_eq!(first.surface, 2);
        b.plots.details = true;
        b.plots.tab = 1;
        for _ in 0..3 {
            let _ = paint(&mut b, vec![]);
        }
        let prefix = format!("{} ", first.id);
        let frame = paint(&mut b, vec![]);
        let pos = frame.shapes.iter().find_map(|s| match &s.shape {
            Shape::Text(t)
                if t.galley.text().starts_with(&prefix) && t.galley.text().contains("clipped") =>
            {
                Some(t.pos + 0.5 * t.galley.size())
            }
            _ => None,
        });
        let pos = pos.unwrap();
        // An open draft owns its cell while the plots inspect the last run.
        use meridian_project::recovery::DraftText;
        let draft = DraftText {
            row: 0,
            column: crate::Column::Radius,
            text: "bad".into(),
        };
        b.table.restore_draft(&ctx, &mut b.editor, draft.clone());
        click(&mut b, pos);
        assert_eq!(DraftText::from(b.editor.draft().unwrap()), draft);
        assert_eq!(b.table.selected_surface, Some(0));
        assert_eq!(b.plots.selected_ray, Some(first.id));
        assert_eq!(b.plots.selected_surface, Some(2));
        b.table.discard(&mut b.editor);
        let _ = paint(&mut b, vec![]);
        assert_eq!(b.plots.selected_ray, None);
        assert_eq!(b.plots.selected_surface, Some(0));

        // Insert before the failed surface, then keep the previous plots
        // by cancelling before collection. S3 now means a different row.
        let mut plane = b.editor.design().prescription().surfaces[0].clone();
        plane.id = "inserted".into();
        b.editor.insert(1, plane).unwrap();
        b.submit();
        b.worker.cancel();
        b.cancelled = true;
        assert_eq!(b.editor.design().surface_id(3), "last");
        click(&mut b, pos);
        assert_eq!(b.plots.selected_ray, Some(first.id));
        assert_eq!(b.plots.selected_surface, Some(2));
        assert_eq!(b.table.selected_surface, Some(0));

        // Nor should selecting the new row reinterpret the previous result.
        b.table.selected_surface = Some(1);
        let _ = paint(&mut b, vec![]);
        assert_eq!(b.plots.selected_surface, Some(2));
        assert_eq!(b.plots.selected_ray, Some(first.id));

        b.editor.undo().unwrap();
        b.editor
            .stage(1, crate::Column::SemiDiameter, "4.51 mm")
            .unwrap();
        b.editor.commit().unwrap();
        b.submit();
        ready(&mut b);
        // Even if a new trace rejects the same launch at the same row,
        // the local selection from the cancelled view must not carry over.
        b.table.selected_surface = Some(2);
        let _ = paint(&mut b, vec![]);
        assert_eq!(b.plots.selected_surface, b.table.selected_surface);
        assert_eq!(b.plots.selected_ray, None);
        click(&mut b, pos);
        assert_eq!(b.plots.selected_ray, Some(first.id));
        assert_eq!(b.plots.selected_surface, Some(2));
        assert_eq!(b.table.selected_surface, Some(2));

        // A later result can move the same ID to S1. Keep the selected cell.
        b.editor
            .stage(0, crate::Column::SemiDiameter, "3 mm")
            .unwrap();
        b.editor.commit().unwrap();
        b.submit();
        ready(&mut b);
        let _ = paint(&mut b, vec![]);
        let views = &b.display.as_ref().unwrap().views;
        assert_eq!(views.failed_by_id(first.id).unwrap().surface, 0);
        assert_eq!(b.table.selected_surface, Some(2));
        assert_eq!(b.plots.selected_surface, Some(2));
        assert_eq!(b.plots.selected_ray, None);
    }

    #[test]
    fn small_spots_and_nonrepresentative_failed_paths_retain_their_scale() {
        let limit = range(0.03908639238);
        assert_eq!(concise(limit, 1).parse::<f64>().unwrap(), 0.04);
        let path = optics::RayPath {
            id: 2004,
            points_mm: vec![[-20., 5.], [100., 94.528]],
            failed_surface: Some(1),
        };
        let base = Bounds {
            min: [-20., -47.],
            max: [149., 47.],
        };
        let fitted = layout_bounds(base, Some(&path));
        assert_eq!(fitted.min, base.min);
        assert_eq!(fitted.max, [149., 94.528]);
    }

    #[test]
    fn a_spot_clipped_by_a_locked_range_cannot_be_selected_in_the_margin() {
        let d = Design::load(include_str!("../../../examples/singlet.json"), 1).unwrap();
        let mut p = d.prescription().clone();
        p.analysis.rings = 1;
        p.analysis.azimuths = 4;
        let d = Design::compile(p, 2).unwrap();
        let run = d
            .analyze(&[], &std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let v = Views::new(&d, &run).unwrap();
        let limit = extent(&v) * 0.94;
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(320., 248.));
        let viewport = rect.shrink2(vec2(13., 24.));
        let t = fit(
            &Bounds {
                min: [-limit; 2],
                max: [limit; 2],
            },
            viewport,
        );
        let pos = project(&t, v.spots[1].xy_um);
        assert!(rect.contains(pos) && !viewport.contains(pos));
        let mut plots = Plots::default();
        let ctx = egui::Context::default();
        let click = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        for events in [
            vec![],
            vec![Event::PointerMoved(pos), click(true)],
            vec![click(false)],
        ] {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(rect),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            assert_eq!(plots.scatter(ui, &v, rect, limit, None).0.shown, 2);
                        });
                },
            );
        }
        assert!(plots.selected_ray.is_none());
    }

    #[test]
    fn dragging_by_two_points_previews_then_commits_or_cancels() {
        let d = Design::load(include_str!("../../../examples/singlet.json"), 1).unwrap();
        let (tx, rx) = mpsc::channel();
        let mut worker = SpotWorker::new(move || tx.send(()).unwrap()).unwrap();
        worker.submit(&d, &optics::layout_ids(&d));
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let run = worker.poll().unwrap().result.unwrap();
        let views = Views::new(&d, &run).unwrap();
        let press = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        for (width, height, cancel) in [(720., 700., false), (440., 490., true)] {
            let ctx = egui::Context::default();
            let mut plots = Plots::default();
            let mut step = |events| {
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, height))),
                    events,
                    ..Default::default()
                };
                let mut edit = None;
                let frame = ctx.run(input, |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            edit = plots.show(ui, &d, &run, &views).or(edit);
                        });
                });
                (edit, frame)
            };
            // Locate the painted handle instead of assuming a pixel position.
            let (_, first) = step(vec![]);
            let start = first
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Circle(c) if c.radius == 5. => Some(c.center),
                    _ => None,
                })
                .unwrap();
            let end = start - vec2(2., 0.);
            assert_eq!(
                step(vec![Event::PointerMoved(start), press(start, true)]).0,
                None
            );
            let Some(FocusEdit::Preview(mm)) = step(vec![Event::PointerMoved(end)]).0 else {
                panic!("missing preview")
            };
            assert!(mm > 0. && mm < d.gap_m() * 1000.);
            if cancel {
                let esc = Event::Key {
                    key: egui::Key::Escape,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                    physical_key: None,
                };
                assert_eq!(step(vec![esc]).0, Some(FocusEdit::Cancel));
            }
            assert_eq!(
                step(vec![press(end, false)]).0,
                (!cancel).then_some(FocusEdit::Commit(mm))
            );
            assert_eq!(step(vec![]).0, None);
        }
    }
}
