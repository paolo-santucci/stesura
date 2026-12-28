//! The canonical slots and orders of the shell hosts.
//!
//! The tables are canon data (UI design bible 6.1, 6.3, 6.9 and mockups 08, 12,
//! 21), not host logic: they change only with an owner-approved canon change.

use gettextrs::{gettext, pgettext};

/// One section of a menu host, in canonical order.
pub(in crate::ui) struct Slot {
    /// The section id; the full slot id is `<host>.<id>`.
    pub(in crate::ui) id: &'static str,
    /// The canonical order; lower comes first.
    pub(in crate::ui) order: u32,
    /// The visible heading, translated when called; `None` for a section
    /// that is separated but not titled.
    pub(in crate::ui) heading: Option<fn() -> String>,
    /// True for a slot that is a menu of its own behind its heading. Commands that
    /// also have a key or a place on the page, so that the menu fits the window.
    pub(in crate::ui) is_submenu: bool,
    /// The order from which the entries stand behind a separator: the start of a
    /// second group in the same slot (mockup 57).
    pub(in crate::ui) second_group: Option<u32>,
}

/// The host id of the view switcher; slot id of its items.
pub(in crate::ui) const VIEW_HOST: &str = "view";
/// The host id of the layouts of the text; slot id of its items.
pub(in crate::ui) const PAGE_HOST: &str = "page";
/// The host id of the MARGIN pane sections.
pub(in crate::ui) const MARGIN_HOST: &str = "margin";
/// The host id of the main menu; section slots are `main-menu.<section>`.
pub(in crate::ui) const MAIN_MENU_HOST: &str = "main-menu";
/// The host id of the row menu; group slots are `row-menu.<group>`.
pub(in crate::ui) const ROW_MENU_HOST: &str = "row-menu";

/// The host id of the faces of the structure view; slot id of its items.
pub(in crate::ui) const STRUCTURE_HOST: &str = "structure";
/// The host id of the ways to show the sections of a chapter in the MARGIN pane;
/// slot id of its items.
pub(in crate::ui) const SECTIONS_HOST: &str = "sections";
/// The host id of the ways to write a footnote; slot id of its items.
pub(in crate::ui) const FOOTNOTE_HOST: &str = "footnote";
/// The host id of the formats a book is exported in; slot id of its items.
pub(in crate::ui) const EXPORT_HOST: &str = "export";
/// The host id of the pages for agents and printers; slot id of its items.
pub(in crate::ui) const EXPORT_PAGE_HOST: &str = "export-page";
/// The host id of the looks whose command a module offers; slot id of its items.
pub(in crate::ui) const LOOK_HOST: &str = "look";
/// The host id of the notes pages of the chapters; slot id of its items.
pub(in crate::ui) const NOTE_PAGES_HOST: &str = "note-pages";
/// The host id of the corner status; slot id of its items.
pub(in crate::ui) const STATUS_HOST: &str = "status";

/// The host id of what accompanies the writing; slot id of its items.
pub(in crate::ui) const AID_HOST: &str = "aid";

/// The order given to an id the table does not list: after every ranked id.
pub(in crate::ui) const UNRANKED: u32 = u32::MAX;

/// The order of the first look of a paragraph in the Format menu.
const FORMAT_LOOKS: u32 = 40;

/// The sections of the main menu (mockup 12). A group is there
/// only while it has an entry.
pub(in crate::ui) const MAIN_MENU: &[Slot] = &[
    Slot {
        id: "page",
        order: 100,
        heading: Some(|| gettext("Page")),
        is_submenu: false,
        second_group: None,
    },
    // Apart from the profiles of the page: each is one choice of its own.
    Slot {
        id: "layout",
        order: 150,
        heading: Some(|| gettext("Layout")),
        is_submenu: false,
        second_group: None,
    },
    Slot {
        id: "view",
        order: 200,
        heading: None,
        is_submenu: false,
        second_group: None,
    },
    Slot {
        id: "format",
        order: 300,
        heading: Some(|| gettext("Format")),
        is_submenu: true,
        // The looks of a paragraph, after the marks of the letters.
        second_group: Some(FORMAT_LOOKS),
    },
    Slot {
        id: "chapter",
        order: 400,
        heading: Some(|| pgettext("section of the main menu", "Chapter")),
        is_submenu: true,
        second_group: None,
    },
    Slot {
        id: "output",
        order: 500,
        heading: None,
        is_submenu: false,
        second_group: None,
    },
    Slot {
        id: "app",
        order: 900,
        heading: None,
        is_submenu: false,
        second_group: None,
    },
];

/// The groups of the row menu (mockup 08).
pub(in crate::ui) const ROW_MENU: &[Slot] = &[
    Slot {
        id: "edit",
        order: 100,
        heading: None,
        is_submenu: false,
        second_group: None,
    },
    Slot {
        id: "order",
        order: 200,
        heading: None,
        is_submenu: false,
        second_group: None,
    },
    Slot {
        id: "export",
        order: 300,
        heading: None,
        is_submenu: false,
        second_group: None,
    },
    Slot {
        id: "darlings",
        order: 400,
        heading: None,
        is_submenu: false,
        second_group: None,
    },
];

