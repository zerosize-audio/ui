//! A grid of step cells: levels, ties and bars, painted and edited by pointer and wheel.

use egui::{
    Color32, CornerRadius, Event, Painter, PointerButton, Pos2, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, pos2, vec2,
};

use crate::{Skin, entry, metrics};

/// Inset of a cell's content from the cell's edges, across and along.
const PAD_X: f32 = 3.0;
const PAD_Y: f32 = 4.0;
/// How far a [`Cell::Tie`] reaches into the cell before it.
const TIE_REACH: f32 = 3.0;
/// Height of a tie and of a bar's base tick.
const BASE_H: f32 = 2.0;
/// Shortest block a [`Cell::Fill`] draws.
const FILL_MIN: f32 = 4.0;
/// Radius of the dot an empty cell shows (1.6 px across).
const DOT_R: f32 = 0.8;
/// Share of a cell's colour kept past the end.
const PAST_END: f32 = 0.3;

/// What one cell of a [`StepGrid`] shows. Levels run `0.0..=1.0` up the cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cell {
    /// Nothing set: a dot.
    Empty,
    /// A bar along the cell's base that joins the cell before it.
    Tie,
    /// A block filled from the base to the level.
    Fill(f32),
    /// An outlined bar up to the level. `Bar(0.0)` draws a 2 px base tick.
    Bar(f32),
}

/// What a [`StepGrid`] reports for one frame, in the order it happened within the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridEvent {
    /// Every primary press without Alt, including both presses of a double-click.
    Press { row: usize, col: usize },
    /// Held after a press: each further cell the pointer path crosses, once per stroke, in
    /// path order.
    Paint { row: usize, col: usize },
    /// The wheel over a cell, once per frame it turned: `+1` up, `-1` down, however far it
    /// turned (as [`Knob`](crate::Knob) steps).
    Scroll { row: usize, col: usize, delta: i32 },
    /// Alt-click.
    Reset { row: usize, col: usize },
    /// Enter in the field a double-click opened, with the value `parse` read.
    Typed { row: usize, col: usize, value: i32 },
}

/// What [`StepGrid::show_at`] returns.
pub struct GridResponse {
    /// The whole grid's response.
    pub response: Response,
    /// This frame's events.
    pub events: Vec<GridEvent>,
    /// The cell under the pointer, if any.
    pub hovered: Option<(usize, usize)>,
}

/// A rows × columns grid of [`Cell`]s: a sequencer's steps, a pattern's notes. Rows run top to
/// bottom, row 0 on top; the grid is split evenly across the rect it is drawn in.
///
/// Gestures: press (and drag to paint), Alt-click resets, wheel steps, double-click types into
/// the cell (Enter sets, Escape cancels). The grid only reports them; the host decides what
/// they change.
///
/// # Examples
///
/// ```
/// # egui::__run_test_ui(|ui| {
/// use zerosize_ui::{Cell, GridEvent, StepGrid};
///
/// let cells = |r: usize, c: usize| if (r + c) % 3 == 0 { Cell::Fill(0.5) } else { Cell::Empty };
/// let grid = StepGrid::new(4, 8, &cells).beat(4).end(Some(6));
/// let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(320.0, 160.0));
/// let out = grid.show_at(ui, area);
/// for event in out.events {
///     if let GridEvent::Press { row, col } = event {
///         let _ = (row, col);
///     }
/// }
/// # });
/// ```
#[must_use = "draw it with `show_at`"]
pub struct StepGrid<'a> {
    rows: usize,
    cols: usize,
    cell: &'a dyn Fn(usize, usize) -> Cell,
    beat: usize,
    end: Option<usize>,
    marker: Option<usize>,
    text: Option<&'a dyn Fn(usize, usize) -> String>,
    parse: Option<RowReader<'a>>,
    id_salt: Option<egui::Id>,
}

/// Reads typed text in a row: the value it stands for, or `None`.
type RowReader<'a> = &'a dyn Fn(usize, &str) -> Option<i32>;

/// A paint stroke in progress: where the pointer was last frame and the cells it has reported.
#[derive(Clone)]
struct PaintStroke {
    last: Pos2,
    visited: Vec<(usize, usize)>,
}

