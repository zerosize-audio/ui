//! Controls that stand for a piece of hardware: LEDs, pads, meters, waveforms, slice rows.

use egui::{
    Align2, Color32, CornerRadius, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind,
    Ui, Vec2, Widget, vec2,
};

use crate::{Skin, Type, entry, text::paint_tracked, text::tracked_width};

/// Paint an LED of `color` at `brightness` (0..=255) centred at `c`: a glow of two soft discs
/// and the dot. Dark, it shows as an unlit `grid` dot.
pub fn led(painter: &Painter, c: Pos2, radius: f32, color: Color32, brightness: u8) {
    let skin = Skin::current(painter.ctx());
    painter.circle_filled(c, radius, skin.grid());
    if brightness == 0 {
        return;
    }
    let b = f32::from(brightness) / 255.0;
    let a = |x: f32| Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), x as u8);
    painter.circle_filled(c, radius * 3.0, a(b * 36.0));
    painter.circle_filled(c, radius * 1.8, a(b * 60.0));
    painter.circle_filled(c, radius, a(40.0 + b * 215.0));
}

/// Paint an RGB LED from its three channels: the hue at full value, the brightest channel
/// driving the glow.
pub fn led_rgb(painter: &Painter, c: Pos2, radius: f32, rgb: [u8; 3]) {
    let level = rgb.iter().copied().max().unwrap_or(0);
    let scale = if level == 0 {
        0.0
    } else {
        255.0 / f32::from(level)
    };
    let [r, g, b] = rgb.map(|v| (f32::from(v) * scale) as u8);
    led(painter, c, radius, Color32::from_rgb(r, g, b), level);
}

/// A spinning 270° accent arc for work in progress. Call `ctx.request_repaint()` while shown.
pub fn spinner(painter: &Painter, c: Pos2, radius: f32, time: f64) {
    let skin = Skin::current(painter.ctx());
    let start = (time * 5.0) as f32;
    let pts = (0..=24)
        .map(|i| c + Vec2::angled(start + i as f32 / 24.0 * std::f32::consts::PI * 1.5) * radius)
        .collect();
    painter.add(Shape::line(pts, Stroke::new(1.6_f32, skin.accent)));
}

/// A thin horizontal bar, `frac` of it lit: capacity (USED 1.2 / 15.5 MB), a mix amount.
/// Track in `line`, lit part in ink (or accent with [`accent`](Self::accent)).
#[must_use = "add it with `ui.add(...)`"]
pub struct Bar {
    frac: f32,
    size: Vec2,
    accent: bool,
}

impl Bar {
    pub fn new(frac: f32) -> Self {
        Self {
            frac,
            size: vec2(140.0, 2.0),
            accent: false,
        }
    }
    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.size = vec2(w, h);
        self
    }
    pub fn accent(mut self, accent: bool) -> Self {
        self.accent = accent;
        self
    }
}

impl Widget for Bar {
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let (rect, resp) =
            ui.allocate_exact_size(vec2(self.size.x, self.size.y.max(8.0)), Sense::hover());
        let track = Rect::from_center_size(rect.center(), self.size);
        ui.painter().rect_filled(track, 0.0, skin.line());
        let lit = Rect::from_min_size(
            track.min,
            vec2(track.width() * self.frac.clamp(0.0, 1.0), track.height()),
        );
        ui.painter()
            .rect_filled(lit, 0.0, if self.accent { skin.accent } else { skin.ink });
        resp
    }
}

/// Level meter: bottom of the scale.
pub const METER_FLOOR_DB: f32 = -60.0;
/// Level meter: top of the scale, a little headroom above full scale.
pub const METER_TOP_DB: f32 = 6.0;
/// Peak-hold fall rate, dB per second.
pub const METER_FALL_DB_S: f32 = 24.0;

