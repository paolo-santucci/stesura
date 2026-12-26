//! The spelling underlines of the page (LNG-03, `mark.spelling` of the bible).
//!
//! A misspelled word carries a text tag and nothing else: the tag is never part
//! of the session, the history or the saved text.
//!
//! The text is checked one buffer line, which is one paragraph, at a time, on an
//! idle and for at most [`SLICE`] in a row, so that a long book never holds a
//! key press back. What is still to check is one range between two marks:
//! turning the check on puts the whole book in it, and every change of the text
//! the lines it touched. The word being typed is not underlined until the caret
//! leaves it.

use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use gtk::glib;
use gtk::prelude::*;
use stesura_core::spelling::Speller;

use super::book_editor::BookEditor;
use super::format_tags::{KEPT_INLINE, SPELLING};

/// How long one idle may check before it lets the main loop run.
const SLICE: Duration = Duration::from_millis(5);

/// A word of the page, in buffer offsets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PageWord {
    pub(super) range: Range<i32>,
    pub(super) text: String,
}

/// The spelling check of the page of one open book.
pub(super) struct PageSpelling {
    editor: Weak<BookEditor>,
    buffer: gtk::TextBuffer,
    tag: gtk::TextTag,
    kept: gtk::TextTag,
    /// `Some` exactly while the check is on.
    speller: RefCell<Option<Speller>>,
    /// The ends of the text still to check, meaningful while `queued`.
    from: gtk::TextMark,
    to: gtk::TextMark,
    /// An idle is there to check that text.
    queued: Cell<bool>,
    /// The author changed the text and the caret has not left the word yet.
    typing: Cell<bool>,
    /// The place of the word left without its underline because it is being
    /// typed, while there is one.
    held: RefCell<Option<gtk::TextMark>>,
}

/// The offset of `iter` in the text of its line.
fn line_offset(iter: &gtk::TextIter) -> usize {
    usize::try_from(iter.line_offset()).unwrap_or(0)
}

/// The start of the line of `iter`, and the text of that line. An embedded
/// widget is one character of it, so the offsets are those of the buffer.
fn line_text(iter: &gtk::TextIter) -> (gtk::TextIter, String) {
    let mut start = *iter;
    start.set_line_offset(0);
    let mut end = start;
    if !end.ends_line() {
        end.forward_to_line_end();
    }
    let text = start.buffer().slice(&start, &end, true).into();
    (start, text)
}

impl PageSpelling {
    /// Connects the check to the page of `editor`. It is off.
    ///
    /// # Panics
    /// When the buffer does not have the tag table of `format_tags`.
    pub(super) fn connect(editor: &Rc<BookEditor>) -> Rc<Self> {
        let buffer = editor.view().buffer();
        let tag = |name| {
            let tag = buffer.tag_table().lookup(name);
            tag.expect("the page has the tags of format_tags")
        };
        let start = buffer.start_iter();
        let this = Rc::new(Self {
            editor: Rc::downgrade(editor),
            tag: tag(SPELLING),
            kept: tag(KEPT_INLINE),
            speller: RefCell::new(None),
            from: buffer.create_mark(None, &start, true),
            to: buffer.create_mark(None, &start, false),
            queued: Cell::new(false),
            typing: Cell::new(false),
            held: RefCell::new(None),
            buffer: buffer.clone(),
        });
        // After GTK applied a change; a change the session refused never gets
        // here. The first argument after the buffer is the end of what came in,
        // or the place of what went away.
        for name in ["insert-text", "insert-child-anchor", "delete-range"] {
            let weak = Rc::downgrade(&this);
            buffer.connect_local(name, true, move |values| {
                let end = values.get(1).and_then(|at| at.get::<gtk::TextIter>().ok());
                let length = match name {
                    "insert-text" => values
                        .get(2)
                        .and_then(|text| text.get::<&str>().ok())
                        .map_or(0, |text| text.chars().count()),
                    _ => 0,
                };
                if let (Some(this), Some(end)) = (weak.upgrade(), end) {
                    this.text_changed(&end, i32::try_from(length).unwrap_or(i32::MAX));
                }
                None
            });
        }
        let weak = Rc::downgrade(&this);
        buffer.connect_cursor_position_notify(move |_| {
            if let Some(this) = weak.upgrade() {
                this.caret_moved();
            }
        });
        this
    }

    /// Whether the check is on.
    pub(super) fn is_on(&self) -> bool {
        self.speller.borrow().is_some()
    }

    /// Whether some text is still to check, for the smoke.
    pub(super) fn is_checking(&self) -> bool {
        self.queued.get()
    }

    /// Turns the check on, or goes on with another dictionary.
    pub(super) fn start(self: &Rc<Self>, speller: Speller) {
        self.speller.replace(Some(speller));
        self.check_everything();
    }

    /// Turns the check off and takes every underline away.
    pub(super) fn stop(&self) {
        self.speller.replace(None);
        self.held
            .take()
            .inspect(|mark| self.buffer.delete_mark(mark));
        let (start, end) = self.buffer.bounds();
        self.buffer.remove_tag(&self.tag, &start, &end);
    }

    /// Checks again with these personal words. Does nothing while off.
    pub(super) fn set_personal_words(self: &Rc<Self>, words: impl IntoIterator<Item = String>) {
        if let Some(speller) = self.speller.borrow_mut().as_mut() {
            speller.set_personal_words(words);
        }
        self.check_everything();
    }

