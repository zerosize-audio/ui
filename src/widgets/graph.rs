use egui::{Align2, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Widget, vec2};

use crate::{Skin, Type, text::paint_tracked};

/// Dotted-grid plot: rows of 25 dots in `grid`, a 1.5 px ink curve, an optional dashed
/// marker and tracked axis labels. Points are `[x, y]` in 0..=1 with y up.
#[must_use = "add it with `ui.add(...)`"]
pub struct DotGraph<'a> {
    points: &'a [[f32; 2]],
    size: egui::Vec2,
    rows: usize,
    marker: Option<f32>,
    handles: bool,
    axis: &'a [(f32, &'a str)],
}

impl<'a> DotGraph<'a> {
    pub fn new(points: &'a [[f32; 2]]) -> Self {
        Self {
            points,
            size: vec2(600.0, 160.0),
            rows: 3,
            marker: None,
            handles: false,
            axis: &[],
        }
    }
    /// Plot area size (axis labels add 26 px under it).
    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.size = vec2(w, h);
        self
    }
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows.max(2);
        self
    }
    /// A dashed vertical line at `x` (0..=1): cutoff, playhead.
    pub fn marker(mut self, x: f32) -> Self {
        self.marker = Some(x);
        self
    }
    /// Dots on every point (breakpoint envelopes).
    pub fn handles(mut self, on: bool) -> Self {
        self.handles = on;
        self
    }
    /// Labels `(x, text)` under the plot; x = 0 and 1 align to the edges.
    pub fn axis(mut self, axis: &'a [(f32, &'a str)]) -> Self {
        self.axis = axis;
        self
    }
}

fn dashed_vline(p: &egui::Painter, x: f32, y0: f32, y1: f32, stroke: Stroke) {
    let mut y = y0;
    while y < y1 {
        p.vline(x, y..=(y + 3.0).min(y1), stroke);
        y += 7.0;
    }
}

/// The dotted grid: `rows` lines of 25 dots across `plot`. Shared by [`DotGraph`] and
/// [`NodeGraph`] so the two look the same at the same size.
fn paint_grid(painter: &egui::Painter, plot: Rect, rows: usize, skin: &Skin) {
    for r in 0..rows {
        let y = plot.top() + plot.height() * r as f32 / (rows - 1) as f32;
        for k in 0..=24 {
            painter.circle_filled(
                Pos2::new(plot.left() + plot.width() * k as f32 / 24.0, y),
                1.1,
                skin.grid(),
            );
        }
    }
}

impl Widget for DotGraph<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let extra = if self.axis.is_empty() { 0.0 } else { 26.0 };
        let (rect, resp) = ui.allocate_exact_size(self.size + vec2(0.0, extra), Sense::hover());
        let plot = Rect::from_min_size(rect.min, self.size).shrink(8.0);
        let p = ui.painter();
        paint_grid(p, plot, self.rows, &skin);
        let at = |q: [f32; 2]| {
            Pos2::new(
                plot.left() + q[0] * plot.width(),
                plot.bottom() - q[1] * plot.height(),
            )
        };
        if let Some(m) = self.marker {
            dashed_vline(
                p,
                at([m, 0.0]).x,
                plot.top(),
                plot.bottom(),
                Stroke::new(1.0_f32, skin.line_hi()),
            );
        }
        if self.points.len() > 1 {
            p.add(Shape::line(
                self.points.iter().copied().map(at).collect(),
                Stroke::new(1.5_f32, skin.ink),
            ));
        }
        if self.handles {
            for q in self.points {
                p.circle_filled(at(*q), 3.0, skin.ink);
            }
        }
        for &(x, label) in self.axis {
            let align = if x <= 0.0 {
                Align2::LEFT_TOP
            } else if x >= 1.0 {
                Align2::RIGHT_TOP
            } else {
                Align2::CENTER_TOP
            };
            paint_tracked(
                p,
                Pos2::new(at([x, 0.0]).x, plot.bottom() + 16.0),
                align,
                label,
                Type::SUBLABEL,
                skin.ink_3(),
            );
        }
        resp
    }
}

/// An ADSR envelope as a line drawing with handle dots at the attack peak and sustain
/// corners; no grid, no fill. Values 0..=127. Pair with four small knobs in a 2 × 2 grid.
#[must_use = "add it with `ui.add(...)`"]
pub struct Envelope {
    adsr: [i32; 4],
    size: egui::Vec2,
}

