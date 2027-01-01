//! The colour model: three inputs, everything else mixed from ground toward ink.

use egui::{Color32, Context, Id};

/// The whole palette of a Zerosize Audio editor.
///
/// A plugin picks three colours. Every neutral the widgets draw is an *opaque* mix of
/// [`ground`](Self::ground) toward [`ink`](Self::ink) at a fixed strength, which keeps
/// anti-aliased hairlines crisp (an alpha blend over a busy background would not).
///
/// # Examples
///
/// ```
/// use zerosize_ui::Skin;
///
/// let skin = Skin::from_hex(0x16241A, 0xE6F0DC, 0xF5B400);
/// assert_eq!(skin.mix(0.0), skin.ground);
/// assert_eq!(skin.mix(1.0), skin.ink);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skin {
    /// The window, the faceplate, the fill inside node rings.
    pub ground: Color32,
    /// Text and line art: values, names, arcs, rings, curves.
    pub ink: Color32,
    /// The one highlight: active tab dot, LED, node on-dot, slider fill, changed or dragged knob arc.
    pub accent: Color32,
    /// Typed text that reads nothing. Defaults to a red readable on the preset's ground.
    pub danger: Color32,
    /// How far toward ink each derived neutral sits. [`Neutrals::DEFAULT`] unless the plugin
    /// sets its own with [`with_neutrals`](Self::with_neutrals).
    pub neutrals: Neutrals,
}

/// The strengths of the derived neutrals: each is the fraction of the way from ground to
/// ink, except [`well`](Self::well), which pushes the ground *away* from ink.
///
/// [`DEFAULT`](Self::DEFAULT) is the kit's contrast-checked set (see [`mix`]). A plugin that
/// must keep an existing look sets its own, and answers for the contrast itself.
///
/// # Examples
///
/// ```
/// use zerosize_ui::{Neutrals, Skin};
///
/// let skin = Skin::STUDIO.with_neutrals(Neutrals { line_hi: 0.25, ..Neutrals::DEFAULT });
/// assert_eq!(skin.line_hi(), skin.mix(0.25));
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Neutrals {
    /// Secondary text: captions, button labels, idle tabs.
    pub ink_2: f32,
    /// Sub-labels and idle segment options.
    pub ink_3: f32,
    /// Control outlines, knob ring track, slider track, chain wire.
    pub line_hi: f32,
    /// Disabled text and controls.
    pub ink_off: f32,
    /// Graph dots, the off dot inside a node.
    pub grid: f32,
    /// 1 px structure: header and tab-bar rules, dividers.
    pub line: f32,
    /// Pressed wash on a button, the popover body.
    pub press: f32,
    /// Recessed wells: text fields, typed-value entry, hovered cells.
    pub field: f32,
    /// Sunken drawing areas: the fraction the ground is pushed away from ink.
    pub well: f32,
}

impl Neutrals {
    /// The kit's own strengths, the [`mix`] constants.
    pub const DEFAULT: Self = Self {
        ink_2: mix::INK_2,
        ink_3: mix::INK_3,
        line_hi: mix::LINE_HI,
        ink_off: mix::INK_OFF,
        grid: mix::GRID,
        line: mix::LINE,
        press: mix::PRESS,
        field: mix::FIELD,
        well: mix::WELL,
    };
}

impl Default for Neutrals {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Mix strengths of the derived neutrals (fraction of ink over ground).
pub mod mix {
    /// Secondary text: captions, button labels, idle tabs.
    pub const INK_2: f32 = 0.78;
    /// Sub-labels and idle segment options. Reaches 4.5:1 when ground↔ink is ≥ 7:1.
    pub const INK_3: f32 = 0.72;
    /// Control outlines, knob ring track, slider track, chain wire. Reaches 3:1.
    pub const LINE_HI: f32 = 0.52;
    /// Disabled. Not for readable text.
    pub const INK_OFF: f32 = 0.34;
    /// Graph dots, the off dot inside a node.
    pub const GRID: f32 = 0.30;
    /// 1 px structure: header and tab-bar rules, dividers.
    pub const LINE: f32 = 0.20;
    /// Pressed wash on a button.
    pub const PRESS: f32 = 0.10;
    /// Recessed wells: text fields, popups, typed-value entry.
    pub const FIELD: f32 = 0.07;
    /// The bands behind the header and the tab bar.
    pub const BAND: f32 = 0.045;
    /// Sunken drawing areas: the ground pushed this far *away* from ink.
    pub const WELL: f32 = 0.03;
}

/// Selected text behind typed values: a neutral gray, never the accent.
const SELECTION: f32 = 0.3;

const fn rgb(x: u32) -> Color32 {
    Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8)
}

