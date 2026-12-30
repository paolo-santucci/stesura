//! The scroll that carries the author to another page (bible 7, `motion.page`).
//!
//! GTK's own animated scroll starts at full speed: its first frame covers a
//! quarter of the way, which reads as a jump. A glide starts and ends at rest.
//! What it goes to can move while it is under way, because the text above is laid
//! out in the background; the way that is left is measured from the place of the
//! moment, so the page never jumps.
//!
//! The glide counts its own time ([`Pace`]). An animation of libadwaita follows the
//! clock of the computer: after a frame that came late it makes up for the time lost
//! with a jump. So the animation here only asks for the frames and says when they
//! come, and a late frame makes the glide longer instead.
//!
//! The author comes first: [`PageGlide::land`] ends the glide at the next frame.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;

/// `motion.page`.
const DURATION_MS: f64 = 500.0;
/// The easing of `motion.page`.
const EASING: adw::Easing = adw::Easing::EaseInOut;
/// The most that one frame takes the glide on: three frames of a 60 Hz screen. The
/// glide keeps its duration down to 20 frames a second, and no step is longer than
/// about a sixth of the way.
const LONGEST_FRAME_MS: f64 = 50.0;
/// When a glide on a computer that draws almost nothing goes to its place at once.
const LIMIT_MS: u32 = 5_000;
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

/// The time of a glide, counted from its first frame.
#[derive(Clone, Copy, Debug, Default)]
struct Pace {
    elapsed_ms: f64,
    last_frame_ms: Option<f64>,
}

impl Pace {
    /// The pace after the frame of time `now_ms`.
    fn after(self, now_ms: f64) -> Self {
        let since_last = self.last_frame_ms.map_or(0.0, |last| now_ms - last);
        Self {
            elapsed_ms: self.elapsed_ms + since_last.clamp(0.0, LONGEST_FRAME_MS),
            last_frame_ms: Some(now_ms),
        }
    }

    /// The part of the duration that is over, from 0 to 1.
    fn part(self) -> f64 {
        (self.elapsed_ms / DURATION_MS).min(1.0)
    }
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
    running: Rc<RefCell<Option<adw::TimedAnimation>>>,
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
        let show = Rc::new(move |left: f64| {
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
        let flight = self.flight.clone();
        let show_end = show.clone();
        let arrive = Rc::new(move || {
            show_end(0.0);
            if flight.replace(Flight::Landed) == Flight::Gliding {
                done();
            }
        });
        let end = arrive.clone();
        let pace = Cell::new(Pace::default());
        let running = Rc::downgrade(&self.running);
        let step = adw::CallbackAnimationTarget::new(move |now_ms| {
            if now_ms >= f64::from(LIMIT_MS) {
                // The animation is over before the glide, and says so next.
                return;
            }
            pace.set(pace.get().after(now_ms));
            let part = pace.get().part();
            if part < 1.0 {
                show(1.0 - EASING.ease(part));
                return;
            }
            // The borrow ends before `arrive`, which can reach back here.
            let animation = running.upgrade().and_then(|own| own.borrow().clone());
            if let Some(animation) = animation {
                animation.pause();
            }
            arrive();
        });
        // Its value is the time since it started.
        let animation = adw::TimedAnimation::new(widget, 0.0, f64::from(LIMIT_MS), LIMIT_MS, step);
        animation.set_easing(adw::Easing::Linear);
        // At its limit, with animations turned off, or when the widget leaves the screen.
        animation.connect_done(move |_| end());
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

    /// The part of the duration that is over at each frame of these times.
    fn parts_at(frames_ms: &[f64]) -> Vec<f64> {
        let mut pace = Pace::default();
        let frames = frames_ms.iter();
        frames
            .map(|now_ms| {
                pace = pace.after(*now_ms);
                pace.part()
            })
            .collect()
    }

    #[test]
    fn the_glide_starts_at_its_first_frame_and_lasts_its_duration() {
        let frames: Vec<f64> = (0..=50)
            .map(|frame| 7_000.0 + f64::from(frame) * 10.0)
            .collect();
        let parts = parts_at(&frames);
        assert_eq!((parts[0], parts[25], parts[50]), (0.0, 0.5, 1.0));
        assert!(parts[49] < 1.0);
    }

    #[test]
    fn a_late_frame_makes_the_glide_longer_and_not_its_step() {
        // The computer is busy for 300 ms at the first step, and then again.
        let parts = parts_at(&[0.0, 300.0, 310.0, 610.0, 620.0]);
        assert_eq!(parts, [0.0, 0.1, 0.12, 0.22, 0.24]);
    }

    #[test]
    fn a_clock_that_goes_back_does_not_move_the_page_back() {
        assert_eq!(parts_at(&[500.0, 400.0]), [0.0, 0.0]);
    }
}
