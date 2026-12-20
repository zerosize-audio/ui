//! Unboxed values: the big draggable numeral and the `CAPTION ‹ value ›` stepper.

use std::ops::RangeInclusive;

use egui::{Align2, Pos2, Rect, Response, Sense, Ui, Widget, vec2};

use crate::{Icon, Skin, Type, entry, metrics, text::paint_tracked, text::tracked_width};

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
#[must_use = "add it with `ui.add(...)`"]
pub struct Numeral<'a> {
    value: &'a mut i32,
    range: RangeInclusive<i32>,
    default: Option<i32>,
    stored: Option<i32>,
    size: f32,
    format: Option<&'a dyn Fn(i32) -> String>,
    id_salt: Option<egui::Id>,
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
            format: None,
            id_salt: None,
        }
    }
    /// Default font size: 96 pt mono.
    pub const SIZE: f32 = 96.0;
    /// Font size in points.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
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
    /// Tell two numerals with the same value apart.
    pub fn id_salt(mut self, salt: impl std::hash::Hash) -> Self {
        self.id_salt = Some(egui::Id::new(salt));
        self
    }
}

impl Widget for Numeral<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let plain = |v: i32| v.to_string();
        let fmt: &dyn Fn(i32) -> String = self.format.unwrap_or(&plain);
        let style = Type::PATCH_NUMBER.sized(self.size);
        let text_w = [lo, hi, *self.value]
            .into_iter()
            .map(|v| tracked_width(ui.painter(), style, &fmt(v)))
            .fold(0.0, f32::max);
        let (rect, _) = ui.allocate_exact_size(vec2(text_w, self.size), Sense::hover());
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
        let read = |t: &str| entry::read(t, lo, hi, fmt);
        let text_rect = Rect::from_min_size(
            rect.min,
            vec2(
                tracked_width(ui.painter(), style, &fmt(*self.value)),
                self.size,
            ),
        );
        if let Some(v) = entry::show(ui, key, text_rect, &read) {
            *self.value = v;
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
    id_salt: Option<egui::Id>,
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
            id_salt: None,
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
    /// Tell two steppers with the same caption apart.
    pub fn id_salt(mut self, salt: impl std::hash::Hash) -> Self {
        self.id_salt = Some(egui::Id::new(salt));
        self
    }
}

impl Widget for Stepper<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let plain = |v: i32| v.to_string();
        let fmt: &dyn Fn(i32) -> String = self.format.unwrap_or(&plain);
        let style = Type::READOUT;
        let cap_w = if self.caption.is_empty() {
            0.0
        } else {
            tracked_width(ui.painter(), Type::CAPTION, self.caption) + CAPTION_GAP
        };
        let val_w = [lo, hi, *self.value]
            .into_iter()
            .map(|v| tracked_width(ui.painter(), style, &fmt(v)))
            .fold(0.0, f32::max);
        let width = cap_w + CHEVRON_W + GAP + val_w + GAP + CHEVRON_W;
        let (rect, mut resp) = ui.allocate_exact_size(vec2(width, metrics::ROW_H), Sense::hover());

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
        let dec_r = Rect::from_min_size(Pos2::new(x, rect.top()), vec2(CHEVRON_W, metrics::ROW_H));
        x += CHEVRON_W + GAP;
        let value_r = Rect::from_min_size(Pos2::new(x, rect.top()), vec2(val_w, metrics::ROW_H));
        x += val_w + GAP;
        let inc_r = Rect::from_min_size(Pos2::new(x, rect.top()), vec2(CHEVRON_W, metrics::ROW_H));

        let base = ui.id().with((
            "zs-stepper",
            self.id_salt.unwrap_or_else(|| egui::Id::new(self.caption)),
        ));
        let dec = ui.interact(dec_r, base.with("dec"), Sense::click());
        let inc = ui.interact(inc_r, base.with("inc"), Sense::click());
        let value = ui.interact(value_r, base.with("value"), Sense::click());
        let key = base.with("typed");
        let open = entry::is_open(ui.ctx(), key);
        let alt = ui.input(|i| i.modifiers.alt);
        let before = *self.value;

        let chevron = |cell: &Response| {
            if cell.hovered() {
                skin.ink
            } else {
                skin.ink_2()
            }
        };
        Icon::Left.paint(ui.painter(), dec_r.center(), chevron(&dec));
        Icon::Right.paint(ui.painter(), inc_r.center(), chevron(&inc));
        if !open {
            let col = if self.accent { skin.accent } else { skin.ink };
            paint_tracked(
                ui.painter(),
                value_r.left_center(),
                Align2::LEFT_CENTER,
                &fmt(*self.value),
                style,
                col,
            );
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
        let read = |t: &str| entry::read(t, lo, hi, fmt);
        if let Some(v) = entry::show(ui, key, value_r, &read) {
            *self.value = v;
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
