//! Close and library-return guard.
//!
//! After [`FlushPump::wait_clean`](super::flush_pump::FlushPump::wait_clean)
//! the window closes only when the text is durable. Otherwise it stays open and
//! the author chooses in an `AdwAlertDialog`: 'Cancel' (the default and the
//! close response) or 'Close without saving' (destructive) (FR-68, bible 6.8,
//! irreversible action).

use super::flush_pump::WaitOutcome;
use adw::prelude::*;
use gettextrs::{gettext, pgettext};

/// What the window does once the wait has ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CloseDecision {
    /// Every edit is durable: close.
    Proceed,
    /// Text may be lost: ask the author first.
    AskDiscard,
}

/// Decides from the outcome of the wait. Exhaustive on purpose: a new outcome
/// must be classified here.
pub(super) fn decide(outcome: &WaitOutcome) -> CloseDecision {
    match outcome {
        WaitOutcome::Clean => CloseDecision::Proceed,
        WaitOutcome::Failed | WaitOutcome::TimedOut => CloseDecision::AskDiscard,
    }
}

const RESPONSE_CANCEL: &str = "cancel";
const RESPONSE_DISCARD: &str = "discard";

/// Asks whether to close with unsaved text. `on_discard` runs only for
/// 'Close without saving'; Cancel, Escape and closing the dialog leave the
/// window open and call nothing.
pub(super) fn present_discard_dialog(
    parent: &impl IsA<gtk::Widget>,
    on_discard: impl Fn() + 'static,
) {
    let dialog = adw::AlertDialog::new(
        Some(&gettext("Close without saving?")),
        Some(&gettext(
            "Your latest changes could not be saved. If you close now, they are lost.",
        )),
    );
    dialog.add_response(RESPONSE_CANCEL, &pgettext("dialog response", "Cancel"));
    dialog.add_response(RESPONSE_DISCARD, &gettext("Close without saving"));
    dialog.set_response_appearance(RESPONSE_DISCARD, adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some(RESPONSE_CANCEL));
    dialog.set_close_response(RESPONSE_CANCEL);
    dialog.connect_response(None, move |_, response| {
        if response == RESPONSE_DISCARD {
            on_discard();
        }
    });
    dialog.present(Some(parent));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_proceeds() {
        assert_eq!(decide(&WaitOutcome::Clean), CloseDecision::Proceed);
    }

    #[test]
    fn a_failed_flush_asks_to_discard() {
        assert_eq!(decide(&WaitOutcome::Failed), CloseDecision::AskDiscard);
    }

    #[test]
    fn timed_out_asks_to_discard() {
        assert_eq!(decide(&WaitOutcome::TimedOut), CloseDecision::AskDiscard);
    }
}
