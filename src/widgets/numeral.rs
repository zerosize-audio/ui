//! Unboxed values: the big draggable numeral and the `CAPTION ‹ value ›` stepper (with its
//! optional list of every value).

use std::ops::RangeInclusive;

use egui::{Align2, Pos2, Rect, Response, Sense, Ui, Widget, vec2};

use crate::{
    Icon, PopupList, Skin, Type, entry, metrics, text::paint_tracked, text::tracked_width,
};

/// Chevron cell width of a [`Stepper`].
const CHEVRON_W: f32 = 18.0;
/// Gap between the parts of a [`Stepper`] row.
const GAP: f32 = 4.0;
/// Gap between a [`Stepper`]'s caption and its first chevron.
const CAPTION_GAP: f32 = 8.0;

/// Where a value moves to: `d` steps from `v`, clamped to `lo..=hi` or wrapped round.
fn step_value(v: i32, d: i32, lo: i32, hi: i32, wrap: bool) -> i32 {
    let next = v.saturating_add(d);
    if wrap && next > hi {
        lo
    } else if wrap && next < lo {
        hi
    } else {
        next.clamp(lo, hi)
    }
}

/// A big unboxed mono value (AMP's ATTACK 14): the number itself is the control.
///
/// Same gestures as [`Knob`](crate::Knob): drag ↕ (220 px per range; Shift fine, 900 px),
/// wheel ±1, Alt-click resets to [`default`](Self::default) (else `stored`, else the range
/// start), double-click types (Enter sets, Escape cancels). Ink, and accent while dragged or
/// while the value differs from [`stored`](Self::stored).
///
/// With [`list`](Self::list) a click on the value opens a [`PopupList`] of every value to pick
/// from; a second click closes it. A drag or a double-click does not open it.
#[must_use = "add it with `ui.add(...)`"]
pub struct Numeral<'a> {
    value: &'a mut i32,
    range: RangeInclusive<i32>,
    default: Option<i32>,
    stored: Option<i32>,
    size: f32,
    style: Option<Type>,
    format: Option<&'a dyn Fn(i32) -> String>,
    parse: Option<entry::Reader<'a>>,
    id_salt: Option<egui::Id>,
    list: Option<usize>,
    list_row_h: f32,
    list_within: Option<Rect>,
}

impl<'a> Numeral<'a> {
    /// The size defaults to [`Numeral::SIZE`].
    pub fn new(value: &'a mut i32, range: RangeInclusive<i32>) -> Self {
        Self {
            value,
            range,
            default: None,
            stored: None,
            size: Self::SIZE,
            style: None,
            format: None,
            parse: None,
            id_salt: None,
            list: None,
            list_row_h: PopupList::ROW_H,
            list_within: None,
        }
    }
    /// Default font size: 96 pt mono.
    pub const SIZE: f32 = 96.0;
    /// Font size in points. Ignored once [`style`](Self::style) is set.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
    /// The text style, used as given: its size and tracking, and [`size`](Self::size) then has
    /// no effect (the height follows the style's size). Defaults to [`Type::PATCH_NUMBER`] at `size`, whose tracking suits
    /// a 128 pt numeral only; a small one (a note name in a table row) wants its own style.
    pub fn style(mut self, style: Type) -> Self {
        self.style = Some(style);
        self
    }
    /// The value Alt-click restores.
    pub fn default(mut self, v: i32) -> Self {
        self.default = Some(v);
        self
    }
    /// The value in the stored patch; a different value draws in accent.
    pub fn stored(mut self, v: i32) -> Self {
        self.stored = Some(v);
        self
    }
    /// How a value is shown and typed back.
    pub fn format(mut self, f: &'a dyn Fn(i32) -> String) -> Self {
        self.format = Some(f);
        self
    }
    /// Read typed text with `parse` instead of [`entry::read`] over the formatted values: a
    /// plugin's own reader (units, note names, aliases). `None` from it keeps the field open,
    /// in danger. The value it returns is clamped to the range.
    pub fn parse(mut self, parse: entry::Reader<'a>) -> Self {
        self.parse = Some(parse);
        self
    }
    /// Tell two numerals with the same value apart.
    pub fn id_salt(mut self, salt: impl std::hash::Hash) -> Self {
        self.id_salt = Some(egui::Id::new(salt));
        self
    }
    /// Open a [`PopupList`] of every value, in columns of `rows`, on a click on the value.
    /// Named by [`id_salt`](Self::id_salt), for [`Numeral::set_list_open`].
    pub fn list(mut self, rows: usize) -> Self {
        self.list = Some(rows.max(1));
        self
    }
    /// Row height of the list. Defaults to [`PopupList::ROW_H`].
    pub fn list_row_height(mut self, h: f32) -> Self {
        self.list_row_h = h;
        self
    }
    /// Keep the list inside `bounds` (see [`PopupList::within`]).
    pub fn list_within(mut self, bounds: Rect) -> Self {
        self.list_within = Some(bounds);
        self
    }

