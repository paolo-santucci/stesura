//! The Preferences window: an ordered registry of pages and the dialog that shows them.
//!
//! Modules register a page by id and owner; the canonical order is
//! `PREFERENCES_ORDER` (bible 6.9), and an id it does not list goes last. The
//! registry holds a `build` closure per page, not a widget: `present` calls
//! every closure and assembles a fresh `AdwPreferencesDialog` each time. The
//! dialog is rebuilt on every `present` so that it shows the stored state at
//! that moment (a feature turned off or on elsewhere, a changed setting), never
//! the state of an earlier opening. Nothing but `present` builds a page.
//!
//! Focus (HD-14, bible 6.1): `present` records the widget that has focus in the
//! window and gives it focus back when the dialog closes, so Esc returns the
//! caret. While a dialog is open, a second `present` opens no second one.

#![allow(
    dead_code,
    reason = "the window wiring (win.preferences) and the Features page of the following tasks of Milestone 6A consume this module"
)]

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

pub(super) mod backup_group;
mod body_font_row;
mod choice_list;
pub(super) mod features_page;
pub(super) mod general_page;
mod interface_group;
pub(super) mod page_page;
#[cfg(feature = "read-aloud")]
mod reading_groups;
pub(super) mod setting_rows;
pub(super) mod shortcuts_page;
mod style;

use super::hosts::ordered::{Keyed, Ordered};
use super::hosts::slots::{order_of, PREFERENCES_ORDER};
use super::hosts::{HostError, Owner};

/// One page of the Preferences window.
pub(super) struct PreferencesPageItem {
    id: &'static str,
    owner: Owner,
    /// Builds the page from the stored state; called only by `Preferences::present`.
    build: Box<dyn Fn() -> adw::PreferencesPage>,
}

impl PreferencesPageItem {
    /// A page registered under `id` by `owner`. `build` is not called here.
    pub(super) fn new(
        id: &'static str,
        owner: Owner,
        build: impl Fn() -> adw::PreferencesPage + 'static,
    ) -> Self {
        Self {
            id,
            owner,
            build: Box::new(build),
        }
    }
}

impl Keyed for PreferencesPageItem {
    fn id(&self) -> &'static str {
        self.id
    }

    fn owner(&self) -> Owner {
        self.owner
    }

    fn order(&self) -> u32 {
        order_of(PREFERENCES_ORDER, self.id)
    }
}

/// The pages and the dialog that is open, if any.
pub(super) struct Preferences {
    pages: Ordered<PreferencesPageItem>,
    /// The dialog on screen; cleared by its `closed` signal.
    open: Rc<RefCell<Option<adw::PreferencesDialog>>>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self::new()
    }
}

impl Preferences {
    /// A window with no page.
    pub(super) fn new() -> Self {
        Self {
            pages: Ordered::new(),
            open: Rc::new(RefCell::new(None)),
        }
    }

    /// Registers `page` in canonical order without building it.
    ///
    /// # Errors
    ///
    /// `HostError::DuplicateId` when a page has that id; nothing changes.
    pub(super) fn add_page(&mut self, page: PreferencesPageItem) -> Result<(), HostError> {
        self.pages.insert(page).map(|_| ())
    }

    /// The page ids in the order the dialog shows them.
    pub(super) fn page_ids(&self) -> Vec<&'static str> {
        self.pages.iter().map(Keyed::id).collect()
    }

    /// Shows the dialog over `window`, built fresh from the pages.
    ///
    /// Does nothing when a dialog is already open. The widget that has focus in
    /// `window` is recorded first and takes focus again when the dialog closes
    /// (HD-14); it is held weakly, so a widget destroyed or removed from the window
    /// meanwhile is skipped, and `fallback_focus` takes the focus instead (the text
    /// view, when a module switched off in the dialog took the focused widget with it).
    pub(super) fn present(
        &self,
        window: &adw::ApplicationWindow,
        fallback_focus: Option<gtk::Widget>,
    ) {
        if self.open.borrow().is_some() {
            return;
        }
        let dialog = adw::PreferencesDialog::new();
        for page in self.pages.iter() {
            dialog.add(&(page.build)());
        }
        // Not the menu the dialog was chosen from: it is closed when the dialog ends.
        let previous_focus = gtk::prelude::GtkWindowExt::focus(window)
            .filter(|widget| widget.ancestor(gtk::MenuButton::static_type()).is_none())
            .map(|widget| widget.downgrade());
        let open = Rc::clone(&self.open);
        dialog.connect_closed(move |_| {
            open.borrow_mut().take();
            let previous = previous_focus
                .as_ref()
                .and_then(|weak| weak.upgrade())
                .filter(|widget| widget.root().is_some());
            if let Some(widget) = previous.or_else(|| fallback_focus.clone()) {
                widget.grab_focus();
            }
        });
        *self.open.borrow_mut() = Some(dialog.clone());
        dialog.present(Some(window));
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::{Preferences, PreferencesPageItem};
    use crate::ui::hosts::{HostError, Owner};

    /// A page whose `build` counts its calls; the counter must stay 0 in
    /// every test here, because only `present` may build a page.
    fn page(id: &'static str, built: &Rc<Cell<u32>>) -> PreferencesPageItem {
        let built = Rc::clone(built);
        PreferencesPageItem::new(id, Owner::Shell, move || {
            built.set(built.get() + 1);
            adw::PreferencesPage::new()
        })
    }

    #[test]
    fn adding_a_page_does_not_build_it() {
        let built = Rc::new(Cell::new(0));
        let mut preferences = Preferences::new();
        assert!(preferences.page_ids().is_empty());
        preferences.add_page(page("general", &built)).unwrap();
        assert_eq!(built.get(), 0);
    }

    #[test]
    fn page_ids_follow_the_canonical_order_with_unranked_last() {
        let built = Rc::new(Cell::new(0));
        let mut preferences = Preferences::new();
        preferences.add_page(page("extra", &built)).unwrap();
        preferences.add_page(page("features", &built)).unwrap();
        preferences.add_page(page("general", &built)).unwrap();
        assert_eq!(preferences.page_ids(), ["general", "features", "extra"]);
        assert_eq!(built.get(), 0);
    }

    #[test]
    fn a_second_page_with_the_same_id_is_refused_and_nothing_is_built() {
        let built = Rc::new(Cell::new(0));
        let mut preferences = Preferences::new();
        preferences.add_page(page("features", &built)).unwrap();
        let refused = preferences.add_page(page("features", &built));
        assert_eq!(refused, Err(HostError::DuplicateId("features")));
        assert_eq!(preferences.page_ids(), ["features"]);
        assert_eq!(built.get(), 0);
    }
}
