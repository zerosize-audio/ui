//! Status boxes and read-only memory: what a page reports rather than what it edits.

use egui::{
    Align2, Color32, CornerRadius, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, vec2,
};

use crate::{Button, Skin, Type, metrics, text::paint_tracked};

/// Inset of a [`Notice`]'s content from its edges.
const NOTICE_PAD: f32 = 14.0;
/// The DISMISS button of an error [`Notice`].
const DISMISS_W: f32 = 90.0;
const DISMISS_H: f32 = 28.0;

/// What a [`Notice`] reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NoticeKind {
    Error,
    Busy,
}

/// A status line across a panel: an error to read and dismiss, or work in progress.
///
/// - [`error`](Self::error): a `danger` wash and outline, the message wrapped in mono 12 ink,
///   and a DISMISS button at the top right.
/// - [`busy`](Self::busy): the [`spinner`](crate::spinner) and a tracked caption (WORKING...).
///   It asks for repaints while shown.
///
/// The box takes the available width (or [`width`](Self::width)) and grows to fit the
/// message, at least 48 px.
///
/// # Examples
///
/// ```
/// # egui::__run_test_ui(|ui| {
/// let mut error = Some(String::from("loop.wav: not an audio file"));
/// if let Some(msg) = &error {
///     if zerosize_ui::Notice::error(msg).show(ui).dismissed {
///         error = None;
///     }
/// } else {
///     zerosize_ui::Notice::busy("WORKING...").show(ui);
/// }
/// # });
/// ```
#[must_use = "show it with `.show(ui)`"]
pub struct Notice<'a> {
    text: &'a str,
    kind: NoticeKind,
    width: Option<f32>,
}

/// What [`Notice::show`] reports.
pub struct NoticeResponse {
    /// The whole box.
    pub response: Response,
    /// DISMISS was clicked this frame.
    pub dismissed: bool,
}

impl<'a> Notice<'a> {
    /// An error with a DISMISS button.
    pub fn error(text: &'a str) -> Self {
        Self {
            text,
            kind: NoticeKind::Error,
            width: None,
        }
    }
    /// Work in progress: the spinner and `caption`.
    pub fn busy(caption: &'a str) -> Self {
        Self {
            text: caption,
            kind: NoticeKind::Busy,
            width: None,
        }
    }
    /// Fixed width; the available width otherwise.
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }

    pub fn show(self, ui: &mut Ui) -> NoticeResponse {
        let skin = Skin::current(ui.ctx());
        let w = self.width.unwrap_or_else(|| ui.available_width());
        match self.kind {
            NoticeKind::Busy => {
                let (rect, response) =
                    ui.allocate_exact_size(vec2(w, metrics::ROW_H), Sense::hover());
                let time = ui.input(|i| i.time);
                crate::spinner(
                    ui.painter(),
                    Pos2::new(rect.left() + 10.0, rect.center().y),
                    7.0,
                    time,
                );
                paint_tracked(
                    ui.painter(),
                    Pos2::new(rect.left() + 28.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    self.text,
                    Type::CAPTION,
                    skin.ink_2(),
                );
                ui.ctx().request_repaint();
                NoticeResponse {
                    response,
                    dismissed: false,
                }
            }
            NoticeKind::Error => {
                let font = crate::text::resolve_in(ui.ctx(), crate::text::mono(12.0));
                let wrap = (w - 3.0 * NOTICE_PAD - DISMISS_W).max(40.0);
                let mut job = egui::text::LayoutJob::single_section(
                    self.text.to_owned(),
                    egui::TextFormat {
                        font_id: font,
                        color: skin.ink,
                        line_height: Some(18.0),
                        ..Default::default()
                    },
                );
                job.wrap.max_width = wrap;
                let galley = ui.fonts(|f| f.layout_job(job));
                let h = (galley.size().y + 2.0 * 12.0).max(48.0);
                let (rect, response) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
                let p = ui.painter();
                let radius = CornerRadius::same(metrics::RADIUS_MD);
                p.rect_filled(rect, radius, with_alpha(skin.danger, 18));
                p.rect_stroke(
                    rect,
                    radius,
                    Stroke::new(1.0_f32, with_alpha(skin.danger, 120)),
                    StrokeKind::Inside,
                );
                p.with_clip_rect(rect.shrink(1.0)).galley(
                    rect.min + vec2(NOTICE_PAD, 12.0),
                    galley,
                    skin.ink,
                );
                let button = Rect::from_min_size(
                    Pos2::new(rect.right() - NOTICE_PAD - DISMISS_W, rect.top() + 10.0),
                    vec2(DISMISS_W, DISMISS_H),
                );
                let dismissed = ui
                    .put(
                        button,
                        Button::new("DISMISS").width(DISMISS_W).height(DISMISS_H),
                    )
                    .clicked();
                NoticeResponse {
                    response,
                    dismissed,
                }
            }
        }
    }
}

fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// A read-only grid of numbered memory cells, read along the rows: a sequencer's step memory,
/// a list of stored slots. Each cell shows its number (from 1) small in its top-left corner
/// and its value in the middle.
///
/// Cells from [`len`](Self::len) on are unused: a `line` outline and dim text. The
/// [`current`](Self::current) cell (the last step written, the slot playing) is outlined and
/// its value drawn in accent, and washed in accent while [`live`](Self::live). With no cell
/// used, [`empty`](Self::empty) is written over the grid.
///
/// The grid sits in a recessed well and splits the rect it is drawn in evenly.
///
/// # Examples
///
/// ```
/// # egui::__run_test_ui(|ui| {
/// let steps = [3u8, 1, 4, 1, 5, 9, 2, 6];
/// let value = |i: usize| steps.get(i).map_or(String::new(), u8::to_string);
/// let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(400.0, 100.0));
/// zerosize_ui::MemoryGrid::new(16, 8, &value)
///     .len(6)
///     .current(Some(5))
///     .live(true)
///     .show_at(ui, area);
/// # });
/// ```
#[must_use = "draw it with `show_at`"]
pub struct MemoryGrid<'a> {
    count: usize,
    cols: usize,
    value: &'a dyn Fn(usize) -> String,
    len: usize,
    current: Option<usize>,
    live: bool,
    empty: &'a str,
}

/// Inset of the cells from the well's edge, and the gap between cells.
const WELL_PAD: f32 = 14.0;
const CELL_GAP: f32 = 6.0;

impl<'a> MemoryGrid<'a> {
    /// `count` cells, `cols` to a row; `value` gives the text of cell `i`.
    pub fn new(count: usize, cols: usize, value: &'a dyn Fn(usize) -> String) -> Self {
        Self {
            count,
            cols: cols.max(1),
            value,
            len: count,
            current: None,
            live: false,
            empty: "EMPTY",
        }
    }
    /// How many cells, from the first, are in use (default: all).
    pub fn len(mut self, len: usize) -> Self {
        self.len = len;
        self
    }
    /// The cell marked in accent.
    pub fn current(mut self, i: Option<usize>) -> Self {
        self.current = i;
        self
    }
    /// Wash the current cell: the memory is being written or played.
    pub fn live(mut self, live: bool) -> Self {
        self.live = live;
        self
    }
    /// Text over the grid while no cell is used (default EMPTY; `""` for none).
    pub fn empty(mut self, text: &'a str) -> Self {
        self.empty = text;
        self
    }

    /// The rect of cell `i` when the grid is drawn in `rect`.
    #[must_use]
    pub fn cell_rect(&self, rect: Rect, i: usize) -> Rect {
        let rows = self.count.div_ceil(self.cols).max(1);
        let inner = rect.shrink(WELL_PAD);
        let cw = (inner.width() - CELL_GAP * (self.cols - 1) as f32) / self.cols as f32;
        let ch = (inner.height() - CELL_GAP * (rows - 1) as f32) / rows as f32;
        let (row, col) = (i / self.cols, i % self.cols);
        Rect::from_min_size(
            Pos2::new(
                inner.left() + col as f32 * (cw + CELL_GAP),
                inner.top() + row as f32 * (ch + CELL_GAP),
            ),
            vec2(cw, ch),
        )
    }

    /// Draw the grid over `rect`.
    pub fn show_at(self, ui: &mut Ui, rect: Rect) -> Response {
        let skin = Skin::current(ui.ctx());
        let response = ui.allocate_rect(rect, Sense::hover());
        let p = ui.painter();
        let radius = CornerRadius::same(metrics::RADIUS_LG);
        p.rect_filled(rect, radius, skin.well());
        p.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0_f32, skin.line()),
            StrokeKind::Inside,
        );
        let cell_radius = CornerRadius::same(metrics::RADIUS_MD);
        let len = self.len.min(self.count);
        for i in 0..self.count {
            let cell = self.cell_rect(rect, i);
            let used = i < len;
            let current = self.current == Some(i);
            let border = if current {
                skin.accent
            } else if used {
                skin.line_hi()
            } else {
                skin.line()
            };
            if current && self.live {
                p.rect_filled(cell, cell_radius, with_alpha(skin.accent, 28));
            }
            p.rect_stroke(
                cell,
                cell_radius,
                Stroke::new(1.0_f32, border),
                StrokeKind::Inside,
            );
            paint_tracked(
                p,
                cell.left_top() + vec2(6.0, 5.0),
                Align2::LEFT_TOP,
                &format!("{:03}", i + 1),
                Type::SUBLABEL.sized(9.0),
                skin.ink_off(),
            );
            let color = if current {
                skin.accent
            } else if used {
                skin.ink
            } else {
                skin.ink_off()
            };
            paint_tracked(
                p,
                cell.center() + vec2(0.0, 5.0),
                Align2::CENTER_CENTER,
                &(self.value)(i),
                Type::READOUT.sized(16.0),
                color,
            );
        }
        if len == 0 && !self.empty.is_empty() {
            p.rect_filled(rect.shrink(1.0), radius, with_alpha(skin.well(), 190));
            paint_tracked(
                p,
                rect.center(),
                Align2::CENTER_CENTER,
                self.empty,
                Type::TAB.sized(18.0),
                skin.ink_2(),
            );
        }
        response
    }
}
