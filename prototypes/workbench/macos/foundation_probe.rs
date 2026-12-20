// U77 test binary. Link the patched Foundation 0.2.2 rlib from the native
// workbench build. The parent must also time out a blocked dispatch callback.
#[cfg(not(target_os = "macos"))]
compile_error!("this probe requires native macOS");

use objc2_foundation::{MainThreadBound, MainThreadMarker, run_on_main};
use std::ffi::c_void;
use std::sync::mpsc::{self, Sender, TryRecvError};
use std::thread::{self, ThreadId};

// CoreFoundation/CFRunLoop.h. CFTimeInterval is double, Boolean is UInt8
// and CFRunLoopRunResult is signed 32-bit. Both pointers are borrowed.
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFRunLoopDefaultMode: *const c_void;
    fn CFRunLoopRunInMode(mode: *const c_void, seconds: f64, after_source: u8) -> i32;
    fn CFRunLoopGetMain() -> *mut c_void;
    fn CFRunLoopStop(run_loop: *mut c_void);
}
const STOPPED: i32 = 2;

fn on_main(main: ThreadId, marker: MainThreadMarker) -> bool {
    thread::current().id() == main && MainThreadMarker::new() == Some(marker)
}

// Exercise a synchronous non-'static borrow, including inline reentry.
// Keep assertions outside all callbacks invoked by libdispatch.
fn borrowed(main: ThreadId) -> bool {
    let mut value = 17;
    let result = run_on_main(|outer| {
        value += 2;
        let inner = run_on_main(|marker| {
            value *= 3;
            (value + 1, on_main(main, marker))
        });
        (on_main(main, outer), inner)
    });
    result == (true, (58, true)) && value == 57
}

struct Witness {
    // The marker makes the unwrapped payload neither Send nor Sync.
    marker: MainThreadMarker,
    main: ThreadId,
    value: i32,
    dropped: Sender<(bool, i32)>,
}

impl Drop for Witness {
    fn drop(&mut self) {
        let _ = self
            .dropped
            .send((on_main(self.main, self.marker), self.value));
    }
}

fn main() {
    let main = thread::current().id();
    let marker = MainThreadMarker::new().expect("process main thread");
    assert!(borrowed(main), "inline dispatch or reentry failed");
    let (dropped, rx) = mpsc::channel();
    let mut bound = MainThreadBound::new(
        Witness {
            marker,
            main,
            value: 10,
            dropped,
        },
        marker,
    );
    let worker = thread::spawn(move || {
        let off_main = thread::current().id() != main && MainThreadMarker::new().is_none();
        let nested = borrowed(main);
        let mut delta = 13;
        let changed = bound.get_on_main_mut(|item| {
            item.value += delta;
            delta += 1;
            (on_main(main, item.marker), item.value)
        });
        let seen = bound.get_on_main(|item| (on_main(main, item.marker), item.value));
        drop(bound);
        // A synchronous destructor must have sent exactly one message and
        // released the last sender before the worker can proceed.
        let first = rx.try_recv();
        let next = rx.try_recv();
        let stopped = run_on_main(|token| {
            // SAFETY: CFRunLoopGetMain returns the live process main loop.
            // Stop only borrows it. No pointer crosses a thread boundary.
            unsafe { CFRunLoopStop(CFRunLoopGetMain()) };
            on_main(main, token)
        });
        assert!(
            off_main && nested && stopped,
            "worker routing or reentry failed"
        );
        assert_eq!(changed, (true, 23));
        assert_eq!(delta, 14);
        assert_eq!(seen, changed);
        assert_eq!(first, Ok((true, 23)));
        assert_eq!(next, Err(TryRecvError::Disconnected));
    });

    // SAFETY: Enter the process main loop with its system-owned default
    // mode and a finite timeout. Wait for the explicit stop, not one source.
    let reason = unsafe { CFRunLoopRunInMode(kCFRunLoopDefaultMode, 5.0, 0) };
    assert_eq!(reason, STOPPED, "main loop did not stop on request");
    worker.join().expect("worker assertions");
    assert!(on_main(main, marker));
    println!("U77 Foundation main/worker reentry, bound drop and run-loop stop passed");
}
