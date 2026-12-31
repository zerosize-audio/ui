//! Popovers: a raised panel over the page, its settings rows, and boxed key groups.

use egui::{
    Align2, Color32, Context, CornerRadius, Frame, Id, Modifiers, Order, Pos2, Rect, Sense, Shadow,
    Stroke, StrokeKind, Ui, vec2,
};

use crate::{Icon, Skin, Type, metrics, text::paint_tracked, text::tracked_width};

/// Padding between the panel's edge and its contents.
const PAD: f32 = 32.0;
/// Height of the header row (title and close cross).
const HEADER_H: f32 = 44.0;
/// Clickable square of the close cross.
const CLOSE_HIT: f32 = 40.0;
/// Height of a [`key_group`] box.
const KEY_H: f32 = 32.0;

/// A raised panel on the foreground layer: title in tracked caps, a close cross, then the
/// contents. Used for settings popovers and list pickers.
#[must_use = "show it with `.show(...)`"]
pub struct Popover<'a> {
    title: &'a str,
    width: f32,
    id_salt: Option<egui::IdSalt>,
}

/// What [`Popover::show`] returns.
pub struct PopoverResponse<R> {
    /// What the contents closure returned.
    pub inner: R,
    /// The close cross was clicked, or Escape pressed.
    pub close: bool,
    /// The panel's outer rect.
    pub rect: Rect,
}

impl<'a> Popover<'a> {
    /// Width defaults to [`Popover::WIDTH`].
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            width: Self::WIDTH,
            id_salt: None,
        }
    }
    /// Default outer width.
    pub const WIDTH: f32 = 840.0;
    /// Outer width in points.
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
    pub fn id_salt(mut self, salt: impl egui::AsIdSalt) -> Self {
        self.id_salt = Some(egui::IdSalt::new(salt));
        self
    }
    /// Show the panel with its top-left at `at` (moved to stay inside the screen).
    pub fn show<R>(
        self,
        ctx: &Context,
        at: Pos2,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> PopoverResponse<R> {
        let skin = Skin::current(ctx);
        let id = Id::unique("zs-popover").with(
            self.id_salt
                .unwrap_or_else(|| egui::IdSalt::new(self.title)),
        );
        // Escape belongs to a focused text field (the entry or a name editor) when there is one.
        let mut close = ctx.memory(egui::Memory::focused).is_none()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, egui::Key::Escape));
        let (title, width) = (self.title, self.width);
        let area = egui::Area::new(id)
            .order(Order::Foreground)
            .fixed_pos(at)
            .constrain(true)
            .show(ctx, |ui| {
                Frame::NONE
                    .fill(skin.press())
                    .stroke(Stroke::new(1.0_f32, skin.line_hi()))
                    .corner_radius(CornerRadius::same(metrics::RADIUS_LG))
                    .inner_margin(egui::Margin::same(PAD as i8))
                    .shadow(Shadow {
                        offset: [0, 16],
                        blur: 48,
                        spread: 0,
                        color: Color32::from_black_alpha(160),
                    })
                    .show(ui, |ui| {
                        ui.set_width(width - 2.0 * PAD);
                        let (row, _) = ui.allocate_exact_size(
                            vec2(ui.available_width(), HEADER_H),
                            Sense::hover(),
                        );
                        let p = ui.painter().clone();
                        paint_tracked(
                            &p,
                            row.left_center(),
                            Align2::LEFT_CENTER,
                            title,
                            Type::CAPTION.sized(14.0),
                            skin.ink,
                        );
                        let hit = Rect::from_center_size(
                            Pos2::new(row.right() - 16.0, row.center().y),
                            vec2(CLOSE_HIT, CLOSE_HIT),
                        );
                        let resp = ui
                            .interact(hit, ui.scope_id().with("zs-close"), Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        if resp.clicked() {
                            close = true;
                        }
                        Icon::Close.paint(
                            &p,
                            hit.center(),
                            if resp.hovered() {
                                skin.ink
                            } else {
                                skin.ink_2()
                            },
                        );
                        ui.add_space(16.0);
                        add_contents(ui)
                    })
                    .inner
            });
        PopoverResponse {
            inner: area.inner,
            close,
            rect: area.response.rect,
        }
    }
}

