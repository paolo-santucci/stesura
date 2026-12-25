//! The plain window actions of one module, added and removed together.

use gtk::gio;
use gtk::gio::prelude::*;

/// The actions a module put on the window of the open book.
#[derive(Default)]
pub(super) struct WindowActions {
    actions: Vec<gio::SimpleAction>,
}

impl WindowActions {
    /// Adds an action without a parameter to `map` and keeps it. `run` holds its
    /// owner weakly.
    pub(super) fn add(
        &mut self,
        map: &impl IsA<gio::ActionMap>,
        name: &str,
        run: impl Fn() + 'static,
    ) -> gio::SimpleAction {
        let action = gio::SimpleAction::new(name, None);
        action.connect_activate(move |_, _| run());
        self.keep(map, action)
    }

    /// Adds `action` to `map` and keeps it.
    pub(super) fn keep(
        &mut self,
        map: &impl IsA<gio::ActionMap>,
        action: gio::SimpleAction,
    ) -> gio::SimpleAction {
        map.add_action(&action);
        self.actions.push(action.clone());
        action
    }

    /// Takes every action away from `map` again.
    pub(super) fn remove_from(&self, map: &impl IsA<gio::ActionMap>) {
        for action in &self.actions {
            map.remove_action(&action.name());
        }
    }
}