    /// The id of the list of the numeral with `id_salt`.
    #[must_use]
    pub fn list_id(id_salt: impl std::hash::Hash) -> egui::Id {
        numeral_list_id_of(egui::Id::new(id_salt))
    }

    /// Open or close the list of the numeral with `id_salt`, as a click on its value would.
    pub fn set_list_open(ctx: &egui::Context, id_salt: impl std::hash::Hash, open: bool) {
        PopupList::set_open(ctx, Self::list_id(id_salt), open);
    }

    /// Whether the list of the numeral with `id_salt` is open.
    #[must_use]
    pub fn list_open(ctx: &egui::Context, id_salt: impl std::hash::Hash) -> bool {
        PopupList::is_open(ctx, Self::list_id(id_salt))
    }
}

/// The list id of a numeral whose salt is already an id.
fn numeral_list_id_of(salt: egui::Id) -> egui::Id {
    egui::Id::new("zs-numeral-list").with(salt)
}

impl Widget for Numeral<'_> {
    #[expect(
        clippy::too_many_lines,
        reason = "one numeral's gestures, typed field and list, kept together so they read as one widget"
    )]
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let plain = |v: i32| v.to_string();
        let fmt: &dyn Fn(i32) -> String = self.format.unwrap_or(&plain);
        let style = self
            .style
            .unwrap_or_else(|| Type::PATCH_NUMBER.sized(self.size));
        let text_w = [lo, hi, *self.value]
            .into_iter()
            .map(|v| tracked_width(ui.painter(), style, &fmt(v)))
            .fold(0.0, f32::max);
        let (rect, _) = ui.allocate_exact_size(vec2(text_w, style.size), Sense::hover());
        let id = ui
            .id()
            .with(("zs-numeral", self.id_salt.unwrap_or(egui::Id::NULL)));
        let mut resp = ui.interact(rect, id, Sense::click_and_drag());
        let key = id.with("typed");

        let span = (hi - lo).max(1) as f32;
        let before = *self.value;
        let alt = ui.input(|i| i.modifiers.alt);

        if resp.clicked() && alt {
            *self.value = self.default.or(self.stored).unwrap_or(lo).clamp(lo, hi);
        } else if !resp.double_clicked() && !entry::is_open(ui.ctx(), key) {
            let acc_id = id.with("acc");
            if resp.drag_started() {
                ui.ctx()
                    .data_mut(|d| d.insert_temp(acc_id, *self.value as f32));
            }
            if resp.dragged() {
                let d = resp.drag_delta();
                let per_px = span
                    / if ui.input(|i| i.modifiers.shift) {
                        metrics::DRAG_FINE_PX
                    } else {
                        metrics::DRAG_PX
                    };
                let acc: f32 = ui
                    .ctx()
                    .data(|m| m.get_temp(acc_id))
                    .unwrap_or(*self.value as f32);
                let acc = (acc + (d.x * 0.5 - d.y) * per_px).clamp(lo as f32, hi as f32);
                ui.ctx().data_mut(|m| m.insert_temp(acc_id, acc));
                *self.value = acc.round() as i32;
            }
            if resp.hovered() {
                // One notch is one step; swallow the smoothed delta so no parent scrolls.
                let scroll = ui.input_mut(|i| {
                    i.smooth_scroll_delta.y = 0.0;
                    i.raw_scroll_delta.y
                });
                if scroll.abs() > 0.5 {
                    *self.value = step_value(
                        *self.value,
                        if scroll > 0.0 { 1 } else { -1 },
                        lo,
                        hi,
                        false,
                    );
                }
            }
        }
        if resp.double_clicked() && !alt {
            entry::open(ui.ctx(), key, fmt(*self.value));
        }
        let read = |t: &str| match self.parse {
            Some(parse) => parse(t).map(|v| v.clamp(lo, hi)),
            None => entry::read(t, lo, hi, fmt),
        };
        let text_rect = Rect::from_min_size(
            rect.min,
            vec2(
                tracked_width(ui.painter(), style, &fmt(*self.value)),
                style.size,
            ),
        );
        if let Some(v) = entry::show(ui, key, text_rect, &read) {
            *self.value = v;
        }

        if let Some(rows) = self.list {
            let list_id = numeral_list_id_of(self.id_salt.unwrap_or(egui::Id::NULL));
            let mut shown = PopupList::is_open(ui.ctx(), list_id);
            if resp.clicked() && !alt && !resp.double_clicked() {
                shown = !shown;
            }
            // The typed field takes the list's place (a double-click's first click opened it).
            if entry::is_open(ui.ctx(), key) {
                shown = false;
            }
            if shown {
                let items: Vec<String> = (lo..=hi).map(fmt).collect();
                let current = usize::try_from(*self.value - lo).ok();
                let mut list = PopupList::new(list_id, &items)
                    .current(current)
                    .rows(rows)
                    .row_height(self.list_row_h);
                if let Some(bounds) = self.list_within {
                    list = list.within(bounds);
                }
                let shown_list = list.show(ui, text_rect);
                if let Some(k) = shown_list.picked {
                    *self.value = i32::try_from(k).map_or(hi, |k| lo.saturating_add(k).min(hi));
                }
                shown = !shown_list.close;
            }
            PopupList::set_open(ui.ctx(), list_id, shown);
        }

        if *self.value != before {
            resp.mark_changed();
        }

        let v = (*self.value).clamp(lo, hi);
        let text = fmt(v);
        let hot = resp.dragged() || self.stored.is_some_and(|s| s != v);
        if !entry::is_open(ui.ctx(), key) {
            let col = if hot { skin.accent } else { skin.ink };
            paint_tracked(ui.painter(), rect.min, Align2::LEFT_TOP, &text, style, col);
        }
        resp.rect = rect;
        resp.widget_info(|| egui::WidgetInfo::slider(true, f64::from(v), &text));
        resp
    }
}

