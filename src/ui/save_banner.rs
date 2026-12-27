//! Save-failure banner: the pure model and the `AdwBanner` presenter (M6D-17).
//!
//! [`BannerModel`] is a function of [`FlushState`] alone, so a stale banner is
//! impossible: the flush pump feeds every poll result to
//! [`SaveBanner::show_state`], never the return value of one call (FR-62). The
//! presenter only applies the model. It never takes keyboard focus (FR-69) and
//! announces a new or changed failure once, through the accessible announcement
//! of the banner (bible 6.2, 8).
//!
//! Wording comes from [`failure_text`](super::failure_text), chosen from the
//! variant alone: no path, OS text or manuscript text reaches the banner or the
//! details dialog (FR-66).

// The window wires the banner in a later task; until then only the tests and
// the smoke use it.

use super::failure_text;
use adw::prelude::*;
use gettextrs::pgettext;
use gtk::gio;
use std::cell::RefCell;
use std::rc::Rc;
use stesura_core::editing_session::{FlushState, StorageFailure};

/// One thing the author can ask of the banner. The window maps each to a
/// session call; the banner itself only handles [`BannerAction::ShowDetails`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BannerAction {
    /// Ask the session for a flush now (`request_flush`).
    TryAgain,
    /// Reconcile after an external change, keeping the author's text.
    KeepMine,
    /// Reconcile after an external change, loading the file and reapplying.
    ReloadAndReapply,
    /// Put the whole manuscript on the clipboard.
    CopyAll,
    /// Run `retry_recovery`, then open the book again.
    Reopen,
    /// Open the explanation of the failure class.
    ShowDetails,
}

impl BannerAction {
    /// The name of the action inside the `banner` action group.
    fn name(self) -> &'static str {
        match self {
            BannerAction::TryAgain => "try-again",
            BannerAction::KeepMine => "keep-mine",
            BannerAction::ReloadAndReapply => "reload-and-reapply",
            BannerAction::CopyAll => "copy-all",
            BannerAction::Reopen => "reopen",
            BannerAction::ShowDetails => "show-details",
        }
    }

    /// The translated label, sentence case.
    pub(super) fn label(self) -> String {
        match self {
            BannerAction::TryAgain => pgettext("save banner action", "Try Again"),
            BannerAction::KeepMine => pgettext("save banner action", "Keep My Text"),
            BannerAction::ReloadAndReapply => {
                pgettext("save banner action", "Load the File and Reapply My Edits")
            }
            BannerAction::CopyAll => pgettext("save banner action", "Copy All Text"),
            BannerAction::Reopen => pgettext("save banner action", "Reopen Book"),
            BannerAction::ShowDetails => pgettext("save banner action", "Show Details"),
        }
    }

    const ALL: [BannerAction; 6] = [
        BannerAction::TryAgain,
        BannerAction::KeepMine,
        BannerAction::ReloadAndReapply,
        BannerAction::CopyAll,
        BannerAction::Reopen,
        BannerAction::ShowDetails,
    ];
}

/// What the banner shows: a pure value, compared by the presenter to decide
/// whether anything changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct BannerModel {
    /// Whether the banner is revealed.
    pub(super) visible: bool,
    /// The heading of the details dialog.
    pub(super) heading: String,
    /// The banner text: that the text is not saved, and why in one sentence.
    pub(super) title: String,
    /// The explanation shown by "Show Details".
    pub(super) details: String,
    /// The actions in order: the first is the banner button, the rest sit in
    /// the menu button beside the text. Empty when hidden.
    pub(super) actions: Vec<BannerAction>,
}

impl BannerModel {
    /// The banner of one flush state. The matches have no wildcard arm, so a new
    /// `FlushState` or `StorageFailure` variant breaks the build until it is
    /// given an answer.
    pub(super) fn from_state(state: &FlushState) -> BannerModel {
        let failure = match state {
            FlushState::Clean => return BannerModel::hidden(),
            FlushState::Dirty => return BannerModel::hidden(),
            FlushState::Failed(failure) => failure,
        };
        let actions = match failure {
            StorageFailure::ExternalChange => vec![
                BannerAction::KeepMine,
                BannerAction::ReloadAndReapply,
                BannerAction::ShowDetails,
            ],
            StorageFailure::NothingWritten { .. } => {
                vec![BannerAction::TryAgain, BannerAction::ShowDetails]
            }
            StorageFailure::PartiallyPublished { .. } => {
                vec![BannerAction::TryAgain, BannerAction::ShowDetails]
            }
            StorageFailure::RecoveryRequired { .. } => {
                vec![BannerAction::TryAgain, BannerAction::ShowDetails]
            }
            StorageFailure::Unrecoverable { .. } => vec![
                BannerAction::CopyAll,
                BannerAction::Reopen,
                BannerAction::ShowDetails,
            ],
        };
        BannerModel {
            visible: true,
            heading: failure_text::banner_title(failure),
            title: failure_text::storage_failure(failure),
            details: failure_text::failure_details(failure),
            actions,
        }
    }

