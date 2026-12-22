use std::f32::consts::PI;
use std::ops::RangeInclusive;

use egui::{Align2, Color32, Pos2, Response, Sense, Shape, Stroke, Ui, Vec2, Widget, vec2};

use crate::{Skin, Type, entry, metrics, text::paint_tracked, text::tracked_width};

/// Slot id line above the ring: its caps centre 22 px above the ring (Bluebox).
const KNOB_SLOT_H: f32 = 22.0 + Type::SUBLABEL.size / 2.0;
/// Gap from the ring to the caption's caps: their centre 18 px under the ring (Bluebox).
const KNOB_LABEL_GAP: f32 = 18.0 - Type::CAPTION.size / 2.0;

/// Ring arc start (bottom-left, 135°) and sweep (270°), screen coordinates (+Y down).
const START: f32 = 0.75 * PI;
const SWEEP: f32 = 1.5 * PI;

/// Diameter class of a [`Knob`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KnobSize {
    /// 112 px: HOME E1–E8 encoders.
    #[default]
    Large,
    /// 88 px: page-level knob rows.
    Medium,
    /// 64 px: dense blocks (ADSR).
    Small,
    /// 20 px: matrix rows. No number or caption; write the value beside it.
    Mini,
}

impl KnobSize {
    /// Ring diameter in points.
    #[must_use]
    pub const fn diameter(self) -> f32 {
        match self {
            Self::Large => metrics::KNOB_LG,
            Self::Medium => metrics::KNOB_MD,
            Self::Small => metrics::KNOB_SM,
            Self::Mini => metrics::KNOB_MINI,
        }
    }
    const fn value_type(self) -> Option<Type> {
        match self {
            Self::Large => Some(Type::VALUE_XL),
            Self::Medium => Some(Type::VALUE_XL.sized(20.0)),
            Self::Small => Some(Type::VALUE_SM),
            Self::Mini => None,
        }
    }
}

/// How a [`Knob`] shows its value on the ring.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KnobStyle {
    /// A 2.4 px arc from the start to the dot, always (Bluebox, K5000RS).
    #[default]
    Arc,
    /// The dot alone; the arc appears, in accent, only while dragged or changed (VXT,
    /// Digicore).
    Dot,
}

/// The value ring: a 1.2 px circle with a dot riding a 270° sweep from bottom-left, a 2.4 px
/// arc from the start to the dot, the value in mono inside and a tracked caption under it.
///
/// The arc and dot are ink, and turn **accent** while dragged and whenever the value differs
/// from [`stored`](Self::stored): the screen shows what has been edited.
///
/// Gestures: drag ↕ (220 px per range; Shift fine, 900 px), wheel ±1 (or
/// [`wheel_step`](Self::wheel_step)), Alt-click resets to
/// [`default`](Self::default), double-click types (Enter sets, Escape cancels).
///
/// The returned [`Response`] reports `changed()`; with nih-plug, wrap edits in
/// `begin_set_parameter` / `end_set_parameter` on `drag_started()` / `drag_stopped()`.
///
/// # Examples
///
/// ```
/// # egui::__run_test_ui(|ui| {
/// let mut cutoff = 62;
/// let resp = ui.add(zerosize_ui::Knob::new(&mut cutoff, 0..=127).label("CUTOFF").slot("E1").stored(62));
/// # let _ = resp.changed();
/// # });
/// ```
#[must_use = "add it with `ui.add(...)`"]
pub struct Knob<'a> {
    value: &'a mut i32,
    range: RangeInclusive<i32>,
    default: Option<i32>,
    stored: Option<i32>,
    size: KnobSize,
    style: KnobStyle,
    label: &'a str,
    slot: &'a str,
    signed: bool,
    origin: Option<i32>,
    format: Option<&'a dyn Fn(i32) -> String>,
    parse: Option<entry::Reader<'a>>,
    id_salt: Option<egui::Id>,
    entry_at: Option<egui::Rect>,
    overrange: bool,
    wheel_step: i32,
}