/// Smooth a linear `peak` (0..) into dBFS with a falling hold kept in egui memory under
/// `id_salt`: rises instantly, falls at [`METER_FALL_DB_S`]. Feed the result to
/// [`LevelMeter`]. Keep repainting while audio runs.
pub fn meter_ballistics(ui: &Ui, id_salt: impl std::hash::Hash, peak: f32) -> f32 {
    let id = ui.id().with(("zs-meter", id_salt));
    let dt = ui.input(|i| i.unstable_dt).min(0.1);
    let db = if peak > 0.0 {
        20.0 * peak.log10()
    } else {
        METER_FLOOR_DB
    };
    let held = ui
        .ctx()
        .data(|d| d.get_temp::<f32>(id))
        .unwrap_or(METER_FLOOR_DB);
    let next = db.max(held - METER_FALL_DB_S * dt).max(METER_FLOOR_DB);
    ui.ctx().data_mut(|d| d.insert_temp(id, next));
    next
}

/// Horizontal level meter: `line` track, ink level, an accent tick at 0 dBFS; above
/// 0 dBFS (or [`hot`](Self::hot)) the level turns accent. Optional dBFS readout under it,
/// a peak-hold dot, its own dB scale and scale marks.
#[must_use = "add it with `ui.add(...)`"]
pub struct LevelMeter {
    db: f32,
    width: f32,
    readout: bool,
    scale: Option<fn(f32) -> f32>,
    peak: Option<f32>,
    hot: f32,
    thickness: f32,
    ticks: &'static [f32],
}

impl LevelMeter {
    /// A meter showing `db` dBFS (usually from [`meter_ballistics`]).
    pub fn new(db: f32) -> Self {
        Self {
            db,
            width: 136.0,
            readout: false,
            scale: None,
            peak: None,
            hot: 0.0,
            thickness: 2.0,
            ticks: &[],
        }
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
    /// Write the level under the bar (-25.0 DBFS).
    pub fn readout(mut self, on: bool) -> Self {
        self.readout = on;
        self
    }
    /// Where a level in dBFS sits along the meter, 0..=1. Defaults to [`LevelMeter::frac`]
    /// (linear in dB from [`METER_FLOOR_DB`] to [`METER_TOP_DB`]); an analyzer may spread the
    /// top of the scale (a power curve over -60..0).
    pub fn scale(mut self, scale: fn(f32) -> f32) -> Self {
        self.scale = Some(scale);
        self
    }
    /// A peak-hold dot at `db` dBFS.
    pub fn peak(mut self, db: f32) -> Self {
        self.peak = Some(db);
        self
    }
    /// Above this level (dBFS, default 0) the level and the peak dot turn accent.
    pub fn hot(mut self, db: f32) -> Self {
        self.hot = db;
        self
    }
    /// Thickness of the lit level, in points (default 2, the track's).
    pub fn thickness(mut self, t: f32) -> Self {
        self.thickness = t.max(1.0);
        self
    }
    /// Scale marks under the meter: a short tick and the dB value at each.
    pub fn ticks(mut self, ticks: &'static [f32]) -> Self {
        self.ticks = ticks;
        self
    }

    /// Position of `db` on the scale, 0..=1.
    #[must_use]
    pub fn frac(db: f32) -> f32 {
        ((db - METER_FLOOR_DB) / (METER_TOP_DB - METER_FLOOR_DB)).clamp(0.0, 1.0)
    }
}

/// From a [`LevelMeter`]'s track centre down to its scale ticks, and their length.
const METER_TICK_GAP: f32 = 18.0;
const METER_TICK_LEN: f32 = 6.0;
/// From a [`LevelMeter`]'s track centre down to the centre of its scale labels.
const METER_TICK_LABEL: f32 = 37.0;

impl Widget for LevelMeter {
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let lit_h = self.thickness;
        // The track sits 5 down; a thicker level or a peak dot needs room above it.
        let dot_d = if self.peak.is_some() {
            2.0 * lit_h + 2.0
        } else {
            0.0
        };
        let room = (lit_h.max(dot_d) / 2.0 - 1.0).max(0.0).ceil();
        let marks = if self.ticks.is_empty() {
            0.0
        } else {
            METER_TICK_LABEL + 8.0
        };
        let h = if self.readout { 34.0 } else { 10.0 } + 2.0 * room + marks;
        let (rect, resp) = ui.allocate_exact_size(vec2(self.width, h), Sense::hover());
        let track = Rect::from_min_size(
            Pos2::new(rect.left(), rect.top() + 4.0 + room),
            vec2(self.width, 2.0),
        );
        let frac = self.scale.unwrap_or(Self::frac);
        let x_of = |db: f32| track.left() + track.width() * frac(db).clamp(0.0, 1.0);
        let p = ui.painter();
        p.rect_filled(track, 0.0, skin.line());
        let lit = Rect::from_min_max(
            Pos2::new(track.left(), track.center().y - lit_h / 2.0),
            Pos2::new(x_of(self.db), track.center().y + lit_h / 2.0),
        );
        let hot = |db: f32| if db > self.hot { skin.accent } else { skin.ink };
        p.rect_filled(lit, 0.0, hot(self.db));
        let zero = x_of(0.0);
        p.vline(
            zero,
            (track.top() - 3.0)..=(track.bottom() + 3.0),
            Stroke::new(1.0_f32, skin.accent),
        );
        if let Some(peak) = self.peak {
            p.circle_filled(
                Pos2::new(x_of(peak), track.center().y),
                lit_h + 1.0,
                hot(peak),
            );
        }
        for &db in self.ticks {
            let x = x_of(db);
            let y = track.center().y;
            p.vline(
                x,
                (y + METER_TICK_GAP)..=(y + METER_TICK_GAP + METER_TICK_LEN),
                Stroke::new(1.0_f32, skin.ink_3()),
            );
            paint_tracked(
                p,
                Pos2::new(x, y + METER_TICK_LABEL),
                Align2::CENTER_CENTER,
                &format!("{db:.0}"),
                Type::SUBLABEL,
                skin.ink_3(),
            );
        }
        if self.readout {
            let t = if self.db <= METER_FLOOR_DB {
                "-INF DBFS".to_owned()
            } else {
                format!("{:.1} DBFS", self.db)
            };
            paint_tracked(
                p,
                Pos2::new(rect.center().x, rect.bottom() - marks),
                Align2::CENTER_BOTTOM,
                &t,
                Type::CAPTION,
                skin.ink_3(),
            );
        }
        resp
    }
}

