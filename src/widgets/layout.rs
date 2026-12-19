use egui::{
    Align2, CornerRadius, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Widget, vec2,
};

use crate::{Skin, Type, metrics, text::paint_tracked, text::tracked_width};

/// Fill the whole editor with ground and draw the faceplate frame (1 px `line`, 10 px in from
/// the window, starting under the header). Returns the faceplate rect. Call first each frame,
/// before any ambient background.
pub fn faceplate(ui: &Ui) -> Rect {
    let skin = Skin::current(ui.ctx());
    let screen = ui.max_rect();
    ui.painter().rect_filled(screen, 0.0, skin.ground);
    let plate = Rect::from_min_max(
        Pos2::new(
            screen.left() + metrics::PLATE_INSET,
            screen.top() + metrics::HEADER_H,
        ),
        Pos2::new(
            screen.right() - metrics::PLATE_INSET,
            screen.bottom() - metrics::PLATE_INSET,
        ),
    );
    ui.painter().rect_stroke(
        plate,
        CornerRadius::same(metrics::RADIUS_SM),
        Stroke::new(1.0_f32, skin.line()),
        StrokeKind::Inside,
    );
    plate
}

/// A full-width 1 px `line` divider.
pub fn rule(ui: &mut Ui) {
    let skin = Skin::current(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(1.0_f32, skin.line()),
    );
}

/// Tracked upper-case text in any [`Type`] and colour role; the building block of captions,
/// section titles and sub-lines.
#[must_use = "add it with `ui.add(...)`"]
pub struct Label<'a> {
    text: &'a str,
    style: Type,
    color: Option<egui::Color32>,
    role: Role,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Ink,
    Ink2,
    Ink3,
    Accent,
}

impl<'a> Label<'a> {
    /// A caption (12 / 2.5, `ink_2`): knob captions, header captions, settings row names.
    pub fn caption(text: &'a str) -> Self {
        Self {
            text,
            style: Type::CAPTION,
            color: None,
            role: Role::Ink2,
        }
    }
    /// A section title: caption style in ink.
    pub fn section(text: &'a str) -> Self {
        Self {
            text,
            style: Type::CAPTION,
            color: None,
            role: Role::Ink,
        }
    }
    /// A sub-line (11 / 2, `ink_3`): SAW · 60, footer facts.
    pub fn sub(text: &'a str) -> Self {
        Self {
            text,
            style: Type::SUBLABEL,
            color: None,
            role: Role::Ink3,
        }
    }
    /// The patch or page title (sans 52).
    pub fn title(text: &'a str) -> Self {
        Self {
            text,
            style: Type::TITLE,
            color: None,
            role: Role::Ink,
        }
    }
    pub fn style(mut self, style: Type) -> Self {
        self.style = style;
        self
    }
    /// Draw in ink.
    pub fn ink(mut self) -> Self {
        self.role = Role::Ink;
        self
    }
    /// Draw in accent (one word at most).
    pub fn accent(mut self) -> Self {
        self.role = Role::Accent;
        self
    }
    pub fn color(mut self, c: egui::Color32) -> Self {
        self.color = Some(c);
        self
    }
}

impl Widget for Label<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let color = self.color.unwrap_or(match self.role {
            Role::Ink => skin.ink,
            Role::Ink2 => skin.ink_2(),
            Role::Ink3 => skin.ink_3(),
            Role::Accent => skin.accent,
        });
        let w = tracked_width(ui.painter(), self.style, self.text);
        let (rect, resp) = ui.allocate_exact_size(vec2(w, self.style.size * 1.15), Sense::hover());
        paint_tracked(
            ui.painter(),
            rect.left_center(),
            Align2::LEFT_CENTER,
            self.text,
            self.style,
            color,
        );
        resp
    }
}

/// Sentence-case prose (sans 14), wrapped to the available width. Rare: settings pages.
pub fn body(ui: &mut Ui, text: &str) -> Response {
    let skin = Skin::current(ui.ctx());
    ui.add(
        egui::Label::new(
            egui::RichText::new(text)
                .font(crate::text::resolve_in(ui.ctx(), Type::BODY.font()))
                .color(skin.ink),
        )
        .wrap(),
    )
}

/// A recessed field (`field` wash, 1 px outline, mono 14): paths, file names, names.
/// Read-only unless made [`editable`](Self::editable).
#[must_use = "add it with `ui.add(...)`"]
pub struct Field<'a> {
    text: FieldText<'a>,
    width: f32,
}

enum FieldText<'a> {
    Shown(&'a str),
    Edit(&'a mut String),
}

impl<'a> Field<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            text: FieldText::Shown(text),
            width: 480.0,
        }
    }
    pub fn editable(text: &'a mut String) -> Self {
        Self {
            text: FieldText::Edit(text),
            width: 480.0,
        }
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
}

impl Widget for Field<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let (rect, resp) = ui.allocate_exact_size(vec2(self.width, 42.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(metrics::RADIUS_SM), skin.field());
        let hovered = resp.hovered();
        p.rect_stroke(
            rect,
            CornerRadius::same(metrics::RADIUS_SM),
            Stroke::new(
                1.0_f32,
                if hovered {
                    skin.ink_3()
                } else {
                    skin.line_hi()
                },
            ),
            StrokeKind::Inside,
        );
        let inner = rect.shrink2(vec2(14.0, 0.0));
        match self.text {
            FieldText::Shown(t) => {
                let font = crate::text::resolve_in(ui.ctx(), crate::text::mono(14.0));
                let galley = ui
                    .painter()
                    .layout(t.to_owned(), font, skin.ink, f32::INFINITY);
                let clip = ui.painter().with_clip_rect(inner);
                clip.galley(
                    Pos2::new(inner.left(), inner.center().y - galley.size().y / 2.0),
                    galley,
                    skin.ink,
                );
                resp
            }
            FieldText::Edit(s) => ui.put(
                inner,
                egui::TextEdit::singleline(s)
                    .font(crate::text::resolve_in(ui.ctx(), crate::text::mono(14.0)))
                    .text_color(skin.ink)
                    .frame(false)
                    .vertical_align(egui::Align::Center),
            ),
        }
    }
}
