//! Fonts, the type scale and tracked (letter-spaced) text.

use std::sync::Arc;

use egui::{
    Align2, Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Painter, Pos2, Rect,
    vec2,
};

const GEIST: &[u8] = include_bytes!("../assets/fonts/Geist-VariableFont_wght.ttf");
const GEIST_MONO: &[u8] = include_bytes!("../assets/fonts/GeistMono-VariableFont_wght.ttf");

/// Family name of Geist (sans) in egui's font definitions.
pub const SANS: &str = "zs-geist";
/// Family name of Geist Mono in egui's font definitions.
pub const MONO: &str = "zs-geist-mono";

/// Add Geist and Geist Mono to `fonts` as the named families [`SANS`] and [`MONO`], and put
/// them first in egui's proportional and monospace families. egui's own fonts (if enabled)
/// stay behind them as glyph fallbacks.
pub fn add_fonts(fonts: &mut FontDefinitions) {
    for (name, bytes, generic) in [
        (SANS, GEIST, FontFamily::Proportional),
        (MONO, GEIST_MONO, FontFamily::Monospace),
    ] {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
        let fallback = fonts.families.get(&generic).cloned().unwrap_or_default();
        fonts.families.insert(
            FontFamily::Name(name.into()),
            std::iter::once(name.to_owned())
                .chain(fallback.iter().cloned())
                .collect(),
        );
        fonts
            .families
            .entry(generic)
            .or_default()
            .insert(0, name.to_owned());
    }
}

/// Install the fonts into `ctx` (start from egui's defaults). Call once, when the editor opens.
pub fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    add_fonts(&mut fonts);
    ctx.set_fonts(fonts);
}

/// `font` if its family is installed in `ctx`, else the same size in egui's generic family.
/// Widgets resolve through this, so a frame drawn before [`install_fonts`] takes effect
/// (egui applies new fonts on the next frame) falls back instead of panicking.
#[must_use]
pub fn resolve(fonts: &egui::epaint::Fonts, font: FontId) -> FontId {
    match &font.family {
        FontFamily::Name(name) if !fonts.families().contains(&font.family) => FontId::new(
            font.size,
            if &**name == MONO {
                FontFamily::Monospace
            } else {
                FontFamily::Proportional
            },
        ),
        _ => font,
    }
}

/// [`resolve`] through a context.
#[must_use]
pub fn resolve_in(ctx: &Context, font: FontId) -> FontId {
    ctx.fonts(|f| resolve(f, font))
}

/// Geist Mono at `size` points.
#[must_use]
pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(MONO.into()))
}

/// Geist at `size` points.
#[must_use]
pub fn sans(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SANS.into()))
}

/// A text style of the type scale: family, size and extra letter spacing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Type {
    pub mono: bool,
    pub size: f32,
    /// Extra gap between glyphs, in points.
    pub tracking: f32,
}

impl Type {
    const fn m(size: f32, tracking: f32) -> Self {
        Self {
            mono: true,
            size,
            tracking,
        }
    }
    /// The huge program number on HOME.
    pub const PATCH_NUMBER: Self = Self::m(128.0, -2.0);
    /// Patch, page or model name. The only large sans.
    pub const TITLE: Self = Self {
        mono: false,
        size: 52.0,
        tracking: -1.0,
    };
    /// Value inside a large knob.
    pub const VALUE_XL: Self = Self::m(24.0, 0.0);
    /// Plugin wordmark.
    pub const BRAND: Self = Self::m(15.0, 5.0);
    /// Header readout values.
    pub const READOUT: Self = Self::m(18.0, 1.0);
    /// Tab-bar items, node names.
    pub const TAB: Self = Self::m(15.0, 3.5);
    /// Button and capsule labels.
    pub const BUTTON: Self = Self::m(13.0, 3.0);
    /// Knob captions, header captions, section titles.
    pub const CAPTION: Self = Self::m(12.0, 2.5);
    /// Segment options.
    pub const SEGMENT: Self = Self::m(13.0, 2.5);
    /// Status line in the header.
    pub const STATUS: Self = Self::m(12.0, 2.0);
    /// Second line under a node, slot ids.
    pub const SUBLABEL: Self = Self::m(11.0, 2.0);
    /// Value inside a small knob, table values.
    pub const VALUE_SM: Self = Self::m(13.0, 0.0);
    /// Sentence-case prose on settings pages.
    pub const BODY: Self = Self {
        mono: false,
        size: 14.0,
        tracking: 0.0,
    };

