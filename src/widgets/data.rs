//! Settings and data controls: boxed switches, number fields, list rows, links, notes and
//! the page / setup switch of the header.

use std::ops::RangeInclusive;

use egui::{
    Align2, CornerRadius, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, Widget, vec2,
};

use crate::{Icon, Skin, Type, entry, metrics, text::paint_tracked, text::tracked_width};

/// A boxed row of choices (SYNC: HOST | INTERNAL): one outline, hairline separators, the
/// chosen cell lifted and its label in accent. For settings rows; page-level choices use
/// [`Segment`](crate::Segment).
#[must_use = "add it with `ui.add(...)`"]
pub struct Switch<'a, S: AsRef<str>> {
    options: &'a [S],
    selected: &'a mut usize,
    size: Vec2,
}

impl<'a, S: AsRef<str>> Switch<'a, S> {
    pub fn new(selected: &'a mut usize, options: &'a [S]) -> Self {
        Self {
            options,
            selected,
            size: vec2(220.0, metrics::ROW_H),
        }
    }
    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.size = vec2(w, h);
        self
    }
}

impl<S: AsRef<str>> Widget for Switch<'_, S> {
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let (rect, mut resp) = ui.allocate_exact_size(self.size, Sense::hover());
        let p = ui.painter().clone();
        let r = CornerRadius::same(metrics::RADIUS_MD);
        p.rect_stroke(
            rect,
            r,
            Stroke::new(1.0_f32, skin.line_hi()),
            StrokeKind::Inside,
        );
        let n = self.options.len().max(1);
        let w = rect.width() / n as f32;
        for (i, o) in self.options.iter().enumerate() {
            let cell = Rect::from_min_size(
                Pos2::new(rect.left() + w * i as f32, rect.top()),
                vec2(w, rect.height()),
            );
            let c = ui
                .interact(cell, resp.id.with(i), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if c.clicked() && *self.selected != i {
                *self.selected = i;
                resp.mark_changed();
            }
            let on = *self.selected == i;
            if on {
                p.rect_filled(
                    cell.shrink(1.0),
                    CornerRadius::same(metrics::RADIUS_SM),
                    skin.press(),
                );
            } else if c.hovered() {
                p.rect_filled(
                    cell.shrink(1.0),
                    CornerRadius::same(metrics::RADIUS_SM),
                    skin.field(),
                );
            }
            if i > 0 {
                p.vline(
                    cell.left(),
                    (cell.top() + 6.0)..=(cell.bottom() - 6.0),
                    Stroke::new(1.0_f32, skin.line_hi()),
                );
            }
            let col = if on {
                skin.accent
            } else if c.hovered() {
                skin.ink
            } else {
                skin.ink_2()
            };
            paint_tracked(
                &p,
                cell.center(),
                Align2::CENTER_CENTER,
                o.as_ref(),
                Type::CAPTION.sized(12.0),
                col,
            );
        }
        resp
    }
}

/// A boxed integer field (pad notes, CC numbers, seeds): drag ↕ or → (Shift fine), wheel ±1,
/// Alt-click resets, double-click types, like every continuous control. The outline turns
/// accent while dragged or when [`highlight`](Self::highlight)ed (listening for MIDI learn).
#[must_use = "add it with `ui.add(...)`"]
pub struct NumberField<'a> {
    value: &'a mut i32,
    range: RangeInclusive<i32>,
    default: i32,
    format: Option<&'a dyn Fn(i32) -> String>,
    highlight: bool,
    size: Vec2,
    id_salt: egui::Id,
    parse: Option<entry::Reader<'a>>,
}

impl<'a> NumberField<'a> {
    /// `id_salt` tells fields apart (a row index, a parameter name).
    pub fn new(
        value: &'a mut i32,
        range: RangeInclusive<i32>,
        id_salt: impl std::hash::Hash,
    ) -> Self {
        let default = *range.start();
        Self {
            value,
            range,
            default,
            format: None,
            highlight: false,
            size: vec2(80.0, metrics::ROW_H),
            id_salt: egui::Id::new(id_salt),
            parse: None,
        }
    }
    pub fn default(mut self, v: i32) -> Self {
        self.default = v;
        self
    }
    /// Show the value as text (`36  C1`). Typed entry reads it back.
    pub fn format(mut self, f: &'a dyn Fn(i32) -> String) -> Self {
        self.format = Some(f);
        self
    }
    pub fn highlight(mut self, on: bool) -> Self {
        self.highlight = on;
        self
    }
    /// Read typed text with `parse` instead of as a number, so typing reads as the plugin's
    /// parameters read everywhere else (a note name, `C4`). `None` from it keeps the field open,
    /// in danger. The value it returns is clamped to the range.
    pub fn parse(mut self, parse: entry::Reader<'a>) -> Self {
        self.parse = Some(parse);
        self
    }
    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.size = vec2(w, h);
        self
    }
}

