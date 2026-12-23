//! Dimmed periphery while typing.
//!
//! A pure state machine (FR-55; bible 5 and 6.2). After 1.5 s of typing the
//! header bar, panes and corner status fade to `chrome.dimmed-opacity` over
//! `motion.dim`. Pointer motion, chrome focus or a shortcut restores them at
//! once. Time is injected as a `Duration` since any fixed origin: the model
//! owns no timer, so the caller ticks it and applies [`Look`] to the widgets.

// The window composition arrives in a later M6 task; until then only the tests
// call this module.
#![allow(dead_code)]

use std::time::Duration;

/// Continuous typing needed before the chrome dims.
const TYPING_DELAY: Duration = Duration::from_millis(1_500);

/// Longest gap between two keystrokes that still counts as one typing run.
const RUN_GAP: Duration = Duration::from_millis(1_500);

/// `motion.dim`: the fade to the dimmed opacity.
const DIM_FADE: Duration = Duration::from_millis(400);

/// `chrome.dimmed-opacity`.
const DIMMED_OPACITY: f64 = 0.55;

/// The dimmed opacity under Brighter Interface.
const DIMMED_OPACITY_BRIGHTER: f64 = 0.75;

/// Full opacity.
const NORMAL_OPACITY: f64 = 1.0;

/// The parts of the window that follow the periphery state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum DimTarget {
    HeaderBar,
    Panes,
    CornerStatus,
    /// Save errors never dim: the banner is the one thing that must be seen.
    SaveBanner,
}

impl DimTarget {
    /// Whether this part takes the dimmed opacity.
    pub(super) fn dims(self) -> bool {
        match self {
            DimTarget::HeaderBar | DimTarget::Panes | DimTarget::CornerStatus => true,
            DimTarget::SaveBanner => false,
        }
    }
}

/// The state of the periphery.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum DimState {
    Normal,
    Dimming,
}

/// The system settings that change how, or whether, the chrome dims.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct DimPolicy {
    /// System high contrast: the chrome never dims.
    pub(super) high_contrast: bool,
    /// Whether animations are enabled; when off the change is instant.
    pub(super) animations: bool,
    /// Brighter Interface: the dimmed opacity rises to 0.75.
    pub(super) brighter: bool,
}

impl Default for DimPolicy {
    fn default() -> Self {
        DimPolicy {
            high_contrast: false,
            animations: true,
            brighter: false,
        }
    }
}

/// What the presenter applies to a dimmable part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Look {
    /// Target opacity.
    pub(super) opacity: f64,
    /// Duration of the fade to that opacity; zero is an instant change.
    pub(super) fade: Duration,
}

/// Tracks typing runs against an injected clock.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct ChromeDimming {
    /// When the current typing run began.
    run_start: Option<Duration>,
    /// The latest keystroke.
    last_typed: Option<Duration>,
    /// Set once a run reached the delay; kept until a restore, so a pause in
    /// typing does not flash the chrome back.
    dimmed: bool,
}

impl ChromeDimming {
    /// A periphery that has seen no typing.
    pub(super) fn new() -> Self {
        Self::default()
    }

    /// Records a keystroke at `now`.
    ///
    /// A keystroke more than 1.5 s after the previous one starts a new run.
    pub(super) fn typed(&mut self, now: Duration) {
        let continues_run = match self.last_typed {
            Some(last) => now.saturating_sub(last) <= RUN_GAP,
            None => false,
        };
        if !continues_run {
            self.run_start = Some(now);
        }
        self.last_typed = Some(now);
        if let Some(start) = self.run_start {
            if now.saturating_sub(start) >= TYPING_DELAY {
                self.dimmed = true;
            }
        }
    }

    /// Restores the periphery at once.
    ///
    /// Called on pointer motion, focus entering the chrome and any shortcut
    /// that opens chrome. The next dimming needs a fresh 1.5 s typing run.
    pub(super) fn restore(&mut self) {
        *self = Self::default();
    }

    /// The state at `now`.
    ///
    /// Dimming is entered when a run has lasted 1.5 s and is still live (its
    /// latest keystroke is within the run gap), or when it was entered before.
    pub(super) fn state(&self, now: Duration) -> DimState {
        if self.dimmed {
            return DimState::Dimming;
        }
        let (Some(start), Some(last)) = (self.run_start, self.last_typed) else {
            return DimState::Normal;
        };
        let run_is_live = now.saturating_sub(last) <= RUN_GAP;
        if run_is_live && now.saturating_sub(start) >= TYPING_DELAY {
            return DimState::Dimming;
        }
        DimState::Normal
    }