impl<'a> Knob<'a> {
    pub fn new(value: &'a mut i32, range: RangeInclusive<i32>) -> Self {
        Self {
            value,
            range,
            default: None,
            stored: None,
            size: KnobSize::Large,
            style: KnobStyle::Arc,
            label: "",
            slot: "",
            signed: false,
            origin: None,
            format: None,
            parse: None,
            id_salt: None,
            entry_at: None,
            overrange: false,
            wheel_step: 1,
        }
    }
    /// Caption under the ring (upper case).
    pub fn label(mut self, label: &'a str) -> Self {
        self.label = label;
        self
    }
    /// How far one wheel notch moves the value (default 1): a fine range standing for a
    /// continuous parameter (0..=1000) still steps in sensible notches.
    pub fn wheel_step(mut self, step: i32) -> Self {
        self.wheel_step = step.max(1);
        self
    }
    /// Encoder id above the ring, e.g. `"E1"`.
    pub fn slot(mut self, slot: &'a str) -> Self {
        self.slot = slot;
        self
    }
    pub fn size(mut self, size: KnobSize) -> Self {
        self.size = size;
        self
    }
    /// Arc or dot only. Pick one per plugin.
    pub fn style(mut self, style: KnobStyle) -> Self {
        self.style = style;
        self
    }
    /// The value Alt-click restores. Defaults to `stored`, else the range start.
    pub fn default(mut self, v: i32) -> Self {
        self.default = Some(v);
        self
    }
    /// Where the arc starts: a bipolar value (pan, a ±dB trim) draws its arc from here to
    /// the dot, either way round. Defaults to the range start.
    pub fn origin(mut self, v: i32) -> Self {
        self.origin = Some(v);
        self
    }
    /// The value in the stored patch. A different current value draws the arc in accent.
    pub fn stored(mut self, v: i32) -> Self {
        self.stored = Some(v);
        self
    }
    /// Prefix positive values with `+` (bipolar parameters).
    pub fn signed(mut self, signed: bool) -> Self {
        self.signed = signed;
        self
    }
    /// Show the value as text (a note name, a unit). Typed entry reads it back.
    pub fn format(mut self, f: &'a dyn Fn(i32) -> String) -> Self {
        self.format = Some(f);
        self
    }
    /// Read typed text with `parse` instead of [`entry::read`] over the formatted values: a
    /// plugin's own reader, so typing reads as its parameters read everywhere else. `None`
    /// from it keeps the field open, in danger. The value it returns is clamped to the range.
    pub fn parse(mut self, parse: entry::Reader<'a>) -> Self {
        self.parse = Some(parse);
        self
    }
    /// Show a value outside the range as it is (a stored program may hold one) instead of
    /// clamping it: the number reads the value, the ring stops at its end. Any edit brings
    /// the value back into the range.
    pub fn overrange(mut self, on: bool) -> Self {
        self.overrange = on;
        self
    }
    /// Disambiguate knobs that share a label.
    pub fn id_salt(mut self, salt: impl std::hash::Hash) -> Self {
        self.id_salt = Some(egui::Id::new(salt));
        self
    }
    /// Where the typed-value field opens: over the value a page writes beside the knob, for
    /// one. Without it the field opens over the ring. A [`Mini`](KnobSize::Mini) knob takes
    /// typed values only with one, since it has no value of its own to type over.
    pub fn entry_at(mut self, rect: egui::Rect) -> Self {
        self.entry_at = Some(rect);
        self
    }

    /// The size the knob takes: the ring, the slot line above it and the caption under it.
    #[must_use]
    pub fn desired_size(&self, ui: &Ui) -> Vec2 {
        let (slot_h, dia, label_h, label_w) = self.extent(ui);
        vec2(dia.max(label_w) + 4.0, slot_h + dia + label_h)
    }

    /// Draw the knob in `rect` without taking space in `ui`'s layout: for faceplates that
    /// place every control at fixed points. The knob is centred across `rect` and sits at its
    /// top. Same gestures and response as adding it.
    pub fn show_at(self, ui: &mut Ui, rect: egui::Rect) -> Response {
        let size = self.desired_size(ui);
        let at =
            egui::Rect::from_min_size(Pos2::new(rect.center().x - size.x / 2.0, rect.top()), size);
        self.draw(ui, at)
    }

    /// Whether the typed-value field of the knob with `id_salt` (or label) and `slot` is
    /// open in `ui`: a page that writes the value beside a knob hides it while it is typed.
    #[must_use]
    pub fn typing(ui: &Ui, id_salt: impl std::hash::Hash, slot: &str) -> bool {
        entry::is_open(ui.ctx(), Self::key(ui, egui::Id::new(id_salt), slot))
    }