impl Widget for NumberField<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let id = ui.id().with(("zs-number", self.id_salt));
        let (rect, _) = ui.allocate_exact_size(self.size, Sense::hover());
        let mut resp = ui
            .interact(rect, id, Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::ResizeVertical);
        let key = id.with("typed");
        let plain = |v: i32| v.to_string();
        let fmt: &dyn Fn(i32) -> String = self.format.unwrap_or(&plain);
        let before = *self.value;
        let alt = ui.input(|i| i.modifiers.alt);
        if resp.clicked() && alt {
            *self.value = self.default.clamp(lo, hi);
        } else if resp.double_clicked() {
            entry::open(ui.ctx(), key, fmt(*self.value));
        } else if !entry::is_open(ui.ctx(), key) {
            let acc_id = id.with("acc");
            if resp.drag_started() {
                ui.ctx()
                    .data_mut(|d| d.insert_temp(acc_id, *self.value as f32));
            }
            if resp.dragged() {
                let d = resp.drag_delta();
                let speed = if ui.input(|i| i.modifiers.shift) {
                    0.05
                } else {
                    0.25
                };
                let acc: f32 = ui
                    .ctx()
                    .data(|m| m.get_temp(acc_id))
                    .unwrap_or(*self.value as f32);
                let acc = (acc + (d.x - d.y) * speed).clamp(lo as f32, hi as f32);
                ui.ctx().data_mut(|m| m.insert_temp(acc_id, acc));
                *self.value = acc.round() as i32;
            }
            if resp.hovered() {
                let scroll = ui.input_mut(|i| {
                    i.smooth_scroll_delta.y = 0.0;
                    i.raw_scroll_delta.y
                });
                if scroll.abs() > 0.5 {
                    *self.value = (*self.value + if scroll > 0.0 { 1 } else { -1 }).clamp(lo, hi);
                }
            }
        }
        let parse = self.parse;
        let read = |t: &str| match parse {
            Some(parse) => parse(t).map(|v| v.clamp(lo, hi)),
            None => entry::read(t, lo, hi, fmt),
        };
        if let Some(v) = entry::show(ui, key, rect, &read) {
            *self.value = v;
        }
        if *self.value != before {
            resp.mark_changed();
        }
        let p = ui.painter();
        let r = CornerRadius::same(metrics::RADIUS_MD);
        let border = if self.highlight || resp.dragged() {
            skin.accent
        } else if resp.hovered() {
            skin.ink_3()
        } else {
            skin.line_hi()
        };
        p.rect_filled(rect, r, skin.field());
        p.rect_stroke(rect, r, Stroke::new(1.0_f32, border), StrokeKind::Inside);
        let size = (rect.height() * 0.5).clamp(12.0, 18.0);
        paint_tracked(
            p,
            Pos2::new(rect.left() + 10.0, rect.center().y),
            Align2::LEFT_CENTER,
            &fmt(*self.value),
            Type {
                mono: true,
                size,
                tracking: 1.0,
            },
            skin.ink,
        );
        resp
    }
}

/// Columns of a [`table_header`] / [`TableRow`] list: each a caption and its left offset
/// from the row's left edge.
pub type Columns<'a> = &'a [(&'a str, f32)];

/// The caption row of a list, with a hairline under it. Width: the available width.
pub fn table_header(ui: &mut Ui, columns: Columns<'_>) -> Response {
    let skin = Skin::current(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    for (label, x) in columns {
        paint_tracked(
            ui.painter(),
            Pos2::new(rect.left() + x, rect.top()),
            Align2::LEFT_TOP,
            label,
            Type::CAPTION,
            skin.ink_2(),
        );
    }
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0_f32, skin.line()),
    );
    resp
}

/// What a [`TableRow`] reports.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RowEvent {
    pub clicked: bool,
    pub double_clicked: bool,
    /// An up (-1) or down (+1) reorder arrow was clicked.
    pub moved: Option<i8>,
}

/// One 48 px row of a list: an index (accent when selected), cells at the column offsets,
/// a lifted fill when selected, a hairline under it, and optional reorder arrows on the
/// selected or hovered row. Mono 15 for cells; cells past `small_from` use mono 12.
///
/// With [`detail`](Self::detail) the first cell gets a second line under it (a program's name over
/// its description).
#[must_use = "call `show`"]
pub struct TableRow<'a> {
    index: &'a str,
    cells: &'a [&'a str],
    columns: Columns<'a>,
    selected: bool,
    marked: bool,
    reorder: Option<(bool, bool)>,
    small_from: usize,
    height: f32,
    style: Option<Type>,
    detail: Option<&'a str>,
}

