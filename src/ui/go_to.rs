//! Go to popover: a search entry over the list of chapter titles.
//!
//! The popover takes chapters as plain `(Uuid, String)` values and reports the
//! chosen id through a callback; it reads no other module. Wiring the
//! `win.go-to` action is done by the window.
#![allow(dead_code)] // The window wires it in the Go to action task (TASK-37).

use gettextrs::gettext;
use gtk::glib;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use uuid::Uuid;

/// First and last code point of the Unicode block of combining diacritical
/// marks, dropped after canonical decomposition to fold accents.
const COMBINING_MARKS: std::ops::RangeInclusive<char> = '\u{300}'..='\u{36f}';

/// One chapter that matches the typed query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Match {
    /// The chapter the row jumps to.
    pub(crate) id: Uuid,
    /// The text shown in the row; the translated "Untitled chapter" when the
    /// chapter has no title.
    pub(crate) title: String,
}

/// Case folds `text` and removes its accents, so "\u{c8}migrazione" and
/// "emigrazione" compare equal.
fn fold(text: &str) -> String {
    let decomposed = glib::normalize(glib::casefold(text), glib::NormalizeMode::Default);
    decomposed
        .chars()
        .filter(|c| !COMBINING_MARKS.contains(c))
        .collect()
}

/// The chapters whose title contains `query`, ignoring case and accents.
///
/// Titles that start with the query come first, then the others; each group
/// keeps the order of `chapters`. An empty query matches every chapter. A
/// chapter with an empty title is matched, and shown, as the translated
/// "Untitled chapter".
pub(crate) fn match_titles(query: &str, chapters: &[(Uuid, String)]) -> Vec<Match> {
    let needle = fold(query.trim());
    let mut prefix_matches = Vec::new();
    let mut other_matches = Vec::new();
    // Walk the chapters once in book order, sorting each hit into the
    // prefix or the substring group so both groups stay stable.
    for (id, title) in chapters {
        let shown = if title.is_empty() {
            gettext("Untitled chapter")
        } else {
            title.clone()
        };
        let folded = fold(&shown);
        let hit = Match {
            id: *id,
            title: shown,
        };
        if folded.starts_with(&needle) {
            prefix_matches.push(hit);
        } else if folded.contains(&needle) {
            other_matches.push(hit);
        }
    }
    prefix_matches.extend(other_matches);
    prefix_matches
}

/// The popover. Cloning shares the same widgets and state.
#[derive(Clone)]
pub(crate) struct GoToPopover {
    popover: gtk::Popover,
    entry: gtk::SearchEntry,
    list: gtk::ListBox,
    pages: gtk::Stack,
    chapters: Rc<RefCell<Vec<(Uuid, String)>>>,
    shown: Rc<RefCell<Vec<Uuid>>>,
}

impl GoToPopover {
    /// Builds the popover. `on_chosen` receives the id of the chapter the user
    /// picked with Enter or a click; the popover has closed by then.
    pub(crate) fn new(on_chosen: impl Fn(Uuid) + 'static) -> Self {
        let entry = gtk::SearchEntry::builder()
            .placeholder_text(gettext("Go to chapter"))
            .build();
        entry.update_property(&[gtk::accessible::Property::Label(&gettext("Go to chapter"))]);

        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::Browse)
            .activate_on_single_click(true)
            .build();
        list.add_css_class("navigation-sidebar");
        list.update_property(&[gtk::accessible::Property::Label(&gettext(
            "Matching chapters",
        ))]);
        let scrolled = gtk::ScrolledWindow::builder()
            .child(&list)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(320)
            .build();

        let no_match = gtk::Label::builder()
            .label(gettext("No chapter matches"))
            .wrap(true)
            .margin_top(12)
            .margin_bottom(12)
            .build();
        no_match.add_css_class("dim-label");

        let pages = gtk::Stack::new();
        pages.add_named(&scrolled, Some("list"));
        pages.add_named(&no_match, Some("no-match"));

        let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
        content.set_width_request(280);
        content.append(&entry);
        content.append(&pages);
        let popover = gtk::Popover::builder().child(&content).build();

        let this = Self {
            popover,
            entry,
            list,
            pages,
            chapters: Rc::new(RefCell::new(Vec::new())),
            shown: Rc::new(RefCell::new(Vec::new())),
        };
        let on_chosen = Rc::new(on_chosen);

