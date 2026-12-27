//! Footnotes: the popover a footnote is written in (NOT-03, bible 6.7). An optional
//! module, off by default.
//!
//! The module offers the widget and nothing else. The shell has the commands, because
//! they write the book, and shows the footnotes of a book whether or not this is on.
//! The words can carry the marks of the text; the keys are those of the text too,
//! and reach the popover through [`FootnoteEditor::take`].

use std::rc::Rc;

use gettextrs::gettext;
use gtk::prelude::*;
use gtk::{gdk, pango};
use stesura_core::manuscript::{FootnoteRun, FootnoteWords, Mark};

use super::edit_actions::EditAction;
use super::feature_modules::ModuleUi;
use super::footnote_face::{Answer, Done, FootnoteEditor, FootnoteItem};
use super::hosts::{BookHosts, HostError, HostItem, Owner};
use super::note_popover::{self, NotePopover};
use super::page_area::PageArea;

/// The registry id of the feature and the owner of what it registers.
const FEATURE_ID: &str = "footnotes";

/// The entry of this module in `MODULES`.
pub(super) const UI: ModuleUi = ModuleUi {
    feature_id: FEATURE_ID,
    install,
};

fn install(hosts: &BookHosts) -> Result<(), HostError> {
    hosts.register(
        "footnote",
        HostItem::Footnote(FootnoteItem {
            id: "footnote-popover",
            owner: Owner::Feature(FEATURE_ID),
            order: 0,
            build: |area| Rc::new(FootnotePopover::new(area)),
        }),
    )
}

/// The marks and the names of their tags in the popover.
const TAGS: [(Mark, &str); 4] = [
    (Mark::Strong, "strong"),
    (Mark::Emphasis, "emphasis"),
    (Mark::Underline, "underline"),
    (Mark::Strike, "strike"),
];

struct FootnotePopover {
    popover: Rc<NotePopover>,
}

impl FootnotePopover {
    fn new(area: &PageArea) -> Self {
        let popover = NotePopover::new(area, Some(&gettext("Move to Darlings")));
        let text = popover.parts().1;
        text.set_widget_name("footnote-popover");
        let buffer = text.buffer();
        for (mark, name) in TAGS {
            let tag = gtk::TextTag::builder().name(name).build();
            match mark {
                Mark::Strong => tag.set_weight(700),
                Mark::Emphasis => tag.set_style(pango::Style::Italic),
                Mark::Underline => tag.set_underline(pango::Underline::Single),
                Mark::Strike => tag.set_strikethrough(true),
            }
            buffer.tag_table().add(&tag);
        }
        Self { popover }
    }
}

impl Drop for FootnotePopover {
    /// The module can be turned off while the book is open.
    fn drop(&mut self) {
        self.popover.remove();
    }
}

impl FootnoteEditor for FootnotePopover {
    fn open(&self, place: &gdk::Rectangle, number: usize, words: &FootnoteWords, done: Done) {
        let label = gettext("Footnote {number}").replace("{number}", &number.to_string());
        let buffer = self.popover.parts().1.buffer();
        let written = buffer.clone();
        self.popover
            .open(place, &label, &words.text(), move |answer| {
                done(match answer {
                    note_popover::Answer::Text(_) => Answer::Words(words_of(&written)),
                    note_popover::Answer::Button => Answer::Remove,
                });
            });
        mark_words(&buffer, words);
    }

    fn point_to(&self, place: &gdk::Rectangle) {
        self.popover.point_to(place);
    }

    fn take(&self, action: EditAction) -> bool {
        let (popover, text, _) = self.popover.parts();
        if !popover.is_visible() {
            return false;
        }
        let buffer = text.buffer();
        match action {
            EditAction::Undo => buffer.undo(),
            EditAction::Redo => buffer.redo(),
            EditAction::Bold => toggle(&buffer, Mark::Strong),
            EditAction::Italic => toggle(&buffer, Mark::Emphasis),
            EditAction::Underline => toggle(&buffer, Mark::Underline),
            EditAction::Strike => toggle(&buffer, Mark::Strike),
            // The looks of a paragraph: a footnote is part of one.
            EditAction::Flush | EditAction::Poetry | EditAction::BodyParagraph => {}
        }
        true
    }

    fn parts(&self) -> (gtk::Popover, gtk::TextView, gtk::Button) {
        let (popover, text, button) = self.popover.parts();
        (popover.clone(), text.clone(), button.clone())
    }
}

fn tag(buffer: &gtk::TextBuffer, mark: Mark) -> gtk::TextTag {
    let (_, name) = TAGS[TAGS.iter().position(|own| own.0 == mark).unwrap_or(0)];
    let tag = buffer.tag_table().lookup(name);
    tag.expect("a new popover has a tag for each mark")
}

/// Gives the text of `buffer`, which is that of `words`, their marks.
fn mark_words(buffer: &gtk::TextBuffer, words: &FootnoteWords) {
    let mut at = 0;
    for run in &words.0 {
        let end = at + i32::try_from(run.text.chars().count()).unwrap_or(0);
        for mark in &run.marks {
            let (from, to) = (buffer.iter_at_offset(at), buffer.iter_at_offset(end));
            buffer.apply_tag(&tag(buffer, *mark), &from, &to);
        }
        at = end;
    }
}

/// The words of `buffer`, one run for each stretch with the same marks.
fn words_of(buffer: &gtk::TextBuffer) -> FootnoteWords {
    let mut runs = Vec::new();
    let mut from = buffer.start_iter();
    // From one change of the tags to the next.
    while !from.is_end() {
        let mut to = from;
        to.forward_to_tag_toggle(None::<&gtk::TextTag>);
        let marks = TAGS.iter().map(|(mark, _)| *mark);
        runs.push(FootnoteRun {
            text: buffer.slice(&from, &to, true).into(),
            marks: marks
                .filter(|mark| from.has_tag(&tag(buffer, *mark)))
                .collect(),
        });
        from = to;
    }
    FootnoteWords(runs)
}

/// Gives the selection `mark`, or takes it away where all of it has it. As in the
/// text, nothing changes without a selection.
fn toggle(buffer: &gtk::TextBuffer, mark: Mark) {
    let Some((start, end)) = buffer.selection_bounds() else {
        return;
    };
    let tag = tag(buffer, mark);
    let mut covered = start;
    let has_all =
        start.has_tag(&tag) && (!covered.forward_to_tag_toggle(Some(&tag)) || covered >= end);
    if has_all {
        buffer.remove_tag(&tag, &start, &end);
    } else {
        buffer.apply_tag(&tag, &start, &end);
    }
}