    /// The opacity and fade to apply at `now` under `policy`.
    ///
    /// Restoring is always instant; only the dimming fade takes `motion.dim`.
    pub(super) fn look(&self, now: Duration, policy: DimPolicy) -> Look {
        let restored = Look {
            opacity: NORMAL_OPACITY,
            fade: Duration::ZERO,
        };
        if policy.high_contrast || self.state(now) == DimState::Normal {
            return restored;
        }
        let opacity = if policy.brighter {
            DIMMED_OPACITY_BRIGHTER
        } else {
            DIMMED_OPACITY
        };
        let fade = if policy.animations {
            DIM_FADE
        } else {
            Duration::ZERO
        };
        Look { opacity, fade }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn at(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    fn typing_every_100ms_until(dimming: &mut ChromeDimming, last_ms: u64) {
        for ms in (0..=last_ms).step_by(100) {
            dimming.typed(at(ms));
        }
    }

    #[test]
    fn typing_for_less_than_1500_ms_stays_normal() {
        let mut dimming = ChromeDimming::new();
        typing_every_100ms_until(&mut dimming, 1_400);
        assert_eq!(dimming.state(at(1_400)), DimState::Normal);
    }

    #[test]
    fn typing_for_1500_ms_enters_dimming() {
        let mut dimming = ChromeDimming::new();
        typing_every_100ms_until(&mut dimming, 1_500);
        assert_eq!(dimming.state(at(1_500)), DimState::Dimming);
    }

    #[test]
    fn pointer_motion_restores_at_once() {
        let mut dimming = ChromeDimming::new();
        typing_every_100ms_until(&mut dimming, 1_900);
        dimming.restore();
        assert_eq!(dimming.state(at(2_000)), DimState::Normal);
    }

    #[test]
    fn typing_after_a_restore_needs_a_fresh_run() {
        let mut dimming = ChromeDimming::new();
        typing_every_100ms_until(&mut dimming, 2_000);
        dimming.restore();
        dimming.typed(at(2_100));
        assert_eq!(dimming.state(at(2_100)), DimState::Normal);
        dimming.typed(at(3_500));
        assert_eq!(dimming.state(at(3_500)), DimState::Normal);
    }

    #[test]
    fn no_typing_stays_normal() {
        let dimming = ChromeDimming::new();
        assert_eq!(dimming.state(at(10_000)), DimState::Normal);
    }

    #[test]
    fn a_long_pause_starts_a_new_run() {
        let mut dimming = ChromeDimming::new();
        typing_every_100ms_until(&mut dimming, 1_000);
        dimming.typed(at(5_000));
        assert_eq!(dimming.state(at(5_000)), DimState::Normal);
        dimming.typed(at(6_000));
        assert_eq!(dimming.state(at(6_400)), DimState::Normal);
    }

    #[test]
    fn dimmed_state_persists_after_typing_stops() {
        let mut dimming = ChromeDimming::new();
        typing_every_100ms_until(&mut dimming, 1_500);
        assert_eq!(dimming.state(at(30_000)), DimState::Dimming);
    }

    #[test]
    fn high_contrast_never_dims() {
        let mut dimming = ChromeDimming::new();
        typing_every_100ms_until(&mut dimming, 3_000);
        let policy = DimPolicy {
            high_contrast: true,
            ..DimPolicy::default()
        };
        let look = dimming.look(at(3_000), policy);
        assert_eq!(look.opacity, 1.0);
    }

    #[test]
    fn dimmed_look_uses_tokens() {
        let mut dimming = ChromeDimming::new();
        typing_every_100ms_until(&mut dimming, 1_500);
        let look = dimming.look(at(1_500), DimPolicy::default());
        assert_eq!(look.opacity, 0.55);
        assert_eq!(look.fade, Duration::from_millis(400));
    }

    #[test]
    fn disabled_animations_make_the_change_instant() {
        let mut dimming = ChromeDimming::new();
        typing_every_100ms_until(&mut dimming, 1_500);
        let policy = DimPolicy {
            animations: false,
            ..DimPolicy::default()
        };
        let look = dimming.look(at(1_500), policy);
        assert_eq!(look.opacity, 0.55);
        assert_eq!(look.fade, Duration::ZERO);
    }

    #[test]
    fn brighter_interface_raises_the_dimmed_opacity() {
        let mut dimming = ChromeDimming::new();
        typing_every_100ms_until(&mut dimming, 1_500);
        let policy = DimPolicy {
            brighter: true,
            ..DimPolicy::default()
        };
        assert_eq!(dimming.look(at(1_500), policy).opacity, 0.75);
    }

    #[test]
    fn normal_look_is_opaque_and_restores_instantly() {
        let dimming = ChromeDimming::new();
        let look = dimming.look(at(0), DimPolicy::default());
        assert_eq!(look.opacity, 1.0);
        assert_eq!(look.fade, Duration::ZERO);
    }

    #[test]
    fn the_save_banner_is_never_dimmed() {
        assert!(DimTarget::HeaderBar.dims());
        assert!(DimTarget::Panes.dims());
        assert!(DimTarget::CornerStatus.dims());
        assert!(!DimTarget::SaveBanner.dims());
    }
}
