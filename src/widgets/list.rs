//! A popup list of choices: every value of a parameter in columns, over the page.

use egui::{Align2, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::{Skin, Type, metrics, text::paint_tracked, text::tracked_width};

/// Inner padding of a [`PopupList`] panel.
const PAD: f32 = 8.0;
/// Gap between the anchor and the panel.
const GAP: f32 = 8.0;
/// Room added to the widest item for its column.
const COLUMN_PAD: f32 = 28.0;
/// Inset of an item's text from its cell's left edge.
const TEXT_INSET: f32 = 10.0;

/// A list of choices on the foreground layer, in columns of [`rows`](Self::rows), under an
/// anchor (above it when there is no room below): a wave name's waves, a modulation
/// destination's targets, a filter model.
///
/// The current item is lifted and in accent, a hovered one lifted a little less. A click on
/// an item picks it; a pick, Escape or a click outside the panel and the anchor closes the
/// list. The panel takes every click inside it, so nothing under it reacts.
///
/// The panel is an egui [`Area`](egui::Area) on the foreground, so a widget that checks which
/// layer is on top (a [`StepGrid`](crate::StepGrid)) leaves its clicks alone. Like any area it
/// sizes itself unseen on the frame it first opens, and shows from the next.
///
/// The list does not remember whether it is open: keep that yourself, or use
/// [`PopupList::is_open`] / [`PopupList::set_open`] with the list's id.
/// [`Stepper::list`](crate::Stepper::list) wires one to a stepper.
///
/// # Examples
///
/// ```
/// # egui::__run_test_ui(|ui| {
/// use zerosize_ui::PopupList;
///
/// let id = egui::Id::unique("wave-list");
/// let waves = ["SAW", "TRI", "SQUARE"];
/// let anchor = egui::Rect::from_min_size(egui::pos2(40.0, 40.0), egui::vec2(60.0, 20.0));
/// if PopupList::is_open(ui.ctx(), id) {
///     let list = PopupList::new(id, &waves).current(Some(0)).show(ui, anchor);
///     if list.close {
///         PopupList::set_open(ui.ctx(), id, false);
///     }
/// }
/// # });
/// ```
#[must_use = "show it with `.show(ui, anchor)`"]
pub struct PopupList<'a, S: AsRef<str>> {
    id: Id,
    items: &'a [S],
    current: Option<usize>,
    rows: usize,
    row_h: f32,
    style: Type,
    within: Option<Rect>,
}

/// What [`PopupList::show`] reports.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListResponse {
    /// The item clicked this frame.
    pub picked: Option<usize>,
    /// The list should close: an item was picked, Escape pressed, or a click landed outside
    /// the panel and the anchor.
    pub close: bool,
    /// The panel's rect.
    pub rect: Rect,
}

impl PopupList<'static, &'static str> {
    /// Default rows per column.
    pub const ROWS: usize = 16;
    /// Default row height.
    pub const ROW_H: f32 = 26.0;

    /// Whether the list with `id` is open.
    #[must_use]
    pub fn is_open(ctx: &egui::Context, id: Id) -> bool {
        ctx.data(|d| d.get_temp::<bool>(open_slot(id)))
            .unwrap_or(false)
    }

    /// Open or close the list with `id`.
    pub fn set_open(ctx: &egui::Context, id: Id, open: bool) {
        ctx.data_mut(|d| d.insert_temp(open_slot(id), open));
    }
}

/// The egui temp memory slot of whether the list with `id` is open.
fn open_slot(id: Id) -> Id {
    id.with("zs-list-open")
}