/// What a [`Pad`] shows besides its number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PadState {
    /// Held by any source (editor, MIDI, host): accent outline and raised fill.
    pub held: bool,
    /// LED brightness, 0..=255.
    pub led: u8,
}

/// Momentary pad: a rounded square with its LED above a mono number. Press-and-hold: read
/// `response.is_pointer_button_down_on()` each frame for the editor's own press.
#[must_use = "add it with `ui.add(...)`"]
pub struct Pad<'a> {
    label: &'a str,
    state: PadState,
    size: Vec2,
}

impl<'a> Pad<'a> {
    pub fn new(label: &'a str, state: PadState) -> Self {
        Self {
            label,
            state,
            size: vec2(128.0, 70.0),
        }
    }
    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.size = vec2(w, h);
        self
    }
}

impl Widget for Pad<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let (rect, resp) = ui.allocate_exact_size(self.size, Sense::click_and_drag());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let down = self.state.held || resp.is_pointer_button_down_on();
        let lit = down || self.state.led > 24;
        let p = ui.painter();
        let r = CornerRadius::same(crate::metrics::RADIUS_LG);
        p.rect_filled(rect, r, if down { skin.press() } else { skin.ground });
        let border = if down {
            skin.accent
        } else if resp.hovered() {
            skin.ink
        } else {
            skin.line_hi()
        };
        p.rect_stroke(rect, r, Stroke::new(1.0_f32, border), StrokeKind::Inside);
        led(
            p,
            Pos2::new(rect.center().x, rect.top() + 23.0),
            3.0,
            skin.accent,
            self.state.led.max(if down { 255 } else { 0 }),
        );
        paint_tracked(
            p,
            Pos2::new(rect.center().x, rect.top() + 46.0),
            Align2::CENTER_CENTER,
            self.label,
            Type {
                mono: true,
                size: 18.0,
                tracking: 2.0,
            },
            if lit { skin.ink } else { skin.ink_2() },
        );
        resp
    }
}

