use egui::{
    Align2, CornerRadius, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Widget, vec2,
};

use crate::{Skin, Type, metrics, text::paint_tracked, text::tracked_width};

/// A 9 px line-drawn glyph for a button. The fonts carry none, so they are shapes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    /// Rounded square with a centre pip: RANDOM.
    Dice,
    /// Filled square: STOP.
    Stop,
    /// Triangle: PLAY.
    Play,
    /// Ring with eight spokes: SETUP.
    Gear,
    /// Small filled triangle pointing up: move up, increment.
    Up,
    /// Small filled triangle pointing down: move down, decrement, open a list.
    Down,
    /// Thin chevron pointing left: step back.
    Left,
    /// Thin chevron pointing right: step forward.
    Right,
    /// Diagonal cross: close a popover.
    Close,
}

impl Icon {
    pub const SIZE: f32 = 9.0;

    /// Paint the icon centred at `c`.
    pub fn paint(self, painter: &egui::Painter, c: Pos2, color: egui::Color32) {
        let sq = Rect::from_center_size(c, egui::Vec2::splat(Self::SIZE));
        match self {
            Self::Dice => {
                painter.rect_stroke(
                    sq,
                    CornerRadius::same(2),
                    Stroke::new(1.0_f32, color),
                    StrokeKind::Inside,
                );
                painter.circle_filled(c, 1.3, color);
            }
            Self::Stop => {
                painter.rect_filled(sq.shrink(1.0), 0.0, color);
            }
            Self::Play => {
                let pts = vec![
                    Pos2::new(sq.min.x + 1.0, sq.min.y),
                    Pos2::new(sq.max.x, c.y),
                    Pos2::new(sq.min.x + 1.0, sq.max.y),
                ];
                painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
            }
            Self::Gear => {
                let stroke = Stroke::new(1.3_f32, color);
                painter.circle_stroke(c, 2.4, stroke);
                for k in 0..8 {
                    let d = egui::Vec2::angled(k as f32 * std::f32::consts::FRAC_PI_4);
                    let (r0, r1) = if k % 2 == 0 { (4.9, 7.1) } else { (4.5, 6.6) };
                    painter.line_segment([c + d * r0, c + d * r1], stroke);
                }
            }
            Self::Up | Self::Down => {
                let dir = if self == Self::Up { -1.0 } else { 1.0 };
                let (w, h) = (Self::SIZE * 0.55, Self::SIZE * 0.4);
                // Clockwise winding for egui's anti-aliasing.
                let mut pts = vec![
                    Pos2::new(c.x - w, c.y - dir * h),
                    Pos2::new(c.x + w, c.y - dir * h),
                    Pos2::new(c.x, c.y + dir * h),
                ];
                if dir < 0.0 {
                    pts.reverse();
                }
                painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
            }
            Self::Left | Self::Right => {
                let dir = if self == Self::Left { -1.0 } else { 1.0 };
                let (w, h) = (Self::SIZE * 0.25, Self::SIZE * 0.5);
                let stroke = Stroke::new(1.3_f32, color);
                let tip = Pos2::new(c.x + dir * w, c.y);
                painter.line_segment([Pos2::new(c.x - dir * w, c.y - h), tip], stroke);
                painter.line_segment([tip, Pos2::new(c.x - dir * w, c.y + h)], stroke);
            }
            Self::Close => {
                let r = Self::SIZE * 0.5;
                let stroke = Stroke::new(1.3_f32, color);
                painter.line_segment([c + vec2(-r, -r), c + vec2(r, r)], stroke);
                painter.line_segment([c + vec2(r, -r), c + vec2(-r, r)], stroke);
            }
        }
    }
}

/// Rectangular outlined button: 36 px high, 3 px radius, 1 px outline, tracked mono label.
///
/// [`strong`](Self::strong) raises outline and label to ink for the primary action of a
/// group. [`active`](Self::active) lights outline and label in accent for a mode that is
/// waiting on the player (LEARN). Disable it with `ui.add_enabled(false, …)`. Never fill a
/// button with accent.
#[must_use = "add it with `ui.add(...)`"]
pub struct Button<'a> {
    text: &'a str,
    strong: bool,
    icon: Option<Icon>,
    width: Option<f32>,
    height: f32,
    active: bool,
}