    /// The banner after the next poll. A failure stays until the session reports
    /// `Clean`: `Dirty` (the author typed, or a retry is running) keeps what
    /// is shown, and a new `Failed` replaces it. [`from_state`](Self::from_state)
    /// alone would hide the banner on the first keystroke after a failure.
    pub(super) fn after(&self, state: &FlushState) -> BannerModel {
        match state {
            FlushState::Clean => BannerModel::hidden(),
            FlushState::Dirty => self.clone(),
            FlushState::Failed(_) => BannerModel::from_state(state),
        }
    }

    /// Whether moving from `self` to `next` needs a new announcement: the banner
    /// appears or its text changes. A failure that comes back unchanged after a
    /// retry is not announced again.
    pub(super) fn announces(&self, next: &BannerModel) -> bool {
        next.visible && !(self.visible && self.title == next.title)
    }

    fn hidden() -> BannerModel {
        BannerModel {
            visible: false,
            heading: String::new(),
            title: String::new(),
            details: String::new(),
            actions: Vec::new(),
        }
    }
}

/// The banner widget. Clones share the same widgets and model.
///
/// The root holds the `AdwBanner` and, beside it, a menu button with the other
/// actions. <!-- CANON GAP: bible 6.8 names `AdwBanner` with a "Show Details"
/// action only; `AdwBanner` has one button, so the further actions of the
/// external-change and unrecoverable cases sit in a menu button beside the
/// text. -->
#[derive(Clone)]
pub(super) struct SaveBanner {
    root: gtk::Box,
    banner: adw::Banner,
    menu_button: gtk::MenuButton,
    menu: gio::Menu,
    model: Rc<RefCell<BannerModel>>,
}

impl SaveBanner {
    /// Builds a hidden banner. `on_action` receives every action except
    /// [`BannerAction::ShowDetails`], which the banner answers itself.
    pub(super) fn new(on_action: impl Fn(BannerAction) + 'static) -> SaveBanner {
        let banner = adw::Banner::new("");
        banner.set_revealed(false);
        // The banner never takes focus when it appears (FR-69).
        banner.set_focusable(false);
        banner.set_hexpand(true);

        let menu = gio::Menu::new();
        let menu_button = gtk::MenuButton::new();
        menu_button.set_icon_name("pan-down-symbolic");
        menu_button.set_menu_model(Some(&menu));
        menu_button.set_valign(gtk::Align::Center);
        menu_button.set_tooltip_text(Some(&pgettext("save banner action", "More actions")));
        menu_button.add_css_class("flat");
        menu_button.set_visible(false);

        let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        root.append(&banner);
        root.append(&menu_button);

        let model = Rc::new(RefCell::new(BannerModel::hidden()));
        let on_action = Rc::new(on_action);
        let group = gio::SimpleActionGroup::new();
        for action in BannerAction::ALL {
            let simple = gio::SimpleAction::new(action.name(), None);
            if action == BannerAction::ShowDetails {
                let model = model.clone();
                let anchor = root.downgrade();
                simple.connect_activate(move |_, _| {
                    let Some(anchor) = anchor.upgrade() else {
                        return;
                    };
                    let (heading, details) = {
                        let current = model.borrow();
                        (current.heading.clone(), current.details.clone())
                    };
                    present_details(&anchor, &heading, &details);
                });
            } else {
                let on_action = on_action.clone();
                simple.connect_activate(move |_, _| on_action(action));
            }
            group.add_action(&simple);
        }
        root.insert_action_group("banner", Some(&group));

        SaveBanner {
            root,
            banner,
            menu_button,
            menu,
            model,
        }
    }

    /// The widget to place at the top of the content area.
    pub(super) fn widget(&self) -> &gtk::Box {
        &self.root
    }

    /// Applies the banner of the latest polled state. Call it on every poll and
    /// after every session call. Keyboard focus is never touched.
    pub(super) fn show_state(&self, state: &FlushState) {
        let (next, announce) = {
            let previous = self.model.borrow();
            let next = previous.after(state);
            let announce = previous.announces(&next);
            (next, announce)
        };
        if *self.model.borrow() == next {
            return;
        }
        self.apply(&next);
        if announce {
            self.root
                .announce(&next.title, gtk::AccessibleAnnouncementPriority::Medium);
        }
        *self.model.borrow_mut() = next;
    }

    /// Writes the model into the widgets.
    fn apply(&self, next: &BannerModel) {
        self.banner.set_title(&next.title);
        self.menu.remove_all();
        match next.actions.split_first() {
            Some((primary, rest)) => {
                self.banner.set_button_label(Some(&primary.label()));
                self.banner
                    .set_action_name(Some(&format!("banner.{}", primary.name())));
                for action in rest {
                    let target = format!("banner.{}", action.name());
                    self.menu.append(Some(&action.label()), Some(&target));
                }
            }
            None => {
                self.banner.set_button_label(None);
                self.banner.set_action_name(None);
            }
        }
        self.menu_button
            .set_visible(next.visible && !self.menu_is_empty());
        self.banner.set_revealed(next.visible);
    }