/// A row of slice (or step) nodes on a hairline, numbered underneath: the current one a
/// solid accent dot, the others ink rings. Shows at most `window` nodes, paging to the
/// window holding the current one. Returns the slice clicked.
#[must_use = "add it with `ui.add(...)`"]
pub struct SliceRow<'a> {
    total: usize,
    current: Option<usize>,
    caption: &'a str,
    window: usize,
    clicked: Option<&'a mut Option<usize>>,
}

impl<'a> SliceRow<'a> {
    pub fn new(total: usize, current: Option<usize>) -> Self {
        Self {
            total,
            current,
            caption: "SLICES",
            window: 32,
            clicked: None,
        }
    }
    pub fn caption(mut self, caption: &'a str) -> Self {
        self.caption = caption;
        self
    }
    pub fn window(mut self, n: usize) -> Self {
        self.window = n.max(1);
        self
    }
    /// Receive the index of a clicked node.
    pub fn on_click(mut self, out: &'a mut Option<usize>) -> Self {
        self.clicked = Some(out);
        self
    }
}

impl Widget for SliceRow<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
        let p = ui.painter().clone();
        let y = rect.top() + 8.0;
        let left = if self.caption.is_empty() {
            rect.left()
        } else {
            paint_tracked(
                &p,
                Pos2::new(rect.left(), y - 6.0),
                Align2::LEFT_CENTER,
                self.caption,
                Type::CAPTION,
                skin.ink_2(),
            );
            rect.left() + 96.0
        };
        p.hline(
            (left + 14.0)..=(rect.right() - 30.0),
            y,
            Stroke::new(1.0_f32, skin.line()),
        );
        if self.total == 0 {
            return resp;
        }
        let window = self.window.min(self.total);
        let first = self
            .current
            .map_or(0, |c| c.min(self.total - 1) / window * window);
        let shown = window.min(self.total - first);
        let col = (rect.right() - left) / window as f32;
        let mut clicked = None;
        for k in 0..shown {
            let idx = first + k;
            let c = Pos2::new(left + col * (k as f32 + 0.5), y);
            let on = self.current == Some(idx);
            let r = ui.interact(
                Rect::from_center_size(c, Vec2::splat(18.0)),
                resp.id.with(idx),
                Sense::click(),
            );
            if r.clicked() {
                clicked = Some(idx);
            }
            if on {
                p.circle_filled(c, 6.0, skin.accent);
            } else {
                p.circle_filled(c, 6.0, skin.ground);
                p.circle_stroke(
                    c,
                    5.25,
                    Stroke::new(1.5_f32, if r.hovered() { skin.accent } else { skin.ink }),
                );
            }
            let n = (idx + 1).to_string();
            paint_tracked(
                &p,
                Pos2::new(c.x, y + 21.0),
                Align2::CENTER_CENTER,
                &n,
                Type::SUBLABEL.sized(11.0),
                if on { skin.accent } else { skin.ink_3() },
            );
        }
        if let Some(out) = self.clicked {
            *out = clicked;
        }
        resp
    }
}

/// Room above and below a [`StepBar`]'s box for its value and its number.
const STEP_TEXT_H: f32 = 28.0;

/// One sequencer step: a tall outlined box filled from the bottom to its value, the value
/// above it and the step's number under it. Values outside the bar's range can stand for a
/// word ([`label`](Self::label): RST) or a rest ([`rest`](Self::rest): OFF, dimmed).
///
/// The fill is `ink_2`, and **accent** while the value differs from [`stored`](Self::stored).
/// A press or drag puts the value under the pointer; Alt-click sets
/// [`default`](Self::default) (else `stored`, else the range start); right-click toggles the
/// rest, back to the middle of the range; double-click types (the double-click's presses are
/// undone first). Enter sets, Escape cancels.
///
/// # Examples
///
/// ```
/// # egui::__run_test_ui(|ui| {
/// let mut step = 64;
/// ui.add(zerosize_ui::StepBar::new(&mut step, 0..=100).number("1").rest(101, "OFF"));
/// # });
/// ```
#[must_use = "add it with `ui.add(...)`"]
pub struct StepBar<'a> {
    value: &'a mut i32,
    range: std::ops::RangeInclusive<i32>,
    size: Vec2,
    number: &'a str,
    stored: Option<i32>,
    default: Option<i32>,
    labels: &'a [(i32, &'a str)],
    rest: Option<(i32, &'a str)>,
    format: Option<&'a dyn Fn(i32) -> String>,
    parse: Option<entry::Reader<'a>>,
    id_salt: Option<egui::Id>,
}

