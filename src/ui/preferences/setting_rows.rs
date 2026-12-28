//! The two kinds of rows of a setting: one choice out of a list, and on or off.
//!
//! Both store what the author chose at once. A choice that cannot be stored goes back
//! to the one in use, with a toast.

use std::rc::Rc;

use adw::prelude::*;
use stesura_core::Result;

use crate::ui::error_text;

/// Presents a toast; the window shows it over the dialog.
pub(in crate::ui) type ShowToast = Rc<dyn Fn(&adw::Toast)>;

/// One setting: how to read the value in use and how to store another.
pub(in crate::ui) struct Setting<T> {
    pub(in crate::ui) current: fn() -> T,
    pub(in crate::ui) store: Rc<dyn Fn(T) -> Result<()>>,
}

impl<T: Copy + PartialEq> Setting<T> {
    /// Stores `chosen` unless it is in use already, and says in a toast why it could
    /// not. Returns the value in use after that.
    pub(super) fn choose(&self, chosen: T, show_toast: &ShowToast) -> T {
        if chosen != (self.current)() {
            if let Err(error) = (self.store)(chosen) {
                let toast = adw::Toast::builder()
                    .title(error_text::message(&error))
                    .use_markup(false)
                    .build();
                show_toast(&toast);
            }
        }
        (self.current)()
    }
}

/// A row that chooses one of `choices`, each with the name the author reads.
pub(in crate::ui) fn choice_row<T: Copy + PartialEq + 'static>(
    title: &str,
    choices: Vec<(T, String)>,
    setting: Setting<T>,
    show_toast: &ShowToast,
) -> adw::ComboRow {
    let names: Vec<&str> = choices.iter().map(|(_, name)| name.as_str()).collect();
    let row = adw::ComboRow::builder()
        .title(title)
        .model(&gtk::StringList::new(&names))
        .build();
    let position_of = move |choices: &[(T, String)], value: T| {
        let index = choices.iter().position(|(choice, _)| *choice == value);
        index.and_then(|index| u32::try_from(index).ok())
    };
    if let Some(position) = position_of(&choices, (setting.current)()) {
        row.set_selected(position);
    }
    let show_toast = Rc::clone(show_toast);
    row.connect_selected_notify(move |row| {
        let index = usize::try_from(row.selected()).unwrap_or(usize::MAX);
        let Some((chosen, _)) = choices.get(index) else {
            return;
        };
        let in_use = setting.choose(*chosen, &show_toast);
        // Going back notifies again, and then the choice is the one in use.
        if let Some(position) = position_of(&choices, in_use).filter(|_| in_use != *chosen) {
            row.set_selected(position);
        }
    });
    row
}

/// A row with a switch.
pub(in crate::ui) fn switch_row(
    title: &str,
    subtitle: &str,
    setting: Setting<bool>,
    show_toast: &ShowToast,
) -> adw::SwitchRow {
    let row = adw::SwitchRow::builder()
        .title(title)
        .subtitle(subtitle)
        .active((setting.current)())
        .build();
    let show_toast = Rc::clone(show_toast);
    row.connect_active_notify(move |row| {
        let in_use = setting.choose(row.is_active(), &show_toast);
        if in_use != row.is_active() {
            row.set_active(in_use);
        }
    });
    row
}
