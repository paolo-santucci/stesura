//! The keys of the structure view (OUT-03, OUT-04, KEY-06).
//!
//! They act on the line that has the focus and mean something else on the page,
//! so they are no accelerators of the window. This one table drives the view and
//! gives the shortcuts window its rows.

use gettextrs::{gettext, pgettext};
use gtk::gdk::{Key, ModifierType};

use super::accelerators::Section;
use super::shortcuts_dialog::ExtraShortcut;
use super::structure_edit::Command;

/// What a key of the view asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StructureKey {
    /// Goes to the text of the line.
    Open,
    Run(Command),
}

struct Binding {
    key: Key,
    held: ModifierType,
    /// The same keys as a GTK accelerator, for the shortcuts window.
    accelerator: &'static str,
    means: StructureKey,
    /// A function, so that each msgid is a literal the catalog tools see.
    label: fn() -> String,
}

const SHIFT_CONTROL: ModifierType = ModifierType::SHIFT_MASK.union(ModifierType::CONTROL_MASK);

const BINDINGS: &[Binding] = &[
    Binding {
        key: Key::Return,
        held: ModifierType::empty(),
        accelerator: "Return",
        means: StructureKey::Run(Command::NewChapter),
        label: || gettext("New chapter"),
    },
    Binding {
        key: Key::Return,
        held: ModifierType::ALT_MASK,
        accelerator: "<Alt>Return",
        means: StructureKey::Run(Command::NewSection),
        label: || gettext("New section"),
    },
    Binding {
        key: Key::Tab,
        held: ModifierType::empty(),
        accelerator: "Tab",
        means: StructureKey::Run(Command::Indent),
        label: || gettext("Make a chapter a section, or add a section"),
    },
    Binding {
        key: Key::Tab,
        held: ModifierType::SHIFT_MASK,
        accelerator: "<Shift>Tab",
        means: StructureKey::Run(Command::ToChapter),
        label: || gettext("Make a section a chapter"),
    },
    // The two conversions once more, for the cards, where Tab goes to the next one.
    Binding {
        key: Key::bracketright,
        held: ModifierType::CONTROL_MASK,
        accelerator: "<Primary>bracketright",
        means: StructureKey::Run(Command::ToSection),
        label: || gettext("Make a chapter a section"),
    },
    Binding {
        key: Key::bracketleft,
        held: ModifierType::CONTROL_MASK,
        accelerator: "<Primary>bracketleft",
        means: StructureKey::Run(Command::ToChapter),
        label: || gettext("Make a section a chapter"),
    },
    Binding {
        key: Key::Up,
        held: SHIFT_CONTROL,
        accelerator: "<Primary><Shift>Up",
        means: StructureKey::Run(Command::MoveUp),
        label: || gettext("Move up"),
    },
    Binding {
        key: Key::Down,
        held: SHIFT_CONTROL,
        accelerator: "<Primary><Shift>Down",
        means: StructureKey::Run(Command::MoveDown),
        label: || gettext("Move down"),
    },
    Binding {
        key: Key::Return,
        held: ModifierType::CONTROL_MASK,
        accelerator: "<Primary>Return",
        means: StructureKey::Open,
        label: || gettext("Go to the text"),
    },
];

/// What `key` with `state` means in the view, or `None` when it is the field's.
pub(super) fn key_of(key: Key, state: ModifierType) -> Option<StructureKey> {
    let held = state
        & (SHIFT_CONTROL
            | ModifierType::ALT_MASK
            | ModifierType::SUPER_MASK
            | ModifierType::HYPER_MASK
            | ModifierType::META_MASK);
    let key = match key {
        Key::KP_Enter | Key::ISO_Enter => Key::Return,
        // What Shift makes of Tab.
        Key::ISO_Left_Tab => Key::Tab,
        Key::KP_Up => Key::Up,
        Key::KP_Down => Key::Down,
        other => other,
    };
    let mut same = BINDINGS
        .iter()
        .filter(|binding| binding.key == key && binding.held == held);
    same.next().map(|binding| binding.means)
}

/// The name of `binding` in a screenplay, whose lines are all scenes; `None` for a key
/// that has no use there.
fn script_label(binding: &Binding) -> Option<String> {
    match binding.means {
        StructureKey::Run(Command::NewChapter) => Some(pgettext("shortcut", "New scene")),
        StructureKey::Run(
            Command::NewSection | Command::Indent | Command::ToSection | Command::ToChapter,
        ) => None,
        StructureKey::Run(Command::MoveUp | Command::MoveDown) | StructureKey::Open => {
            Some((binding.label)())
        }
    }
}

/// One row of the shortcuts window for each key that a book or, with `is_script`, a
/// screenplay has.
pub(super) fn shortcuts(is_script: bool) -> Vec<ExtraShortcut> {
    let row = |binding: &Binding| {
        let label = if is_script {
            script_label(binding)?
        } else {
            (binding.label)()
        };
        Some(ExtraShortcut {
            label,
            accelerator: binding.accelerator.to_owned(),
            section: Section::Structure,
        })
    };
    BINDINGS.iter().filter_map(row).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_of_the_table_is_found_and_no_other() {
        for binding in BINDINGS {
            assert_eq!(key_of(binding.key, binding.held), Some(binding.means));
        }
        // A lock is not a modifier the author holds.
        assert_eq!(
            key_of(Key::Return, ModifierType::LOCK_MASK),
            Some(StructureKey::Run(Command::NewChapter))
        );
        assert_eq!(
            key_of(Key::ISO_Left_Tab, ModifierType::SHIFT_MASK),
            Some(StructureKey::Run(Command::ToChapter))
        );
        // Shift+Enter breaks a line of the sketch.
        assert_eq!(key_of(Key::Return, ModifierType::SHIFT_MASK), None);
        assert_eq!(key_of(Key::a, ModifierType::empty()), None);
    }

    #[test]
    fn the_shortcuts_window_lists_each_key_once() {
        let rows = shortcuts(false);
        assert_eq!(rows.len(), BINDINGS.len());
        for (index, row) in rows.iter().enumerate() {
            assert!(!row.label.is_empty());
            let same = |other: &ExtraShortcut| other.accelerator == row.accelerator;
            assert_eq!(rows.iter().position(same), Some(index));
        }
    }
}