/// `CAPTION ‹ value ›` in one row: a header stepper (ZONE, OCT).
///
/// A chevron click or a wheel notch anywhere on the item moves the value by
/// [`step`](Self::step), clamped to the range (or wrapping round with [`wrap`](Self::wrap)).
/// Double-click on the value types it; Alt-click on the value resets to
/// [`default`](Self::default). Nothing steps while the typed field is open.
///
/// With [`list`](Self::list) a down mark follows the chevrons, and a click on the value or the
/// mark opens a [`PopupList`] of every value to pick from (a modulation destination, a filter
/// model). A double-click still types: its second click closes the list again.
///
/// # Examples
///
/// ```
/// # egui::__run_test_ui(|ui| {
/// let names = ["OFF", "OSC 1", "OSC 2", "FILTER"];
/// let fmt = |v: i32| names[v as usize].to_owned();
/// let mut dest = 0;
/// ui.add(
///     zerosize_ui::Stepper::new(&mut dest, 0..=3)
///         .format(&fmt)
///         .list(16)
///         .fit_value(true)
///         .id_salt("dest"),
/// );
/// # });
/// ```
#[must_use = "add it with `ui.add(...)`"]
pub struct Stepper<'a> {
    value: &'a mut i32,
    range: RangeInclusive<i32>,
    caption: &'a str,
    step: i32,
    wrap: bool,
    default: Option<i32>,
    accent: bool,
    format: Option<&'a dyn Fn(i32) -> String>,
    parse: Option<entry::Reader<'a>>,
    id_salt: Option<egui::Id>,
    style: Type,
    chevron: f32,
    height: f32,
    fit: bool,
    list: Option<usize>,
    list_row_h: f32,
    list_within: Option<Rect>,
}

