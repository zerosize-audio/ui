use egui::{
    Align2, CornerRadius, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Widget, vec2,
};

use crate::{Skin, Type, faceplate_with, metrics, text::paint_tracked, text::tracked_width};

/// Fill the whole editor with ground and draw the faceplate frame (1 px `line`, 10 px in from
/// the window, starting under the header). Returns the faceplate rect. Call first each frame.
/// With a 3D or other background, use [`faceplate_with`](crate::faceplate_with) instead.
pub fn faceplate(ui: &Ui) -> Rect {
    faceplate_with(ui, 0, &mut [])
}

/// Draw only the faceplate frame for `screen`; returns the faceplate rect.
pub(crate) fn plate_frame(ui: &Ui, screen: Rect) -> Rect {
    let skin = Skin::current(ui.ctx());
    let plate = crate::backdrop::plate_rect(screen);
    ui.painter().rect_stroke(
        plate,
        CornerRadius::same(metrics::RADIUS_LG),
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
    height: f32,
    hint: Option<&'a str>,
    char_limit: Option<usize>,
    font: Option<egui::FontId>,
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
            height: metrics::FIELD_H,
            hint: None,
            char_limit: None,
            font: None,
        }
    }
    pub fn editable(text: &'a mut String) -> Self {
        Self {
            text: FieldText::Edit(text),
            width: 480.0,
            height: metrics::FIELD_H,
            hint: None,
            char_limit: None,
            font: None,
        }
    }
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
    /// Height: [`metrics::FIELD_H`] (40) by default; [`metrics::BUTTON_H`] (36) beside
    /// buttons in one row.
    pub fn height(mut self, h: f32) -> Self {
        self.height = h;
        self
    }
    /// Text shown in `ink_3` while the field is empty (FOLDER WITH THE OS FILES).
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = Some(hint);
        self
    }
    /// The text's font: Geist Mono 14 by default; a name typed in place, say, in
    /// [`text::sans`](crate::text::sans) at the size it is shown in.
    pub fn font(mut self, font: egui::FontId) -> Self {
        self.font = Some(font);
        self
    }
    /// The most characters an editable field takes (a name that has to fit a display).
    pub fn char_limit(mut self, n: usize) -> Self {
        self.char_limit = Some(n);
        self
    }
}

impl Widget for Field<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let skin = Skin::current(ui.ctx());
        let (rect, resp) = ui.allocate_exact_size(vec2(self.width, self.height), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(metrics::RADIUS_MD), skin.field());
        let hovered = resp.hovered();
        p.rect_stroke(
            rect,
            CornerRadius::same(metrics::RADIUS_MD),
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
        let font = crate::text::resolve_in(
            ui.ctx(),
            self.font.unwrap_or_else(|| crate::text::mono(14.0)),
        );
        match self.text {
            FieldText::Shown(t) => {
                let (shown, color) = match self.hint {
                    Some(h) if t.is_empty() => (h, skin.ink_3()),
                    _ => (t, skin.ink),
                };
                let galley = ui
                    .painter()
                    .layout(shown.to_owned(), font, color, f32::INFINITY);
                let clip = ui.painter().with_clip_rect(inner);
                clip.galley(
                    Pos2::new(inner.left(), inner.center().y - galley.size().y / 2.0),
                    galley,
                    color,
                );
                resp
            }
            FieldText::Edit(s) => {
                let mut edit = egui::TextEdit::singleline(s)
                    .font(font.clone())
                    .text_color(skin.ink)
                    .frame(egui::Frame::NONE)
                    .align(Align2::LEFT_CENTER);
                if let Some(h) = self.hint {
                    edit = edit.hint_text(egui::RichText::new(h).font(font).color(skin.ink_3()));
                }
                if let Some(n) = self.char_limit {
                    edit = edit.char_limit(n);
                }
                ui.put(inner, edit)
            }
        }
    }
}
