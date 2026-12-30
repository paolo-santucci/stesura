//! Go to popover: a search entry over the chapters and the other places of a book.
//!
//! The popover takes the pages in book order as plain values, id, role and
//! stored title, and after them the places other modules offer
//! ([`GoToPlace`]): placeholders and notes. It reports the choice through a
//! callback. Wiring the `win.go-to` action is done by the window.

use super::go_to_place::GoToPlace;
use super::{chapter_label, style};
use gettextrs::gettext;
use gtk::glib;
use gtk::pango;
use gtk::prelude::*;
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use stesura_core::page_kind::PageRole;
use uuid::Uuid;

/// First and last code point of the Unicode block of combining diacritical
/// marks, dropped after canonical decomposition to fold accents.
const COMBINING_MARKS: std::ops::RangeInclusive<char> = '\u{300}'..='\u{36f}';

/// One chapter that matches the typed query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Match {
    /// The chapter the row jumps to.
    pub(crate) id: Uuid,
    /// The number before the title; `None` for a page without a number, and for a
    /// chapter whose name says it.
    pub(crate) number: Option<usize>,
    /// The text shown in the row: the title, or the short name of a page without one.
    pub(crate) title: String,
    /// The letters of the title that match, in bytes.
    pub(crate) matched: Option<Range<usize>>,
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

/// The part of `title` that matches the folded `needle`, as bytes, for the
/// bold letters of the row. `None` when nothing is typed or nothing matches.
fn matched_part(title: &str, needle: &str) -> Option<Range<usize>> {
    if needle.is_empty() {
        return None;
    }
    // Folding changes the length of the text, so no offset of the folded title
    // is one of the title. From each letter, take letters until their folded
    // form holds the needle; the first start whose form begins with it wins.
    title.char_indices().find_map(|(start, _)| {
        let rest = &title[start..];
        rest.char_indices()
            .map(|(at, letter)| start + at + letter.len_utf8())
            .find(|end| fold(&title[start..*end]).starts_with(needle))
            .map(|end| start..end)
    })
}

/// The chapters whose title contains `query`, ignoring case and accents, and
/// the chapter whose number is `query`.
///
/// Titles that start with the query and the chapter with that number come
/// first, then the others; each group keeps the order of `chapters`. An empty
/// query matches every chapter. A chapter with an empty title is matched, and
/// shown, by its short name, such as "Chapter 3".
pub(crate) fn match_titles(query: &str, chapters: &[(Uuid, PageRole, String)]) -> Vec<Match> {
    let needle = fold(query.trim());
    let mut prefix_matches = Vec::new();
    let mut other_matches = Vec::new();
    // Walk the chapters once in book order, sorting each hit into the
    // prefix or the substring group so both groups stay stable.
    for (id, role, title) in chapters {
        let is_number =
            chapter_label::list_number(*role).is_some_and(|number| number.to_string() == needle);
        let (number, title) = chapter_label::list_columns(*role, Some(title));
        let folded = fold(&title);
        let hit = Match {
            id: *id,
            number,
            matched: matched_part(&title, &needle),
            title,
        };
        if folded.starts_with(&needle) || is_number {
            prefix_matches.push(hit);
        } else if folded.contains(&needle) {
            other_matches.push(hit);
        }
    }
    prefix_matches.extend(other_matches);
    prefix_matches
}

/// The places whose words contain `query`, ignoring case and accents, in order,
/// each with the letters that match. An empty query matches every place.
fn match_places<'a>(
    query: &str,
    places: &'a [GoToPlace],
) -> Vec<(&'a GoToPlace, Option<Range<usize>>)> {
    let needle = fold(query.trim());
    let hits = places
        .iter()
        .filter(|place| fold(&place.title).contains(&needle));
    hits.map(|place| (place, matched_part(&place.title, &needle)))
        .collect()
}

/// What the author picked.
#[derive(Clone)]
pub(crate) enum Choice {
    Chapter(Uuid),
    Place(GoToPlace),
}

/// The popover. What its widgets call holds it weakly.
pub(crate) struct GoToPopover {
    popover: gtk::Popover,
    entry: gtk::SearchEntry,
    list: gtk::ListBox,
    pages: gtk::Stack,
    chapters: RefCell<Vec<(Uuid, PageRole, String)>>,
    places: RefCell<Vec<GoToPlace>>,
    shown: RefCell<Vec<Choice>>,
}

