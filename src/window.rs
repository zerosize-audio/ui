//! Window scale and the resize grip (from VXT).
//!
//! An editor is laid out at a fixed design size (1280 × 960 by default) and the window may be
//! any multiple of it at the same aspect ratio; the whole UI is zoomed to fill it. Hosts cannot
//! resize a plugin window themselves, so a grip in the bottom-right corner asks for a new size.
//! Nothing here depends on nih-plug: hand the requested size to
//! `EguiState::set_requested_size`, and the window's size to [`apply_zoom`] each frame. The
//! scale range is the kit's ([`MIN_SCALE`] to [`MAX_SCALE`]) unless a plugin passes its own
//! [`ScaleLimits`] to the `*_within` functions.

use egui::{Context, CursorIcon, Id, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use crate::Skin;

/// Smallest scale the grip goes down to.
pub const MIN_SCALE: f32 = 0.6;
/// Largest scale the grip goes up to.
pub const MAX_SCALE: f32 = 2.5;
/// How far a window's aspect ratio may be from the design's and still count as a scale of it.
const ASPECT_TOLERANCE: f32 = 0.02;
/// The grip's square, in design points.
pub const GRIP: f32 = 16.0;

/// The scales a window may take: [`MIN_SCALE`] to [`MAX_SCALE`] by default. A plugin that
/// keeps its own range (a design too dense to shrink far, a host that cannot show a large
/// window) passes its limits to the `*_within` functions.
///
/// # Examples
///
/// ```
/// use zerosize_ui::window::{self, ScaleLimits};
///
/// let limits = ScaleLimits::new(0.5, 1.6);
/// assert_eq!(limits.scaled_size((1280, 960), 0.4), (640, 480));
/// assert_eq!(limits.scaled_size((1280, 960), 2.0), (2048, 1536));
/// assert_eq!(window::scaled_size((1280, 960), 2.0), (2560, 1920));
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScaleLimits {
    /// Smallest scale.
    pub min: f32,
    /// Largest scale.
    pub max: f32,
}

impl ScaleLimits {
    /// The kit's range, [`MIN_SCALE`] to [`MAX_SCALE`].
    pub const DEFAULT: Self = Self {
        min: MIN_SCALE,
        max: MAX_SCALE,
    };

    /// Limits from `min` to `max` (swapped if given the other way round).
    #[must_use]
    pub fn new(min: f32, max: f32) -> Self {
        Self {
            min: min.min(max),
            max: max.max(min),
        }
    }

    /// `scale` brought inside the limits.
    #[must_use]
    pub fn clamp(self, scale: f32) -> f32 {
        scale.clamp(self.min, self.max)
    }

    /// Window size in logical points for `design` at `scale` (clamped to the limits).
    #[must_use]
    pub fn scaled_size(self, design: (u32, u32), scale: f32) -> (u32, u32) {
        let s = self.clamp(scale);
        (
            (design.0 as f32 * s).round() as u32,
            (design.1 as f32 * s).round() as u32,
        )
    }

    /// The scale a `window` has over `design`, or `None` when it is another shape or
    /// outside the limits.
    #[must_use]
    pub fn scale_of(self, window: (u32, u32), design: (u32, u32)) -> Option<f32> {
        let sx = window.0 as f32 / design.0 as f32;
        let sy = window.1 as f32 / design.1 as f32;
        let shaped = (sx - sy).abs() <= ASPECT_TOLERANCE * sx.max(sy);
        let scale = f32::midpoint(sx, sy);
        let in_range = (self.min - 0.005..=self.max + 0.005).contains(&scale);
        (shaped && in_range).then_some(self.clamp(scale))
    }

    /// The scale shown for `window`: its scale over `design`, or the fitting one.
    #[must_use]
    pub fn current_scale(self, window: (u32, u32), design: (u32, u32)) -> f32 {
        self.scale_of(window, design)
            .unwrap_or_else(|| fit_scale(window, design))
    }

    /// The scale that puts the window's corner under a `pointer` logical points from the
    /// top-left, clamped to the limits.
    #[must_use]
    pub fn scale_for_pointer(self, pointer: Vec2, design: (u32, u32)) -> f32 {
        self.clamp(f32::midpoint(
            pointer.x / design.0 as f32,
            pointer.y / design.1 as f32,
        ))
    }
}

impl Default for ScaleLimits {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Window size in logical points for `design` at `scale` (clamped to the scale range).
///
/// # Examples
///
/// ```
/// assert_eq!(zerosize_ui::window::scaled_size((1280, 960), 0.75), (960, 720));
/// ```
#[must_use]
pub fn scaled_size(design: (u32, u32), scale: f32) -> (u32, u32) {
    ScaleLimits::DEFAULT.scaled_size(design, scale)
}

/// The scale a `window` has over `design`, or `None` when it is another shape or outside the
/// scale range (a size left behind by another build).
#[must_use]
pub fn scale_of(window: (u32, u32), design: (u32, u32)) -> Option<f32> {
    ScaleLimits::DEFAULT.scale_of(window, design)
}

/// The largest scale at which `design` fits in `window` (a host refused a resize).
#[must_use]
pub fn fit_scale(window: (u32, u32), design: (u32, u32)) -> f32 {
    let sx = window.0 as f32 / design.0 as f32;
    let sy = window.1 as f32 / design.1 as f32;
    sx.min(sy).max(0.1)
}

/// The scale shown for `window`: its scale over `design`, or the fitting one.
#[must_use]
pub fn current_scale(window: (u32, u32), design: (u32, u32)) -> f32 {
    ScaleLimits::DEFAULT.current_scale(window, design)
}

/// Where the design-sized panel sits in a `screen` zoomed to fit it: centred.
#[must_use]
pub fn panel_rect(screen: Rect, design: (u32, u32)) -> Rect {
    let size = Vec2::new(design.0 as f32, design.1 as f32);
    Rect::from_center_size(screen.center(), size.min(screen.size()))
}

/// The scale that puts the window's corner under a pointer `pointer` logical points from the
/// top-left: the mean of both axes, so a diagonal drag follows and an edge drag still resizes.
#[must_use]
pub fn scale_for_pointer(pointer: Vec2, design: (u32, u32)) -> f32 {
    ScaleLimits::DEFAULT.scale_for_pointer(pointer, design)
}

/// Zoom the UI so `design` fills a window of `window` logical points. Call once per frame
/// before drawing; also turns off egui's keyboard zoom, which would zoom without resizing.
pub fn apply_zoom(ctx: &Context, window: (u32, u32), design: (u32, u32)) {
    apply_zoom_within(ctx, window, design, ScaleLimits::DEFAULT);
}

/// [`apply_zoom`] for a window kept within `limits`.
pub fn apply_zoom_within(
    ctx: &Context,
    window: (u32, u32),
    design: (u32, u32),
    limits: ScaleLimits,
) {
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    let scale = limits.current_scale(window, design);
    if (ctx.zoom_factor() - scale).abs() > 1e-4 {
        ctx.options_mut(|o| o.zoom_factor = scale);
        ctx.request_discard("window scale changed");
    }
}

/// The zoom this pass is laid out at (pixels per point over the display's own).
fn pass_zoom(ctx: &Context) -> f32 {
    let ppp = ctx.input(|i| i.pixels_per_point);
    match ctx.input(|i| i.viewport().native_pixels_per_point) {
        Some(native) if native > 0.0 => ppp / native,
        _ => ppp / ctx.zoom_factor(),
    }
}

/// What the grip asks for this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GripEvent {
    /// Ask the host for this window size now (during a drag, or on a double-click).
    pub request: Option<(u32, u32)>,
    /// The scale the user settled on: at the end of a drag or on a double-click. Save it as
    /// the default for new instances.
    pub settled: Option<f32>,
}

/// Three short diagonal hairlines in the bottom-right corner of `ui`'s rect. Drag to scale
/// the window (aspect kept), double-click for `default_scale`. `window` is the window's size
/// now, in logical points.
pub fn resize_grip(
    ui: &mut Ui,
    window: (u32, u32),
    design: (u32, u32),
    default_scale: f32,
) -> GripEvent {
    resize_grip_within(ui, window, design, default_scale, ScaleLimits::DEFAULT)
}

/// [`resize_grip`] that keeps the window within `limits`: a drag stops at them, and
/// `default_scale` is clamped to them.
pub fn resize_grip_within(
    ui: &mut Ui,
    window: (u32, u32),
    design: (u32, u32),
    default_scale: f32,
    limits: ScaleLimits,
) -> GripEvent {
    let corner = ui.max_rect().max;
    let rect = Rect::from_min_max(corner - Vec2::splat(GRIP), corner);
    let id = Id::new("zerosize-ui::resize-grip");
    let resp = ui
        .interact(rect, id, Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::ResizeNwSe);
    let wanted = if resp.double_clicked() {
        Some(limits.clamp(default_scale))
    } else if resp.dragged() {
        let zoom = pass_zoom(ui.ctx());
        resp.interact_pointer_pos()
            .map(|p| limits.scale_for_pointer(p.to_vec2() * zoom, design))
    } else {
        None
    };
    let mut ev = GripEvent::default();
    if let Some(scale) = wanted {
        let size = limits.scaled_size(design, scale);
        if size != window {
            ev.request = Some(size);
        }
        if resp.dragged() {
            ui.ctx().data_mut(|d| d.insert_temp(id, scale));
        }
    }
    ev.settled = if resp.double_clicked() {
        wanted
    } else if resp.drag_stopped() {
        ui.ctx().data_mut(|d| d.remove_temp::<f32>(id))
    } else {
        None
    };
    let skin = Skin::current(ui.ctx());
    let color = if resp.hovered() || resp.dragged() {
        skin.ink_2()
    } else {
        skin.ink_off()
    };
    paint_grip(ui, rect, color);
    ev
}

/// Paint the grip's three hairlines into `rect` (the 16 pt corner square).
pub fn paint_grip(ui: &Ui, rect: Rect, color: egui::Color32) {
    let c = rect.max - Vec2::splat(3.0);
    for step in [4.0_f32, 8.0, 12.0] {
        ui.painter().line_segment(
            [Pos2::new(c.x - step, c.y), Pos2::new(c.x, c.y - step)],
            Stroke::new(1.0_f32, color),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaled_sizes_read_back_as_their_scale() {
        for s in [MIN_SCALE, 0.75, 1.0, 1.25, 2.0, MAX_SCALE] {
            let back = scale_of(scaled_size((1280, 960), s), (1280, 960)).expect("a scale");
            assert!((back - s).abs() < 0.005, "{s} came back as {back}");
        }
        assert_eq!(scale_of((1000, 960), (1280, 960)), None, "another shape");
    }

    #[test]
    fn limits_bound_every_size_and_reading() {
        let limits = ScaleLimits::new(0.5, 1.6);
        assert_eq!(limits.scaled_size((1280, 960), 0.0), (640, 480));
        assert_eq!(limits.scaled_size((1280, 960), 9.0), (2048, 1536));
        assert_eq!(
            limits.scale_of((2560, 1920), (1280, 960)),
            None,
            "past the top"
        );
        assert_eq!(
            scale_of((640, 480), (1280, 960)),
            None,
            "under the kit's range"
        );
        let back = limits.scale_of((640, 480), (1280, 960)).expect("a scale");
        assert!((back - 0.5).abs() < 1e-6);
        assert!(
            (limits.scale_for_pointer(Vec2::new(5000.0, 5000.0), (1280, 960)) - 1.6).abs() < 1e-6
        );
        assert_eq!(
            ScaleLimits::new(1.6, 0.5),
            limits,
            "given the other way round"
        );
        assert_eq!(ScaleLimits::default(), ScaleLimits::DEFAULT);
    }
}