impl<'a> StepGrid<'a> {
    /// `cell` gives the content of `(row, col)`.
    pub fn new(rows: usize, cols: usize, cell: &'a dyn Fn(usize, usize) -> Cell) -> Self {
        Self {
            rows,
            cols,
            cell,
            beat: 4,
            end: None,
            marker: None,
            text: None,
            parse: None,
            id_salt: None,
        }
    }
    /// A stronger rule every `every` columns; `0` draws none. Default 4.
    pub fn beat(mut self, every: usize) -> Self {
        self.beat = every;
        self
    }
    /// The columns from `cols` on are past the end: drawn dimmed, with a marker line at their
    /// start.
    pub fn end(mut self, cols: Option<usize>) -> Self {
        self.end = cols;
        self
    }
    /// Tints column `col` behind the cells, the full grid height, in the accent at 20 % alpha.
    /// `None` (the default) tints nothing; a column past the last draws nothing.
    pub fn marker(mut self, col: Option<usize>) -> Self {
        self.marker = col;
        self
    }
    /// The text a double-click opens the cell's field with.
    pub fn text(mut self, f: &'a dyn Fn(usize, usize) -> String) -> Self {
        self.text = Some(f);
        self
    }
    /// Read typed text in a row with `parse` (`row`, `text`) instead of as a plain integer.
    /// `None` from it keeps the field open, in danger.
    pub fn parse(mut self, f: RowReader<'a>) -> Self {
        self.parse = Some(f);
        self
    }
    /// Disambiguate grids that share a layout.
    pub fn id_salt(mut self, salt: impl std::hash::Hash) -> Self {
        self.id_salt = Some(egui::Id::new(salt));
        self
    }