impl<'a> StepBar<'a> {
    /// `range` is what the bar spans; values outside it are words ([`label`](Self::label),
    /// [`rest`](Self::rest)).
    pub fn new(value: &'a mut i32, range: std::ops::RangeInclusive<i32>) -> Self {
        Self {
            value,
            range,
            size: vec2(60.0, 300.0),
            number: "",
            stored: None,
            default: None,
            labels: &[],
            rest: None,
            format: None,
            parse: None,
            id_salt: None,
        }
    }
    /// Size of the box; the value and number add [`StepBar::TEXT_H`] above and below.
    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.size = vec2(w, h);
        self
    }
    /// The step's number, under the box.
    pub fn number(mut self, number: &'a str) -> Self {
        self.number = number;
        self
    }
    /// The value in the stored pattern; a different value fills in accent.
    pub fn stored(mut self, v: i32) -> Self {
        self.stored = Some(v);
        self
    }
    /// The value Alt-click sets (a reset step, say).
    pub fn default(mut self, v: i32) -> Self {
        self.default = Some(v);
        self
    }
    /// Values outside the bar's range shown as a word in the box, in ink (RST).
    pub fn label(mut self, labels: &'a [(i32, &'a str)]) -> Self {
        self.labels = labels;
        self
    }
    /// The rest value and its word (OFF): drawn dimmed; right-click toggles it.
    pub fn rest(mut self, v: i32, text: &'a str) -> Self {
        self.rest = Some((v, text));
        self
    }
    /// How a value is shown above the box and typed back.
    pub fn format(mut self, f: &'a dyn Fn(i32) -> String) -> Self {
        self.format = Some(f);
        self
    }
    /// Read typed text with `parse`, which may return a word's value or the rest. Without
    /// it, typed text reads as the bar's values, a label's or the rest's word.
    pub fn parse(mut self, parse: entry::Reader<'a>) -> Self {
        self.parse = Some(parse);
        self
    }
    /// Tell steps apart (the step's parameter).
    pub fn id_salt(mut self, salt: impl std::hash::Hash) -> Self {
        self.id_salt = Some(egui::Id::new(salt));
        self
    }

    /// Room above and below the box for the value and the number.
    pub const TEXT_H: f32 = STEP_TEXT_H;
}

