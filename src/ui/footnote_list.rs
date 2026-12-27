//! The footnotes under the last line of each chapter, on the continuous page
//! (NOT-03): widgets over the paper, never part of the text.
//!
//! The paper under a chapter makes room for its list with
//! [`ManuscriptView::set_end_spaces`]. This module knows widgets and places; which
//! footnotes there are is the business of its owner.

use std::cell::{Cell, RefCell};

use gettextrs::gettext;
use gtk::pango;
use gtk::prelude::*;
use stesura_core::manuscript::{FootnoteWords, Mark};

use super::footnote_marks::{target, EDIT_ACTION};
use super::manuscript_view::{EndSpace, ManuscriptView};
use super::page_theme::{
    NOTE_BELOW_EM, NOTE_GAP_EM, NOTE_INDENT_EM, NOTE_NUMBER_EM, NOTE_RULE_GAP_EM, NOTE_RULE_WIDTH,
};

/// Where a list is parked while its place is not measured, far above the text.
/// GTK cannot take an overlay child out of a text view (see `chapter_heads`).
const PARKED: (i32, i32) = (0, -10_000);

/// The footnotes of one chapter, each as its number and its words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ChapterNotes {
    /// The chapter by its place in the book.
    pub(super) chapter: usize,
    pub(super) notes: Vec<(usize, FootnoteWords)>,
}

/// What Pango needs to show `words` with their marks.
pub(super) fn word_attributes(words: &FootnoteWords) -> pango::AttrList {
    let list = pango::AttrList::new();
    let mut at = 0;
    for run in &words.0 {
        let end = at + run.text.len();
        for mark in &run.marks {
            let mut look: pango::Attribute = match mark {
                Mark::Emphasis => pango::AttrInt::new_style(pango::Style::Italic).into(),
                Mark::Strong => pango::AttrInt::new_weight(pango::Weight::Bold).into(),
                Mark::Underline => pango::AttrInt::new_underline(pango::Underline::Single).into(),
                Mark::Strike => pango::AttrInt::new_strikethrough(true).into(),
            };
            look.set_start_index(u32::try_from(at).unwrap_or(u32::MAX));
            look.set_end_index(u32::try_from(end).unwrap_or(u32::MAX));
            list.insert(look);
        }
        at = end;
    }
    list
}

/// One footnote of a list: its number, then its words. A click opens it.
struct Row {
    button: gtk::Button,
    number: gtk::Label,
    words: gtk::Label,
}

impl Row {
    fn new() -> Self {
        let number = gtk::Label::builder().xalign(1.0).yalign(0.0).build();
        number.add_css_class("page-ornament");
        let words = gtk::Label::builder()
            .xalign(0.0)
            .yalign(0.0)
            .hexpand(true)
            .wrap(true)
            .wrap_mode(pango::WrapMode::WordChar)
            .build();
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        line.append(&number);
        line.append(&words);
        // The keys reach the number in the text: a Tab through every list of the
        // book would never come to the end.
        let button = gtk::Button::builder()
            .child(&line)
            .focusable(false)
            .action_name(EDIT_ACTION)
            .action_target(&target(0))
            .build();
        button.add_css_class("page-footnote-row");
        Self {
            button,
            number,
            words,
        }
    }

    fn show(&self, number: usize, words: &FootnoteWords) {
        let text = words.text();
        self.number.set_label(&number.to_string());
        self.words.set_label(&text);
        self.words.set_attributes(Some(&word_attributes(words)));
        self.button.set_action_target_value(Some(&target(number)));
        let name = gettext("Footnote {number}: {note}")
            .replace("{number}", &number.to_string())
            .replace("{note}", &text);
        self.button
            .update_property(&[gtk::accessible::Property::Label(&name)]);
        self.button.set_visible(true);
    }
}

/// The list of one chapter. It is used again for another one.
struct List {
    root: gtk::Box,
    rule: gtk::Box,
    rows: Vec<Row>,
    /// The place last given to the view, to move it only on change.
    at: Cell<(i32, i32)>,
}

