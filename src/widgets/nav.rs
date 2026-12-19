use egui::{Align2, Pos2, Rect, Response, Sense, Stroke, Ui, Widget, vec2};

use crate::{Skin, Type, metrics, text::paint_tracked, text::tracked_width};

/// A caption + value pair (PROG A·01). `accent` only for the one value that signals a
/// non-default state (an unsaved EDIT buffer, the active zone).
#[must_use = "add it with `ui.add(...)`"]
pub struct Readout<'a> {
    caption: &'a str,
    value: &'a str,
    accent: bool,
}

impl<'a> Readout<'a> {
    pub fn new(caption: &'a str, value: &'a str) -> Self {
        Self {
            caption,
            value,
            accent: false,
        }
    }
    pub fn accent(mut self, accent: bool) -> Self {
        self.accent = accent;
        self
    }
}

impl Widget for Readout<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let cw = tracked_width(ui.painter(), Type::CAPTION, self.caption);
        let vw = tracked_width(ui.painter(), Type::READOUT, self.value);
        let (rect, resp) = ui.allocate_exact_size(
            vec2(cw + metrics::SPACE_3 + vw, Type::READOUT.size + 4.0),
            Sense::hover(),
        );
        let y = rect.center().y;
        // Caption sits on the value's baseline: a little lower than centred.
        paint_tracked(
            ui.painter(),
            Pos2::new(rect.left(), y + 2.0),
            Align2::LEFT_CENTER,
            self.caption,
            Type::CAPTION,
            skin.ink_2(),
        );
        paint_tracked(
            ui.painter(),
            Pos2::new(rect.left() + cw + metrics::SPACE_3, y),
            Align2::LEFT_CENTER,
            self.value,
            Type::READOUT,
            if self.accent { skin.accent } else { skin.ink },
        );
        resp
    }
}

/// The top 60 px bar: tracked wordmark, readouts, a status line, and right-aligned tools
/// (Buttons, Capsules) drawn by `tools`. No fill and no rule: the faceplate frame under it
/// is the separator.
///
/// # Examples
///
/// ```
/// # egui::__run_test_ui(|ui| {
/// use zerosize_ui::{Button, Header, Readout};
/// Header::new("BLUEBOX").status("RUNNING · 2.49× RT").show(
///     ui,
///     |ui| { ui.add(Readout::new("BPM", "120")); },
///     |ui| { ui.add(Button::new("PANIC")); },
/// );
/// # });
/// ```
#[must_use = "call `show`"]
pub struct Header<'a> {
    brand: &'a str,
    status: Option<&'a str>,
}

impl<'a> Header<'a> {
    pub fn new(brand: &'a str) -> Self {
        Self {
            brand,
            status: None,
        }
    }
    pub fn status(mut self, status: &'a str) -> Self {
        self.status = Some(status);
        self
    }

    /// Draw across the full width of `ui`. `readouts` lays out left to right after the
    /// wordmark (40 px apart); `tools` right to left from the right edge (12 px apart).
    pub fn show(
        self,
        ui: &mut Ui,
        readouts: impl FnOnce(&mut Ui),
        tools: impl FnOnce(&mut Ui),
    ) -> Response {
        let skin = Skin::current(ui.ctx());
        let (rect, resp) = ui.allocate_exact_size(
            vec2(ui.available_width(), metrics::HEADER_H),
            Sense::hover(),
        );
        let y = rect.center().y;
        let brand = paint_tracked(
            ui.painter(),
            Pos2::new(rect.left() + metrics::SPACE_10, y),
            Align2::LEFT_CENTER,
            self.brand,
            Type::BRAND,
            skin.ink,
        );
        let mut left = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_max(
                    Pos2::new(brand.right() + 64.0, rect.top()),
                    Pos2::new(rect.right() - 40.0, rect.bottom()),
                ))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        left.spacing_mut().item_spacing.x = metrics::SPACE_10;
        readouts(&mut left);
        if let Some(s) = self.status {
            left.add(StatusText(s));
        }
        let mut right = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_max(
                    rect.left_top(),
                    Pos2::new(rect.right() - 30.0, rect.bottom()),
                ))
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        right.spacing_mut().item_spacing.x = metrics::SPACE_3;
        tools(&mut right);
        resp
    }
}

struct StatusText<'a>(&'a str);

impl Widget for StatusText<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let col = Skin::current(ui.ctx()).ink_2();
        let w = tracked_width(ui.painter(), Type::STATUS, self.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(w, Type::STATUS.size + 4.0), Sense::hover());
        paint_tracked(
            ui.painter(),
            rect.left_center(),
            Align2::LEFT_CENTER,
            self.0,
            Type::STATUS,
            col,
        );
        resp
    }
}

/// Bottom page navigation: an 80 px band under a hairline, items spread evenly, the active
/// page in ink with an 8 px accent dot above it. Always the last thing on the screen.
#[must_use = "add it with `ui.add(...)`"]
pub struct TabBar<'a, S: AsRef<str>> {
    tabs: &'a [S],
    selected: &'a mut usize,
}

impl<'a, S: AsRef<str>> TabBar<'a, S> {
    pub fn new(selected: &'a mut usize, tabs: &'a [S]) -> Self {
        Self { tabs, selected }
    }
}

impl<S: AsRef<str>> Widget for TabBar<'_, S> {
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let (rect, mut resp) = ui.allocate_exact_size(
            vec2(ui.available_width(), metrics::TABBAR_H),
            Sense::hover(),
        );
        let p = ui.painter();
        p.hline(
            rect.x_range(),
            rect.top() + 0.5,
            Stroke::new(1.0_f32, skin.line()),
        );
        let inner = rect.shrink2(vec2(metrics::SPACE_12, 0.0));
        let step = inner.width() / self.tabs.len().max(1) as f32;
        for (i, t) in self.tabs.iter().enumerate() {
            let c = Pos2::new(inner.left() + step * (i as f32 + 0.5), rect.top() + 44.0);
            let on = *self.selected == i;
            let w = tracked_width(p, Type::TAB, t.as_ref());
            let hit = Rect::from_center_size(c, vec2(w + 28.0, 52.0));
            let r = ui.interact(hit, resp.id.with(i), Sense::click());
            if r.clicked() && !on {
                *self.selected = i;
                resp.mark_changed();
            }
            paint_tracked(
                p,
                c,
                Align2::CENTER_CENTER,
                t.as_ref(),
                Type::TAB,
                if on || r.hovered() {
                    skin.ink
                } else {
                    skin.ink_2()
                },
            );
            if on {
                p.circle_filled(
                    Pos2::new(c.x, rect.top() + 18.0),
                    metrics::LED / 2.0,
                    skin.accent,
                );
            }
        }
        resp
    }
}