    fn menu_is_empty(&self) -> bool {
        self.menu.n_items() == 0
    }
}

/// Shows the explanation of a failure class. The dialog has one response and
/// returns focus to where it came from when closed.
fn present_details(anchor: &gtk::Box, heading: &str, details: &str) {
    let dialog = adw::AlertDialog::new(Some(heading), Some(details));
    dialog.add_response("close", &pgettext("save banner action", "Close"));
    dialog.set_default_response(Some("close"));
    dialog.set_close_response("close");
    dialog.present(Some(anchor));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    use std::sync::Arc;
    use stesura_core::Error;

    fn cause() -> Arc<Error> {
        Arc::new(Error::Io(io::Error::other("/home/x/c.md os error 13")))
    }

    fn model(state: &FlushState) -> BannerModel {
        BannerModel::from_state(state)
    }

    #[test]
    fn clean_and_dirty_hide_the_banner() {
        for state in [FlushState::Clean, FlushState::Dirty] {
            let hidden = model(&state);
            assert!(!hidden.visible);
            assert!(hidden.actions.is_empty());
        }
    }

    #[test]
    fn retryable_failures_offer_try_again_and_details() {
        let retryable = [
            StorageFailure::NothingWritten { cause: cause() },
            StorageFailure::PartiallyPublished { recovered: false },
            StorageFailure::PartiallyPublished { recovered: true },
            StorageFailure::RecoveryRequired { recovered: false },
            StorageFailure::RecoveryRequired { recovered: true },
        ];
        for failure in retryable {
            let shown = model(&FlushState::Failed(failure));
            assert!(shown.visible);
            assert_eq!(
                shown.actions,
                [BannerAction::TryAgain, BannerAction::ShowDetails]
            );
        }
    }

    #[test]
    fn external_change_offers_both_resolutions_and_details() {
        let shown = model(&FlushState::Failed(StorageFailure::ExternalChange));
        assert!(shown.visible);
        assert_eq!(
            shown.actions,
            [
                BannerAction::KeepMine,
                BannerAction::ReloadAndReapply,
                BannerAction::ShowDetails
            ]
        );
    }

    #[test]
    fn unrecoverable_offers_copy_reopen_and_details() {
        let shown = model(&FlushState::Failed(StorageFailure::Unrecoverable {
            cause: cause(),
        }));
        assert!(shown.visible);
        assert_eq!(
            shown.actions,
            [
                BannerAction::CopyAll,
                BannerAction::Reopen,
                BannerAction::ShowDetails
            ]
        );
    }

    #[test]
    fn every_visible_model_has_clean_words() {
        let failures = [
            StorageFailure::ExternalChange,
            StorageFailure::NothingWritten { cause: cause() },
            StorageFailure::PartiallyPublished { recovered: true },
            StorageFailure::RecoveryRequired { recovered: false },
            StorageFailure::Unrecoverable { cause: cause() },
        ];
        for failure in failures {
            let shown = model(&FlushState::Failed(failure));
            for text in [&shown.heading, &shown.title, &shown.details] {
                assert!(!text.is_empty());
                for forbidden in ["/", "os error", ".md"] {
                    assert!(!text.contains(forbidden), "{forbidden:?} in {text:?}");
                }
            }
            for action in &shown.actions {
                assert!(!action.label().is_empty());
            }
        }
    }

    #[test]
    fn failed_then_clean_hides_the_banner() {
        let failed = model(&FlushState::Failed(StorageFailure::NothingWritten {
            cause: cause(),
        }));
        let next = failed.after(&FlushState::Clean);
        assert!(!next.visible);
    }

    #[test]
    fn typing_after_a_failure_keeps_the_banner() {
        let failed = model(&FlushState::Failed(StorageFailure::ExternalChange));
        let typing = failed.after(&FlushState::Dirty);
        assert_eq!(typing, failed);
        let hidden = model(&FlushState::Clean);
        assert!(!hidden.after(&FlushState::Dirty).visible);
    }

    #[test]
    fn failed_dirty_failed_announces_once() {
        let failure = StorageFailure::NothingWritten { cause: cause() };
        let hidden = model(&FlushState::Clean);
        let first = hidden.after(&FlushState::Failed(failure.clone()));
        assert!(hidden.announces(&first));
        let flushing = first.after(&FlushState::Dirty);
        assert!(!first.announces(&flushing));
        let again = flushing.after(&FlushState::Failed(failure));
        assert!(!flushing.announces(&again));
        let other = again.after(&FlushState::Failed(StorageFailure::ExternalChange));
        assert!(again.announces(&other));
    }
}