impl<'a> Stepper<'a> {
    pub fn new(value: &'a mut i32, range: RangeInclusive<i32>) -> Self {
        Self {
            value,
            range,
            caption: "",
            step: 1,
            wrap: false,
            default: None,
            accent: false,
            format: None,
            parse: None,
            id_salt: None,
            style: Type::READOUT,
            chevron: Icon::SIZE,
            height: metrics::ROW_H,
            fit: false,
            list: None,
            list_row_h: PopupList::ROW_H,
            list_within: None,
        }
    }
    /// The caption before the chevrons (upper case).
    pub fn caption(mut self, caption: &'a str) -> Self {
        self.caption = caption;
        self
    }
    /// How far one chevron click or wheel notch moves. Defaults to 1.
    pub fn step(mut self, step: i32) -> Self {
        self.step = step;
        self
    }
    /// Past either end, wrap round to the other.
    pub fn wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self
    }
    /// The value Alt-click restores. Defaults to the range start.
    pub fn default(mut self, v: i32) -> Self {
        self.default = Some(v);
        self
    }
    /// Draw the value in accent.
    pub fn accent(mut self, accent: bool) -> Self {
        self.accent = accent;
        self
    }
    /// How a value is shown and typed back.
    pub fn format(mut self, f: &'a dyn Fn(i32) -> String) -> Self {
        self.format = Some(f);
        self
    }
    /// Read typed text with `parse` instead of [`entry::read`] over the formatted values: a
    /// plugin's own reader (units, note names, aliases). `None` from it keeps the field open,
    /// in danger. The value it returns is clamped to the range.
    pub fn parse(mut self, parse: entry::Reader<'a>) -> Self {
        self.parse = Some(parse);
        self
    }
    /// Tell two steppers with the same caption apart. Also names the stepper's list for
    /// [`Stepper::set_list_open`].
    pub fn id_salt(mut self, salt: impl std::hash::Hash) -> Self {
        self.id_salt = Some(egui::Id::new(salt));
        self
    }
    /// The value's text style. Defaults to [`Type::READOUT`].
    pub fn style(mut self, style: Type) -> Self {
        self.style = style;
        self
    }
    /// Size of the chevrons, in points. Defaults to [`Icon::SIZE`]; the chevron cells widen
    /// with it. The list mark keeps the icon size.
    pub fn chevron_size(mut self, size: f32) -> Self {
        self.chevron = size;
        self
    }
    /// Row height. Defaults to [`metrics::ROW_H`].
    pub fn height(mut self, h: f32) -> Self {
        self.height = h;
        self
    }
    /// Size the value cell to the value shown, left-aligned, so the next chevron follows the
    /// name: for names of very different lengths in running text. Without it the cell is as
    /// wide as the widest value of the range (every value of a range under 256 long), and the
    /// value is centred in it, so the chevrons stay put as the value changes.
    pub fn fit_value(mut self, fit: bool) -> Self {
        self.fit = fit;
        self
    }
    /// Follow the chevrons with a down mark, and open a [`PopupList`] of every value, in
    /// columns of `rows`, on a click on the value or the mark.
    pub fn list(mut self, rows: usize) -> Self {
        self.list = Some(rows.max(1));
        self
    }
    /// Row height of the list. Defaults to [`PopupList::ROW_H`].
    pub fn list_row_height(mut self, h: f32) -> Self {
        self.list_row_h = h;
        self
    }
    /// Keep the list inside `bounds` (see [`PopupList::within`]).
    pub fn list_within(mut self, bounds: Rect) -> Self {
        self.list_within = Some(bounds);
        self
    }

    /// The id of the list of the stepper with `id_salt` (or caption).
    #[must_use]
    pub fn list_id(id_salt: impl std::hash::Hash) -> egui::Id {
        list_id_of(egui::Id::new(id_salt))
    }

    /// Open or close the list of the stepper with `id_salt` (or caption), as a click on its
    /// value would.
    pub fn set_list_open(ctx: &egui::Context, id_salt: impl std::hash::Hash, open: bool) {
        PopupList::set_open(ctx, Self::list_id(id_salt), open);
    }

    /// Whether the list of the stepper with `id_salt` (or caption) is open.
    #[must_use]
    pub fn list_open(ctx: &egui::Context, id_salt: impl std::hash::Hash) -> bool {
        PopupList::is_open(ctx, Self::list_id(id_salt))
    }
}