impl GoToPopover {
    /// Builds the popover. `on_chosen` receives what the author picked with
    /// Enter or a click; the popover has closed by then.
    pub(crate) fn new(on_chosen: impl Fn(Choice) + 'static) -> Rc<Self> {
        let entry = gtk::SearchEntry::builder()
            .placeholder_text(gettext("Go to chapter or note"))
            .build();
        entry.update_property(&[gtk::accessible::Property::Label(&gettext(
            "Go to chapter or note",
        ))]);

        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::Browse)
            .activate_on_single_click(true)
            .build();
        list.add_css_class("navigation-sidebar");
        list.update_property(&[gtk::accessible::Property::Label(&gettext(
            "Matching places",
        ))]);
        let scrolled = gtk::ScrolledWindow::builder()
            .child(&list)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(320)
            .build();

        let no_match = gtk::Label::builder()
            .label(gettext("Nothing matches"))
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
        let popover = gtk::Popover::builder()
            .name("go-to")
            .child(&content)
            .build();

        let this = Rc::new(Self {
            popover,
            entry,
            list,
            pages,
            chapters: RefCell::new(Vec::new()),
            places: RefCell::new(Vec::new()),
            shown: RefCell::new(Vec::new()),
        });
        let on_chosen = Rc::new(on_chosen);