impl<'a> TableRow<'a> {
    /// `columns[0]` is the index column; `cells[i]` goes in `columns[i + 1]`.
    pub fn new(index: &'a str, cells: &'a [&'a str], columns: Columns<'a>) -> Self {
        Self {
            index,
            cells,
            columns,
            selected: false,
            marked: false,
            reorder: None,
            small_from: usize::MAX,
            height: Self::HEIGHT,
            style: None,
            detail: None,
        }
    }
    /// Default row height.
    pub const HEIGHT: f32 = 48.0;
    /// Row height (default [`HEIGHT`](Self::HEIGHT)).
    pub fn height(mut self, h: f32) -> Self {
        self.height = h;
        self
    }
    /// Text style of the cells (default mono 15): names in [`Type::BODY`], say.
    pub fn style(mut self, style: Type) -> Self {
        self.style = Some(style);
        self
    }
    /// A second line under the first cell, in the sub-label style (`ink_3`): a name's
    /// description. The first cell moves up to make room.
    pub fn detail(mut self, text: &'a str) -> Self {
        self.detail = Some(text);
        self
    }
    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }
    /// A dot after the index (the item now loaded or playing).
    pub fn marked(mut self, on: bool) -> Self {
        self.marked = on;
        self
    }
    /// Show reorder arrows; `(can_up, can_down)`.
    pub fn reorder(mut self, can_up: bool, can_down: bool) -> Self {
        self.reorder = Some((can_up, can_down));
        self
    }
    /// Cells from this index on are small (sizes, units).
    pub fn small_from(mut self, i: usize) -> Self {
        self.small_from = i;
        self
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one row's cells, lines and arrows share one geometry"
    )]
    pub fn show(self, ui: &mut Ui) -> RowEvent {
        let skin = Skin::current(ui.ctx());
        let (rect, resp) =
            ui.allocate_exact_size(vec2(ui.available_width(), self.height), Sense::click());
        let p = ui.painter().clone();
        if self.selected {
            p.rect_filled(rect, 0.0, skin.press());
        } else if resp.hovered() {
            p.rect_filled(rect, 0.0, skin.field());
        }
        p.hline(
            rect.x_range(),
            rect.bottom() - 0.5,
            Stroke::new(1.0_f32, skin.field().lerp_to_gamma(skin.line(), 0.5)),
        );
        let y = rect.center().y;
        let cell = Type {
            mono: true,
            size: 15.0,
            tracking: 1.0,
        };
        let ink = if self.selected {
            skin.ink
        } else {
            skin.ink_2()
        };
        let x0 = self.columns.first().map_or(0.0, |c| c.1);
        paint_tracked(
            &p,
            Pos2::new(rect.left() + x0, y),
            Align2::LEFT_CENTER,
            self.index,
            cell,
            if self.selected {
                skin.accent
            } else {
                skin.ink_3()
            },
        );
        if self.marked {
            let x = self.columns.get(1).map_or(34.0, |c| c.1 - 10.0);
            p.circle_filled(Pos2::new(rect.left() + x, y), 2.5, skin.ink);
        }
        for (i, text) in self.cells.iter().enumerate() {
            let Some(&(_, x)) = self.columns.get(i + 1) else {
                break;
            };
            let next = self.columns.get(i + 2).map_or(rect.width(), |c| c.1) - 10.0;
            let clip = p.with_clip_rect(Rect::from_x_y_ranges(
                (rect.left() + x)..=(rect.left() + next),
                rect.y_range(),
            ));
            let style = if i >= self.small_from {
                Type::CAPTION.sized(12.0)
            } else {
                self.style.unwrap_or(cell)
            };
            if let Some(sub) = self.detail.filter(|_| i == 0) {
                // Two lines about the row's centre: the cell above, its sub-line under.
                paint_tracked(
                    &clip,
                    Pos2::new(rect.left() + x, y - 1.0),
                    Align2::LEFT_BOTTOM,
                    text,
                    style,
                    ink,
                );
                paint_tracked(
                    &clip,
                    Pos2::new(rect.left() + x, y + 3.0),
                    Align2::LEFT_TOP,
                    sub,
                    Type::SUBLABEL,
                    skin.ink_3(),
                );
            } else {
                paint_tracked(
                    &clip,
                    Pos2::new(rect.left() + x, y),
                    Align2::LEFT_CENTER,
                    text,
                    style,
                    ink,
                );
            }
        }
        let mut ev = RowEvent {
            clicked: resp.clicked(),
            double_clicked: resp.double_clicked(),
            moved: None,
        };
        if let Some((up, down)) = self.reorder
            && (self.selected || resp.hovered())
        {
            for (k, (icon, ok, dir)) in [(Icon::Up, up, -1_i8), (Icon::Down, down, 1)]
                .into_iter()
                .enumerate()
            {
                let c = Pos2::new(rect.right() - 36.0 + k as f32 * 18.0, y);
                let a = ui.interact(
                    Rect::from_center_size(c, vec2(16.0, 24.0)),
                    resp.id.with(("move", k)),
                    Sense::click(),
                );
                let col = if !ok {
                    skin.ink_off()
                } else if a.hovered() {
                    skin.accent
                } else {
                    skin.ink_2()
                };
                icon.paint(&p, c, col);
                if a.clicked() && ok {
                    ev.moved = Some(dir);
                    ev.clicked = false;
                }
            }
        }
        ev
    }
}