impl Skin {
    /// VXT: near-black studio.
    pub const STUDIO: Self = Self::from_hex(0x0A0A0A, 0xEDEDED, 0xFF5A1F).with_danger(0xFF6B6B);
    /// Bluebox: blueprint blue.
    pub const BLUEPRINT: Self = Self::from_hex(0x1E4DA8, 0xF4F7FF, 0xFF7A3D).with_danger(0xFFB4A8);
    /// K5000RS: satin silver.
    pub const SILVER: Self = Self::from_hex(0xD6DAE0, 0x0D0F14, 0xC4381C).with_danger(0xB01C1C);

    /// A skin from three `0xRRGGBB` colours. Danger is picked for the ground's lightness.
    #[must_use]
    pub const fn from_hex(ground: u32, ink: u32, accent: u32) -> Self {
        Self::new(rgb(ground), rgb(ink), rgb(accent))
    }

    /// A skin from three colours. Danger is picked for the ground's lightness.
    #[must_use]
    pub const fn new(ground: Color32, ink: Color32, accent: Color32) -> Self {
        // Light ground (ink darker than ground): a deep red; dark ground: a light red.
        let light = ground.r() as u16 + ground.g() as u16 + ground.b() as u16
            > ink.r() as u16 + ink.g() as u16 + ink.b() as u16;
        let danger = if light { rgb(0xB01C1C) } else { rgb(0xFF6B6B) };
        Self {
            ground,
            ink,
            accent,
            danger,
            neutrals: Neutrals::DEFAULT,
        }
    }

    /// Replace the strengths of the derived neutrals.
    #[must_use]
    pub const fn with_neutrals(mut self, neutrals: Neutrals) -> Self {
        self.neutrals = neutrals;
        self
    }

    /// Replace the danger colour.
    #[must_use]
    pub const fn with_danger(mut self, danger: u32) -> Self {
        self.danger = rgb(danger);
        self
    }

    /// Opaque `a` (0..=1) of the way from ground to ink.
    #[must_use]
    pub fn mix(&self, a: f32) -> Color32 {
        let a = a.clamp(0.0, 1.0);
        let m = |g: u8, i: u8| (f32::from(g) + (f32::from(i) - f32::from(g)) * a).round() as u8;
        let (g, i) = (self.ground, self.ink);
        Color32::from_rgb(m(g.r(), i.r()), m(g.g(), i.g()), m(g.b(), i.b()))
    }

    /// Secondary text: captions, button labels, idle tabs.
    #[must_use]
    pub fn ink_2(&self) -> Color32 {
        self.mix(self.neutrals.ink_2)
    }
    /// Sub-labels, idle segment options.
    #[must_use]
    pub fn ink_3(&self) -> Color32 {
        self.mix(self.neutrals.ink_3)
    }
    /// Control outlines, knob track, slider track, chain wire.
    #[must_use]
    pub fn line_hi(&self) -> Color32 {
        self.mix(self.neutrals.line_hi)
    }
    /// Disabled text and controls.
    #[must_use]
    pub fn ink_off(&self) -> Color32 {
        self.mix(self.neutrals.ink_off)
    }
    /// Graph dots, the off dot inside a node.
    #[must_use]
    pub fn grid(&self) -> Color32 {
        self.mix(self.neutrals.grid)
    }
    /// Structural hairlines.
    #[must_use]
    pub fn line(&self) -> Color32 {
        self.mix(self.neutrals.line)
    }
    /// Pressed wash.
    #[must_use]
    pub fn press(&self) -> Color32 {
        self.mix(self.neutrals.press)
    }
    /// Sunken areas that hold drawings (waveform, sequencer grid): the ground pushed
    /// [`Neutrals::well`] (3 % by default) away from ink, so it reads deeper than the faceplate on dark and light skins.
    #[must_use]
    pub fn well(&self) -> Color32 {
        let m = |g: u8, i: u8| {
            (f32::from(g) - (f32::from(i) - f32::from(g)) * self.neutrals.well)
                .clamp(0.0, 255.0)
                .round() as u8
        };
        let (g, i) = (self.ground, self.ink);
        Color32::from_rgb(m(g.r(), i.r()), m(g.g(), i.g()), m(g.b(), i.b()))
    }

    /// `c` as linear-light RGB in 0..=1, for shaders (a backdrop's line and fog colours).
    #[must_use]
    pub fn linear(c: Color32) -> [f32; 3] {
        let l = egui::Rgba::from(c);
        [l.r(), l.g(), l.b()]
    }

    /// Recessed wells.
    #[must_use]
    pub fn field(&self) -> Color32 {
        self.mix(self.neutrals.field)
    }

    /// The bands behind the header and the tab bar: lighter than a dark ground, darker than a
    /// light one.
    #[must_use]
    pub fn band(&self) -> Color32 {
        self.mix(mix::BAND)
    }

