//! The keys the cards have beside those of the structure view (OUT-06, OUT-07,
//! OUT-09, KEY-04): what the pointer does with several cards and the loose ones.
//!
//! This one table drives the cards and gives the shortcuts window its rows.

use gettextrs::gettext;
use gtk::gdk::{Key, ModifierType};

use crate::ui::accelerators::Section;
use crate::ui::shortcuts_dialog::ExtraShortcut;

/// What a key asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CardKey {
    /// Selects the card, or no longer.
    Toggle,
    /// Selects from the card chosen before to this one.
    Run,
    Unselect,
    Delete,
    /// To the loose cards, or back into the manuscript.
    Across,
    Up,
    Down,
    Paste,
}

/// The accelerator of a row, and its label: a function, so that each msgid is a
/// literal the catalog tools see.
type Row = (&'static str, fn() -> String);

struct Binding {
    keys: &'static [Key],
    held: ModifierType,
    /// The row of the shortcuts window. `None` for a key that the view has one of,
    /// and for the paste of every text field.
    row: Option<Row>,
    means: CardKey,
}

const CONTROL: ModifierType = ModifierType::CONTROL_MASK;
const SHIFT_CONTROL: ModifierType = ModifierType::SHIFT_MASK.union(CONTROL);

const BINDINGS: &[Binding] = &[
    Binding {
        keys: &[Key::space, Key::KP_Space],
        held: CONTROL,
        row: Some(("<Primary>space", || gettext("Select a card"))),
        means: CardKey::Toggle,
    },
    Binding {
        keys: &[Key::space, Key::KP_Space],
        held: SHIFT_CONTROL,
        row: Some(("<Primary><Shift>space", || {
            gettext("Select the cards up to this one")
        })),
        means: CardKey::Run,
    },
    Binding {
        keys: &[Key::Escape],
        held: ModifierType::empty(),
        row: None,
        means: CardKey::Unselect,
    },
    Binding {
        keys: &[Key::Delete, Key::KP_Delete, Key::BackSpace],
        held: ModifierType::empty(),
        row: Some(("Delete", || gettext("Delete the selected cards"))),
        means: CardKey::Delete,
    },
    Binding {
        keys: &[Key::l, Key::L],
        held: SHIFT_CONTROL,
        row: Some(("<Primary><Shift>l", || {
            gettext("Move to Loose Cards, or back to the manuscript")
        })),
        means: CardKey::Across,
    },
    Binding {
        keys: &[Key::Up, Key::KP_Up],
        held: SHIFT_CONTROL,
        row: None,
        means: CardKey::Up,
    },
    Binding {
        keys: &[Key::Down, Key::KP_Down],
        held: SHIFT_CONTROL,
        row: None,
        means: CardKey::Down,
    },
    Binding {
        keys: &[Key::v, Key::V],
        held: CONTROL,
        row: None,
        means: CardKey::Paste,
    },
];

/// What `key` with `state` means on a card, or `None` when it is not one of these.
pub(super) fn card_key(key: Key, state: ModifierType) -> Option<CardKey> {
    let held = state & gtk::accelerator_get_default_mod_mask();
    let mut same = BINDINGS
        .iter()
        .filter(|binding| binding.keys.contains(&key) && binding.held == held);
    same.next().map(|binding| binding.means)
}

/// The rows of the shortcuts window.
pub(super) fn shortcuts() -> Vec<ExtraShortcut> {
    let rows = BINDINGS.iter().filter_map(|binding| binding.row);
    rows.map(|(accelerator, label)| ExtraShortcut {
        label: label(),
        accelerator: accelerator.to_owned(),
        section: Section::Structure,
    })
    .collect()
}
