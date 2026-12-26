//! The Shortcuts page of Preferences: the keys of what is on screen (KEY-06, OPT-05).
//!
//! It lists what the shortcuts window lists, from the same table, and changes nothing.
//!
//! CANON GAP: mockups 21 and 22 show the page in the switcher and not what it holds.
//! Decision, assumed: the list of the keys. Keys the author can choose are no
//! requirement of 1.0.

use adw::prelude::*;
use gettextrs::gettext;

use crate::ui::shortcuts_dialog::{section_title, ShortcutGroup};

/// Builds the page from `groups`.
pub(in crate::ui) fn shortcuts_page(groups: &[ShortcutGroup]) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::builder()
        .name("shortcuts")
        .title(gettext("Shortcuts"))
        .icon_name("input-keyboard-symbolic")
        .build();
    for group in groups {
        let list = adw::PreferencesGroup::builder()
            .title(section_title(group.section))
            .build();
        let with_keys = group
            .items
            .iter()
            .filter(|item| !item.accelerators.is_empty());
        let mut is_empty = true;
        for item in with_keys {
            let row = adw::ActionRow::builder()
                .title(&item.label)
                .use_markup(false)
                .build();
            let keys = adw::ShortcutLabel::new(&item.accelerators);
            keys.set_valign(gtk::Align::Center);
            row.add_suffix(&keys);
            list.add(&row);
            is_empty = false;
        }
        if !is_empty {
            page.add(&list);
        }
    }
    page
}
