//! The end of the process.
//!
//! GTK draws icons ahead on threads of its own, and does not wait for them when the
//! application ends. A plain `exit` runs the exit handlers of every library while
//! those threads still draw: the one of pixman frees the table of functions that
//! draw, and the next stroke jumps into freed memory. The process then ends with a
//! segmentation fault, after all its work. No thread can be waited for from outside
//! GTK, so the handlers are left out: the system takes everything back.

use std::io::Write;

/// The status of a run that did what it was asked.
const SUCCESS: i32 = 0;
/// The status of a run that did not.
const FAILURE: i32 = 1;

/// Ends the process at once, without the exit handlers of the libraries.
///
/// Call it as the last statement of `main`: every value that writes when it is
/// dropped, such as an open book, must be gone, because nothing is dropped here.
/// The standard output is flushed; the error stream has no buffer.
pub(crate) fn end(is_success: bool) -> ! {
    // A reader that has gone away is no reason to stay.
    let _ = std::io::stdout().flush();
    // SAFETY: `_exit` takes a plain number, touches no memory of the process and does
    // not return. What it leaves out, handlers and destructors, holds nothing to save:
    // see the contract above.
    unsafe { libc::_exit(if is_success { SUCCESS } else { FAILURE }) }
}

#[cfg(test)]
mod tests {
    use super::end;
    use gtk::cairo::{Context, Format, ImageSurface};
    use std::process::Command;
    use std::time::Duration;

    /// Set in the process that the test starts, which draws and ends.
    const CHILD: &str = "STESURA_TEST_PROCESS_END";
    const NAME: &str = "process_end::tests::threads_that_still_draw_do_not_crash_the_end";
    /// One run can end between two strokes; without the correction ten never did.
    const RUNS: usize = 10;

    /// Draws circles for ever, as a thread of GTK draws an icon.
    fn draw() {
        let surface = ImageSurface::create(Format::ARgb32, 64, 64).expect("a small surface");
        let context = Context::new(&surface).expect("a context of the surface");
        loop {
            context.arc(32.0, 32.0, 30.0, 0.0, std::f64::consts::TAU);
            context.fill().expect("the circle is filled");
        }
    }

    #[test]
    fn threads_that_still_draw_do_not_crash_the_end() {
        if std::env::var_os(CHILD).is_some() {
            for _ in 0..4 {
                std::thread::spawn(draw);
            }
            std::thread::sleep(Duration::from_millis(50));
            end(true);
        }
        let this = std::env::current_exe().expect("the path of the tests");
        for run in 0..RUNS {
            let child = Command::new(&this)
                .args([NAME, "--exact"])
                .env(CHILD, "1")
                .output()
                .expect("the tests start again");
            assert!(
                child.status.success(),
                "run {run} ended with {}",
                child.status
            );
        }
    }
}
