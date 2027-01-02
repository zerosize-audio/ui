//! The slot behind the page: 3D hardware wireframes, scanlines, anything drawn under the
//! controls.
//!
//! Each plugin keeps its own renderer (VXT, Bluebox and K5000RS each draw their machine from a
//! GLB model through an egui paint callback) and plugs it in by implementing [`Backdrop`].
//! [`faceplate_with`] then fills the ground, steps and paints every layer in order, keeps the
//! frame rate up while they move, and lays the header's and the tab bar's bands on top.

use std::time::Duration;

use egui::{Color32, Painter, Pos2, Rect, Shape, TextureHandle, Ui};

use crate::{Skin, metrics};

/// Something drawn behind the page.
///
/// # Examples
///
/// Adapting an existing GL renderer (the plugins' `Bg3d`):
///
/// ```ignore
/// impl zerosize_ui::Backdrop for Bg3d {
///     fn step(&mut self, dt: f32) {
///         Bg3d::step(self, dt);
///     }
///     fn set_page(&mut self, page: usize) {
///         self.set_view(BgView::from_page(page));
///     }
///     fn set_pointer(&mut self, x: f32, y: f32) {
///         Bg3d::set_pointer(self, x, y);
///     }
///     fn repaint_after(&self) -> Option<std::time::Duration> {
///         self.needs_repaint().then(|| std::time::Duration::from_millis(33))
///     }
///     fn shape(&mut self, rect: egui::Rect, _skin: &zerosize_ui::Skin) -> Option<egui::Shape> {
///         if self.is_visible() {
///             Some(egui::Shape::Callback(self.paint_callback(rect)))
///         } else if self.has_gl_resources() {
///             Some(egui::Shape::Callback(self.release_callback(rect)))
///         } else {
///             None
///         }
///     }
/// }
/// ```
pub trait Backdrop {
    /// Called every frame first, with the editor's context: create textures or GL resources
    /// lazily, follow `ctx.pixels_per_point()` (host window scaling, MSAA buffer sizes).
    fn prepare(&mut self, ctx: &egui::Context) {
        let _ = ctx;
    }

    /// Advance animation by `dt` seconds. Called once per frame, before [`shape`](Self::shape).
    fn step(&mut self, dt: f32) {
        let _ = dt;
    }

    /// The page shown now changed (index into the tab bar). Move the camera, change the focus.
    fn set_page(&mut self, page: usize) {
        let _ = page;
    }

    /// Pointer position over the editor, -1..=1 on both axes (0 = centre), for parallax.
    fn set_pointer(&mut self, x: f32, y: f32) {
        let _ = (x, y);
    }

    /// While moving, how soon the next frame is wanted (~33 ms for ambient motion).
    fn repaint_after(&self) -> Option<Duration> {
        None
    }

    /// How strongly the layer shows, 0..=1: 1 as [`shape`](Self::shape) draws it, 0 not at all.
    /// Return the plugin's setting here and the kit fades the layer with [`fade`]; the renderer
    /// needs no opacity of its own. This fades the layers under it too, so put the 3D model first.
    fn opacity(&self) -> f32 {
        1.0
    }

    /// What to draw over `rect` (the whole editor). Take colours from `skin` (lines from
    /// [`Skin::line`] / [`Skin::line_hi`] at low opacity, the accent sparingly; shaders use
    /// [`Skin::linear`]) so the backdrop follows the plugin's skin. `None` draws nothing.
    fn shape(&mut self, rect: Rect, skin: &Skin) -> Option<Shape>;
}

/// State kept between frames by [`faceplate_with`].
#[derive(Clone, Copy, Debug, Default)]
struct Frame {
    page: Option<usize>,
}

/// [`faceplate`](crate::faceplate) with backdrop layers: fill the ground, give each layer the
/// time step, page and pointer, paint them in order (first is deepest) at their
/// [`opacity`](Backdrop::opacity), request repaints while any moves, then draw the [`bands`]. Returns the faceplate rect.
pub fn faceplate_with(ui: &Ui, page: usize, layers: &mut [&mut dyn Backdrop]) -> Rect {
    chrome_with(ui, Chrome::Frame, page, layers)
}

/// How much of the window the page takes. Both draw the same [`bands`] and no frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Chrome {
    /// The faceplate: 10 px in from the window, under the header (Bluebox, K5000RS).
    #[default]
    Frame,
    /// Everything under the header, to the window's edges (Digicore, compact editors).
    Rules,
}

impl Chrome {
    /// The rect the page's chrome encloses: the faceplate for [`Chrome::Frame`], everything
    /// under the header for [`Chrome::Rules`].
    #[must_use]
    pub fn plate(self, screen: Rect) -> Rect {
        match self {
            Self::Frame => metrics::plate_rect(screen),
            Self::Rules => Rect::from_min_max(
                egui::pos2(screen.left(), screen.top() + metrics::HEADER_H),
                screen.max,
            ),
        }
    }

    /// Where the [`TabBar`](crate::TabBar) goes: [`metrics::TABBAR_FROM_BOTTOM`] above the
    /// window's bottom edge, across the plate.
    #[must_use]
    pub fn tabbar(self, screen: Rect) -> Rect {
        let plate = self.plate(screen);
        Rect::from_min_max(
            egui::pos2(plate.left(), screen.bottom() - metrics::TABBAR_FROM_BOTTOM),
            plate.right_bottom(),
        )
    }
}

