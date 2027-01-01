//! Keeps the system's graphics libraries loaded on Linux.
//!
//! baseview loads OpenGL for each window and unloads it with the last one. The libraries have set
//! the system to call them when a thread that used them ends, and the window's thread ends after
//! that, so the call goes to code that is gone and the host crashes as an editor closes.

/// Call when the editor's window is there, so that its libraries are too. Only those are
/// kept: none is loaded for it. [`crate::Skin::install`] does it, as every editor calls that.
pub(crate) fn keep_graphics() {
    #[cfg(target_os = "linux")]
    {
        use std::sync::atomic::{AtomicBool, Ordering};
        /// Once is enough, and a skin can change often.
        static KEPT: AtomicBool = AtomicBool::new(false);
        if !KEPT.load(Ordering::Relaxed) {
            let names = [c"libEGL.so.1", c"libEGL.so", c"libGL.so.1", c"libGL.so"];
            let kept = names.map(keep).contains(&true);
            KEPT.store(kept, Ordering::Relaxed);
        }
    }
}

/// Whether the library was loaded, and so stays until the process ends.
#[cfg(target_os = "linux")]
fn keep(name: &std::ffi::CStr) -> bool {
    let how = libc::RTLD_LAZY | libc::RTLD_NOLOAD | libc::RTLD_NODELETE;
    // SAFETY: the name is a C string, and a library that is loaded already runs no code of its own.
    let library = unsafe { libc::dlopen(name.as_ptr(), how) };
    if library.is_null() {
        return false;
    }
    // SAFETY: the handle is from `dlopen`. This gives back only the use that it counted.
    unsafe { libc::dlclose(library) };
    true
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::keep;

    /// A small library of glibc that nothing here uses.
    const NAME: &std::ffi::CStr = c"libBrokenLocale.so.1";

    #[test]
    fn a_library_is_kept_only_if_it_was_loaded() {
        let loaded = || {
            // SAFETY: as in `keep`.
            let library =
                unsafe { libc::dlopen(NAME.as_ptr(), libc::RTLD_LAZY | libc::RTLD_NOLOAD) };
            if !library.is_null() {
                // SAFETY: as in `keep`.
                unsafe { libc::dlclose(library) };
            }
            !library.is_null()
        };
        // SAFETY: as in `keep`.
        let open = || unsafe { libc::dlopen(NAME.as_ptr(), libc::RTLD_LAZY) };
        assert!(!keep(NAME) && !loaded(), "it is not loaded for this");

        let library = open();
        assert!(!library.is_null());
        // SAFETY: as in `keep`.
        unsafe { libc::dlclose(library) };
        assert!(!loaded(), "without it, the last user unloads the library");

        let library = open();
        assert!(keep(NAME));
        // SAFETY: as in `keep`.
        unsafe { libc::dlclose(library) };
        assert!(loaded());
    }
}