/// The word a [`StepBar`] shows for `v`, if it is one, and whether it is the (dimmed) rest.
fn step_word<'a>(
    labels: &[(i32, &'a str)],
    rest: Option<(i32, &'a str)>,
    v: i32,
) -> Option<(&'a str, bool)> {
    labels
        .iter()
        .find(|(w, _)| *w == v)
        .map(|(_, t)| (*t, false))
        .or_else(|| rest.filter(|(r, _)| *r == v).map(|(_, t)| (t, true)))
}

impl Widget for StepBar<'_> {
    #[expect(
        clippy::too_many_lines,
        reason = "the step's gestures and its drawing share one geometry"
    )]
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let span = (hi - lo).max(1) as f32;
        let (outer, _) =
            ui.allocate_exact_size(self.size + vec2(0.0, 2.0 * STEP_TEXT_H), Sense::hover());
        let boxed = Rect::from_min_size(outer.min + vec2(0.0, STEP_TEXT_H), self.size);
        let id = ui
            .id()
            .with(("zs-step-bar", self.id_salt.unwrap_or(egui::Id::NULL)));
        let mut resp = ui.interact(boxed, id, Sense::click_and_drag());
        let key = id.with("typed");
        let value_at = Rect::from_center_size(
            Pos2::new(boxed.center().x, boxed.top() - STEP_TEXT_H / 2.0),
            vec2(self.size.x + 8.0, STEP_TEXT_H),
        );
        let plain = |v: i32| v.to_string();
        let fmt: &dyn Fn(i32) -> String = self.format.unwrap_or(&plain);
        let (labels, rest_word) = (self.labels, self.rest);
        let show =
            |v: i32| step_word(labels, rest_word, v).map_or_else(|| fmt(v), |(t, _)| t.to_owned());
        let before = *self.value;
        let alt = ui.input(|i| i.modifiers.alt);

        let restore = entry::before_press(ui, &resp, *self.value);
        if let Some(b) = restore {
            *self.value = b;
        } else if resp.clicked() && alt {
            *self.value = self.default.or(self.stored).unwrap_or(lo);
        } else if !alt
            && !entry::is_open(ui.ctx(), key)
            && (resp.dragged() || resp.clicked())
            && let Some(p) = resp.interact_pointer_pos()
        {
            let f = ((boxed.bottom() - p.y) / boxed.height()).clamp(0.0, 1.0);
            *self.value = lo + (f * span).round() as i32;
        }
        if resp.secondary_clicked()
            && let Some((r, _)) = rest_word
        {
            *self.value = if *self.value == r { lo.midpoint(hi) } else { r };
        }
        if restore.is_some() && !alt {
            entry::open(ui.ctx(), key, show(*self.value));
        }
        let parse = self.parse;
        let read = |t: &str| {
            if let Some(parse) = parse {
                return parse(t);
            }
            let typed = t.trim().to_uppercase();
            labels
                .iter()
                .copied()
                .chain(rest_word)
                .find(|(_, w)| w.to_uppercase() == typed)
                .map(|(v, _)| v)
                .or_else(|| entry::read(t, lo, hi, fmt))
        };
        if let Some(v) = entry::show(ui, key, value_at, &read) {
            *self.value = v;
        }
        if *self.value != before {
            resp.mark_changed();
        }

        let v = *self.value;
        let p = ui.painter();
        let outline = if resp.hovered() {
            skin.ink_3()
        } else {
            skin.line_hi()
        };
        p.rect_stroke(
            boxed,
            CornerRadius::same(crate::metrics::RADIUS_SM),
            Stroke::new(1.0_f32, outline),
            StrokeKind::Inside,
        );
        let typing = entry::is_open(ui.ctx(), key);
        if let Some((word, dim)) = step_word(labels, rest_word, v) {
            paint_tracked(
                p,
                boxed.center(),
                Align2::CENTER_CENTER,
                word,
                Type::CAPTION,
                if dim { skin.ink_3() } else { skin.ink },
            );
        } else {
            let f = ((v.clamp(lo, hi) - lo) as f32 / span).clamp(0.0, 1.0);
            let bar = Rect::from_min_max(
                Pos2::new(boxed.left() + 6.0, boxed.bottom() - boxed.height() * f),
                Pos2::new(boxed.right() - 6.0, boxed.bottom() - 2.0),
            );
            let changed = self.stored.is_some_and(|s| s != v);
            p.rect_filled(
                bar,
                CornerRadius::same(1),
                if changed { skin.accent } else { skin.ink_2() },
            );
            if !typing {
                paint_tracked(
                    p,
                    value_at.center(),
                    Align2::CENTER_CENTER,
                    &fmt(v),
                    Type::VALUE_SM,
                    skin.ink,
                );
            }
        }
        if !self.number.is_empty() {
            paint_tracked(
                p,
                Pos2::new(boxed.center().x, boxed.bottom() + 16.0),
                Align2::CENTER_CENTER,
                self.number,
                Type::SUBLABEL,
                skin.ink_2(),
            );
        }
        resp.rect = outer;
        resp.widget_info(|| egui::WidgetInfo::slider(true, f64::from(v), self.number));
        resp
    }
}

/// Smallest kept fraction of a cropped waveform.
const CROP_MIN_GAP: f32 = 0.01;

