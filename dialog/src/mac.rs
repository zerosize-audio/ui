//! The dialogs on macOS.

use std::future::Future;
use std::mem;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use rfd::FileHandle;

type Pending<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// Set once macOS had no panel, so that the next dialog doesn't wait a minute for it again.
static NO_PANEL: AtomicBool = AtomicBool::new(false);

/// What `osascript` asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask {
    File,
    Files,
    Folder,
    Save,
}

/// The texts that a dialog of `osascript` shows.
#[derive(Clone, Debug, Default)]
struct Texts {
    title: String,
    file_name: String,
}

macro_rules! dialog {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Debug, Default)]
        pub struct $name {
            rfd: rfd::$name,
            texts: Texts,
        }

        impl $name {
            #[must_use]
            pub fn new() -> Self {
                Self::default()
            }
            /// The title. macOS shows it as a line of text in the dialog.
            #[must_use]
            pub fn set_title(mut self, title: impl Into<String>) -> Self {
                self.texts.title = title.into();
                self.rfd = self.rfd.set_title(&self.texts.title);
                self
            }
            /// Offer only files with these extensions. A dialog of `osascript` offers all files.
            #[must_use]
            pub fn add_filter(mut self, name: impl Into<String>, extensions: &[impl ToString]) -> Self {
                self.rfd = self.rfd.add_filter(name, extensions);
                self
            }
            /// The name that a dialog for saving starts with.
            #[must_use]
            pub fn set_file_name(mut self, name: impl Into<String>) -> Self {
                self.texts.file_name = name.into();
                self.rfd = self.rfd.set_file_name(&self.texts.file_name);
                self
            }
            /// The folder that the dialog starts in. A dialog of `osascript` starts in the last one.
            #[must_use]
            pub fn set_directory(mut self, path: impl AsRef<Path>) -> Self {
                self.rfd = self.rfd.set_directory(path);
                self
            }
            /// Whether the dialog can make folders.
            #[must_use]
            pub fn set_can_create_directories(mut self, can: bool) -> Self {
                self.rfd = self.rfd.set_can_create_directories(can);
                self
            }
        }
    };
}

dialog! {
    /// A dialog that gives a future. It opens from the main queue after the current frame, whichever
    /// thread asks for it, and also if the future is never polled.
    AsyncFileDialog
}

dialog! {
    /// A dialog that blocks the calling thread until it is closed. Never ask for it in a frame.
    FileDialog
}

impl AsyncFileDialog {
    /// Pick a file. `None` if the dialog was cancelled.
    pub fn pick_file(self) -> impl Future<Output = Option<FileHandle>> + Send + use<> {
        let Self { rfd, texts } = self;
        start(|| Box::pin(rfd.pick_file()), Ask::File, texts, first)
    }

    /// Pick one or more files. `None` if the dialog was cancelled.
    pub fn pick_files(self) -> impl Future<Output = Option<Vec<FileHandle>>> + Send + use<> {
        let Self { rfd, texts } = self;
        start(|| Box::pin(rfd.pick_files()), Ask::Files, texts, all)
    }

    /// Pick a folder. `None` if the dialog was cancelled.
    pub fn pick_folder(self) -> impl Future<Output = Option<FileHandle>> + Send + use<> {
        let Self { rfd, texts } = self;
        start(|| Box::pin(rfd.pick_folder()), Ask::Folder, texts, first)
    }

    /// Choose a name to save a file under. `None` if the dialog was cancelled.
    pub fn save_file(self) -> impl Future<Output = Option<FileHandle>> + Send + use<> {
        let Self { rfd, texts } = self;
        start(|| Box::pin(rfd.save_file()), Ask::Save, texts, first)
    }
}

impl FileDialog {
    /// Pick a file. `None` if the dialog was cancelled.
    pub fn pick_file(self) -> Option<PathBuf> {
        let Self { rfd, texts } = self;
        wait(|| rfd.pick_file(), Ask::File, &texts, first)
    }

    /// Pick one or more files. `None` if the dialog was cancelled.
    pub fn pick_files(self) -> Option<Vec<PathBuf>> {
        let Self { rfd, texts } = self;
        wait(|| rfd.pick_files(), Ask::Files, &texts, all)
    }

    /// Pick a folder. `None` if the dialog was cancelled.
    pub fn pick_folder(self) -> Option<PathBuf> {
        let Self { rfd, texts } = self;
        wait(|| rfd.pick_folder(), Ask::Folder, &texts, first)
    }