/// The list id of a stepper whose salt is already an id.
fn list_id_of(salt: egui::Id) -> egui::Id {
    egui::Id::new("zs-stepper-list").with(salt)
}

impl Widget for Stepper<'_> {
    #[expect(
        clippy::too_many_lines,
        reason = "one row's layout, gestures and list, kept together so they read as one widget"
    )]
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let plain = |v: i32| v.to_string();
        let fmt: &dyn Fn(i32) -> String = self.format.unwrap_or(&plain);
        let style = self.style;
        let h = self.height;
        let chev_w = CHEVRON_W.max(2.0 * self.chevron);
        let cap_w = if self.caption.is_empty() {
            0.0
        } else {
            tracked_width(ui.painter(), Type::CAPTION, self.caption) + CAPTION_GAP
        };
        let widest = |vs: &mut dyn Iterator<Item = i32>| {
            vs.map(|v| tracked_width(ui.painter(), style, &fmt(v)))
                .fold(0.0, f32::max)
        };
        let val_w = if self.fit {
            tracked_width(ui.painter(), style, &fmt(*self.value))
        } else if i64::from(hi) - i64::from(lo) < 256 {
            // Every value of a small range, so the cell (and the chevrons) never move.
            widest(&mut (lo..=hi).chain([*self.value]))
        } else {
            widest(&mut [lo, hi, *self.value].into_iter())
        };
        // The list mark stays small whatever the chevrons' size.
        let mark_w = if self.list.is_some() { CHEVRON_W } else { 0.0 };
        let width = cap_w + chev_w + GAP + val_w + GAP + chev_w + mark_w;
        let (rect, mut resp) = ui.allocate_exact_size(vec2(width, h), Sense::hover());

        let cy = rect.center().y;
        let mut x = rect.left();
        if !self.caption.is_empty() {
            paint_tracked(
                ui.painter(),
                Pos2::new(x, cy),
                Align2::LEFT_CENTER,
                self.caption,
                Type::CAPTION,
                skin.ink_2(),
            );
        }
        x += cap_w;
        let dec_r = Rect::from_min_size(Pos2::new(x, rect.top()), vec2(chev_w, h));
        x += chev_w + GAP;
        let value_r = Rect::from_min_size(Pos2::new(x, rect.top()), vec2(val_w, h));
        x += val_w + GAP;
        let inc_r = Rect::from_min_size(Pos2::new(x, rect.top()), vec2(chev_w, h));
        x += chev_w;
        let mark_r = Rect::from_min_size(Pos2::new(x, rect.top()), vec2(mark_w, h));

        let salt = self.id_salt.unwrap_or_else(|| egui::Id::new(self.caption));
        let base = ui.id().with(("zs-stepper", salt));
        let dec = ui.interact(dec_r, base.with("dec"), Sense::click());
        let inc = ui.interact(inc_r, base.with("inc"), Sense::click());
        let value = ui.interact(value_r, base.with("value"), Sense::click());
        let mark = self
            .list
            .map(|_| ui.interact(mark_r, base.with("mark"), Sense::click()));
        let key = base.with("typed");
        let open = entry::is_open(ui.ctx(), key);
        let alt = ui.input(|i| i.modifiers.alt);
        let before = *self.value;

        let hot = |cell: &Response| {
            if cell.hovered() {
                skin.ink
            } else {
                skin.ink_2()
            }
        };
        let chevron = self.chevron;
        Icon::Left.paint_sized(ui.painter(), dec_r.center(), hot(&dec), chevron);
        Icon::Right.paint_sized(ui.painter(), inc_r.center(), hot(&inc), chevron);
        if let Some(m) = &mark {
            Icon::Down.paint(ui.painter(), mark_r.center(), hot(m));
        }
        if !open {
            let col = if self.accent { skin.accent } else { skin.ink };
            // A fitted cell is the text, so it starts at its left edge; otherwise the value sits
            // in the middle of its cell, between the chevrons.
            let (at, align) = if self.fit {
                (value_r.left_center(), Align2::LEFT_CENTER)
            } else {
                (value_r.center(), Align2::CENTER_CENTER)
            };
            paint_tracked(ui.painter(), at, align, &fmt(*self.value), style, col);
        }

        // While the typed field is open it takes the value: no chevron click or wheel step.
        let default = self.default.unwrap_or(lo);
        let (step, wrap) = (self.step, self.wrap);
        if value.clicked() && alt {
            *self.value = default.clamp(lo, hi);
        } else if !open {
            if dec.clicked() {
                *self.value = step_value(*self.value, -step, lo, hi, wrap);
            } else if inc.clicked() {
                *self.value = step_value(*self.value, step, lo, hi, wrap);
            } else if ui.rect_contains_pointer(rect) {
                // One notch is one step; swallow the smoothed delta so no parent scrolls.
                let scroll = ui.input_mut(|i| {
                    i.smooth_scroll_delta.y = 0.0;
                    i.raw_scroll_delta.y
                });
                if scroll.abs() > 0.5 {
                    let d = if scroll > 0.0 { step } else { -step };
                    *self.value = step_value(*self.value, d, lo, hi, wrap);
                }
            }
        }
        if value.double_clicked() && !alt {
            entry::open(ui.ctx(), key, fmt(*self.value));
        }
        let read = |t: &str| match self.parse {
            Some(parse) => parse(t).map(|v| v.clamp(lo, hi)),
            None => entry::read(t, lo, hi, fmt),
        };
        if let Some(v) = entry::show(ui, key, value_r, &read) {
            *self.value = v;
        }

        if let Some(rows) = self.list {
            let list_id = list_id_of(salt);
            let mut shown = PopupList::is_open(ui.ctx(), list_id);
            let toggled = (value.clicked() && !alt && !value.double_clicked())
                || mark.as_ref().is_some_and(Response::clicked);
            if toggled {
                shown = !shown;
            }
            // The typed field takes the list's place (a double-click's first click opened it).
            if entry::is_open(ui.ctx(), key) {
                shown = false;
            }
            if shown {
                let items: Vec<String> = (lo..=hi).map(fmt).collect();
                let current = usize::try_from(*self.value - lo).ok();
                let mut list = PopupList::new(list_id, &items)
                    .current(current)
                    .rows(rows)
                    .row_height(self.list_row_h);
                if let Some(bounds) = self.list_within {
                    list = list.within(bounds);
                }
                let anchor = if mark_w > 0.0 {
                    value_r.union(mark_r)
                } else {
                    value_r
                };
                let shown_list = list.show(ui, anchor);
                if let Some(k) = shown_list.picked {
                    *self.value = i32::try_from(k).map_or(hi, |k| lo.saturating_add(k).min(hi));
                }
                shown = !shown_list.close;
            }
            PopupList::set_open(ui.ctx(), list_id, shown);
        }

        if *self.value != before {
            resp.mark_changed();
        }
        resp.rect = rect;
        let v = *self.value;
        resp.widget_info(|| egui::WidgetInfo::slider(true, f64::from(v), self.caption));
        resp
    }
}