/// A settings row inside a popover: `name` in tracked caps in a `label_w` wide column, the
/// controls `add` lays out to its right. Returns what `add` returned.
pub fn settings_row<R>(ui: &mut Ui, name: &str, label_w: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let skin = Skin::current(ui.ctx());
    ui.horizontal_top(|ui| {
        let (label, _) = ui.allocate_exact_size(vec2(label_w, metrics::ROW_H), Sense::hover());
        paint_tracked(
            ui.painter(),
            Pos2::new(label.left(), label.top() + 10.0),
            Align2::LEFT_TOP,
            name,
            Type::CAPTION,
            skin.ink_off(),
        );
        ui.add_space(24.0);
        ui.vertical(add).inner
    })
    .inner
}

/// One cell of a [`key_group`].
#[derive(Clone, Copy, Debug)]
pub enum Key<'a> {
    /// A tracked text key (LCD).
    Text(&'a str),
    /// An icon key; `light` paints a small dot at the icon's centre (the engine's state on the gear).
    Icon { icon: Icon, light: Option<Color32> },
}

/// What [`key_group`] reports.
pub struct KeyHit {
    /// The key clicked this frame.
    pub clicked: Option<usize>,
    /// The key under the pointer, for tooltips.
    pub hovered: Option<usize>,
    /// Every key's rect, in order.
    pub rects: Vec<Rect>,
}

/// A row of keys in one outlined box, split by short hairlines (LCD | ⚙ | ■).
pub fn key_group(ui: &mut Ui, keys: &[Key<'_>]) -> KeyHit {
    let skin = Skin::current(ui.ctx());
    let widths: Vec<f32> = keys
        .iter()
        .map(|k| match k {
            Key::Text(t) => tracked_width(ui.painter(), Type::BUTTON, t) + 32.0,
            Key::Icon { .. } => 41.0,
        })
        .collect();
    let total: f32 = widths.iter().sum();
    let (rect, _) = ui.allocate_exact_size(vec2(total, KEY_H), Sense::hover());
    let p = ui.painter().clone();
    p.rect_stroke(
        rect,
        CornerRadius::same(metrics::RADIUS_LG),
        Stroke::new(1.0_f32, skin.line_hi()),
        StrokeKind::Inside,
    );
    let base = ui.scope_id().with("zs-key-group");
    let mut hit = KeyHit {
        clicked: None,
        hovered: None,
        rects: Vec::with_capacity(keys.len()),
    };
    let mut x = rect.left();
    for (i, (key, w)) in keys.iter().zip(&widths).enumerate() {
        let cell = Rect::from_min_size(Pos2::new(x, rect.top()), vec2(*w, KEY_H));
        x += w;
        hit.rects.push(cell);
        let a = ui
            .interact(cell, base.with(i), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if a.hovered() {
            hit.hovered = Some(i);
            p.rect_filled(
                cell.shrink(1.0),
                CornerRadius::same(metrics::RADIUS_MD),
                skin.field(),
            );
        }
        if a.clicked() {
            hit.clicked = Some(i);
        }
        let colour = if a.hovered() { skin.ink } else { skin.ink_2() };
        match key {
            Key::Text(t) => {
                paint_tracked(
                    &p,
                    cell.center(),
                    Align2::CENTER_CENTER,
                    t,
                    Type::BUTTON,
                    colour,
                );
            }
            Key::Icon { icon, light } => {
                icon.paint(&p, cell.center(), colour);
                if let Some(c) = light {
                    p.circle_filled(cell.center(), 1.6, *c);
                }
            }
        }
    }
    // Hairlines between cells, 18 px tall, centred on the box.
    for cell in hit.rects.iter().take(keys.len().saturating_sub(1)) {
        p.vline(
            cell.right(),
            (rect.center().y - 9.0)..=(rect.center().y + 9.0),
            Stroke::new(1.0_f32, skin.line_hi()),
        );
    }
    hit
}
