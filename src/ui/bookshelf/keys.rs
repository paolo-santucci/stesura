//! The keys of the bookshelf. They are caught on the shelf and not on the window, so
//! that a book can give the same keys a meaning of its own.

use gettextrs::gettext;
use gtk::prelude::*;

use crate::ui::accelerators::Section;
use crate::ui::shortcuts_dialog::ExtraShortcut;

/// One command of the shelf with its key.
pub(super) struct ShelfKey {
    /// The action with its group: `library` on the page, `book` on a tile.
    pub(super) action: &'static str,
    pub(super) accelerator: &'static str,
    /// The translated label, as a literal call that the catalog tools see.
    label: fn() -> String,
}

const KEYS: &[ShelfKey] = &[
    ShelfKey {
        action: "library.new-book",
        accelerator: "<Primary>n",
        label: || gettext("New Book"),
    },
    ShelfKey {
        action: "library.search",
        accelerator: "<Primary>f",
        label: || gettext("Search"),
    },
    ShelfKey {
        action: "book.rename",
        accelerator: "F2",
        label: || gettext("Rename"),
    },
    ShelfKey {
        action: "book.details",
        accelerator: "<Alt>Return",
        label: || gettext("Details"),
    },
    ShelfKey {
        action: "book.earlier",
        accelerator: "<Primary><Shift>Left",
        label: || gettext("Move Left"),
    },
    ShelfKey {
        action: "book.later",
        accelerator: "<Primary><Shift>Right",
        label: || gettext("Move Right"),
    },
    ShelfKey {
        action: "book.shelf-above",
        accelerator: "<Primary><Shift>Up",
        label: || gettext("Move to the shelf above"),
    },
    ShelfKey {
        action: "book.shelf-below",
        accelerator: "<Primary><Shift>Down",
        label: || gettext("Move to the shelf below"),
    },
    ShelfKey {
        action: "book.delete",
        accelerator: "Delete",
        label: || gettext("Delete"),
    },
];

/// The controller that runs the keys of `group` while the focus is inside `widget`.
pub(super) fn add_keys(widget: &impl IsA<gtk::Widget>, group: &str) {
    let controller = gtk::ShortcutController::new();
    for key in KEYS {
        if key.action.split('.').next() == Some(group) {
            controller.add_shortcut(gtk::Shortcut::new(
                gtk::ShortcutTrigger::parse_string(key.accelerator),
                Some(gtk::NamedAction::new(key.action)),
            ));
        }
    }
    widget.add_controller(controller);
}

/// The menu entry of `action`, with its key when it has one.
pub(super) fn menu_item(label: &str, action: &str) -> gtk::gio::MenuItem {
    let item = gtk::gio::MenuItem::new(Some(label), Some(action));
    if let Some(key) = KEYS.iter().find(|key| key.action == action) {
        item.set_attribute_value("accel", Some(&key.accelerator.to_variant()));
    }
    item
}

/// The rows of the shortcuts window beside the shelf.
pub(in crate::ui) fn shortcuts() -> Vec<ExtraShortcut> {
    let row = |key: &ShelfKey| ExtraShortcut {
        label: (key.label)(),
        accelerator: key.accelerator.to_owned(),
        section: Section::Library,
    };
    KEYS.iter().map(row).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn no_two_commands_share_a_key() {
        let keys: HashSet<_> = KEYS.iter().map(|key| key.accelerator).collect();
        assert_eq!(keys.len(), KEYS.len());
    }

    #[test]
    fn every_command_has_a_group_and_a_label() {
        for key in KEYS {
            let group = key.action.split('.').next();
            assert!(matches!(group, Some("library" | "book")), "{}", key.action);
            assert!(!(key.label)().is_empty());
        }
    }
}