        // Not `search-changed`, which waits for a pause: Enter right after the last
        // letter would open the first place of the list for the words before.
        this.entry.connect_changed({
            let this = Rc::downgrade(&this);
            move |_| {
                if let Some(this) = this.upgrade() {
                    this.refresh();
                }
            }
        });
        // Enter in the entry jumps to the selected row, else to the first one.
        this.entry.connect_activate({
            let this = Rc::downgrade(&this);
            let on_chosen = on_chosen.clone();
            move |_| {
                let Some(this) = this.upgrade() else {
                    return;
                };
                let index = this.list.selected_row().map_or(0, |row| row.index());
                let chosen = this.shown.borrow().get(index as usize).cloned();
                if let Some(choice) = chosen {
                    this.popover.popdown();
                    on_chosen(choice);
                }
            }
        });
        this.list.connect_row_activated({
            let this = Rc::downgrade(&this);
            move |_, row| {
                let Some(this) = this.upgrade() else {
                    return;
                };
                let chosen = this.shown.borrow().get(row.index() as usize).cloned();
                if let Some(choice) = chosen {
                    this.popover.popdown();
                    on_chosen(choice);
                }
            }
        });
        // Arrow keys in the entry move the selection without leaving it.
        this.entry.connect_next_match({
            let this = Rc::downgrade(&this);
            move |_| {
                if let Some(this) = this.upgrade() {
                    this.move_selection(1);
                }
            }
        });
        this.entry.connect_previous_match({
            let this = Rc::downgrade(&this);
            move |_| {
                if let Some(this) = this.upgrade() {
                    this.move_selection(-1);
                }
            }
        });
        // The entry's own Esc handling clears the text; a second Esc, or Esc
        // on an empty entry, closes the popover, which returns focus to its
        // parent widget.
        this.entry.connect_stop_search({
            let this = Rc::downgrade(&this);
            move |_| {
                if let Some(this) = this.upgrade() {
                    this.popover.popdown();
                }
            }
        });
        this.popover.connect_show({
            let this = Rc::downgrade(&this);
            move |_| {
                let Some(this) = this.upgrade() else {
                    return;
                };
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

    /// Replaces the chapters offered, in book order, and the places listed after
    /// them, and refreshes the list.
    pub(crate) fn set_entries(
        &self,
        chapters: Vec<(Uuid, PageRole, String)>,
        places: Vec<GoToPlace>,
    ) {
        *self.chapters.borrow_mut() = chapters;
        *self.places.borrow_mut() = places;
        self.refresh();
    }

    /// Opens the popover with an empty query and the entry focused.
    pub(crate) fn popup(&self) {
        self.popover.popup();
    }

    fn refresh(&self) {
        let query = self.entry.text();
        let found = match_titles(&query, &self.chapters.borrow());
        self.list.remove_all();
        let mut shown = Vec::with_capacity(found.len());
        for hit in found {
            let figure = hit.number.map(|number| number.to_string());
            let figure = figure.unwrap_or_default();
            let words = title_label(&hit.title, hit.matched.as_ref());
            self.list.append(&line(&figure, &words));
            shown.push(Choice::Chapter(hit.id));
        }
        for (place, matched) in match_places(&query, &self.places.borrow()) {
            let detail = gtk::Label::builder()
                .label(&place.detail)
                .xalign(0.0)
                .ellipsize(pango::EllipsizeMode::End)
                .build();
            detail.add_css_class("caption");
            detail.add_css_class("dim-label");
            let words = gtk::Box::new(gtk::Orientation::Vertical, 0);
            words.append(&title_label(&place.title, matched.as_ref()));
            words.append(&detail);
            self.list.append(&line("", &words));
            shown.push(Choice::Place(place.clone()));
        }
        let page = if shown.is_empty() { "no-match" } else { "list" };
        *self.shown.borrow_mut() = shown;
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

/// The words of an entry, with the letters that match in bold.
fn title_label(title: &str, matched: Option<&Range<usize>>) -> gtk::Label {
    let label = gtk::Label::builder()
        .label(title)
        .xalign(0.0)
        .ellipsize(pango::EllipsizeMode::End)
        .build();
    if let Some(matched) = matched {
        let mut bold = pango::AttrInt::new_weight(pango::Weight::Bold);
        // An offset past u32 cannot come from a title; it would only
        // leave the letters plain.
        bold.set_start_index(u32::try_from(matched.start).unwrap_or(u32::MAX));
        bold.set_end_index(u32::try_from(matched.end).unwrap_or(u32::MAX));
        let attributes = pango::AttrList::new();
        attributes.insert(bold);
        label.set_attributes(Some(&attributes));
    }
    label
}

/// One line of the list: the number column, empty for a place, and the words.
fn line(number: &str, words: &impl IsA<gtk::Widget>) -> gtk::Box {
    let column = style::chapter_number();
    column.set_label(number);
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    line.append(&column);
    line.append(words);
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::page_kind::{page_roles, ChapterKind};

    fn pages(pages: &[(ChapterKind, &str)]) -> Vec<(Uuid, PageRole, String)> {
        let roles = page_roles(pages.iter().map(|(kind, _)| *kind), false);
        roles
            .into_iter()
            .zip(pages)
            .map(|(role, (_, title))| (Uuid::new_v4(), role, (*title).to_owned()))
            .collect()
    }

    fn chapters(titles: &[&str]) -> Vec<(Uuid, PageRole, String)> {
        let all: Vec<_> = titles.iter().map(|t| (ChapterKind::Chapter, *t)).collect();
        pages(&all)
    }

    #[test]
    fn a_page_without_a_number_is_found_by_what_it_is() {
        let source = pages(&[
            (ChapterKind::Dedication, ""),
            (ChapterKind::Part, "Harbour"),
            (ChapterKind::Chapter, "Ferry"),
        ]);
        let found = match_titles("dedic", &source);
        assert_eq!((found.len(), &*found[0].title), (1, "Dedication"));
        // The number is that of the chapter, not of the Part.
        let found = match_titles("1", &source);
        assert_eq!((found.len(), &*found[0].title), (1, "Ferry"));
    }

    fn titles_of(found: &[Match], source: &[(Uuid, PageRole, String)]) -> Vec<String> {
        found
            .iter()
            .map(|m| source.iter().find(|page| page.0 == m.id).unwrap().2.clone())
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
    fn a_chapter_without_a_title_is_found_by_its_name_and_by_its_number() {
        let source = chapters(&["Arrival", ""]);
        for query in ["chapter", "2"] {
            let found = match_titles(query, &source);
            assert_eq!(found.len(), 1, "{query}");
            assert_eq!(found[0].id, source[1].0);
            assert_eq!((found[0].number, &*found[0].title), (None, "Chapter 2"));
        }
    }

    #[test]
    fn the_matched_letters_are_found_in_the_title_as_written() {
        let part = |title: &str, needle: &str| {
            matched_part(title, needle).map(|range| title[range].to_owned())
        };
        assert_eq!(part("The Night Ferry", "ferr").as_deref(), Some("Ferr"));
        assert_eq!(part("L'\u{c8}migrazione", "em").as_deref(), Some("\u{c8}m"));
        assert_eq!(part("Stra\u{df}e", "sse").as_deref(), Some("\u{df}e"));
        assert_eq!(part("Arrival", ""), None);
        assert_eq!(part("Arrival", "zz"), None);
    }

    #[test]
    fn a_chapter_is_found_by_its_number() {
        let source = chapters(&["Arrival", "Middle", "End"]);
        let found = match_titles("2", &source);
        assert_eq!(titles_of(&found, &source), ["Middle"]);
        assert_eq!((found[0].number, &found[0].matched), (Some(2), &None));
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

    #[test]
    fn places_match_anywhere_in_their_words_and_keep_their_order() {
        let place = |title: &str| GoToPlace {
            title: title.to_owned(),
            detail: String::new(),
            open: Rc::new(|| {}),
        };
        let places = [
            place("Check the tide"),
            place("Marta"),
            place("Marea È alta"),
        ];
        let titles = |query: &str| -> Vec<String> {
            let hits = match_places(query, &places).into_iter();
            hits.map(|(place, _)| place.title.clone()).collect()
        };
        assert_eq!(titles("").len(), 3);
        assert_eq!(titles("mar"), ["Marta", "Marea È alta"]);
        assert_eq!(titles("e alta"), ["Marea È alta"]);
        assert!(titles("boat").is_empty());
    }
}