impl<'a> Button<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            strong: false,
            icon: None,
            width: None,
            height: metrics::BUTTON_H,
            active: false,
        }
    }
    pub fn strong(mut self, strong: bool) -> Self {
        self.strong = strong;
        self
    }
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    /// Light outline and label in accent: a mode waiting on the player (LEARN).
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }
    /// Height: [`metrics::BUTTON_H`] (36) by default; [`metrics::ROW_H`] (30) in settings rows.
    pub fn height(mut self, h: f32) -> Self {
        self.height = h;
        self
    }
    /// Fixed width; otherwise the label plus 18 px padding each side.
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
}

impl Widget for Button<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let tw = tracked_width(ui.painter(), Type::BUTTON, self.text);
        let content = tw + self.icon.map_or(0.0, |_| Icon::SIZE + metrics::SPACE_3);
        let w = self.width.unwrap_or(content + 36.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(w, self.height), Sense::click());
        let on = ui.is_enabled();
        let border = match (on, resp.hovered(), self.strong) {
            (false, ..) => skin.line(),
            _ if self.active => skin.accent,
            (true, true, _) => skin.ink,
            (true, false, true) => skin.ink_3(),
            (true, false, false) => skin.line_hi(),
        };
        let color = match (on, self.strong) {
            (false, _) => skin.ink_off(),
            _ if self.active => skin.accent,
            (true, true) => skin.ink,
            (true, false) => skin.ink_2(),
        };
        let p = ui.painter();
        if resp.is_pointer_button_down_on() {
            p.rect_filled(rect, CornerRadius::same(metrics::RADIUS_MD), skin.press());
        }
        p.rect_stroke(
            rect,
            CornerRadius::same(metrics::RADIUS_MD),
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );
        let left = rect.center().x - content / 2.0;
        let y = rect.center().y;
        if let Some(icon) = self.icon {
            icon.paint(p, Pos2::new(left + Icon::SIZE / 2.0, y), color);
            paint_tracked(
                p,
                Pos2::new(left + Icon::SIZE + metrics::SPACE_3, y),
                Align2::LEFT_CENTER,
                self.text,
                Type::BUTTON,
                color,
            );
        } else {
            paint_tracked(
                p,
                rect.center(),
                Align2::CENTER_CENTER,
                self.text,
                Type::BUTTON,
                color,
            );
        }
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, on, self.text));
        resp
    }
}

/// Pill toggle with an LED: hollow when off, a solid accent dot when on. For engine-wide
/// switches in the header (SEQ START, FX RACK). Page-level choices use [`Segment`].
#[must_use = "add it with `ui.add(...)`"]
pub struct Capsule<'a> {
    on: &'a mut bool,
    text: &'a str,
}

impl<'a> Capsule<'a> {
    pub fn new(on: &'a mut bool, text: &'a str) -> Self {
        Self { on, text }
    }
}

impl Widget for Capsule<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let tw = tracked_width(ui.painter(), Type::BUTTON, self.text);
        let w = 16.0 + metrics::LED + 10.0 + tw + 18.0;
        let (rect, mut resp) = ui.allocate_exact_size(vec2(w, metrics::BUTTON_H), Sense::click());
        if resp.clicked() {
            *self.on = !*self.on;
            resp.mark_changed();
        }
        let on = *self.on;
        let border = if resp.hovered() {
            skin.ink
        } else if on {
            skin.ink_2()
        } else {
            skin.line_hi()
        };
        let p = ui.painter();
        p.rect_stroke(
            rect,
            CornerRadius::same(u8::MAX),
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );
        let led = Pos2::new(rect.left() + 16.0 + metrics::LED / 2.0, rect.center().y);
        if on {
            p.circle_filled(led, metrics::LED / 2.0, skin.accent);
        } else {
            p.circle_stroke(
                led,
                metrics::LED / 2.0 - 0.5,
                Stroke::new(1.0_f32, skin.ink_2()),
            );
        }
        paint_tracked(
            p,
            Pos2::new(led.x + metrics::LED / 2.0 + 10.0, rect.center().y),
            Align2::LEFT_CENTER,
            self.text,
            Type::BUTTON,
            if on { skin.ink } else { skin.ink_2() },
        );
        resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, self.text)
        });
        resp
    }
}

/// Inline text options: the chosen one in ink over a 2 px accent underline, the rest `ink_3`.
/// For 2–7 short, mutually exclusive options. An optional leading caption (SCOPE).
#[must_use = "add it with `ui.add(...)`"]
pub struct Segment<'a, S: AsRef<str>> {
    options: &'a [S],
    selected: &'a mut usize,
    caption: Option<&'a str>,
    style: Type,
    mark: Mark,
    gap: f32,
}