/// The id of the view that holds the text of the book.
pub(in crate::ui) const MANUSCRIPT_VIEW: &str = "manuscript";

/// The views of the switcher; the Manuscript view comes first.
pub(in crate::ui) const VIEW_ORDER: &[(&str, u32)] = &[
    (MANUSCRIPT_VIEW, 0),
    ("notes", 100),
    ("outline", 200),
    ("darlings", 300),
];

/// The MARGIN sections (bible 6.3).
pub(in crate::ui) const MARGIN_ORDER: &[(&str, u32)] = &[
    ("cards", 100),
    ("placeholders", 200),
    ("darlings", 300),
    ("snapshots", 400),
];

/// The faces of the structure view (mockups 15 and 16): the first one is shown
/// until the author chooses.
pub(in crate::ui) const FACE_ORDER: &[(&str, u32)] = &[("corkboard", 100), ("list", 200)];

/// The pages of the Preferences window.
pub(in crate::ui) const PREFERENCES_ORDER: &[(&str, u32)] = &[
    ("general", 100),
    ("page", 200),
    ("features", 300),
    ("shortcuts", 400),
];

/// The accelerators the view host assigns to its views, in order.
pub(in crate::ui) const VIEW_ACCELERATORS: &[&str] = &[
    "<Primary>1",
    "<Primary>2",
    "<Primary>3",
    "<Primary>4",
    "<Primary>5",
    "<Primary>6",
    "<Primary>7",
    "<Primary>8",
    "<Primary>9",
];

/// The canonical order of `id` in `table`, or `UNRANKED` when `table` does
/// not list it. The match is exact and case-sensitive.
pub(in crate::ui) fn order_of(table: &[(&str, u32)], id: &str) -> u32 {
    table
        .iter()
        .find(|(listed, _)| *listed == id)
        .map_or(UNRANKED, |(_, order)| *order)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::accelerators::SHORTCUTS;

    #[test]
    fn margin_order_ranks_cards_first_and_darlings_last() {
        let rank = |id| order_of(MARGIN_ORDER, id);
        assert!(rank("cards") < rank("placeholders"));
        assert!(rank("placeholders") < rank("darlings"));
        assert!(rank("darlings") < UNRANKED);
    }

    #[test]
    fn unknown_empty_or_differently_cased_ids_are_unranked() {
        assert_eq!(order_of(MARGIN_ORDER, "zzz"), UNRANKED);
        assert_eq!(order_of(MARGIN_ORDER, ""), UNRANKED);
        assert_eq!(order_of(MARGIN_ORDER, "Cards"), UNRANKED);
        assert!(order_of(MARGIN_ORDER, "cards") < UNRANKED);
    }

    #[test]
    fn view_order_starts_with_the_manuscript_and_strictly_increases() {
        assert_eq!(VIEW_ORDER[0], ("manuscript", 0));
        assert!(VIEW_ORDER.windows(2).all(|pair| pair[0].1 < pair[1].1));
    }

    #[test]
    fn main_menu_is_ordered_unique_and_titles_only_its_choices_and_submenus() {
        let ids: Vec<_> = MAIN_MENU.iter().map(|slot| slot.id).collect();
        assert_eq!(
            ids,
            ["page", "layout", "view", "format", "chapter", "output", "app"]
        );
        assert!(MAIN_MENU
            .windows(2)
            .all(|pair| pair[0].order < pair[1].order));
        let titled: Vec<_> = MAIN_MENU
            .iter()
            .filter(|slot| slot.heading.is_some())
            .map(|slot| slot.id)
            .collect();
        assert_eq!(titled, ["page", "layout", "format", "chapter"]);
    }

    #[test]
    fn row_menu_is_ordered_edit_order_export_darlings() {
        let ids: Vec<_> = ROW_MENU.iter().map(|slot| slot.id).collect();
        assert_eq!(ids, ["edit", "order", "export", "darlings"]);
        assert!(ROW_MENU
            .windows(2)
            .all(|pair| pair[0].order < pair[1].order));
    }

    #[test]
    fn preferences_pages_are_ordered_general_page_features_shortcuts() {
        let rank = |id| order_of(PREFERENCES_ORDER, id);
        assert!(rank("general") < rank("page"));
        assert!(rank("page") < rank("features"));
        assert!(rank("features") < rank("shortcuts"));
        assert!(rank("shortcuts") < UNRANKED);
    }

    #[test]
    fn view_accelerators_are_nine_distinct_and_unused_by_the_shortcut_table() {
        let expected: Vec<String> = (1..=9).map(|n| format!("<Primary>{n}")).collect();
        assert_eq!(VIEW_ACCELERATORS, expected.as_slice());
        let used = SHORTCUTS.iter().flat_map(|entry| entry.accelerators.iter());
        for accelerator in used {
            assert!(
                !VIEW_ACCELERATORS.contains(accelerator),
                "{accelerator} is taken by the shortcut table"
            );
        }
    }
}
