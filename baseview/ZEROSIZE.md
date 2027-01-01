# baseview for the Zerosize plugins

This is [baseview](https://github.com/RustAudio/baseview) 0.4.2 from crates.io, with one change. Search for
"Patched for the Zerosize kit" to find it. The licences are baseview's own.

- `src/platform/x11/window_thread.rs`: closing a window on Linux always waits for its thread. Upstream first
  asks the thread to show the window. When the thread has just stopped, that fails, and upstream then returns
  without waiting, so the editor's code runs on after the host was told that it's closed.

`Cargo.toml` leaves out upstream's examples and tests.

A plugin with baseview 0.4 uses it with:

```toml
[patch.crates-io]
baseview = { git = "https://github.com/zerosize-audio/ui.git", branch = "main" }
```

Remove it once a release of baseview waits by itself.
