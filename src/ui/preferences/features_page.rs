//! The Features page of Preferences: one switch row per optional feature the
//! build offers on the GNOME desktop (FR-17, bible 6.9).
//!
//! The page shows the stored state and writes nothing while it is built or
//! opened. Flipping a row calls `FeatureState::set`; when that fails the row goes
//! back to the stored position with its own handler blocked, so the revert is
//! never a second toggle, and a toast with the wording of the error (never a
//! path) tells the author. The page is built from the registry alone: no row for
//! an id the build does not know, and no "All Features" row (OQ-09).
// CANON GAP (OQ-20): whether a failed save is a toast or a banner stays recorded
// in bible 6.8; the toast is used until the owner decides.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use stesura_core::features::{FeatureDescriptor, FeatureRegistry, Platform};
use stesura_core::storage::Library;

use crate::ui::error_text;
use crate::ui::feature_state::{FeatureState, ToggleContext};
use crate::ui::hosts::BookHosts;
use crate::ui::i18n::TEXT_DOMAIN;
use gettextrs::gettext;

/// What the page needs to write a flag and to report a failure.
///
/// Cloning shares the handles. The page keeps its own clone, so the context
/// outlives the call that built the page.
#[derive(Clone)]
pub(in crate::ui) struct FeaturesContext {
    /// The library whose `library.toml` holds the flags.
    pub(in crate::ui) library: Library,
    /// The window whose feature actions follow the flags.
    pub(in crate::ui) window: adw::ApplicationWindow,
    /// The application that holds the accelerators of those actions.
    pub(in crate::ui) app: adw::Application,
    /// The hosts of the open book at the moment of a flip; `None` outside a book.
    pub(in crate::ui) hosts: Rc<dyn Fn() -> Option<BookHosts>>,
    /// Presents a toast; the window shows it over the dialog.
    pub(in crate::ui) show_toast: Rc<dyn Fn(&adw::Toast)>,
    /// Runs after a feature was turned on or off.
    pub(in crate::ui) changed: Rc<dyn Fn()>,
    /// How many times a row handler ran a toggle; a revert must not add one.
    pub(in crate::ui) handler_runs: Rc<Cell<u32>>,
}

/// The features this build offers on the GNOME desktop, in registry order.
fn offered(registry: &FeatureRegistry) -> Vec<&'static FeatureDescriptor> {
    registry
        .descriptors()
        .iter()
        .filter(|feature| feature.platforms.contains(&Platform::GnomeDesktop))
        .collect()
}

/// Looks `msgid` up in the application catalog. The msgids belong to the
/// descriptors, which the core keeps free of translation, so the lookup cannot
/// take a literal; each descriptor marks its msgids for the template.
pub(in crate::ui) fn translated(msgid: &str) -> String {
    gettextrs::dgettext(TEXT_DOMAIN, msgid)
}

/// Builds the page, or returns `None` when the build offers no feature.
///
/// Nothing is written: each row starts from `state.enabled`, and the handler
/// is connected after that value is set, so building causes no toggle. A flip
/// that fails returns the row to the stored position, runs the handler once and
/// shows a toast without a path.
pub(in crate::ui) fn features_page(
    state: &Rc<FeatureState>,
    context: &FeaturesContext,
) -> Option<adw::PreferencesPage> {
    let features = offered(state.registry());
    if features.is_empty() {
        return None;
    }
    let group = adw::PreferencesGroup::builder()
        .title(gettext("Optional Features"))
        .build();
    for feature in features {
        group.add(&feature_row(state, context, feature));
    }
    let page = adw::PreferencesPage::builder()
        .title(gettext("Features"))
        .icon_name("application-x-addon-symbolic")
        .build();
    page.add(&group);
    Some(page)
}

/// One switch row of `feature`, titled and described by its translated msgids.
fn feature_row(
    state: &Rc<FeatureState>,
    context: &FeaturesContext,
    feature: &'static FeatureDescriptor,
) -> adw::SwitchRow {
    let row = adw::SwitchRow::builder()
        .title(translated(feature.label))
        .subtitle(translated(feature.description))
        .use_markup(false)
        .active(state.enabled(feature.id))
        .build();
    let handler: Rc<RefCell<Option<glib::SignalHandlerId>>> = Rc::new(RefCell::new(None));
    let (state, context, own_handler) = (Rc::clone(state), context.clone(), Rc::clone(&handler));
    let id = row.connect_active_notify(move |row| {
        // A row that already shows the stored state has nothing to save. This is
        // what ends the notification that the revert below causes: the row
        // proxies its switch, so that notification can arrive after the handler
        // is unblocked.
        if row.is_active() == state.enabled(feature.id) {
            return;
        }
        context.handler_runs.set(context.handler_runs.get() + 1);
        let hosts = (context.hosts)();
        let toggle = ToggleContext {
            library: &context.library,
            window: &context.window,
            app: &context.app,
            hosts: hosts.as_ref(),
        };
        let Err(error) = state.set(feature.id, row.is_active(), &toggle) else {
            (context.changed)();
            return;
        };
        // The row goes back to the stored position; the handler is blocked for
        // the one set_active, and the guard above absorbs a late notification.
        if let Some(id) = own_handler.borrow().as_ref() {
            row.block_signal(id);
            row.set_active(state.enabled(feature.id));
            row.unblock_signal(id);
        }
        let toast = adw::Toast::builder()
            .title(error_text::message(&error))
            .use_markup(false)
            .build();
        (context.show_toast)(&toast);
    });
    *handler.borrow_mut() = Some(id);
    row
}

#[cfg(test)]
mod tests {
    use super::offered;
    use stesura_core::features::FeatureRegistry;

    /// A build without modules offers nothing, so `features_page` is `None`;
    /// a build with a module offers it on the GNOME desktop.
    #[test]
    fn offered_features_follow_the_compiled_modules() {
        let features = offered(&FeatureRegistry::compiled());
        assert_eq!(
            features.is_empty(),
            crate::ui::feature_modules::MODULES.is_empty()
        );
    }
}