    /// Choose a name to save a file under. `None` if the dialog was cancelled.
    pub fn save_file(self) -> Option<PathBuf> {
        let Self { rfd, texts } = self;
        wait(|| rfd.save_file(), Ask::Save, &texts, first)
    }
}

fn first<P: From<PathBuf>>(paths: Vec<PathBuf>) -> Option<P> {
    paths.into_iter().next().map(P::from)
}

fn all<P: From<PathBuf>>(paths: Vec<PathBuf>) -> Option<Vec<P>> {
    (!paths.is_empty()).then(|| paths.into_iter().map(P::from).collect())
}

/// Show rfd's dialog from the main queue, or without a panel that of `osascript`.
fn start<T: Send + 'static>(
    make: impl FnOnce() -> Pending<T> + Send + 'static,
    ask: Ask,
    texts: Texts,
    picked: fn(Vec<PathBuf>) -> T,
) -> Answer<T> {
    let answer = Answer::default();
    let to = answer.clone();
    dispatch2::DispatchQueue::main().exec_async(move || {
        if let Some(future) = with_panel(make) {
            to.set(State::Rfd(future));
        } else {
            std::thread::spawn(move || to.set(State::Done(picked(run(ask, &texts)))));
        }
    });
    answer
}

/// Show rfd's dialog, or without a panel that of `osascript`, and wait for the user.
fn wait<T: Send>(
    show: impl FnOnce() -> T + Send,
    ask: Ask,
    texts: &Texts,
    picked: fn(Vec<PathBuf>) -> T,
) -> T {
    dispatch2::run_on_main(|_| with_panel(show)).unwrap_or_else(|| picked(run(ask, texts)))
}

/// What `show` gives, or `None` if macOS has no panel. Main thread only.
fn with_panel<T>(show: impl FnOnce() -> T) -> Option<T> {
    if !NO_PANEL.load(Ordering::Relaxed) && has_panel() {
        // The panel can still be missing when rfd asks for one itself.
        if let Ok(shown) = catch_unwind(AssertUnwindSafe(show)) {
            return Some(shown);
        }
    }
    NO_PANEL.store(true, Ordering::Relaxed);
    None
}

/// Whether macOS gives this process a file panel. Main thread only.
fn has_panel() -> bool {
    // SAFETY: `+[NSOpenPanel openPanel]` takes nothing and returns an object or nil. The callers are on
    // the main thread.
    let panel: Option<Retained<AnyObject>> = unsafe { msg_send![class!(NSOpenPanel), openPanel] };
    panel.is_some()
}

/// Where a dialog is.
enum State<T> {
    /// Not up yet, or `osascript` shows it.
    Waiting(Option<Waker>),
    Rfd(Pending<T>),
    Done(T),
}

/// The future of a dialog.
struct Answer<T>(Arc<Mutex<State<T>>>);

impl<T> Clone for Answer<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> Default for Answer<T> {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(State::Waiting(None))))
    }
}

impl<T> Answer<T> {
    fn lock(&self) -> MutexGuard<'_, State<T>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, state: State<T>) {
        let before = mem::replace(&mut *self.lock(), state);
        if let State::Waiting(Some(waker)) = before {
            waker.wake();
        }
    }
}

impl<T> Future for Answer<T> {
    type Output = T;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<T> {
        let mut state = self.lock();
        match &mut *state {
            State::Waiting(waker) => {
                *waker = Some(cx.waker().clone());
                Poll::Pending
            }
            State::Rfd(future) => future.as_mut().poll(cx),
            State::Done(_) => {
                let State::Done(answer) = mem::replace(&mut *state, State::Waiting(None)) else {
                    unreachable!("it was done just now")
                };
                Poll::Ready(answer)
            }
        }
    }
}

/// The paths picked in a dialog of `osascript`. None if it was cancelled or failed.
fn run(ask: Ask, texts: &Texts) -> Vec<PathBuf> {
    osascript(script(ask), &[&texts.title, &texts.file_name]).unwrap_or_else(|why| {
        eprintln!("macOS showed no file dialog: {why}");
        vec![]
    })
}

/// The line that shows the dialog and sets `picked` to a list of files.
fn script(ask: Ask) -> &'static str {
    match ask {
        Ask::File => "set picked to {choose file with prompt (item 1 of argv)}",
        Ask::Files => {
            "set picked to choose file with prompt (item 1 of argv) with multiple selections allowed"
        }
        Ask::Folder => "set picked to {choose folder with prompt (item 1 of argv)}",
        Ask::Save => {
            "set picked to {choose file name with prompt (item 1 of argv) default name (item 2 of argv)}"
        }
    }
}

