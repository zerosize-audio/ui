//! # Zerosize Audio UI
//!
//! The line-art control kit shared by Zerosize Audio plugin editors, for egui (the version
//! `nice-plug-egui` uses). A plugin picks three colours in a [`Skin`]; every control, font,
//! size and gesture is fixed.
//!
//! ```no_run
//! # fn editor(ctx: &egui::Context, ui: &mut egui::Ui) {
//! use zerosize_ui::{Knob, Skin};
//!
//! // Once, when the editor opens (`NiceEguiApp::build`):
//! zerosize_ui::install(ctx, Skin::from_hex(0x16241A, 0xE6F0DC, 0xF5B400));
//!
//! // Every frame:
//! let mut cutoff = 62;
//! ui.add(Knob::new(&mut cutoff, 0..=127).label("CUTOFF").slot("E1").stored(62));
//! # }
//! ```
//!
//! Gestures are the same on every continuous control: drag ↕ (Shift fine), wheel ±1,
//! Alt-click reset, double-click to type.

mod backdrop;
pub mod entry;
mod loaded;
pub mod metrics;
mod skin;
pub mod text;
mod widgets;
pub mod window;

pub use backdrop::{
    Backdrop, Chrome, Scanlines, bands, chrome_with, faceplate_with, fade, plate_rect,
};
pub use skin::{Neutrals, Skin, mix, translucent};
pub use text::{Type, install_fonts, paint_tracked, tracked_width};
pub use widgets::*;

/// Install the fonts and `skin` into `ctx`. Call once when the editor opens; call
/// [`Skin::install`] alone to change colours later.
pub fn install(ctx: &egui::Context, skin: Skin) {
    install_fonts(ctx);
    skin.install(ctx);
}