    /// The misspelled word at `offset`, one of its ends included.
    pub(super) fn misspelling_at(&self, offset: i32) -> Option<PageWord> {
        let speller = self.speller.borrow();
        let at = self.buffer.iter_at_offset(offset);
        let (start, text) = line_text(&at);
        let place = line_offset(&at);
        let found = self
            .misspellings(speller.as_ref()?, &start, &text)
            .into_iter()
            .find(|word| word.start <= place && place <= word.end)?;
        Some(PageWord {
            text: text.chars().skip(found.start).take(found.len()).collect(),
            range: self.place(&start, found.start).offset()..self.place(&start, found.end).offset(),
        })
    }

    /// The personal word that makes the word at `offset` right.
    pub(super) fn personal_word_at(&self, offset: i32) -> Option<String> {
        let at = self.buffer.iter_at_offset(offset);
        let (_, text) = line_text(&at);
        let speller = self.speller.borrow();
        let word = speller.as_ref()?.personal_word_at(&text, line_offset(&at));
        word.map(str::to_owned)
    }

    /// What the author may have meant by `word`; nothing while off.
    pub(super) fn suggestions(&self, word: &str) -> Vec<String> {
        let speller = self.speller.borrow();
        let speller = speller.as_ref();
        speller.map_or_else(Vec::new, |speller| speller.suggestions(word))
    }

    /// The place `offset` characters into the line that starts at `start`.
    fn place(&self, start: &gtk::TextIter, offset: usize) -> gtk::TextIter {
        let offset = i32::try_from(offset).unwrap_or(i32::MAX);
        self.buffer
            .iter_at_offset(start.offset().saturating_add(offset))
    }

    /// The misspelled words of the line `text` at `start`, but for the text the
    /// book only keeps and the author cannot edit.
    fn misspellings(
        &self,
        speller: &Speller,
        start: &gtk::TextIter,
        text: &str,
    ) -> Vec<Range<usize>> {
        let mut words = speller.misspellings(text);
        words.retain(|word| !self.place(start, word.start).has_tag(&self.kept));
        words
    }

    fn check_everything(self: &Rc<Self>) {
        let (start, end) = self.buffer.bounds();
        self.queue(&start, &end);
    }

    /// Puts the lines from `start` to `end` among those to check.
    fn queue(self: &Rc<Self>, start: &gtk::TextIter, end: &gtk::TextIter) {
        if !self.is_on() {
            return;
        }
        if !self.queued.replace(true) {
            self.buffer.move_mark(&self.from, start);
            self.buffer.move_mark(&self.to, end);
            let weak = Rc::downgrade(self);
            glib::idle_add_local(move || match weak.upgrade() {
                Some(this) => this.check_slice(),
                None => glib::ControlFlow::Break,
            });
            return;
        }
        if *start < self.buffer.iter_at_mark(&self.from) {
            self.buffer.move_mark(&self.from, start);
        }
        if *end > self.buffer.iter_at_mark(&self.to) {
            self.buffer.move_mark(&self.to, end);
        }
    }

    /// Checks lines until none is left or [`SLICE`] has passed.
    fn check_slice(&self) -> glib::ControlFlow {
        let started = Instant::now();
        let speller = self.speller.borrow();
        let Some(speller) = speller.as_ref() else {
            self.queued.set(false);
            return glib::ControlFlow::Break;
        };
        // One line at a time, from the first to the one the range ends in.
        while started.elapsed() < SLICE {
            let mut line = self.buffer.iter_at_mark(&self.from);
            self.check_line(speller, &line);
            if !line.forward_line() || line > self.buffer.iter_at_mark(&self.to) {
                self.queued.set(false);
                return glib::ControlFlow::Break;
            }
            self.buffer.move_mark(&self.from, &line);
        }
        glib::ControlFlow::Continue
    }

    /// Puts the underlines of the line of `at` where they belong.
    fn check_line(&self, speller: &Speller, at: &gtk::TextIter) {
        let (start, text) = line_text(at);
        let mut end = start;
        if !end.ends_line() {
            end.forward_to_line_end();
        }
        self.buffer.remove_tag(&self.tag, &start, &end);
        let caret = self.buffer.iter_at_mark(&self.buffer.get_insert());
        let caret_here = (start..=end).contains(&caret);
        let mut held = None;
        for word in self.misspellings(speller, &start, &text) {
            let from = self.place(&start, word.start);
            let to = self.place(&start, word.end);
            if caret_here && self.typing.get() && (from..=to).contains(&caret) {
                held = Some(from);
                continue;
            }
            self.buffer.apply_tag(&self.tag, &from, &to);
        }
        if !caret_here {
            return;
        }
        self.typing.set(held.is_some());
        let held = held.map(|from| self.buffer.create_mark(None, &from, true));
        if let Some(old) = self.held.replace(held) {
            self.buffer.delete_mark(&old);
        }
    }

    /// `length` characters came in before `end`, or some went away there.
    fn text_changed(self: &Rc<Self>, end: &gtk::TextIter, length: i32) {
        if !self.is_on() {
            return;
        }
        // The page also writes the text itself, to show Undo and the commands.
        let written = self
            .editor
            .upgrade()
            .is_some_and(|editor| editor.applying().get());
        self.typing.set(!written);
        let start = self.buffer.iter_at_offset(end.offset() - length);
        self.queue(&start, end);
    }

    /// Checks the word being typed again: the caret may have left it.
    fn caret_moved(self: &Rc<Self>) {
        let Some(mark) = self.held.take() else {
            return;
        };
        let word = self.buffer.iter_at_mark(&mark);
        self.buffer.delete_mark(&mark);
        self.queue(&word, &word);
    }
}