/// How a [`Segment`] marks its chosen option.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mark {
    /// Ink text over a 2 px accent underline (page-level choices: SCOPE, 2-POLE / 4-POLE).
    #[default]
    Underline,
    /// Accent text, no underline (compact mode readouts: SYNC HOST INT, PWM DAC CLEAN,
    /// selector positions 1–8).
    Accent,
}

impl<'a, S: AsRef<str>> Segment<'a, S> {
    pub fn new(selected: &'a mut usize, options: &'a [S]) -> Self {
        Self {
            options,
            selected,
            caption: None,
            style: Type::SEGMENT,
            mark: Mark::Underline,
            gap: metrics::SPACE_6,
        }
    }
    /// How the chosen option is marked.
    pub fn mark(mut self, mark: Mark) -> Self {
        self.mark = mark;
        self
    }
    /// Gap between options (default 24).
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }
    pub fn caption(mut self, caption: &'a str) -> Self {
        self.caption = Some(caption);
        self
    }
    /// Use another text style (settings rows use [`Type::TAB`]-sized options at times).
    pub fn style(mut self, style: Type) -> Self {
        self.style = style;
        self
    }
}

impl<S: AsRef<str>> Widget for Segment<'_, S> {
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let p = ui.painter().clone();
        // The caption stands apart by twice the option gap (48 at the default 24).
        let cap_w = self.caption.map_or(0.0, |c| {
            tracked_width(&p, Type::CAPTION, c) + (self.gap * 2.0).max(metrics::SPACE_6)
        });
        let widths: Vec<f32> = self
            .options
            .iter()
            .map(|o| tracked_width(&p, self.style, o.as_ref()))
            .collect();
        let total =
            cap_w + widths.iter().sum::<f32>() + self.gap * widths.len().saturating_sub(1) as f32;
        // Tall enough for the baseline below centre plus the underline 5–7 px under it.
        let h = 2.0 * (crate::text::row_baseline(0.0) + 8.0);
        let (rect, mut resp) = ui.allocate_exact_size(vec2(total, h), Sense::hover());
        // Options and caption share the row baseline so a segment lines up with readouts.
        let base = crate::text::row_baseline(rect.center().y);
        let y = crate::text::center_for_baseline(base, self.style);
        let cap_y = crate::text::center_for_baseline(base, Type::CAPTION);
        if let Some(c) = self.caption {
            paint_tracked(
                &p,
                Pos2::new(rect.left(), cap_y),
                Align2::LEFT_CENTER,
                c,
                Type::CAPTION,
                skin.ink_2(),
            );
        }
        let mut x = rect.left() + cap_w;
        for (i, (o, w)) in self.options.iter().zip(&widths).enumerate() {
            let hit = Rect::from_min_size(Pos2::new(x - 6.0, rect.top()), vec2(w + 12.0, h));
            let r = ui.interact(hit, resp.id.with(i), Sense::click());
            if r.clicked() && *self.selected != i {
                *self.selected = i;
                resp.mark_changed();
            }
            let on = *self.selected == i;
            let color = match (on, self.mark) {
                (true, Mark::Accent) => skin.accent,
                (true, Mark::Underline) => skin.ink,
                (false, _) if r.hovered() => skin.ink,
                (false, _) => skin.ink_3(),
            };
            paint_tracked(
                &p,
                Pos2::new(x, y),
                Align2::LEFT_CENTER,
                o.as_ref(),
                self.style,
                color,
            );
            if on && self.mark == Mark::Underline {
                // The underline spans the glyphs, not the trailing tracking.
                let ul = Rect::from_min_size(Pos2::new(x, base + 5.0), vec2(*w, 2.0));
                p.rect_filled(ul, 0.0, skin.accent);
            }
            x += w + self.gap;
        }
        resp
    }
}

/// Horizontal 0..=1 amount: caption, 1 px track, 2 px accent fill, 14 px ink handle and the
/// percentage. The randomise AMOUNT beside RANDOM / UNDO.
#[must_use = "add it with `ui.add(...)`"]
pub struct AmountSlider<'a> {
    value: &'a mut f32,
    caption: &'a str,
    track: f32,
}