/// Min/max of an audio buffer in fixed columns: compute once per sample edit, then draw
/// every frame with [`Waveform`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Peaks {
    /// `(min, max)` per column, -1..=1.
    pub cols: Vec<(f32, f32)>,
}

impl Peaks {
    /// Columns kept per buffer.
    pub const COLUMNS: usize = 1024;

    /// Peaks of samples in -1..=1.
    ///
    /// # Examples
    ///
    /// ```
    /// let p = zerosize_ui::Peaks::from_samples(&[0.0, 0.5, -1.0, 0.25]);
    /// assert_eq!(p.amplitude(0.0, 1.0), 1.0);
    /// ```
    #[must_use]
    pub fn from_samples(samples: &[f32]) -> Self {
        if samples.is_empty() {
            return Self::default();
        }
        let n = Self::COLUMNS.min(samples.len());
        let cols = (0..n)
            .map(|c| {
                let a = c * samples.len() / n;
                let b = ((c + 1) * samples.len() / n).max(a + 1);
                samples[a..b]
                    .iter()
                    .fold((1.0_f32, -1.0_f32), |(lo, hi), &s| (lo.min(s), hi.max(s)))
            })
            .collect();
        Self { cols }
    }

    /// Largest magnitude between fractions `t0` and `t1` of the buffer.
    #[must_use]
    pub fn amplitude(&self, t0: f32, t1: f32) -> f32 {
        let n = self.cols.len();
        if n == 0 {
            return 0.0;
        }
        let a = ((t0 * n as f32) as usize).min(n - 1);
        let b = ((t1 * n as f32).ceil() as usize).clamp(a + 1, n);
        self.cols[a..b]
            .iter()
            .fold(0.0_f32, |m, &(lo, hi)| m.max(-lo).max(hi))
    }
}

/// A sample drawn as a row of 3.5 px bars in a recessed well, with slice numbers under it.
/// The first bar of each slice is full ink, the rest a step lighter; the playing slice is
/// accent. With [`crop`](Self::crop), handles at both ends drag the kept range and the cut
/// parts dim.
#[must_use = "add it with `ui.add(...)`"]
pub struct Waveform<'a> {
    peaks: &'a Peaks,
    slices: u32,
    playing: Option<u32>,
    crop: Option<&'a mut (f32, f32)>,
    size: Vec2,
}

impl<'a> Waveform<'a> {
    pub fn new(peaks: &'a Peaks) -> Self {
        Self {
            peaks,
            slices: 1,
            playing: None,
            crop: None,
            size: vec2(550.0, 170.0),
        }
    }
    /// Number of slices to mark and number.
    pub fn slices(mut self, n: u32) -> Self {
        self.slices = n.max(1);
        self
    }
    /// The slice playing now.
    pub fn playing(mut self, slice: Option<u32>) -> Self {
        self.playing = slice;
        self
    }
    /// Edit the kept range (fractions 0..=1) with drag handles.
    pub fn crop(mut self, range: &'a mut (f32, f32)) -> Self {
        self.crop = Some(range);
        self
    }
    /// Size of the well (slice numbers add 26 px under it).
    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.size = vec2(w, h);
        self
    }
}

