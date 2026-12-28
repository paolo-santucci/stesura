//! Poetry: the command that makes a paragraph verse (EDT-03, OPT-01). An optional
//! module.
//!
//! The module offers the look and its entry in the Format menu. The command writes the
//! book, so it stays with the other formatting commands, and the page shows the verse
//! of a book whether or not this is on. Body Paragraph turns verse back into prose.

use super::accelerators::SHORTCUTS;
use super::edit_actions::EditAction;
use super::feature_modules::ModuleUi;
use super::hosts::menu_host::{table_entry, MenuEntry};
use super::hosts::{BookHosts, Books, HostError, HostItem, Owner};
use super::look_face::LookItem;

/// The registry id of the feature and the owner of what it registers.
const FEATURE_ID: &str = "poetry";
const OWNER: Owner = Owner::Feature(FEATURE_ID);

/// The place of the entry among those of the shell, which keep their number in the
/// table: after Flush Paragraph and before Body Paragraph.
const MENU_ORDER: u32 = 50;

/// The entry of this module in `MODULES`.
pub(super) const UI: ModuleUi = ModuleUi {
    feature_id: FEATURE_ID,
    install,
};

fn install(hosts: &BookHosts) -> Result<(), HostError> {
    let look = LookItem {
        id: FEATURE_ID,
        owner: OWNER,
        order: 0,
        action: EditAction::Poetry,
    };
    hosts.register("look", HostItem::Look(look))?;
    let entry = MenuEntry {
        owner: OWNER,
        books: Books::Prose,
        ..table_entry(SHORTCUTS, "win.poetry", MENU_ORDER, false)
    };
    hosts.register("main-menu.format", HostItem::Menu(entry))
}