    /// The font of this style.
    #[must_use]
    pub fn font(self) -> FontId {
        if self.mono {
            mono(self.size)
        } else {
            sans(self.size)
        }
    }

    /// This style at another size.
    #[must_use]
    pub const fn sized(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
}

/// Cap height of Geist and Geist Mono as a fraction of the size (OS/2 `sCapHeight` 710 / 1000).
/// egui centres the caps of a `CENTER`-anchored line on the anchor exactly (measured by
/// `examples/measure.rs`), so no optical drop is needed; this is for baselines.
pub const CAP_HEIGHT: f32 = 0.71;

/// Where text of any size sits when it shares a row: the common baseline is the row's
/// centre plus half the cap height of a [`Type::READOUT`] value. Readouts, status lines,
/// segments and captions laid out in one centred row all land on it.
#[must_use]
pub fn row_baseline(row_center_y: f32) -> f32 {
    row_center_y + Type::READOUT.size * CAP_HEIGHT / 2.0
}

/// The `CENTER` anchor y that puts the baseline of `style` text at `baseline`.
#[must_use]
pub fn center_for_baseline(baseline: f32, style: Type) -> f32 {
    baseline - style.size * CAP_HEIGHT / 2.0
}

fn glyph_widths(painter: &Painter, font: &FontId, text: &str) -> Vec<f32> {
    painter.fonts(|f| text.chars().map(|c| f.glyph_width(font, c)).collect())
}

fn font_of(painter: &Painter, style: Type) -> FontId {
    painter.fonts(|f| resolve(f, style.font()))
}

/// Width of `text` in `style`, tracking included (none after the last glyph).
#[must_use]
pub fn tracked_width(painter: &Painter, style: Type, text: &str) -> f32 {
    let w = glyph_widths(painter, &font_of(painter, style), text);
    w.iter().sum::<f32>() + style.tracking * w.len().saturating_sub(1) as f32
}

/// Draw `text` in `style` anchored at `pos`, one glyph at a time so letter spacing is exact
/// and the text stays centred (egui's own `extra_letter_spacing` also pads the last glyph).
/// A `CENTER` anchor centres the capitals on `pos`. Returns the drawn rect.
pub fn paint_tracked(
    painter: &Painter,
    pos: Pos2,
    align: Align2,
    text: &str,
    style: Type,
    color: Color32,
) -> Rect {
    let font = font_of(painter, style);
    if style.tracking.abs() < f32::EPSILON {
        return painter.text(pos, align, text, font, color);
    }
    let widths = glyph_widths(painter, &font, text);
    let width = widths.iter().sum::<f32>() + style.tracking * widths.len().saturating_sub(1) as f32;
    let height = painter.fonts(|f| f.row_height(&font));
    let rect = align.anchor_size(pos, vec2(width, height));
    let mut x = rect.left();
    for (c, w) in text.chars().zip(widths) {
        painter.text(
            Pos2::new(x, rect.center().y),
            Align2::LEFT_CENTER,
            c,
            font.clone(),
            color,
        );
        x += w + style.tracking;
    }
    rect
}

/// `text` cut to fit `max_w` in `style`, ending in `…` when cut.
#[must_use]
pub fn ellipsize(painter: &egui::Painter, style: Type, text: &str, max_w: f32) -> String {
    if tracked_width(painter, style, text) <= max_w {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    for n in (0..chars.len()).rev() {
        let head: String = chars[..n].iter().collect();
        let shown = format!("{}…", head.trim_end());
        if tracked_width(painter, style, &shown) <= max_w {
            return shown;
        }
    }
    String::new()
}

/// The largest size from `style.size` down to `min` at which `text` fits `max_w`; at `min`,
/// the text ellipsized. Returns the text and the style at that size.
#[must_use]
pub fn fit(
    painter: &egui::Painter,
    style: Type,
    text: &str,
    max_w: f32,
    min: f32,
) -> (String, Type) {
    let mut size = style.size;
    while size >= min {
        let sized = style.sized(size);
        if tracked_width(painter, sized, text) <= max_w {
            return (text.to_owned(), sized);
        }
        size -= 1.0;
    }
    let sized = style.sized(min);
    (ellipsize(painter, sized, text, max_w), sized)
}
