//! The menus of the kinds of page (DOC-04, bible 6.3).
//!
//! "New Chapter" in the BOOK pane has one with the other ten kinds, and "Page
//! Kind…" has all eleven with the current one checked. Both show the same groups
//! in the same order, so an author learns them once. A kind that cannot be used
//! now is left out, never shown insensitive (NAT-07).

use gettextrs::{gettext, pgettext};
use gtk::gio;
use gtk::gio::prelude::MenuModelExt;
use gtk::glib::prelude::ToVariant;
use stesura_core::page_kind::{ChapterKind, PageGroup};

/// The menu of the kinds that `offers` accepts. An item activates `action` with
/// the key of its kind; a group without an item is not there.
pub(super) fn kinds_menu(action: &str, offers: impl Fn(ChapterKind) -> bool) -> gio::Menu {
    let menu = gio::Menu::new();
    let groups = [
        (PageGroup::Story, None),
        (PageGroup::Front, Some(gettext("Front of the Book"))),
        (PageGroup::Back, Some(gettext("Back of the Book"))),
    ];
    for (group, heading) in groups {
        let section = gio::Menu::new();
        let kinds = ChapterKind::ALL.into_iter();
        for kind in kinds.filter(|kind| kind.group() == group && offers(*kind)) {
            let item = gio::MenuItem::new(Some(&label(kind)), None);
            item.set_action_and_target_value(Some(action), Some(&kind.key().to_variant()));
            section.append_item(&item);
        }
        if section.n_items() > 0 {
            menu.append_section(heading.as_deref(), &section);
        }
    }
    menu
}

/// The kind an item of the menu stands for.
pub(super) fn kind_of(target: Option<&gtk::glib::Variant>) -> Option<ChapterKind> {
    let key = target?.str()?;
    ChapterKind::ALL.into_iter().find(|kind| kind.key() == key)
}

/// The toast after the application put a new page away from the caret, where the
/// author may not see it. `None` for the kinds that go next to the caret.
pub(super) fn added(kind: ChapterKind) -> Option<String> {
    match kind {
        ChapterKind::Chapter
        | ChapterKind::UnnumberedChapter
        | ChapterKind::Part
        | ChapterKind::Screenplay => None,
        ChapterKind::Prologue => Some(gettext("Prologue added")),
        ChapterKind::Epilogue => Some(gettext("Epilogue added")),
        ChapterKind::Copyright => Some(gettext("Copyright added")),
        ChapterKind::Dedication => Some(gettext("Dedication added")),
        ChapterKind::Epigraph => Some(gettext("Epigraph added")),
        ChapterKind::Contents => Some(gettext("Contents added")),
        ChapterKind::Acknowledgments => Some(gettext("Acknowledgments added")),
        ChapterKind::AboutTheAuthor => Some(gettext("About the Author added")),
    }
}

/// The label of an item, with its access key.
fn label(kind: ChapterKind) -> String {
    match kind {
        ChapterKind::Chapter => pgettext("kind of page, in a menu", "C_hapter"),
        ChapterKind::UnnumberedChapter => {
            pgettext("kind of page, in a menu", "_Unnumbered Chapter")
        }
        ChapterKind::Part => pgettext("kind of page, in a menu", "_Part"),
        ChapterKind::Prologue => pgettext("kind of page, in a menu", "P_rologue"),
        ChapterKind::Epilogue => pgettext("kind of page, in a menu", "_Epilogue"),
        ChapterKind::Copyright => pgettext("kind of page, in a menu", "_Copyright"),
        ChapterKind::Dedication => pgettext("kind of page, in a menu", "_Dedication"),
        ChapterKind::Epigraph => pgettext("kind of page, in a menu", "Ep_igraph"),
        ChapterKind::Contents => pgettext("kind of page, in a menu", "C_ontents"),
        ChapterKind::Acknowledgments => pgettext("kind of page, in a menu", "_Acknowledgments"),
        ChapterKind::AboutTheAuthor => pgettext("kind of page, in a menu", "About the Au_thor"),
        // Not in the menu: a screenplay is made in the library.
        ChapterKind::Screenplay => super::chapter_label::kind_name(kind),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// The heading and the targets of each group.
    fn groups(menu: &gio::Menu) -> Vec<(Option<String>, Vec<String>)> {
        let text = |model: &gio::MenuModel, index, name| {
            let value = model.item_attribute_value(index, name, None)?;
            value.str().map(str::to_owned)
        };
        (0..menu.n_items())
            .map(|index| {
                let section = menu.item_link(index, "section").expect("a section");
                let keys = (0..section.n_items()).filter_map(|item| text(&section, item, "target"));
                let heading = menu.item_attribute_value(index, "label", None);
                (
                    heading.and_then(|label| label.str().map(str::to_owned)),
                    keys.collect(),
                )
            })
            .collect()
    }

    #[test]
    fn the_other_kinds_are_in_three_groups() {
        let menu = kinds_menu("win.add-page", |kind| kind != ChapterKind::Chapter);
        let found = groups(&menu);
        assert_eq!(found[0].0, None);
        assert_eq!(
            found[0].1,
            ["unnumbered-chapter", "part", "prologue", "epilogue"]
        );
        assert_eq!(found[1].0.as_deref(), Some("Front of the Book"));
        assert_eq!(
            found[1].1,
            ["copyright", "dedication", "epigraph", "contents"]
        );
        assert_eq!(found[2].0.as_deref(), Some("Back of the Book"));
        assert_eq!(found[2].1, ["acknowledgments", "about-the-author"]);
    }

    #[test]
    fn a_kind_that_does_not_apply_is_absent_and_so_is_an_empty_group() {
        let menu = kinds_menu("win.add-page", |kind| kind.group() == PageGroup::Back);
        assert_eq!(groups(&menu).len(), 1);
    }

    #[test]
    fn every_item_has_an_access_key_of_its_own() {
        let keys: HashSet<char> = ChapterKind::ALL
            .into_iter()
            .map(|kind| {
                let label = label(kind);
                let (_, after) = label.split_once('_').expect("an access key");
                after.chars().next().unwrap().to_ascii_lowercase()
            })
            .collect();
        assert_eq!(keys.len(), ChapterKind::ALL.len());
    }

    #[test]
    fn the_target_of_an_item_names_its_kind() {
        for kind in ChapterKind::ALL {
            assert_eq!(kind_of(Some(&kind.key().to_variant())), Some(kind));
        }
        assert_eq!(kind_of(Some(&"appendix".to_variant())), None);
        assert_eq!(kind_of(None), None);
    }

    #[test]
    fn a_page_placed_beside_the_caret_has_no_toast() {
        let silent: Vec<_> = ChapterKind::ALL
            .into_iter()
            .filter(|kind| added(*kind).is_none())
            .collect();
        assert_eq!(
            silent,
            [
                ChapterKind::Chapter,
                ChapterKind::UnnumberedChapter,
                ChapterKind::Part
            ]
        );
    }
}