    /// Draw the grid in `rect` without taking space in `ui`'s layout, like
    /// [`Knob::show_at`](crate::Knob::show_at).
    #[expect(
        clippy::too_many_lines,
        reason = "the gestures and the drawing share one geometry, kept together as Knob::draw is"
    )]
    pub fn show_at(self, ui: &mut Ui, rect: Rect) -> GridResponse {
        let skin = Skin::current(ui.ctx());
        let id = ui
            .id()
            .with(("zs-step-grid", self.id_salt.unwrap_or(egui::Id::NULL)));
        let resp = ui.interact(rect, id, Sense::click_and_drag());
        let ctx = ui.ctx().clone();
        let (rows, cols) = (self.rows, self.cols);
        let alt = ui.input(|i| i.modifiers.alt);
        let pos = ui.input(|i| i.pointer.interact_pos());
        let down = ui.input(|i| i.pointer.primary_down());
        let at = |p: Option<Pos2>| p.and_then(|p| cell_at(rect, rows, cols, p));
        let hovered = if resp.hovered() { at(pos) } else { None };
        let stroke_key = id.with("stroke");
        let typed_key = id.with("typed-cell");
        let pending_key = id.with("pending-open");
        let mut events = Vec::new();

        // A double-click opens its field one frame later: the host applies this frame's
        // events (the second press restores the cell) after the grid has been shown, so the
        // text read now would be stale.
        if let Some((r, c)) = ctx.data_mut(|d| d.remove_temp::<(usize, usize)>(pending_key)) {
            let text = self.text.map_or_else(String::new, |f| f(r, c));
            entry::open(&ctx, typed_field(id, r, c), text);
            ctx.data_mut(|d| d.insert_temp(typed_key, (r, c)));
        }

        // The cell whose field is open, if it still is.
        let typed = ctx
            .data(|d| d.get_temp::<(usize, usize)>(typed_key))
            .filter(|&(r, c)| entry::is_open(&ctx, typed_field(id, r, c)));
        if typed.is_none() {
            ctx.data_mut(|d| d.remove::<(usize, usize)>(typed_key));
        }

        // A press counts only where the grid's own layer is on top (a popup or a popover
        // covering the grid takes its presses), and not inside the open typed field.
        let free = {
            let (layer, field) = (ui.layer_id(), entry::field_rect(&ctx));
            let ctx = ctx.clone();
            move |p: Pos2| {
                ctx.layer_id_at(p) == Some(layer) && !field.is_some_and(|f| f.contains(p))
            }
        };
        if resp.clicked() && alt && pos.is_some_and(&free) {
            if let Some((row, col)) = at(pos) {
                events.push(GridEvent::Reset { row, col });
            }
        } else if !alt {
            // Every primary press this frame, from the events themselves: a press and release
            // in one frame (a trackpad tap) is still a press, and a move after it in the same
            // frame starts the stroke from where the press went down.
            let presses: Vec<Pos2> = ui.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed: true,
                            ..
                        } => Some(*pos),
                        _ => None,
                    })
                    .collect()
            });
            for origin in presses {
                if !free(origin) {
                    continue;
                }
                if let Some(cell) = cell_at(rect, rows, cols, origin) {
                    events.push(GridEvent::Press {
                        row: cell.0,
                        col: cell.1,
                    });
                    ctx.data_mut(|d| {
                        d.insert_temp(
                            stroke_key,
                            PaintStroke {
                                last: origin,
                                visited: vec![cell],
                            },
                        );
                    });
                }
            }
        }
        // Walk the path up to the pointer, also on the release frame, so the last segment of
        // a fast stroke is reported; the stroke ends with the release.
        if let Some(p) = pos
            && let Some(mut stroke) = ctx.data(|d| d.get_temp::<PaintStroke>(stroke_key))
        {
            let d = p - stroke.last;
            let steps = (d.length() / 2.0).ceil().max(1.0) as usize;
            for i in 1..=steps {
                let q = stroke.last + d * (i as f32 / steps as f32);
                if let Some(cell) = cell_at(rect, rows, cols, q)
                    && !stroke.visited.contains(&cell)
                {
                    stroke.visited.push(cell);
                    events.push(GridEvent::Paint {
                        row: cell.0,
                        col: cell.1,
                    });
                }
            }
            stroke.last = p;
            ctx.data_mut(|m| m.insert_temp(stroke_key, stroke));
        }
        if !down {
            ctx.data_mut(|d| d.remove::<PaintStroke>(stroke_key));
        }

        if resp.double_clicked()
            && !alt
            && pos.is_some_and(&free)
            && let Some((r, c)) = at(pos)
        {
            ctx.data_mut(|d| d.insert_temp(pending_key, (r, c)));
            ctx.request_repaint();
        }

        // The wheel steps the hovered cell; the smoothed scroll is swallowed so no parent moves.
        if resp.hovered() && typed.is_none() {
            let scroll = ui.input_mut(|i| {
                i.smooth_scroll_delta.y = 0.0;
                i.raw_scroll_delta.y
            });
            if scroll.abs() > 0.5
                && let Some((row, col)) = hovered
            {
                let delta = if scroll > 0.0 { 1 } else { -1 };
                events.push(GridEvent::Scroll { row, col, delta });
            }
        }

        // Drawing.
        let typing = ctx
            .data(|d| d.get_temp::<(usize, usize)>(typed_key))
            .filter(|&(r, c)| entry::is_open(&ctx, typed_field(id, r, c)));
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(metrics::RADIUS_LG), skin.well());
        let (cw, ch) = (
            rect.width() / cols.max(1) as f32,
            rect.height() / rows.max(1) as f32,
        );
        if let Some(c) = self.marker.filter(|&c| c < cols) {
            let left = rect.left() + c as f32 * cw;
            let column = Rect::from_min_max(pos2(left, rect.top()), pos2(left + cw, rect.bottom()));
            p.rect_filled(column, CornerRadius::ZERO, skin.accent.gamma_multiply(0.2));
        }
        for r in 1..rows {
            let y = rect.top() + r as f32 * ch;
            p.line_segment(
                [pos2(rect.left(), y), pos2(rect.right(), y)],
                Stroke::new(metrics::STROKE_HAIR, skin.line()),
            );
        }
        if self.beat > 0 {
            for c in (self.beat..cols).step_by(self.beat) {
                let x = rect.left() + c as f32 * cw;
                p.line_segment(
                    [pos2(x, rect.top()), pos2(x, rect.bottom())],
                    Stroke::new(metrics::STROKE_HAIR, skin.line_hi()),
                );
            }
        }
        for r in 0..rows {
            for c in 0..cols {
                let cell = cell_rect(rect, rows, cols, r, c);
                let past = self.end.is_some_and(|e| c >= e);
                let hot = is_hot((r, c), hovered, typing);
                let reach = if c > 0 { TIE_REACH } else { 0.0 };
                let fade = if past { PAST_END } else { 1.0 };
                draw_cell(p, &skin, cell, (self.cell)(r, c), hot, reach, fade);
            }
        }
        if let Some(n) = self.end.filter(|&n| n <= cols) {
            let x = rect.left() + n as f32 * cw;
            p.line_segment(
                [pos2(x, rect.top()), pos2(x, rect.bottom())],
                Stroke::new(BASE_H, skin.ink_2()),
            );
        }

        // The typed field, over its cell.
        if let Some((r, c)) = typing {
            let key = typed_field(id, r, c);
            let at = cell_rect(rect, rows, cols, r, c).expand2(vec2(4.0, 0.0));
            let parse = self.parse;
            let read = move |t: &str| match parse {
                Some(parse) => parse(r, t),
                None => t.trim().parse::<i32>().ok(),
            };
            if let Some(value) = entry::show(ui, key, at, &read) {
                events.push(GridEvent::Typed {
                    row: r,
                    col: c,
                    value,
                });
            }
            if !entry::is_open(&ctx, key) {
                ctx.data_mut(|d| d.remove::<(usize, usize)>(typed_key));
            }
        }

        GridResponse {
            response: resp,
            events,
            hovered,
        }
    }
}