/// Which half of a [`NavSwitch`] was clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavHit {
    /// The page name.
    Page,
    /// The setup gear.
    Setup,
}

/// The page switch at the right of a compact header: a page name and the setup gear in one
/// 32 px box, split by a short hairline (BANK | ⚙).
pub fn nav_switch(ui: &mut Ui, page: &str, setup_open: bool) -> Option<NavHit> {
    let skin = Skin::current(ui.ctx());
    let tw = tracked_width(ui.painter(), Type::BUTTON, page) + 32.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(tw + 41.0, 32.0), Sense::hover());
    let p = ui.painter().clone();
    let r = CornerRadius::same(metrics::RADIUS_LG);
    p.rect_stroke(
        rect,
        r,
        Stroke::new(1.0_f32, skin.line_hi()),
        StrokeKind::Inside,
    );
    let left = Rect::from_min_size(rect.min, vec2(tw, rect.height()));
    let right = Rect::from_min_max(Pos2::new(left.right() + 1.0, rect.top()), rect.max);
    let mut hit = None;
    for (part, area) in [(NavHit::Page, left), (NavHit::Setup, right)] {
        let a = ui
            .interact(area, resp.id.with(part as u8), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if a.hovered() {
            p.rect_filled(
                area.shrink(1.0),
                CornerRadius::same(metrics::RADIUS_MD),
                skin.field(),
            );
        }
        if a.clicked() {
            hit = Some(part);
        }
    }
    paint_tracked(
        &p,
        left.center(),
        Align2::CENTER_CENTER,
        page,
        Type::BUTTON.sized(13.0),
        skin.ink,
    );
    p.vline(
        left.right() + 0.5,
        (rect.center().y - 9.0)..=(rect.center().y + 9.0),
        Stroke::new(1.0_f32, skin.line_hi()),
    );
    Icon::Gear.paint(
        &p,
        right.center(),
        if setup_open { skin.ink } else { skin.ink_2() },
    );
    hit
}

/// Accent text that opens something (Source code): underlined on hover.
#[must_use = "add it with `ui.add(...)`"]
pub struct Link<'a> {
    text: &'a str,
}

impl<'a> Link<'a> {
    pub fn new(text: &'a str) -> Self {
        Self { text }
    }
}

impl Widget for Link<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let style = Type {
            mono: true,
            size: 13.0,
            tracking: 0.0,
        };
        let w = tracked_width(ui.painter(), style, self.text);
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 20.0), Sense::click());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        paint_tracked(
            ui.painter(),
            rect.left_center(),
            Align2::LEFT_CENTER,
            self.text,
            style,
            skin.accent,
        );
        if resp.hovered() {
            ui.painter().hline(
                rect.x_range(),
                rect.bottom() - 2.0,
                Stroke::new(1.0_f32, skin.accent),
            );
        }
        resp
    }
}

/// A small mono note (12 / 1.65, `ink_3`), wrapped to the available width: hints under a
/// control group ("Drag the edges of the waveform to crop.").
pub fn note(ui: &mut Ui, text: &str) -> Response {
    let skin = Skin::current(ui.ctx());
    let font = crate::text::resolve_in(ui.ctx(), crate::text::mono(12.0));
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat {
            font_id: font,
            color: skin.ink_3(),
            line_height: Some(20.0),
            ..Default::default()
        },
    );
    job.wrap.max_width = ui.available_width();
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let (rect, resp) = ui.allocate_exact_size(galley.size(), Sense::hover());
    ui.painter().galley(rect.min, galley, skin.ink_3());
    resp
}