/// `script` in a program that gives the paths in `picked`, one per line.
fn program(script: &str) -> [&str; 9] {
    [
        "on run argv",
        "activate",
        script,
        "set out to \"\"",
        "repeat with one in picked",
        "set out to out & POSIX path of one & linefeed",
        "end repeat",
        "return out",
        "end run",
    ]
}

/// Run `script` and give the paths. The texts go in as arguments, never into the program's text.
fn osascript(script: &str, args: &[&str]) -> Result<Vec<PathBuf>, String> {
    let out = Command::new("/usr/bin/osascript")
        .args(program(script).iter().flat_map(|line| ["-e", line]))
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        let paths = String::from_utf8_lossy(&out.stdout);
        let paths = paths.lines().filter(|path| !path.is_empty());
        return Ok(paths.map(PathBuf::from).collect());
    }
    let why = String::from_utf8_lossy(&out.stderr);
    // -128: the user cancelled.
    if why.contains("(-128)") {
        Ok(vec![])
    } else {
        Err(why.trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn poll<T>(answer: &mut Answer<T>) -> Poll<T> {
        Pin::new(answer).poll(&mut Context::from_waker(Waker::noop()))
    }

    #[test]
    fn a_dialog_is_not_made_where_it_is_asked_for() {
        // The main queue doesn't run in a test, so a dialog made here would be made in the caller.
        let ask = || -> Pending<()> { panic!("made in the caller") };
        let mut answer = start(ask, Ask::File, Texts::default(), |_| ());
        assert!(poll(&mut answer).is_pending());
        assert!(poll(&mut answer).is_pending());
    }

    #[test]
    fn an_answer_goes_from_waiting_to_rfd_to_done() {
        let mut answer = Answer::default();
        assert!(poll(&mut answer).is_pending());
        answer.set(State::Rfd(Box::pin(async { 1 })));
        assert_eq!(poll(&mut answer), Poll::Ready(1));
        answer.set(State::Done(2));
        assert_eq!(poll(&mut answer), Poll::Ready(2));
        assert!(poll(&mut answer).is_pending());
    }

    #[test]
    fn a_missing_panel_is_no_panic() {
        NO_PANEL.store(true, Ordering::Relaxed);
        assert_eq!(with_panel(|| panic!("rfd was asked")), None::<()>);
    }

    #[test]
    fn a_cancelled_dialog_is_none() {
        assert_eq!(first::<PathBuf>(vec![]), None);
        assert_eq!(all::<PathBuf>(vec![]), None);
        assert_eq!(
            first(vec!["a".into(), "b".into()]),
            Some(PathBuf::from("a"))
        );
        assert_eq!(
            all::<PathBuf>(vec!["a".into(), "b".into()]).unwrap().len(),
            2
        );
    }

    #[test]
    fn the_paths_from_osascript_open_the_picked_files() {
        // macOS may spell the ü differently in the path it gives back, but it is the same file.
        let paths = ["ü \"1\"", "it's 2"].map(|name| {
            std::env::temp_dir().join(format!("zerosize-dialog {} {name}", std::process::id()))
        });
        for path in &paths {
            std::fs::write(path, path.to_str().unwrap()).unwrap();
        }
        let args = paths.each_ref().map(|path| path.to_str().unwrap());
        let script = "set picked to {POSIX file (item 1 of argv), POSIX file (item 2 of argv)}";
        let picked = osascript(script, &args).unwrap();
        let read: Vec<_> = picked
            .iter()
            .map(|p| std::fs::read_to_string(p).unwrap())
            .collect();
        for path in &paths {
            std::fs::remove_file(path).unwrap();
        }
        assert_eq!(read, args);
    }

    #[test]
    fn osascript_tells_a_cancelled_dialog_from_an_error() {
        assert_eq!(osascript("error number -128", &[]), Ok(vec![]));
        let error = osascript("error \"no screen\"", &[]).unwrap_err();
        assert!(error.contains("no screen"));
    }

    #[test]
    fn every_dialog_is_a_script_that_compiles() {
        // `osacompile` checks the text without showing anything.
        for ask in [Ask::File, Ask::Files, Ask::Folder, Ask::Save] {
            let to = format!("zerosize-dialog-{}-{ask:?}.scpt", std::process::id());
            let to = std::env::temp_dir().join(to);
            let done = Command::new("/usr/bin/osacompile")
                .arg("-o")
                .arg(&to)
                .args(program(script(ask)).iter().flat_map(|line| ["-e", line]))
                .status();
            assert!(done.unwrap().success(), "{ask:?}");
            std::fs::remove_file(to).unwrap();
        }
    }
}
