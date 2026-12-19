//! Fixed geometry, in points of the 1280 × 960 logical canvas. Editors scale as a whole
//! (50 / 75 / 100 / 125 %) through egui's `pixels_per_point`, never reflow.

/// Editor logical width.
pub const CANVAS_W: f32 = 1280.0;
/// Editor logical height.
pub const CANVAS_H: f32 = 960.0;
/// Top bar; the faceplate frame starts under it.
pub const HEADER_H: f32 = 60.0;
/// Bottom tab bar, under a hairline.
pub const TABBAR_H: f32 = 80.0;
/// Gap between the window edge and the faceplate frame.
pub const PLATE_INSET: f32 = 10.0;
/// Every header button and capsule.
pub const BUTTON_H: f32 = 36.0;

pub const KNOB_LG: f32 = 112.0;
pub const KNOB_MD: f32 = 88.0;
pub const KNOB_SM: f32 = 64.0;
pub const KNOB_MINI: f32 = 20.0;
/// Signal-chain node diameter.
pub const NODE_D: f32 = 56.0;
/// Dot inside a node.
pub const NODE_DOT: f32 = 12.0;
/// Accent dot: active tab, capsule LED.
pub const LED: f32 = 8.0;

pub const SPACE_1: f32 = 4.0;
pub const SPACE_2: f32 = 8.0;
pub const SPACE_3: f32 = 12.0;
pub const SPACE_4: f32 = 16.0;
pub const SPACE_6: f32 = 24.0;
/// Content inset from the faceplate edge.
pub const SPACE_10: f32 = 40.0;
pub const SPACE_12: f32 = 48.0;

pub const RADIUS_SM: u8 = 2;
pub const RADIUS_MD: u8 = 3;

pub const STROKE_HAIR: f32 = 1.0;
pub const STROKE_RING: f32 = 1.2;
pub const STROKE_NODE: f32 = 1.5;
pub const STROKE_ARC: f32 = 2.4;

/// Drag distance for a full parameter range.
pub const DRAG_PX: f32 = 220.0;
/// Drag distance for a full range with Shift held.
pub const DRAG_FINE_PX: f32 = 900.0;