/// Whether `cell` is drawn in accent: the typed cell while a field is open (no other cell
/// takes the hover accent then), else the hovered one.
fn is_hot(
    cell: (usize, usize),
    hovered: Option<(usize, usize)>,
    typing: Option<(usize, usize)>,
) -> bool {
    match typing {
        Some(t) => t == cell,
        None => hovered == Some(cell),
    }
}

/// The egui id of the typed field for cell `(r, c)` of the grid `id`.
fn typed_field(id: egui::Id, r: usize, c: usize) -> egui::Id {
    id.with(("typed", r, c))
}

/// The cell under `p` in a grid of `rows` × `cols` over `rect`, if `p` is inside it.
fn cell_at(rect: Rect, rows: usize, cols: usize, p: Pos2) -> Option<(usize, usize)> {
    if rows == 0 || cols == 0 || !rect.contains(p) {
        return None;
    }
    let c = ((p.x - rect.left()) / rect.width() * cols as f32).floor() as usize;
    let r = ((p.y - rect.top()) / rect.height() * rows as f32).floor() as usize;
    Some((r.min(rows - 1), c.min(cols - 1)))
}

/// The rect of cell `(r, c)`.
fn cell_rect(rect: Rect, rows: usize, cols: usize, r: usize, c: usize) -> Rect {
    let (cw, ch) = (rect.width() / cols as f32, rect.height() / rows as f32);
    Rect::from_min_size(rect.min + vec2(c as f32 * cw, r as f32 * ch), vec2(cw, ch))
}

/// Paint one cell: its content in ink (accent when `hot`), faded to `fade` past the end.
fn draw_cell(p: &Painter, skin: &Skin, cell: Rect, kind: Cell, hot: bool, reach: f32, fade: f32) {
    let tone = |c: Color32| c.gamma_multiply(fade);
    let inner = cell.shrink2(vec2(PAD_X, PAD_Y));
    let block = if hot { skin.accent } else { skin.ink };
    let outline = if hot { skin.accent } else { skin.ink_2() };
    match kind {
        Cell::Empty => {
            p.circle_filled(cell.center(), DOT_R, tone(skin.grid()));
            if hot {
                p.rect_stroke(
                    cell.shrink(2.0),
                    CornerRadius::same(metrics::RADIUS_SM),
                    Stroke::new(metrics::STROKE_HAIR, tone(outline)),
                    StrokeKind::Inside,
                );
            }
        }
        Cell::Tie => {
            let bar = Rect::from_min_max(
                pos2(cell.left() - reach, cell.bottom() - BASE_H),
                pos2(cell.right(), cell.bottom()),
            );
            p.rect_filled(bar, CornerRadius::ZERO, tone(outline));
        }
        Cell::Fill(level) => {
            let h = (level.clamp(0.0, 1.0) * inner.height())
                .max(FILL_MIN)
                .min(inner.height());
            let block_rect =
                Rect::from_min_max(pos2(inner.left(), inner.bottom() - h), inner.right_bottom());
            p.rect_filled(block_rect, CornerRadius::ZERO, tone(block));
        }
        Cell::Bar(level) if level <= 0.0 => {
            let tick = Rect::from_min_max(
                pos2(inner.left(), inner.bottom() - BASE_H),
                inner.right_bottom(),
            );
            p.rect_filled(tick, CornerRadius::ZERO, tone(outline));
        }
        Cell::Bar(level) => {
            let h = (level.clamp(0.0, 1.0) * inner.height()).min(inner.height());
            let bar =
                Rect::from_min_max(pos2(inner.left(), inner.bottom() - h), inner.right_bottom());
            p.rect_stroke(
                bar,
                CornerRadius::ZERO,
                Stroke::new(metrics::STROKE_RING, tone(outline)),
                StrokeKind::Inside,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::is_hot;

    #[test]
    fn only_the_typed_cell_is_accent_while_typing() {
        assert!(
            is_hot((1, 1), Some((1, 1)), None),
            "hover accents without a field"
        );
        assert!(
            is_hot((1, 1), None, Some((1, 1))),
            "the typed cell is accent"
        );
        assert!(
            !is_hot((2, 2), Some((2, 2)), Some((1, 1))),
            "no hover accent on another cell"
        );
        assert!(!is_hot((1, 1), None, None));
    }
}
