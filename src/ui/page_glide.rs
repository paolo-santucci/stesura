//! The scroll that carries the author to another page (bible 7, `motion.page`).
//!
//! GTK's own animated scroll starts at full speed: its first frame covers a
//! quarter of the way, which reads as a jump. A glide starts and ends at rest.
//! What it goes to can move while it is under way, because the text above is laid
//! out in the background; the way that is left is measured from the place of the
//! moment, so the page never jumps.
//!
//! The author comes first: [`PageGlide::land`] ends the glide at the next frame.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;

/// `motion.page`, with an ease-in-out.
const DURATION_MS: u32 = 500;
/// The longest way, in heights of the window. From further off the glide starts
/// that near, or the pages would go by as a blur.
const LONGEST_WAY: f64 = 3.0;
/// A way too short to see.
const NO_WAY_PX: f64 = 1.0;

/// How a page asked for comes on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Travel {
    /// The author sees the way to it: it was just made, beside the page they were on.
    Glide,
    /// The author asked for that chapter, or was in another view, and wants to be
    /// there.
    AtOnce,
}

/// Where a glide is on its way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Flight {
    #[default]
    Gliding,
    /// The next frame goes to the target.
    Landing,
    /// The scroll belongs to the author again, for the rest of the animation.
    Landed,
}

/// The one glide of a page surface.
#[derive(Default)]
pub(super) struct PageGlide {
    running: RefCell<Option<adw::TimedAnimation>>,
    flight: Rc<Cell<Flight>>,
}

impl PageGlide {
    /// Whether a glide is under way.
    pub(super) fn is_running(&self) -> bool {
        let running = self.running.borrow();
        running
            .as_ref()
            .is_some_and(|animation| animation.state() == adw::AnimationState::Playing)
    }

    /// Glides `scroll` to the value that `target` answers at each frame, and calls
    /// `done` there, unless the author ended the glide. With animations turned off,
    /// or for `widget` off screen, both happen before this returns.
    ///
    /// `target` and `done` must hold the widget weakly.
    pub(super) fn start(
        &self,
        widget: &impl IsA<gtk::Widget>,
        scroll: &gtk::Adjustment,
        target: impl Fn() -> Option<f64> + 'static,
        done: impl Fn() + 'static,
    ) {
        self.stop();
        let way = target().map_or(0.0, |target| target - scroll.value());
        if way.abs() < NO_WAY_PX {
            done();
            return;
        }
        let way = way_to_show(way, scroll.page_size());
        self.flight.set(Flight::Gliding);
        let flight = self.flight.clone();
        let scroll = scroll.clone();
        let step = adw::CallbackAnimationTarget::new(move |left| {
            let left = match flight.get() {
                Flight::Gliding => left,
                Flight::Landing => {
                    flight.set(Flight::Landed);
                    0.0
                }
                Flight::Landed => return,
            };
            if let Some(target) = target() {
                scroll.set_value(target - way * left);
            }
        });
        let animation = adw::TimedAnimation::new(widget, 1.0, 0.0, DURATION_MS, step);
        animation.set_easing(adw::Easing::EaseInOut);
        let flight = self.flight.clone();
        animation.connect_done(move |_| {
            if flight.get() == Flight::Gliding {
                done();
            }
        });
        // The borrow ends before the first frame, which can reach back here.
        self.running.replace(Some(animation.clone()));
        animation.play();
    }

    /// Ends the glide at its place, at the next frame: the author is writing. Safe
    /// in a signal of the text, where the scroll must not move.
    pub(super) fn land(&self) {
        if self.flight.get() == Flight::Gliding {
            self.flight.set(Flight::Landing);
        }
    }

    /// Ends the glide where it is: the author took the scroll. `done` is not called.
    pub(super) fn stop(&self) {
        if let Some(animation) = self.running.take() {
            animation.pause();
        }
    }
}

/// The part of `way` to be seen in a window of `height`.
fn way_to_show(way: f64, height: f64) -> f64 {
    let longest = LONGEST_WAY * height;
    way.clamp(-longest, longest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_far_page_is_seen_coming_from_three_windows_off() {
        assert_eq!(way_to_show(500.0, 700.0), 500.0);
        assert_eq!(way_to_show(9000.0, 700.0), 2100.0);
        assert_eq!(way_to_show(-9000.0, 700.0), -2100.0);
    }
}