        this.entry.connect_search_changed({
            let this = this.clone();
            move |_| this.refresh()
        });
        // Enter in the entry jumps to the selected row, else to the first one.
        this.entry.connect_activate({
            let this = this.clone();
            let on_chosen = on_chosen.clone();
            move |_| {
                let index = this.list.selected_row().map_or(0, |row| row.index());
                let chosen = this.shown.borrow().get(index as usize).copied();
                if let Some(id) = chosen {
                    this.popover.popdown();
                    on_chosen(id);
                }
            }
        });
        this.list.connect_row_activated({
            let this = this.clone();
            move |_, row| {
                let chosen = this.shown.borrow().get(row.index() as usize).copied();
                if let Some(id) = chosen {
                    this.popover.popdown();
                    on_chosen(id);
                }
            }
        });
        // Arrow keys in the entry move the selection without leaving it.
        this.entry.connect_next_match({
            let this = this.clone();
            move |_| this.move_selection(1)
        });
        this.entry.connect_previous_match({
            let this = this.clone();
            move |_| this.move_selection(-1)
        });
        // The entry's own Esc handling clears the text; a second Esc, or Esc
        // on an empty entry, closes the popover, which returns focus to its
        // parent widget.
        this.entry.connect_stop_search({
            let popover = this.popover.clone();
            move |_| popover.popdown()
        });
        this.popover.connect_show({
            let this = this.clone();
            move |_| {
                this.entry.set_text("");
                this.refresh();
                this.entry.grab_focus();
            }
        });
        this
    }

    /// The popover to parent under the header centre with `set_parent` or a
    /// `MenuButton`.
    pub(crate) fn popover(&self) -> &gtk::Popover {
        &self.popover
    }

    /// Replaces the chapters offered, in book order, and refreshes the list.
    pub(crate) fn set_chapters(&self, chapters: Vec<(Uuid, String)>) {
        *self.chapters.borrow_mut() = chapters;
        self.refresh();
    }

    /// Opens the popover with an empty query and the entry focused.
    pub(crate) fn popup(&self) {
        self.popover.popup();
    }

    fn refresh(&self) {
        let found = match_titles(&self.entry.text(), &self.chapters.borrow());
        self.list.remove_all();
        let mut ids = Vec::with_capacity(found.len());
        for hit in &found {
            let label = gtk::Label::builder()
                .label(&hit.title)
                .xalign(0.0)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build();
            self.list.append(&label);
            ids.push(hit.id);
        }
        let page = if ids.is_empty() { "no-match" } else { "list" };
        *self.shown.borrow_mut() = ids;
        self.pages.set_visible_child_name(page);
        if let Some(first) = self.list.row_at_index(0) {
            self.list.select_row(Some(&first));
        }
    }

    fn move_selection(&self, step: i32) {
        let last = self.shown.borrow().len() as i32 - 1;
        let current = self.list.selected_row().map_or(0, |row| row.index());
        let target = (current + step).clamp(0, last.max(0));
        if let Some(row) = self.list.row_at_index(target) {
            self.list.select_row(Some(&row));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chapters(titles: &[&str]) -> Vec<(Uuid, String)> {
        titles
            .iter()
            .map(|title| (Uuid::new_v4(), (*title).to_owned()))
            .collect()
    }

    fn titles_of(found: &[Match], source: &[(Uuid, String)]) -> Vec<String> {
        found
            .iter()
            .map(|m| source.iter().find(|(id, _)| *id == m.id).unwrap().1.clone())
            .collect()
    }

    #[test]
    fn accent_and_case_insensitive_substring() {
        let source = chapters(&["Arrival", "\u{c8}migrazione", "Middle"]);
        let found = match_titles("em", &source);
        assert_eq!(titles_of(&found, &source), ["\u{c8}migrazione"]);
    }

    #[test]
    fn empty_query_returns_all_in_order() {
        let source = chapters(&["Arrival", "\u{c8}migrazione", "Middle"]);
        let found = match_titles("", &source);
        assert_eq!(
            titles_of(&found, &source),
            ["Arrival", "\u{c8}migrazione", "Middle"]
        );
    }

    #[test]
    fn no_match_returns_empty() {
        let source = chapters(&["Arrival", "\u{c8}migrazione", "Middle"]);
        assert!(match_titles("zzz", &source).is_empty());
    }

    #[test]
    fn untitled_chapter_matches_its_translated_label() {
        let source = chapters(&["Arrival", ""]);
        let found = match_titles("untitled", &source);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, source[1].0);
        assert_eq!(found[0].title, "Untitled chapter");
    }

    #[test]
    fn prefix_matches_rank_before_substring_matches() {
        let source = chapters(&["Bathe", "Theme", "Other", "Them"]);
        let found = match_titles("the", &source);
        assert_eq!(
            titles_of(&found, &source),
            ["Theme", "Them", "Bathe", "Other"]
        );
    }
}