    fn key(ui: &Ui, salt: egui::Id, slot: &str) -> egui::Id {
        Self::id(ui, salt, slot).with("typed")
    }

    fn id(ui: &Ui, salt: egui::Id, slot: &str) -> egui::Id {
        ui.id().with(("zs-knob", salt, slot))
    }

    /// Slot line height, ring diameter, caption height and caption width.
    fn extent(&self, ui: &Ui) -> (f32, f32, f32, f32) {
        let mini = self.size == KnobSize::Mini;
        let slot_h = if self.slot.is_empty() || mini {
            0.0
        } else {
            KNOB_SLOT_H
        };
        let label_h = if self.label.is_empty() || mini {
            0.0
        } else {
            KNOB_LABEL_GAP + Type::CAPTION.size
        };
        let label_w = if mini {
            0.0
        } else {
            tracked_width(ui.painter(), Type::CAPTION, self.label)
        };
        (slot_h, self.size.diameter(), label_h, label_w)
    }
}

fn arc_points(c: Pos2, r: f32, from: f32, to: f32) -> Vec<Pos2> {
    let n = ((to - from).abs() / SWEEP * 64.0).ceil().max(2.0) as usize;
    (0..=n)
        .map(|i| {
            let a = from + (to - from) * i as f32 / n as f32;
            c + Vec2::angled(a) * r
        })
        .collect()
}

impl Widget for Knob<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let (rect, _) = ui.allocate_exact_size(self.desired_size(ui), Sense::hover());
        self.draw(ui, rect)
    }
}

impl Knob<'_> {
    #[expect(
        clippy::too_many_lines,
        reason = "one gesture table and one drawing, kept together so they read as one widget"
    )]
    fn draw(self, ui: &mut Ui, rect: egui::Rect) -> Response {
        let skin = Skin::current(ui.ctx());
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let (slot_h, dia, _, _) = self.extent(ui);
        let mini = self.size == KnobSize::Mini;
        let center = Pos2::new(rect.center().x, rect.top() + slot_h + dia * 0.5);
        let circle = egui::Rect::from_center_size(center, Vec2::splat(dia + 8.0));
        let salt = self.id_salt.unwrap_or_else(|| egui::Id::new(self.label));
        let id = Self::id(ui, salt, self.slot);
        let mut resp = ui.interact(circle, id, Sense::click_and_drag());
        let key = Self::key(ui, salt, self.slot);
        let typable = !mini || self.entry_at.is_some();

        let signed = self.signed;
        let plain = move |v: i32| {
            if signed && v > 0 {
                format!("+{v}")
            } else {
                v.to_string()
            }
        };
        let fmt: &dyn Fn(i32) -> String = self.format.unwrap_or(&plain);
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
                // One wheel notch is one step: read the raw delta (egui spreads the smoothed one
                // over several frames) and swallow the smoothed one so no parent scrolls.
                let scroll = ui.input_mut(|i| {
                    i.smooth_scroll_delta.y = 0.0;
                    i.raw_scroll_delta.y
                });
                if scroll.abs() > 0.5 {
                    let step = if scroll > 0.0 {
                        self.wheel_step
                    } else {
                        -self.wheel_step
                    };
                    *self.value = (*self.value + step).clamp(lo, hi);
                }
            }
        }
        if resp.double_clicked() && !alt && typable {
            entry::open(ui.ctx(), key, fmt(*self.value));
        }
        let read = |t: &str| match self.parse {
            Some(parse) => parse(t).map(|v| v.clamp(lo, hi)),
            None => entry::read(t, lo, hi, fmt),
        };
        let field = self
            .entry_at
            .unwrap_or_else(|| egui::Rect::from_center_size(center, vec2(dia * 0.8, 30.0)));
        if let Some(v) = entry::show(ui, key, field, &read) {
            *self.value = v;
        }
        if *self.value != before {
            resp.mark_changed();
        }

        let v = (*self.value).clamp(lo, hi);
        // The number and the stored comparison read the value itself when it may stand
        // outside the range; the ring stops at the range's end.
        let shown = if self.overrange { *self.value } else { v };
        let f = (v - lo) as f32 / span;
        let origin = self
            .origin
            .map_or(0.0, |o| (o.clamp(lo, hi) - lo) as f32 / span);
        let hot = resp.dragged() || self.stored.is_some_and(|s| s != shown);
        let track = if resp.hovered() {
            skin.ink_3()
        } else {
            skin.line_hi()
        };
        let r = dia * 0.5;
        let p = ui.painter();
        ring(p, &skin, center, r, f, origin, hot, self.style, track);

        if let Some(style) = self.size.value_type()
            && !entry::is_open(ui.ctx(), key)
        {
            let t = fmt(shown);
            let n = t.chars().count() as f32;
            let size = style.size.min(dia * 0.62 / (n * 0.6));
            paint_tracked(
                p,
                center,
                Align2::CENTER_CENTER,
                &t,
                style.sized(size),
                skin.ink,
            );
        }
        if !mini && !self.slot.is_empty() {
            paint_tracked(
                p,
                Pos2::new(center.x, rect.top() + Type::SUBLABEL.size / 2.0),
                Align2::CENTER_CENTER,
                self.slot,
                Type::SUBLABEL,
                skin.ink_3(),
            );
        }
        if !mini && !self.label.is_empty() {
            let col = if resp.hovered() || resp.dragged() {
                skin.ink
            } else {
                skin.ink_2()
            };
            paint_tracked(
                p,
                Pos2::new(
                    center.x,
                    center.y + r + KNOB_LABEL_GAP + Type::CAPTION.size / 2.0,
                ),
                Align2::CENTER_CENTER,
                self.label,
                Type::CAPTION,
                col,
            );
        }
        // Report the whole widget (slot line, ring, caption), not just the ring's hit area.
        resp.rect = rect;
        resp.widget_info(|| egui::WidgetInfo::slider(true, f64::from(shown), self.label));
        resp
    }
}