impl List {
    fn new() -> Self {
        let rule = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        rule.add_css_class("page-footnote-rule");
        rule.set_halign(gtk::Align::Start);
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&rule);
        // The view under it has the pointer of the text.
        root.set_cursor_from_name(Some("default"));
        Self {
            root,
            rule,
            rows: Vec::new(),
            at: Cell::new(PARKED),
        }
    }

    fn show(&mut self, notes: &[(usize, FootnoteWords)]) {
        while self.rows.len() < notes.len() {
            let row = Row::new();
            self.root.append(&row.button);
            self.rows.push(row);
        }
        for (row, (number, words)) in self.rows.iter().zip(notes) {
            row.show(*number, words);
        }
        for spare in &self.rows[notes.len()..] {
            spare.button.set_visible(false);
        }
        self.root.set_visible(!notes.is_empty());
    }

    /// Gives the list the sizes for a body of `em` pixels and a column `width` wide,
    /// and answers its height.
    fn measure(&self, width: i32, em: f64) -> i32 {
        let pixels = |ems: f64| (ems * em).round() as i32;
        self.rule
            .set_width_request((f64::from(width) * NOTE_RULE_WIDTH).round() as i32);
        self.rule.set_margin_bottom(pixels(NOTE_RULE_GAP_EM));
        for row in &self.rows {
            row.number.set_width_request(pixels(NOTE_NUMBER_EM));
            row.words
                .set_margin_start(pixels(NOTE_INDENT_EM - NOTE_NUMBER_EM));
            row.button.set_margin_bottom(pixels(NOTE_BELOW_EM));
        }
        self.root.set_width_request(width);
        self.root.measure(gtk::Orientation::Vertical, width).0
    }

    fn move_to(&self, view: &ManuscriptView, at: (i32, i32)) -> bool {
        if self.at.replace(at) == at {
            return false;
        }
        view.move_overlay(&self.root, at.0, at.1);
        true
    }
}

/// The lists of one manuscript view.
pub(super) struct FootnoteList {
    view: ManuscriptView,
    chapters: RefCell<Vec<ChapterNotes>>,
    /// One for each chapter with footnotes, and the hidden ones that wait after them.
    lists: RefCell<Vec<List>>,
}

impl FootnoteList {
    pub(super) fn new(view: &ManuscriptView) -> Self {
        Self {
            view: view.clone(),
            chapters: RefCell::default(),
            lists: RefCell::default(),
        }
    }

    /// Shows `chapters`, in book order, and puts them in place.
    pub(super) fn show(&self, chapters: Vec<ChapterNotes>) {
        if *self.chapters.borrow() == chapters {
            return;
        }
        {
            let mut lists = self.lists.borrow_mut();
            let shown = self.chapters.borrow();
            while lists.len() < chapters.len() {
                let list = List::new();
                self.view.add_overlay(&list.root, PARKED.0, PARKED.1);
                lists.push(list);
            }
            for (index, list) in lists.iter_mut().enumerate() {
                match chapters.get(index) {
                    Some(own) if shown.get(index).map(|old| &old.notes) == Some(&own.notes) => {}
                    Some(own) => list.show(&own.notes),
                    None => {
                        list.show(&[]);
                        list.move_to(&self.view, PARKED);
                    }
                }
            }
        }
        self.chapters.replace(chapters);
        self.place();
    }

    /// Makes room for every list and puts those of the chapters on screen in place.
    /// Runs again when the paper has made the room.
    pub(super) fn place(&self) {
        let view = &self.view;
        let width = view.width() - view.left_margin() - view.right_margin();
        if width <= 0 {
            return;
        }
        let em = view.theme().body_px * view.scale();
        let gap = (NOTE_GAP_EM * em).round() as i32;
        let on_screen = view.visible_chapters();
        let chapters = self.chapters.borrow().clone();
        let mut spaces = vec![0; chapters.last().map_or(0, |last| last.chapter + 1)];
        let mut moved = false;
        for (own, list) in chapters.iter().zip(self.lists.borrow().iter()) {
            let space = gap + list.measure(width, em);
            spaces[own.chapter] = space;
            // Under the text and what else stands there: the room of the footnotes
            // is the last of the chapter.
            let place = on_screen
                .contains(&own.chapter)
                .then(|| view.chapter_extents(own.chapter))
                .flatten()
                .map(|(_, last)| {
                    let under = last.bottom.round() as i32
                        - view.end_space_of(EndSpace::Footnotes, own.chapter);
                    (view.left_margin(), under + gap)
                });
            moved |= list.move_to(view, place.unwrap_or(PARKED));
        }
        view.set_end_spaces(EndSpace::Footnotes, spaces);
        // The view allocates a moved child only when it lays out again.
        if moved {
            view.queue_resize();
        }
    }

    /// The rows of each chapter as their buttons, for the smoke.
    pub(super) fn rows(&self) -> Vec<Vec<gtk::Button>> {
        let chapters = self.chapters.borrow();
        let lists = self.lists.borrow();
        let own = chapters.iter().zip(lists.iter());
        own.map(|(own, list)| {
            let rows = list.rows.iter().take(own.notes.len());
            rows.map(|row| row.button.clone()).collect()
        })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::manuscript::FootnoteRun;

    #[test]
    fn the_marks_cover_the_bytes_of_their_run() {
        let run = |text: &str, marks: &[Mark]| FootnoteRun {
            text: text.into(),
            marks: marks.to_vec(),
        };
        let words = FootnoteWords(vec![
            run("è ", &[]),
            run("già", &[Mark::Emphasis, Mark::Strong]),
            run(" ", &[]),
        ]);
        let list = word_attributes(&words);
        let ranges: Vec<_> = list
            .attributes()
            .iter()
            .map(|look| (look.start_index(), look.end_index()))
            .collect();
        assert_eq!(ranges, [(3, 7), (3, 7)]);
    }
}
