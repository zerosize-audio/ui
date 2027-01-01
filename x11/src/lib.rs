//! Keyboard focus for a plugin's window on X11, and the end of its thread ([`WindowThread`]).
//!
//! baseview leaves `Window::focus` and `Window::has_focus` as `unimplemented!()` on Linux, so an editor
//! that asks for the keyboard when a text field opens panics, and the panic can end the host. An editor
//! that doesn't ask gets no keys while the host's own window has the focus. The plugins' copies of
//! baseview call these two functions there.
//!
//! The two take the window's X11 id and use a connection of their own, so that they work with any version
//! of baseview. That is for a call now and then, not for one every frame.
//!
//! The crate is empty on other systems.

#![cfg(target_os = "linux")]

mod thread;

pub use thread::{Stop, WindowThread};

use x11rb::{
    CURRENT_TIME,
    errors::ReplyOrIdError,
    protocol::xproto::{ConnectionExt as _, InputFocus},
    rust_connection::RustConnection,
};

/// Give `window` the keyboard. When it closes, the focus goes to the window it was in: the host's.
///
/// Returns whether it was given. The X server refuses a window that is not on screen or is gone.
#[must_use = "the X server can refuse"]
pub fn focus(window: u32) -> bool {
    let give = || -> Result<(), ReplyOrIdError> {
        let connection = connect()?;
        connection
            .set_input_focus(InputFocus::PARENT, window, CURRENT_TIME)?
            .check()?;
        Ok(())
    };
    give().is_ok()
}

/// Whether `window` has the keyboard.
#[must_use]
pub fn has_focus(window: u32) -> bool {
    let read =
        || -> Result<u32, ReplyOrIdError> { Ok(connect()?.get_input_focus()?.reply()?.focus) };
    read().is_ok_and(|focused| focused == window)
}

/// To the display that `DISPLAY` names, as baseview does.
fn connect() -> Result<RustConnection, ReplyOrIdError> {
    let (connection, _) =
        RustConnection::connect(None).map_err(|_| x11rb::errors::ConnectionError::UnknownError)?;
    Ok(connection)
}