/// [`faceplate_with`] with a choice of [`Chrome`]. Returns [`Chrome::plate`].
pub fn chrome_with(ui: &Ui, chrome: Chrome, page: usize, layers: &mut [&mut dyn Backdrop]) -> Rect {
    let skin = Skin::current(ui.ctx());
    let screen = ui.max_rect();
    let painter = ui.painter();
    painter.rect_filled(screen, 0.0, skin.ground);

    let id = egui::Id::unique("zerosize-ui::backdrop");
    let mut state: Frame = ui.ctx().data(|d| d.get_temp(id)).unwrap_or_default();
    let page_changed = state.page != Some(page);
    state.page = Some(page);
    ui.ctx().data_mut(|d| d.insert_temp(id, state));

    let dt = ui.input(|i| i.stable_dt).min(0.1);
    let hover = ui.input(|i| i.pointer.hover_pos()).map(|p| {
        let c = screen.center();
        (
            (p.x - c.x) / (screen.width() / 2.0),
            (p.y - c.y) / (screen.height() / 2.0),
        )
    });
    let mut soonest: Option<Duration> = None;
    for layer in layers.iter_mut() {
        layer.prepare(ui.ctx());
        if page_changed {
            layer.set_page(page);
        }
        if let Some((x, y)) = hover {
            layer.set_pointer(x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0));
        }
        layer.step(dt);
        if let Some(shape) = layer.shape(screen, &skin) {
            painter.add(shape);
            fade(painter, screen, layer.opacity());
        }
        if let Some(after) = layer.repaint_after() {
            soonest = Some(soonest.map_or(after, |s| s.min(after)));
        }
    }
    if let Some(after) = soonest {
        ui.ctx().request_repaint_after(after);
    }
    bands(ui, screen);
    chrome.plate(screen)
}

/// Fades what is already painted in `rect` into the ground: at `opacity` 1 it stays as it is, at 0
/// only [`Skin::ground`] is left. [`chrome_with`] does this for a layer's
/// [`opacity`](Backdrop::opacity); an editor that paints its own 3D background calls it right
/// after that and before the [`bands`] and the controls.
pub fn fade(painter: &Painter, rect: Rect, opacity: f32) {
    // A value that is no number counts as 1: a broken setting must not hide the model.
    if opacity < 1.0 {
        let veil = Skin::current(painter.ctx())
            .ground
            .gamma_multiply(1.0 - opacity.max(0.0));
        painter.rect_filled(rect, 0.0, veil);
    }
}

/// The bands behind the header and the tab bar, in [`Skin::band`] across `screen` (the whole
/// editor), with the hairline under the header. The [`TabBar`](crate::TabBar) draws the one
/// over the footer. [`chrome_with`] calls this; an editor that paints its own background calls
/// it after that and before the header.
pub fn bands(ui: &Ui, screen: Rect) {
    let skin = Skin::current(ui.ctx());
    let painter = ui.painter();
    let header = metrics::header_rect(screen);
    let footer = Rect::from_min_max(
        egui::pos2(screen.left(), screen.bottom() - metrics::TABBAR_FROM_BOTTOM),
        screen.max,
    );
    for band in [header, footer] {
        painter.rect_filled(band, 0.0, skin.band());
    }
    painter.hline(
        screen.x_range(),
        header.bottom() - 0.5,
        egui::Stroke::new(1.0_f32, skin.line()),
    );
}

/// Display scanlines (Bluebox): a 1 px line every third physical pixel at any zoom, drawn as
/// one tiled texture quad. `strength` is the line opacity, 0..=1.
pub struct Scanlines {
    strength: f32,
    texture: Option<TextureHandle>,
    pixels_per_point: f32,
}

impl Scanlines {
    /// Bluebox uses about 0.03 on blueprint blue.
    #[must_use]
    pub fn new(strength: f32) -> Self {
        Self {
            strength: strength.clamp(0.0, 1.0),
            texture: None,
            pixels_per_point: 1.0,
        }
    }
}

impl Default for Scanlines {
    fn default() -> Self {
        Self::new(0.03)
    }
}

impl Backdrop for Scanlines {
    fn prepare(&mut self, ctx: &egui::Context) {
        self.pixels_per_point = ctx.pixels_per_point();
        if self.texture.is_none() {
            let line = Color32::from_black_alpha((self.strength * 255.0).round() as u8);
            let image = egui::ColorImage {
                size: [1, 3],
                source_size: egui::vec2(1.0, 3.0),
                pixels: vec![line, Color32::TRANSPARENT, Color32::TRANSPARENT],
            };
            let opts = egui::TextureOptions {
                magnification: egui::TextureFilter::Nearest,
                minification: egui::TextureFilter::Nearest,
                wrap_mode: egui::TextureWrapMode::Repeat,
                mipmap_mode: None,
            };
            self.texture = Some(ctx.load_texture("zerosize-ui-scanlines", image, opts));
        }
    }

    fn shape(&mut self, rect: Rect, _skin: &Skin) -> Option<Shape> {
        let tex = self.texture.as_ref()?;
        let rows = rect.height() * self.pixels_per_point / 3.0;
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, rows));
        Some(Shape::image(tex.id(), rect, uv, Color32::WHITE))
    }
}

/// The faceplate rect for a screen rect (same as [`metrics::plate_rect`]).
#[must_use]
pub fn plate_rect(screen: Rect) -> Rect {
    metrics::plate_rect(screen)
}
