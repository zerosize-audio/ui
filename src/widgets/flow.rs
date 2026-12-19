use egui::{Align2, Pos2, Rect, Response, Sense, Stroke, Ui, Widget, vec2};

use crate::{Skin, Type, metrics, text::paint_tracked, text::tracked_width};

/// What a [`Node`]'s dot says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NodeState {
    /// Accent dot: the block is running.
    #[default]
    On,
    /// Grid-coloured dot: present but silent.
    Off,
    /// Dimmed ring, no dot, dimmed text: bypassed or not in this patch.
    Bypass,
}

/// Where a [`Node`]'s text goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NodeLayout {
    /// Text right of the ring (oscillator lists).
    #[default]
    Row,
    /// Text under the ring, centred (signal-chain nodes).
    Column,
}

/// A block in the signal flow: a 56 px ring filled with ground, a 12 px dot, a tracked name
/// and a sub-line with its key setting. Clickable (open the block's page).
#[must_use = "add it with `ui.add(...)`"]
pub struct Node<'a> {
    name: &'a str,
    sub: &'a str,
    state: NodeState,
    layout: NodeLayout,
}

impl<'a> Node<'a> {
    pub fn new(name: &'a str) -> Self {
        Self {
            name,
            sub: "",
            state: NodeState::On,
            layout: NodeLayout::Row,
        }
    }
    /// The second line: the block's key setting (SAW · 60).
    pub fn detail(mut self, detail: &'a str) -> Self {
        self.sub = detail;
        self
    }
    pub fn state(mut self, state: NodeState) -> Self {
        self.state = state;
        self
    }
    pub fn layout(mut self, layout: NodeLayout) -> Self {
        self.layout = layout;
        self
    }

    fn text_width(&self, ui: &Ui) -> f32 {
        tracked_width(ui.painter(), Type::TAB, self.name).max(tracked_width(
            ui.painter(),
            Type::SUBLABEL,
            self.sub,
        ))
    }

    /// Paint at ring centre `c` (no allocation); used by [`signal_chain`].
    fn paint(&self, ui: &Ui, c: Pos2, hovered: bool) {
        let skin = Skin::current(ui.ctx());
        let p = ui.painter();
        let r = metrics::NODE_D / 2.0;
        let bypass = self.state == NodeState::Bypass;
        p.circle_filled(c, r, skin.ground);
        p.circle_stroke(
            c,
            r,
            Stroke::new(
                metrics::STROKE_NODE,
                if bypass { skin.line_hi() } else { skin.ink },
            ),
        );
        let dot = match self.state {
            NodeState::On => Some(skin.accent),
            NodeState::Off => Some(skin.grid()),
            NodeState::Bypass => None,
        };
        if let Some(col) = dot {
            p.circle_filled(c, metrics::NODE_DOT / 2.0, col);
        }
        let (name_col, sub_col) = if bypass {
            (skin.ink_off(), skin.ink_off())
        } else {
            (skin.ink, if hovered { skin.ink_2() } else { skin.ink_3() })
        };
        match self.layout {
            NodeLayout::Row => {
                let x = c.x + r + 18.0;
                let (ny, sy) = if self.sub.is_empty() {
                    (c.y, 0.0)
                } else {
                    (c.y - 11.0, c.y + 12.0)
                };
                paint_tracked(
                    p,
                    Pos2::new(x, ny),
                    Align2::LEFT_CENTER,
                    self.name,
                    Type::TAB,
                    name_col,
                );
                if !self.sub.is_empty() {
                    paint_tracked(
                        p,
                        Pos2::new(x, sy),
                        Align2::LEFT_CENTER,
                        self.sub,
                        Type::SUBLABEL,
                        sub_col,
                    );
                }
            }
            NodeLayout::Column => {
                let y = c.y + r + 14.0;
                paint_tracked(
                    p,
                    Pos2::new(c.x, y),
                    Align2::CENTER_TOP,
                    self.name,
                    Type::TAB,
                    name_col,
                );
                if !self.sub.is_empty() {
                    paint_tracked(
                        p,
                        Pos2::new(c.x, y + Type::TAB.size + 10.0),
                        Align2::CENTER_TOP,
                        self.sub,
                        Type::SUBLABEL,
                        sub_col,
                    );
                }
            }
        }
    }

    fn column_height(&self) -> f32 {
        metrics::NODE_D
            + 14.0
            + Type::TAB.size
            + if self.sub.is_empty() {
                0.0
            } else {
                10.0 + Type::SUBLABEL.size
            }
    }
}

impl Widget for Node<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let tw = self.text_width(ui);
        let size = match self.layout {
            NodeLayout::Row => vec2(metrics::NODE_D + 18.0 + tw, metrics::NODE_D),
            NodeLayout::Column => vec2(metrics::NODE_D.max(tw), self.column_height()),
        };
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        let c = match self.layout {
            NodeLayout::Row => Pos2::new(rect.left() + metrics::NODE_D / 2.0, rect.center().y),
            NodeLayout::Column => Pos2::new(rect.center().x, rect.top() + metrics::NODE_D / 2.0),
        };
        self.paint(ui, c, resp.hovered());
        resp
    }
}

/// A row of column [`Node`]s threaded on a 1 px wire through their centres, spread over the
/// available width (first and last flush with the edges). Returns the index clicked.
pub fn signal_chain(ui: &mut Ui, nodes: &[Node<'_>]) -> Option<usize> {
    let skin = Skin::current(ui.ctx());
    let h = nodes.iter().map(Node::column_height).fold(0.0, f32::max);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    let half = |n: &Node<'_>| (metrics::NODE_D.max(n.text_width(ui))) / 2.0;
    let (first, last) = (
        nodes.first().map_or(0.0, half),
        nodes.last().map_or(0.0, half),
    );
    let y = rect.top() + metrics::NODE_D / 2.0;
    ui.painter()
        .hline(rect.x_range(), y, Stroke::new(1.0_f32, skin.line_hi()));
    let span = rect.width() - first - last;
    let mut clicked = None;
    for (i, n) in nodes.iter().enumerate() {
        let t = if nodes.len() > 1 {
            i as f32 / (nodes.len() - 1) as f32
        } else {
            0.5
        };
        let c = Pos2::new(rect.left() + first + span * t, y);
        let hit = Rect::from_center_size(c, egui::Vec2::splat(metrics::NODE_D));
        let r = ui.interact(hit, resp.id.with(i), Sense::click());
        if r.clicked() {
            clicked = Some(i);
        }
        n.paint(ui, c, r.hovered());
    }
    clicked
}