/// The one ring drawing behind [`Knob`] and [`paint_ring`]: the `track` circle, the arc from
/// `origin` to `frac` (0..=1 along the 270° sweep, either direction) and the dot at `frac`.
/// The arc shows when it has length and the knob is `hot` or arc-styled; the dot is accent
/// when `hot`, ink otherwise.
#[allow(
    clippy::too_many_arguments,
    reason = "a paint call with the ring's whole state"
)]
fn ring(
    painter: &egui::Painter,
    skin: &Skin,
    center: Pos2,
    radius: f32,
    frac: f32,
    origin: f32,
    hot: bool,
    style: KnobStyle,
    track: Color32,
) {
    painter.circle_stroke(center, radius, Stroke::new(metrics::STROKE_RING, track));
    // Radius 10 is the Mini ring; the other classes are all 32 or more.
    let mini = radius <= 12.0;
    let ink = if hot { skin.accent } else { skin.ink };
    let (from, to) = (START + SWEEP * origin, START + SWEEP * frac);
    if (frac - origin).abs() > 0.001 && (hot || style == KnobStyle::Arc) {
        painter.add(Shape::line(
            arc_points(center, radius, from, to),
            Stroke::new(if mini { 1.5 } else { metrics::STROKE_ARC }, ink),
        ));
    }
    painter.circle_filled(
        center + Vec2::angled(to) * radius,
        if mini { 2.5 } else { (radius * 0.08).max(3.5) },
        ink,
    );
}

/// Paint a value ring the way [`Knob`] does: the `radius` track, the arc from `origin` to
/// `frac` (both 0..=1 along the 270° sweep) and the dot, in accent when `hot`. For controls
/// that keep their own gestures but must look like a knob (a level trim in a header).
#[allow(
    clippy::too_many_arguments,
    reason = "a paint call with the ring's whole state"
)]
pub fn paint_ring(
    painter: &egui::Painter,
    skin: &Skin,
    center: Pos2,
    radius: f32,
    frac: f32,
    origin: f32,
    hot: bool,
    style: KnobStyle,
) {
    ring(
        painter,
        skin,
        center,
        radius,
        frac,
        origin,
        hot,
        style,
        skin.line_hi(),
    );
}

/// Paint an empty knob slot: the track ring alone with a dash inside, for a control that is
/// not there on this page.
pub fn paint_empty_ring(painter: &egui::Painter, skin: &Skin, center: Pos2, size: KnobSize) {
    painter.circle_stroke(
        center,
        size.diameter() * 0.5,
        Stroke::new(metrics::STROKE_RING, skin.line()),
    );
    if size != KnobSize::Mini {
        paint_tracked(
            painter,
            center,
            Align2::CENTER_CENTER,
            "—",
            Type::VALUE_SM,
            skin.ink_off(),
        );
    }
}
