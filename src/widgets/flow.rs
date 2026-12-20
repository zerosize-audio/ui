use egui::{Align2, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, Widget, vec2};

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
        self.paint_as(ui, c, hovered, self.layout);
    }

    /// Paint at ring centre `c` with its text laid out as `layout`.
    fn paint_as(&self, ui: &Ui, c: Pos2, hovered: bool, layout: NodeLayout) {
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
        match layout {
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

/// A signal chain with more to it than one row: source nodes in a grid at its left, feeding
/// the wire (four oscillators in 2 × 2 into a filter), and the chain's nodes at a fixed
/// spacing. Without sources or spacing it lays out as [`signal_chain`] does.
///
/// The wire runs from the first node's centre (the first source column's, with sources) to
/// the last chain node's; source rows sit evenly about it.
///
/// # Examples
///
/// ```
/// # egui::__run_test_ui(|ui| {
/// use zerosize_ui::{Node, NodeLayout, SignalChain};
/// let oscs = ["OSC 1", "OSC 2", "OSC 3", "OSC 4"].map(|n| Node::new(n).layout(NodeLayout::Row));
/// let chain = ["FILTER", "VCA", "OUT"].map(|n| Node::new(n).layout(NodeLayout::Column));
/// let clicked = SignalChain::new(&chain).sources(&oscs, 2).spacing(130.0).show(ui);
/// # let _ = clicked;
/// # });
/// ```
#[must_use = "show it with `.show(ui)`"]
pub struct SignalChain<'a> {
    nodes: &'a [Node<'a>],
    sources: &'a [Node<'a>],
    columns: usize,
    source_step: Vec2,
    spacing: Option<f32>,
}

/// What [`SignalChain::show`] reports: the node clicked this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChainHit {
    /// A source node, by index.
    Source(usize),
    /// A chain node, by index.
    Node(usize),
}

impl<'a> SignalChain<'a> {
    /// The chain's nodes, drawn as [`NodeLayout::Column`] nodes on the wire.
    pub fn new(nodes: &'a [Node<'a>]) -> Self {
        Self {
            nodes,
            sources: &[],
            columns: 1,
            source_step: vec2(250.0, 100.0),
            spacing: None,
        }
    }
    /// Source nodes left of the chain, `columns` across, row by row (drawn as
    /// [`NodeLayout::Row`] nodes: text right of the ring).
    pub fn sources(mut self, sources: &'a [Node<'a>], columns: usize) -> Self {
        self.sources = sources;
        self.columns = columns.max(1);
        self
    }
    /// Centre-to-centre distance of the source columns and rows (default 250 × 100).
    pub fn source_step(mut self, x: f32, y: f32) -> Self {
        self.source_step = vec2(x, y);
        self
    }
    /// Centre-to-centre distance of the chain's nodes; the last sits flush with the right
    /// edge. Without it the chain spreads over the width right of the sources.
    pub fn spacing(mut self, step: f32) -> Self {
        self.spacing = Some(step);
        self
    }

    /// Draw across the available width. Returns the node clicked.
    pub fn show(self, ui: &mut Ui) -> Option<ChainHit> {
        let skin = Skin::current(ui.ctx());
        let rows = self.sources.len().div_ceil(self.columns);
        let grid_h = if rows == 0 {
            0.0
        } else {
            (rows - 1) as f32 * self.source_step.y + metrics::NODE_D
        };
        let chain_h = self
            .nodes
            .iter()
            .map(Node::column_height)
            .fold(0.0, f32::max);
        // The wire is half a node below the chain's top, and the grid is centred on it.
        let wire = (grid_h / 2.0).max(metrics::NODE_D / 2.0);
        let h = (wire - metrics::NODE_D / 2.0 + chain_h).max(grid_h);
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
        let y = rect.top() + wire;
        let r = metrics::NODE_D / 2.0;

        // Source centres: columns from the left edge, rows about the wire.
        let cols = self.columns.min(self.sources.len().max(1));
        let source_at = |i: usize| {
            let (c, row) = (i % self.columns, i / self.columns);
            Pos2::new(
                rect.left() + r + c as f32 * self.source_step.x,
                y + (row as f32 - (rows as f32 - 1.0) / 2.0) * self.source_step.y,
            )
        };
        let sources_right = if self.sources.is_empty() {
            rect.left()
        } else {
            let last = rect.left() + r + (cols - 1) as f32 * self.source_step.x;
            let text = self
                .sources
                .iter()
                .map(|n| n.text_width(ui))
                .fold(0.0, f32::max);
            last + r + 18.0 + text + metrics::SPACE_6
        };
        let half = |n: &Node<'_>| (metrics::NODE_D.max(n.text_width(ui))) / 2.0;
        let n = self.nodes.len();
        let chain_at: Vec<f32> = if let Some(step) = self.spacing {
            (0..n)
                .map(|i| rect.right() - r - (n - 1 - i) as f32 * step)
                .collect()
        } else {
            let first = self.nodes.first().map_or(0.0, half);
            let last = self.nodes.last().map_or(0.0, half);
            let span = rect.right() - sources_right - first - last;
            (0..n)
                .map(|i| {
                    let t = if n > 1 {
                        i as f32 / (n - 1) as f32
                    } else {
                        0.5
                    };
                    sources_right + first + span * t
                })
                .collect()
        };
        let from = if self.sources.is_empty() {
            chain_at.first().copied().unwrap_or(rect.left())
        } else {
            source_at(0).x
        };
        let to = chain_at.last().copied().unwrap_or(rect.right());
        ui.painter()
            .hline(from..=to, y, Stroke::new(1.0_f32, skin.line_hi()));

        let mut clicked = None;
        for (i, node) in self.sources.iter().enumerate() {
            let c = source_at(i);
            let hit = Rect::from_min_size(
                Pos2::new(c.x - r, c.y - r),
                vec2(
                    metrics::NODE_D + 18.0 + node.text_width(ui),
                    metrics::NODE_D,
                ),
            );
            let a = ui.interact(hit, resp.id.with(("source", i)), Sense::click());
            if a.clicked() {
                clicked = Some(ChainHit::Source(i));
            }
            node.paint_as(ui, c, a.hovered(), NodeLayout::Row);
        }
        for (i, (node, x)) in self.nodes.iter().zip(&chain_at).enumerate() {
            let c = Pos2::new(*x, y);
            // The ring and the text under it, as a column node takes on its own.
            let w = metrics::NODE_D.max(node.text_width(ui));
            let hit = Rect::from_min_size(
                Pos2::new(c.x - w / 2.0, c.y - r),
                vec2(w, node.column_height()),
            );
            let a = ui.interact(hit, resp.id.with(("node", i)), Sense::click());
            if a.clicked() {
                clicked = Some(ChainHit::Node(i));
            }
            node.paint_as(ui, c, a.hovered(), NodeLayout::Column);
        }
        clicked
    }
}