impl Envelope {
    pub fn new(attack: i32, decay: i32, sustain: i32, release: i32) -> Self {
        Self {
            adsr: [attack, decay, sustain, release],
            size: vec2(480.0, 180.0),
        }
    }
    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.size = vec2(w, h);
        self
    }

    /// The five breakpoints in 0..=1 (x right, y up): start, peak, decay end, hold end, end.
    #[must_use]
    pub fn points(&self) -> [[f32; 2]; 5] {
        let [a, d, s, r] = self.adsr.map(|v| v.clamp(0, 127) as f32 / 127.0);
        let (seg, hold) = (0.27, 0.14);
        let x1 = a * seg;
        let x2 = x1 + d * seg;
        let x3 = x2 + hold;
        let x4 = x3 + r * seg;
        let k = 1.0 / x4.max(0.6);
        [
            [0.0, 0.0],
            [x1 * k, 1.0],
            [x2 * k, s],
            [x3 * k, s],
            [x4 * k, 0.0],
        ]
    }
}

impl Widget for Envelope {
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let (rect, resp) = ui.allocate_exact_size(self.size, Sense::hover());
        let plot = rect.shrink2(vec2(0.0, 2.0));
        let at = |q: [f32; 2]| {
            Pos2::new(
                plot.left() + q[0] * plot.width(),
                plot.bottom() - q[1] * plot.height(),
            )
        };
        let pts = self.points();
        let p = ui.painter();
        p.add(Shape::line(
            pts.iter().copied().map(at).collect(),
            Stroke::new(1.5_f32, skin.ink),
        ));
        for q in &pts[1..4] {
            p.circle_filled(at(*q), 3.5, skin.ink);
        }
        resp
    }
}

/// A dotted-grid plot whose breakpoints you drag (an envelope you edit by its corners).
/// `line` and `nodes` are `[x, y]` in 0..=1 with y up; the grid is [`DotGraph`]'s.
#[must_use = "show it with `.show(ui)`"]
pub struct NodeGraph<'a> {
    line: &'a [[f32; 2]],
    nodes: &'a [[f32; 2]],
    size: egui::Vec2,
    rows: usize,
    id_salt: Option<egui::Id>,
}

/// What [`NodeGraph::show`] returns.
pub struct NodeDrag {
    pub response: Response,
    /// The node dragged this frame and the pointer's point in the plot, clamped to 0..=1, y up.
    pub dragged: Option<(usize, [f32; 2])>,
}

impl<'a> NodeGraph<'a> {
    pub fn new(line: &'a [[f32; 2]], nodes: &'a [[f32; 2]]) -> Self {
        Self {
            line,
            nodes,
            size: vec2(480.0, 180.0),
            rows: 4,
            id_salt: None,
        }
    }
    /// Plot area size.
    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.size = vec2(w, h);
        self
    }
    /// Dot rows of the grid.
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows.max(2);
        self
    }
    pub fn id_salt(mut self, salt: impl std::hash::Hash) -> Self {
        self.id_salt = Some(egui::Id::new(salt));
        self
    }
    pub fn show(self, ui: &mut Ui) -> NodeDrag {
        let skin = Skin::current(ui.ctx());
        let (rect, resp) = ui.allocate_exact_size(self.size, Sense::hover());
        // The same plot inset as DotGraph, so the grid matches it at the same size.
        let plot = rect.shrink(8.0);
        let base = ui
            .id()
            .with(("zs-node-graph", self.id_salt.unwrap_or(egui::Id::NULL)));
        let at = |q: [f32; 2]| {
            Pos2::new(
                plot.left() + q[0].clamp(0.0, 1.0) * plot.width(),
                plot.bottom() - q[1].clamp(0.0, 1.0) * plot.height(),
            )
        };

        // Interact first (needs `&mut ui`), then paint from the same positions.
        let mut dragged = None;
        let mut nodes = Vec::with_capacity(self.nodes.len());
        for (i, &q) in self.nodes.iter().enumerate() {
            let hit = Rect::from_center_size(at(q), vec2(32.0, 32.0));
            let nr = ui.interact(hit, base.with(("node", i)), Sense::drag());
            if nr.dragged()
                && let Some(ptr) = ui.input(|s| s.pointer.interact_pos())
            {
                dragged = Some((
                    i,
                    [
                        ((ptr.x - plot.left()) / plot.width()).clamp(0.0, 1.0),
                        ((plot.bottom() - ptr.y) / plot.height()).clamp(0.0, 1.0),
                    ],
                ));
            }
            nodes.push((at(q), nr));
        }

        let p = ui.painter();
        paint_grid(p, plot, self.rows, &skin);
        if self.line.len() >= 2 {
            p.add(Shape::line(
                self.line.iter().copied().map(at).collect(),
                Stroke::new(1.5_f32, skin.ink),
            ));
        }
        for (pos, nr) in &nodes {
            if nr.dragged() {
                p.circle_filled(*pos, 6.0, skin.accent);
            } else if nr.hovered() {
                p.circle_filled(*pos, 5.5, skin.ink);
            } else {
                p.circle_filled(*pos, 4.5, skin.ink);
            }
        }

        NodeDrag {
            response: resp,
            dragged,
        }
    }
}
