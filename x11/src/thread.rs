//! The thread of an editor's window, and how it ends.

use std::{
    convert::Infallible,
    io::Write as _,
    os::{
        fd::{AsRawFd, RawFd},
        unix::net::UnixStream,
    },
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

/// How long a host waits for a window that doesn't answer. One that does closes within a frame.
const PATIENCE: Duration = Duration::from_secs(2);

/// The thread that a parented window runs on. Dropping it closes the window.
///
/// The drop waits until the thread has ended, with the window and all that its editor holds freed.
/// baseview only asked the thread to end: it could go on after the host had destroyed the plugin,
/// and run code of a library that the host had unloaded.
///
/// It doesn't wait on the window's own thread, which would wait for itself. And it gives up after two
/// seconds: a window that waits for something the host holds would otherwise hang the host for good.
pub struct WindowThread {
    stop: Arc<AtomicBool>,
    wake: Option<UnixStream>,
    /// Nothing is sent: it ends when the thread's body has returned or panicked. A `JoinHandle`
    /// can't be waited for with a limit.
    ended: Receiver<Infallible>,
    thread: Option<JoinHandle<()>>,
}

/// Tells the window's thread when to end.
pub struct Stop {
    stop: Arc<AtomicBool>,
    wake: Option<UnixStream>,
}

impl WindowThread {
    /// Run `body`, which has to return soon after its [`Stop`] is [requested](Stop::requested).
    pub fn spawn(body: impl FnOnce(Stop) + Send + 'static) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        // Without the sockets (the host has no descriptors left), the window finds out at its next
        // frame.
        let (wake, woken) = UnixStream::pair().ok().unzip();
        let told = Stop {
            stop: Arc::clone(&stop),
            wake: woken,
        };
        let (running, ended) = mpsc::channel();
        let thread = thread::spawn(move || {
            let _running: mpsc::Sender<Infallible> = running;
            body(told);
        });
        Self {
            stop,
            wake,
            ended,
            thread: Some(thread),
        }
    }

    /// Returns whether the thread has ended.
    fn end(&mut self, patience: Duration) -> bool {
        let Some(thread) = self.thread.take() else {
            return true;
        };
        self.stop.store(true, Ordering::Release);
        if let Some(mut wake) = self.wake.take() {
            // If this fails, the socket closes here, which wakes the thread too.
            let _ = wake.write(&[0]);
        }
        if thread.thread().id() == thread::current().id() {
            return false;
        }
        match self.ended.recv_timeout(patience) {
            Ok(never) => match never {},
            Err(RecvTimeoutError::Disconnected) => {
                // A panic in the editor was reported on its own thread.
                let _ = thread.join();
                true
            }
            Err(RecvTimeoutError::Timeout) => false,
        }
    }
}

impl Drop for WindowThread {
    fn drop(&mut self) {
        self.end(PATIENCE);
    }
}

impl Stop {
    #[must_use]
    pub fn requested(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }

    /// Becomes readable with the request, for a `poll` next to the X connection's. It is -1, which
    /// `poll` skips, if there is none.
    #[must_use]
    pub fn fd(&self) -> RawFd {
        self.wake.as_ref().map_or(-1, AsRawFd::as_raw_fd)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Read as _, time::Instant};

    /// As a window does: asleep until it is woken.
    fn wait(stop: &Stop) {
        let mut wake = stop.wake.as_ref().expect("a socket");
        let _ = wake.read(&mut [0]);
        assert!(stop.requested());
    }

    #[test]
    fn a_drop_waits_until_all_is_freed() {
        let editor = Arc::new(());
        let held = Arc::clone(&editor);
        let window = WindowThread::spawn(move |stop| {
            wait(&stop);
            thread::sleep(Duration::from_millis(50));
            drop(held);
        });
        drop(window);
        assert_eq!(Arc::strong_count(&editor), 1);
    }

    #[test]
    fn a_window_that_is_stuck_does_not_hang_the_host() {
        let (go, stuck) = mpsc::channel::<()>();
        let mut window = WindowThread::spawn(move |_| {
            let _ = stuck.recv();
        });
        assert!(!window.end(Duration::from_millis(50)));
        drop(go);
    }

    #[test]
    fn a_window_that_closes_itself_does_not_wait() {
        let (give, take) = mpsc::channel::<WindowThread>();
        let (say, took) = mpsc::channel();
        let window = WindowThread::spawn(move |stop| {
            let start = Instant::now();
            drop(take.recv());
            say.send((stop.requested(), start.elapsed()))
                .expect("the test waits");
        });
        give.send(window).expect("the thread waits");
        let (requested, time) = took.recv().expect("an answer");
        assert!(requested && time < PATIENCE);
    }

    #[test]
    fn a_window_that_panicked_has_ended() {
        let mut window = WindowThread::spawn(|_| panic!("expected by this test"));
        assert!(window.end(Duration::from_secs(10)));
    }
}
