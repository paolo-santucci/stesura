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
    /// The key that menus and lists show, and then any other that does the same.
    pub(super) accelerators: &'static [&'static str],
    /// The translated label, as a literal call that the catalog tools see.
    label: fn() -> String,
}

const KEYS: &[ShelfKey] = &[
    ShelfKey {
        action: "library.new-book",
        accelerators: &["<Primary>n"],
        label: || gettext("New Book"),
    },
    ShelfKey {
        action: "library.search",
        accelerators: &["<Primary>f"],
        label: || gettext("Search"),
    },
    ShelfKey {
        action: "library.zoom-in",
        accelerators: &["<Primary>plus", "<Primary>equal"],
        label: || gettext("Zoom in"),
    },
    ShelfKey {
        action: "library.zoom-out",
        accelerators: &["<Primary>minus"],
        label: || gettext("Zoom out"),
    },
    ShelfKey {
        action: "library.zoom-reset",
        accelerators: &["<Primary>0"],
        label: || gettext("Reset zoom"),
    },
    ShelfKey {
        action: "book.rename",
        accelerators: &["F2"],
        label: || gettext("Rename"),
    },
    ShelfKey {
        action: "book.details",
        accelerators: &["<Alt>Return"],
        label: || gettext("Details"),
    },
    ShelfKey {
        action: "book.earlier",
        accelerators: &["<Primary><Shift>Left"],
        label: || gettext("Move Left"),
    },
    ShelfKey {
        action: "book.later",
        accelerators: &["<Primary><Shift>Right"],
        label: || gettext("Move Right"),
    },
    ShelfKey {
        action: "book.shelf-above",
        accelerators: &["<Primary><Shift>Up"],
        label: || gettext("Move to the shelf above"),
    },
    ShelfKey {
        action: "book.shelf-below",
        accelerators: &["<Primary><Shift>Down"],
        label: || gettext("Move to the shelf below"),
    },
    ShelfKey {
        action: "book.delete",
        accelerators: &["Delete"],
        label: || gettext("Delete"),
    },
];

/// The controller that runs the keys of `group` while the focus is inside `widget`.
pub(super) fn add_keys(widget: &impl IsA<gtk::Widget>, group: &str) {
    let controller = gtk::ShortcutController::new();
    for key in KEYS {
        if key.action.split('.').next() == Some(group) {
            controller.add_shortcut(gtk::Shortcut::new(
                gtk::ShortcutTrigger::parse_string(&key.accelerators.join("|")),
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
        item.set_attribute_value("accel", Some(&key.accelerators[0].to_variant()));
    }
    item
}

/// The rows of the shortcuts window beside the shelf.
pub(in crate::ui) fn shortcuts() -> Vec<ExtraShortcut> {
    let row = |key: &ShelfKey| ExtraShortcut {
        label: (key.label)(),
        accelerator: key.accelerators[0].to_owned(),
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
        let all: Vec<_> = KEYS.iter().flat_map(|key| key.accelerators).collect();
        let distinct: HashSet<_> = all.iter().collect();
        assert_eq!(distinct.len(), all.len());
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