impl<'a> AmountSlider<'a> {
    pub fn new(value: &'a mut f32) -> Self {
        Self {
            value,
            caption: "AMOUNT",
            track: 180.0,
        }
    }
    pub fn caption(mut self, caption: &'a str) -> Self {
        self.caption = caption;
        self
    }
    /// Track length in points (default 180).
    pub fn track(mut self, w: f32) -> Self {
        self.track = w;
        self
    }
}

impl Widget for AmountSlider<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let p = ui.painter().clone();
        let cap_w = tracked_width(&p, Type::CAPTION, self.caption);
        let pct_w = tracked_width(&p, Type::READOUT, "100%");
        let (rect, _) = ui.allocate_exact_size(
            vec2(cap_w + 20.0 + self.track + 20.0 + pct_w, metrics::BUTTON_H),
            Sense::hover(),
        );
        let y = rect.center().y;
        let track = Rect::from_min_size(
            Pos2::new(rect.left() + cap_w + 20.0, y - 8.0),
            vec2(self.track, 16.0),
        );
        let mut resp = ui.interact(
            track.expand2(vec2(7.0, 4.0)),
            ui.id().with(("zs-amount", self.caption)),
            Sense::click_and_drag(),
        );
        if (resp.dragged() || resp.clicked())
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let v = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
            if (v - *self.value).abs() > f32::EPSILON {
                *self.value = v;
                resp.mark_changed();
            }
        }
        let v = self.value.clamp(0.0, 1.0);
        paint_tracked(
            &p,
            Pos2::new(rect.left(), y),
            Align2::LEFT_CENTER,
            self.caption,
            Type::CAPTION,
            skin.ink_2(),
        );
        p.hline(track.x_range(), y, Stroke::new(1.0_f32, skin.line_hi()));
        p.rect_filled(
            Rect::from_min_size(
                Pos2::new(track.left(), y - 1.0),
                vec2(track.width() * v, 2.0),
            ),
            0.0,
            skin.accent,
        );
        p.circle_filled(
            Pos2::new(track.left() + track.width() * v, y),
            7.0,
            skin.ink,
        );
        paint_tracked(
            &p,
            Pos2::new(track.right() + 20.0, y),
            Align2::LEFT_CENTER,
            &format!("{}%", (v * 100.0).round()),
            Type::READOUT,
            skin.ink,
        );
        resp.rect = rect;
        resp
    }
}

/// Which way a [`patch_stepper`] was stepped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Prev,
    Next,
}

/// The big program number between thin ‹ › chevrons (128 pt on HOME, 64 for secondary
/// placements). Returns the step clicked this frame.
pub fn patch_stepper(ui: &mut Ui, number: &str, size: f32) -> Option<Step> {
    let skin = Skin::current(ui.ctx());
    let style = Type::PATCH_NUMBER.sized(size);
    let tw = tracked_width(ui.painter(), style, number);
    let chev = (size * 0.2).max(18.0);
    let gap = 36.0;
    let (rect, _) = ui.allocate_exact_size(
        vec2(chev * 0.5 * 2.0 + 16.0 * 2.0 + gap * 2.0 + tw, size),
        Sense::hover(),
    );
    let y = rect.center().y;
    let mut step = None;
    for (dir, x) in [
        (Step::Prev, rect.left() + 8.0 + chev * 0.25),
        (Step::Next, rect.right() - 8.0 - chev * 0.25),
    ] {
        let hit = Rect::from_center_size(Pos2::new(x, y), vec2(chev * 0.5 + 16.0, chev + 16.0));
        let r = ui.interact(
            hit,
            ui.id().with(("zs-step", number.len(), dir as u8)),
            Sense::click(),
        );
        if r.clicked() {
            step = Some(dir);
        }
        let col = if r.hovered() { skin.ink } else { skin.ink_2() };
        let (hw, hh) = (chev * 0.15, chev * 0.4);
        let s = if dir == Step::Prev { 1.0 } else { -1.0 };
        let pts = vec![
            Pos2::new(x + s * hw, y - hh),
            Pos2::new(x - s * hw, y),
            Pos2::new(x + s * hw, y + hh),
        ];
        ui.painter()
            .add(Shape::line(pts, Stroke::new(1.6_f32, col)));
    }
    paint_tracked(
        ui.painter(),
        rect.center(),
        Align2::CENTER_CENTER,
        number,
        style,
        skin.ink,
    );
    step
}