impl<'a, S: AsRef<str>> PopupList<'a, S> {
    /// A list of `items`; `id` tells lists apart and keeps their open state.
    pub fn new(id: Id, items: &'a [S]) -> Self {
        Self {
            id,
            items,
            current: None,
            rows: PopupList::ROWS,
            row_h: PopupList::ROW_H,
            style: Type::VALUE_SM,
            within: None,
        }
    }
    /// The item chosen now: lifted, in accent.
    pub fn current(mut self, i: Option<usize>) -> Self {
        self.current = i;
        self
    }
    /// Rows per column (default [`PopupList::ROWS`]); more items start another column.
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows.max(1);
        self
    }
    /// Row height (default [`PopupList::ROW_H`]).
    pub fn row_height(mut self, h: f32) -> Self {
        self.row_h = h;
        self
    }
    /// Text style of the items (default [`Type::VALUE_SM`]).
    pub fn style(mut self, style: Type) -> Self {
        self.style = style;
        self
    }
    /// Keep the panel inside `bounds` (default: the screen less 20 points on every side).
    pub fn within(mut self, bounds: Rect) -> Self {
        self.within = Some(bounds);
        self
    }

    /// The panel's size for these items.
    fn size(&self, ui: &Ui) -> egui::Vec2 {
        let cols = self.items.len().div_ceil(self.rows).max(1);
        let rows = self.rows.min(self.items.len()).max(1);
        let col_w = self.column_width(ui);
        vec2(
            cols as f32 * col_w + 2.0 * PAD,
            rows as f32 * self.row_h + 2.0 * PAD,
        )
    }

    fn column_width(&self, ui: &Ui) -> f32 {
        self.items
            .iter()
            .map(|t| tracked_width(ui.painter(), self.style, t.as_ref()))
            .fold(0.0, f32::max)
            + COLUMN_PAD
    }

    /// Draw the list under `anchor` (the value that opened it), above it when there is no
    /// room below, kept inside the bounds.
    pub fn show(self, ui: &mut Ui, anchor: Rect) -> ListResponse {
        let skin = Skin::current(ui.ctx());
        let bounds = self
            .within
            .unwrap_or_else(|| ui.ctx().content_rect().shrink(20.0));
        let size = self.size(ui);
        let col_w = self.column_width(ui);
        let mut min = pos2(anchor.min.x - PAD, anchor.max.y + GAP);
        min.x = min.x.min(bounds.right() - size.x).max(bounds.left());
        if min.y + size.y > bounds.bottom() {
            min.y = (anchor.min.y - GAP - size.y).max(bounds.top());
        }
        let panel = Rect::from_min_size(min, size);
        // An area on the foreground: egui hit-tests areas, so a widget underneath that checks
        // which layer is on top (a step grid) leaves the list's clicks alone.
        let area = egui::Area::new(self.id.with("zs-list-area"))
            .order(egui::Order::Foreground)
            .fixed_pos(min)
            .constrain(false)
            .movable(false)
            .fade_in(false);
        let picked = area
            .show(ui.ctx(), |list| {
                // The panel takes clicks, so none reach the page underneath.
                let _ = list.allocate_rect(panel, Sense::click());
                let p = list.painter();
                p.rect(
                    panel,
                    CornerRadius::same(metrics::RADIUS_LG),
                    skin.ground,
                    Stroke::new(1.0_f32, skin.line_hi()),
                    StrokeKind::Inside,
                );
                let mut picked = None;
                for (k, text) in self.items.iter().enumerate() {
                    let (col, row) = (k / self.rows, k % self.rows);
                    let cell = Rect::from_min_size(
                        Pos2::new(
                            panel.min.x + PAD + col as f32 * col_w,
                            panel.min.y + PAD + row as f32 * self.row_h,
                        ),
                        vec2(col_w - 4.0, self.row_h),
                    );
                    let r = list.interact(cell, self.id.with(("zs-list-item", k)), Sense::click());
                    let chosen = self.current == Some(k);
                    if chosen {
                        p.rect_filled(cell, CornerRadius::same(metrics::RADIUS_MD), skin.press());
                    } else if r.hovered() {
                        p.rect_filled(cell, CornerRadius::same(metrics::RADIUS_MD), skin.field());
                    }
                    paint_tracked(
                        p,
                        Pos2::new(cell.min.x + TEXT_INSET, cell.center().y),
                        Align2::LEFT_CENTER,
                        text.as_ref(),
                        self.style,
                        if chosen { skin.accent } else { skin.ink },
                    );
                    if r.clicked() {
                        picked = Some(k);
                    }
                }
                picked
            })
            .inner;
        let escape = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let outside = ui.input(|i| {
            i.pointer.any_click()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|q| !panel.contains(q) && !anchor.contains(q))
        });
        ListResponse {
            picked,
            close: picked.is_some() || escape || outside,
            rect: panel,
        }
    }
}
