# baseview for the Zerosize plugins

This is [baseview](https://github.com/RustAudio/baseview) 0.4.2 from crates.io, with two changes. Search for
"Patched for the Zerosize kit" to find them. The licences are baseview's own.

- `src/platform/x11/window_thread.rs`: closing a window on Linux always waits for its thread. Upstream first
  asks the thread to show the window. When the thread has just stopped, that fails, and upstream then returns
  without waiting, so the editor's code runs on after the host was told that it's closed.
- `src/platform/macos/window.rs`: a window on macOS that was opened without a parent and then gets one (as CLAP
  hosts and the Audio Unit do) lets its first, own window go. Upstream kept it, closed but in the app's list of
  windows. A file dialog that found no main window opened on it, and so brought up an empty window.

`Cargo.toml` leaves out upstream's examples and tests.

A plugin with baseview 0.4 uses it with:

```toml
[patch.crates-io]
baseview = { git = "https://github.com/zerosize-audio/ui.git", branch = "main" }
```

Remove it once a release of baseview has both.
