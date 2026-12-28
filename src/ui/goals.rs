//! Goals and sprints (Obiettivi e sprint): the words of the day in the corner status,
//! word goals, and writing towards a number of words or for a time (GOA-01 to GOA-03,
//! mockups 01 and 13).
//!
//! An optional feature, off until the author enables it. The module offers one tool to
//! the corner status and one entry to the main menu, and nothing else of the
//! application knows it. Words are counted by `stesura_core::progress` and kept by the
//! library; what is here joins them to the open book.
//!
//! | File | What it owns |
//! |---|---|
//! | `keeper` | the days and the goals of the book, and when they are written |
//! | `tool` | the tool: what the status says, and the sprint |
//! | `words` | the texts |
//! | `popover` | the popover of the status |
//! | `progress_dialog`, `chart` | Goals and Progress |

mod chart;
mod keeper;
mod popover;
mod progress_dialog;
mod tool;
mod words;

use gettextrs::gettext;

use super::feature_modules::ModuleUi;
use super::hosts::menu_host::MenuEntry;
use super::hosts::slots::STATUS_HOST;
use super::hosts::status_host::StatusItem;
use super::hosts::{BookHosts, Books, HostError, HostItem, Owner};
use tool::GoalsTool;

/// The registry id of the feature and the owner of what it registers.
const FEATURE_ID: &str = "goals";
const OWNER: Owner = Owner::Feature(FEATURE_ID);
/// The window action that opens the popover, and its key.
const ACTION: &str = "goals";
const ACCELERATOR: &str = "<Primary><Shift>o";
/// The place in the main menu: after Snapshots…, Preview and Export….
const MENU_ORDER: u32 = 100;

/// The entry of this module in `MODULES`.
pub(super) const UI: ModuleUi = ModuleUi {
    feature_id: FEATURE_ID,
    install,
};

fn install(hosts: &BookHosts) -> Result<(), HostError> {
    let label = || gettext("Goals and Sprints");
    let status = StatusItem {
        id: FEATURE_ID,
        owner: OWNER,
        order: 0,
        action: ACTION,
        accelerator: ACCELERATOR,
        label,
        build: |book| GoalsTool::new(book),
    };
    hosts.register(STATUS_HOST, HostItem::Status(status))?;
    let entry = MenuEntry {
        id: FEATURE_ID,
        owner: OWNER,
        order: MENU_ORDER,
        label,
        action: "win.goals",
        target: None,
        accelerator: Some(ACCELERATOR),
        hide_when_disabled: false,
        books: Books::Any,
    };
    hosts.register("main-menu.output", HostItem::Menu(entry))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::accelerators::SHORTCUTS;
    use stesura_core::features::FeatureRegistry;

    /// The core keeps its texts free of translation: the literals here put them in
    /// the catalog, and fail when the core changes one.
    #[test]
    fn the_catalog_has_the_texts_of_the_feature() {
        let registry = FeatureRegistry::compiled();
        let feature = registry.get(FEATURE_ID).unwrap();
        assert_eq!(feature.label, gettext("Goals and Sprints"));
        assert_eq!(
            feature.description,
            gettext("Daily and book word goals, timed sprints")
        );
    }

    #[test]
    fn the_key_is_free() {
        let mut taken = SHORTCUTS.iter().flat_map(|entry| entry.accelerators);
        assert!(taken.all(|accelerator| *accelerator != ACCELERATOR));
    }
}