    /// WCAG contrast ratio between two colours (1..=21). Use it to vet a new preset:
    /// ground↔ink ≥ 7, ground↔accent ≥ 3.
    #[must_use]
    pub fn contrast(a: Color32, b: Color32) -> f32 {
        fn lum(c: Color32) -> f32 {
            let ch = |v: u8| {
                let v = f32::from(v) / 255.0;
                if v <= 0.039_28 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
        }
        let (la, lb) = (lum(a), lum(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    fn slot() -> Id {
        Id::unique("zerosize-ui::skin")
    }

    /// Make this the skin every widget in `ctx` draws with, and set egui's own visuals
    /// (text edits, selection, tooltips) to match.
    pub fn install(self, ctx: &Context) {
        crate::loaded::keep_graphics();
        ctx.data_mut(|d| d.insert_temp(Self::slot(), self));
        ctx.global_style_mut(|s| {
            let v = &mut s.visuals;
            v.dark_mode = Self::contrast(self.ground, Color32::BLACK)
                < Self::contrast(self.ground, Color32::WHITE);
            v.panel_fill = self.ground;
            v.window_fill = self.ground;
            v.extreme_bg_color = self.field();
            v.override_text_color = Some(self.ink);
            v.selection.bg_fill = self.mix(SELECTION);
            v.selection.stroke = egui::Stroke::new(1.0_f32, self.ink_3());
            v.window_stroke = egui::Stroke::new(1.0_f32, self.line_hi());
            v.text_cursor.stroke = egui::Stroke::new(1.5_f32, self.ink);
            for w in [
                &mut v.widgets.inactive,
                &mut v.widgets.hovered,
                &mut v.widgets.active,
                &mut v.widgets.open,
            ] {
                w.bg_fill = self.field();
                w.weak_bg_fill = self.field();
                w.fg_stroke.color = self.ink;
            }
            v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, self.line_hi());
            v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, self.ink_2());
            v.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, self.ink);
            v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, self.line());
            v.widgets.noninteractive.fg_stroke.color = self.ink_2();
        });
    }

    /// The skin installed in `ctx`, or [`Skin::STUDIO`] if none was.
    #[must_use]
    pub fn current(ctx: &Context) -> Self {
        ctx.data(|d| d.get_temp(Self::slot()))
            .unwrap_or(Self::STUDIO)
    }
}

impl Default for Skin {
    fn default() -> Self {
        Self::STUDIO
    }
}

/// `color` at `alpha`, its light scaled linearly: the see-through colour of glows and tints.
/// egui's own `from_rgba_unmultiplied` did this up to 0.31 and gives a dimmer colour since.
#[must_use]
pub fn translucent(color: Color32, alpha: u8) -> Color32 {
    use egui::ecolor::{gamma_u8_from_linear_f32, linear_f32_from_gamma_u8};
    let a = f32::from(alpha) / 255.0;
    let [r, g, b, _] = color
        .to_array()
        .map(|c| gamma_u8_from_linear_f32(linear_f32_from_gamma_u8(c) * a));
    Color32::from_rgba_premultiplied(r, g, b, alpha)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_meet_contrast() {
        for s in [Skin::STUDIO, Skin::BLUEPRINT, Skin::SILVER] {
            assert!(Skin::contrast(s.ground, s.ink) >= 7.0, "{s:?}");
            assert!(Skin::contrast(s.ground, s.ink_3()) >= 4.5, "{s:?}");
            assert!(Skin::contrast(s.ground, s.line_hi()) >= 3.0, "{s:?}");
            assert!(Skin::contrast(s.ground, s.accent) >= 3.0, "{s:?}");
        }
    }

    #[test]
    fn neutrals_set_every_derived_colour() {
        let n = Neutrals {
            ink_2: 0.564,
            ink_3: 0.5,
            line_hi: 0.2115,
            ink_off: 0.2996,
            grid: 0.1498,
            line: 0.141,
            press: 0.0352,
            field: 0.0705,
            well: 0.0132,
        };
        let s = Skin::STUDIO.with_neutrals(n);
        let grey = |v: u8| Color32::from_rgb(v, v, v);
        assert_eq!(s.ink_2(), grey(0x8A));
        assert_eq!(s.line_hi(), grey(0x3A));
        assert_eq!(s.line(), grey(0x2A));
        assert_eq!(s.grid(), grey(0x2C));
        assert_eq!(s.ink_off(), grey(0x4E));
        assert_eq!(s.press(), grey(0x12));
        assert_eq!(s.field(), grey(0x1A));
        assert_eq!(s.well(), grey(0x07));
        // The three inputs and the default preset are untouched.
        assert_eq!(
            (s.ground, s.ink, s.accent),
            (Skin::STUDIO.ground, Skin::STUDIO.ink, Skin::STUDIO.accent)
        );
        assert_eq!(Skin::STUDIO.neutrals, Neutrals::DEFAULT);
    }

    #[test]
    fn mix_matches_design_system() {
        assert_eq!(Skin::BLUEPRINT.ink_3(), Color32::from_rgb(0xB8, 0xC7, 0xE7));
        assert_eq!(Skin::SILVER.line_hi(), Color32::from_rgb(0x6D, 0x70, 0x76));
    }
}