impl Widget for Waveform<'_> {
    #[expect(
        clippy::too_many_lines,
        reason = "bars, numbers and crop handles share one geometry"
    )]
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let (outer, mut resp) = ui.allocate_exact_size(self.size + vec2(0.0, 26.0), Sense::hover());
        let rect = Rect::from_min_size(outer.min, self.size);
        let p = ui.painter().clone();
        p.rect_filled(
            rect,
            CornerRadius::same(crate::metrics::RADIUS_LG),
            skin.well(),
        );
        p.rect_stroke(
            rect,
            CornerRadius::same(crate::metrics::RADIUS_LG),
            Stroke::new(1.0_f32, skin.line()),
            StrokeKind::Inside,
        );
        let inner = rect.shrink2(vec2(14.0, 16.0));
        let (bar_w, gap) = (3.5_f32, 2.0_f32);
        let count = ((inner.width() + gap) / (bar_w + gap)).floor().max(1.0) as usize;
        let step = (inner.width() + gap) / count as f32;
        let slices = self.slices;
        let soft = skin.mix(0.6);
        for i in 0..count {
            let (t0, t1) = (i as f32 / count as f32, (i + 1) as f32 / count as f32);
            let h = (self.peaks.amplitude(t0, t1) * inner.height()).max(2.0);
            let slice = (t0 * slices as f32) as u32;
            let starts = i == 0 || ((i - 1) as f32 / count as f32 * slices as f32) as u32 != slice;
            let color = match (self.playing == Some(slice), starts) {
                (true, _) => skin.accent,
                (false, true) => skin.ink,
                (false, false) => soft,
            };
            let x = inner.left() + i as f32 * step;
            p.rect_filled(
                Rect::from_center_size(
                    Pos2::new(x + bar_w / 2.0, inner.center().y),
                    vec2(bar_w, h),
                ),
                0.0,
                color,
            );
        }
        let every = (slices as f32 * 26.0 / inner.width()).ceil().max(1.0) as usize;
        for s in (0..slices).step_by(every) {
            let x = inner.left() + (s as f32 + 0.5) / slices as f32 * inner.width();
            let col = if self.playing == Some(s) {
                skin.accent
            } else {
                skin.ink_3()
            };
            paint_tracked(
                &p,
                Pos2::new(x, rect.bottom() + 14.0),
                Align2::CENTER_CENTER,
                &(s + 1).to_string(),
                Type::SUBLABEL.sized(11.0),
                col,
            );
        }
        let Some(crop) = self.crop else { return resp };
        let x_of = |t: f32| inner.left() + t * inner.width();
        let g = skin.ground;
        let dim = Color32::from_rgba_unmultiplied(g.r(), g.g(), g.b(), 200);
        if crop.0 > 0.0 {
            p.rect_filled(
                Rect::from_min_max(rect.min, Pos2::new(x_of(crop.0), rect.bottom())),
                0.0,
                dim,
            );
        }
        if crop.1 < 1.0 {
            p.rect_filled(
                Rect::from_min_max(Pos2::new(x_of(crop.1), rect.top()), rect.max),
                0.0,
                dim,
            );
        }
        for k in 0..2 {
            let t = if k == 0 { crop.0 } else { crop.1 };
            let x = x_of(t);
            let hit =
                Rect::from_center_size(Pos2::new(x, rect.center().y), vec2(14.0, rect.height()));
            let r = ui
                .interact(hit, resp.id.with(("crop", k)), Sense::drag())
                .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
            let hot = r.hovered() || r.dragged();
            let cut = (k == 0 && t > 0.0) || (k == 1 && t < 1.0);
            let c = if hot || cut {
                skin.accent
            } else {
                skin.ink_off()
            };
            p.vline(
                x,
                (rect.top() + 1.0)..=(rect.bottom() - 1.0),
                Stroke::new(if hot { 2.0_f32 } else { 1.0 }, c),
            );
            let tab = if k == 0 {
                Rect::from_min_size(Pos2::new(x, rect.top()), vec2(8.0, 14.0))
            } else {
                Rect::from_min_size(Pos2::new(x - 8.0, rect.top()), vec2(8.0, 14.0))
            };
            p.rect_filled(tab, 0.0, c);
            if r.dragged()
                && let Some(pos) = r.interact_pointer_pos()
            {
                let t = ((pos.x - inner.left()) / inner.width()).clamp(0.0, 1.0);
                if k == 0 {
                    crop.0 = t.min(crop.1 - CROP_MIN_GAP).max(0.0);
                } else {
                    crop.1 = t.max(crop.0 + CROP_MIN_GAP).min(1.0);
                }
                resp.mark_changed();
            }
        }
        resp
    }
}

/// Width of a caption, handy when laying hardware rows out by hand.
#[must_use]
pub fn caption_width(ui: &Ui, text: &str) -> f32 {
    tracked_width(ui.painter(), Type::CAPTION, text)
}
