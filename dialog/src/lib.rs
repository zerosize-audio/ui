//! File dialogs for plugins: [`rfd`]'s, without the ways they can take a host down on macOS.
//!
//! Use [`AsyncFileDialog`] and [`FileDialog`] in place of rfd's. They have the same methods and give the
//! same results. On Windows and Linux they are rfd's own.
//!
//! A panic in a plugin's window or on the main queue ends the host. Two things led there on macOS:
//!
//! - **A dialog that opens while the editor draws a frame.** It takes the focus, which calls back into
//!   the window that is still drawing. rfd opens the dialog when `pick_file` is called, and in an `async`
//!   block that is when the block is first polled, so inside a frame. Here the dialog always opens from
//!   the main queue, after the frame, wherever `pick_file` is called.
//! - **macOS has no file panel to give.** It draws the panel in a process of its own. When that doesn't
//!   answer, `openPanel` blocks for about a minute and returns nil, and rfd panics. That was seen on a
//!   slow cloud Mac with an Intel CPU, in a program without any plugin too. Here `osascript` shows the
//!   dialog then, which waits for the panel for as long as it takes, and in a process of its own.
//!
//! # Examples
//!
//! ```no_run
//! use zerosize_dialog::AsyncFileDialog;
//!
//! let picked = AsyncFileDialog::new()
//!     .set_title("Choose the OS file")
//!     .add_filter("OS file", &["bin", "syx"])
//!     .pick_file();
//! // Poll `picked` once per frame.
//! # drop(picked);
//! ```

#[cfg(target_os = "macos")]
mod mac;

#[cfg(target_os = "macos")]
pub use mac::{AsyncFileDialog, FileDialog};
#[cfg(not(target_os = "macos"))]
pub use rfd::{AsyncFileDialog, FileDialog};

pub use rfd::FileHandle;
