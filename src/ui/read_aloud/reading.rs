//! One reading of the book, sentence after sentence.
//!
//! The voice gets one sentence more than the one it reads, so that there is no silence
//! between two and what the author writes further on is read as it is then. The places
//! are marks of the buffer: they stay with their words while the author writes.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

use gtk::prelude::*;
use gtk::{gio, glib};
use stesura_core::sentence::sentence_at;
use stesura_core::speech::SpeechError;
use stesura_core::storage::SpeechSettings;

use super::voice_thread::{News, Voice};
use crate::ui::format_tags::READING;
use crate::ui::hosts::page_host::PageText;

/// The sentences the voice has at once: the one it reads and the next.
const AHEAD: usize = 2;
/// Where a sentence that was out of sight comes to, as a part of the window.
const REVEAL_AT: f64 = 1.0 / 3.0;
/// The longest wait for the voice to fall silent when the book closes.
const SILENCE_LIMIT: Duration = Duration::from_millis(200);

/// Why a reading ended by itself.
pub(super) enum End {
    /// At the end of the book, or stopped from outside of Stesura.
    Done,
    NoVoice,
    Failed(SpeechError),
}

/// A sentence the voice has.
struct Sentence {
    start: gtk::TextMark,
    end: gtk::TextMark,
}

/// A sentence as it is in the buffer now.
struct Found {
    start: gtk::TextIter,
    end: gtk::TextIter,
    /// Where the one after it is looked for.
    after: gtk::TextIter,
    words: String,
}

pub(super) struct Reading {
    text: PageText,
    /// `None` once the reading ended.
    texts: RefCell<Option<Sender<String>>>,
    silent: Receiver<()>,
    /// Where the next sentence starts; `None` when the book has no more.
    next: RefCell<Option<gtk::TextMark>>,
    /// The sentences the voice has, the one it reads first.
    given: RefCell<VecDeque<Sentence>>,
    /// The first of them was seen on the page when the voice began it.
    follows: Cell<bool>,
}

impl Reading {
    /// Reads `text` from the sentence at `offset`. `begins` runs when there is a voice,
    /// and `ends` once, unless [`Reading::end`] was called before.
    pub(super) fn start(
        text: &PageText,
        offset: i32,
        settings: SpeechSettings,
        begins: impl Fn() + 'static,
        ends: impl Fn(End) + 'static,
    ) -> Rc<Self> {
        let (texts, given) = channel();
        let (silence, silent) = channel();
        let voice = Voice::new(text.language.clone(), settings, given, silence);
        let start = sentence_start(text, &text.buffer.iter_at_offset(offset));
        let this = Rc::new(Self {
            next: RefCell::new(Some(text.buffer.create_mark(None, &start, false))),
            text: text.clone(),
            texts: RefCell::new(Some(texts)),
            silent,
            given: RefCell::default(),
            follows: Cell::new(true),
        });
        let weak = Rc::downgrade(&this);
        glib::spawn_future_local(async move {
            let mut voice = voice;
            // One turn for each piece of news, until the last one.
            loop {
                let heard = gio::spawn_blocking(move || {
                    let news = voice.next();
                    (voice, news)
                });
                let Ok((back, news)) = heard.await else {
                    // Only a defect of the worker ends here. There is no voice any more.
                    return ends(End::Done);
                };
                voice = back;
                let Some(this) = weak.upgrade().filter(|this| this.is_on()) else {
                    return;
                };
                match news {
                    News::Ready => {
                        begins();
                        this.give();
                    }
                    News::Began => this.show(),
                    News::Ended => {
                        this.take_first();
                        this.give();
                    }
                    News::NoVoice => return ends(End::NoVoice),
                    News::Failed(error) => return ends(End::Failed(error)),
                    News::Cancelled | News::Closed => return ends(End::Done),
                }
                if this.given.borrow().is_empty() {
                    return ends(End::Done);
                }
            }
        });
        this
    }

    fn is_on(&self) -> bool {
        self.texts.borrow().is_some()
    }

    /// Stops the voice and takes its mark off the page.
    pub(super) fn end(&self) {
        // The closed channel tells the voice.
        self.texts.take();
        self.unmark();
        let marks = self.given.take().into_iter();
        let marks = marks.flat_map(|sentence| [sentence.start, sentence.end]);
        for mark in marks.chain(self.next.take()) {
            self.text.buffer.delete_mark(&mark);
        }
    }

    /// Waits until the voice has stopped, for a moment: with the process gone, nobody
    /// would tell it.
    pub(super) fn wait_for_silence(&self) {
        // The channel never carries anything; it closes with the voice, or time is up.
        let _ = self.silent.recv_timeout(SILENCE_LIMIT);
    }

    /// Gives the voice sentences until it has [`AHEAD`] or the book ends.
    fn give(&self) {
        let buffer = &self.text.buffer;
        while self.given.borrow().len() < AHEAD {
            let Some(next) = self.next.take() else {
                return;
            };
            let found = sentence_from(&self.text, buffer.iter_at_mark(&next));
            buffer.delete_mark(&next);
            let Some(found) = found else {
                return;
            };
            let sentence = Sentence {
                start: buffer.create_mark(None, &found.start, false),
                end: buffer.create_mark(None, &found.end, true),
            };
            let after = buffer.create_mark(None, &found.after, false);
            self.next.replace(Some(after));
            self.given.borrow_mut().push_back(sentence);
            if let Some(texts) = self.texts.borrow().as_ref() {
                // A voice that is gone says so itself.
                let _ = texts.send(found.words);
            }
        }
    }

    /// Marks the sentence the voice has begun, and brings it into view when the author
    /// was looking at the one before.
    fn show(&self) {
        let buffer = &self.text.buffer;
        let place = {
            let given = self.given.borrow();
            let first = given.front();
            first.map(|sentence| {
                let start = buffer.iter_at_mark(&sentence.start);
                (start, buffer.iter_at_mark(&sentence.end))
            })
        };
        let Some((start, end)) = place else {
            return;
        };
        self.unmark();
        buffer.apply_tag_by_name(READING, &start, &end);
        if self.follows.get() {
            self.reveal(start.offset());
        }
    }

    /// Forgets the sentence the voice has ended.
    fn take_first(&self) {
        let Some(ended) = self.given.borrow_mut().pop_front() else {
            return;
        };
        let buffer = &self.text.buffer;
        let [start, end] =
            [&ended.start, &ended.end].map(|mark| buffer.iter_at_mark(mark).offset());
        self.follows.set(self.is_seen(start) || self.is_seen(end));
        buffer.delete_mark(&ended.start);
        buffer.delete_mark(&ended.end);
    }

    fn unmark(&self) {
        let (start, end) = self.text.buffer.bounds();
        self.text.buffer.remove_tag_by_name(READING, &start, &end);
    }

    /// Whether the line of the character at `offset` is whole in the window.
    fn is_seen(&self, offset: i32) -> bool {
        let Some(surface) = self.text.area.upgrade().map(|area| area.surface()) else {
            return false;
        };
        let height = surface.widget().height();
        let area = surface.character_area(offset);
        area.is_some_and(|area| area.y() >= 0 && area.y() + area.height() <= height)
    }

    fn reveal(&self, offset: i32) {
        if self.is_seen(offset) {
            return;
        }
        let Some(surface) = self.text.area.upgrade().map(|area| area.surface()) else {
            return;
        };
        if let Some(area) = surface.character_area(offset) {
            let scroll = surface.scroll();
            let goal = f64::from(surface.widget().height()) * REVEAL_AT;
            scroll.set_value(scroll.value() + f64::from(area.y()) - goal);
        }
    }
}

/// The paragraph of `at`: where it starts, and its characters, one for each place also
/// for a widget.
fn paragraph_of(at: &gtk::TextIter) -> (gtk::TextIter, String) {
    let (mut start, mut end) = (*at, *at);
    start.set_line_offset(0);
    if !end.ends_line() {
        end.forward_to_line_end();
    }
    let words = start.slice(&end);
    (start, words.into())
}

/// The iterator `characters` after `start`.
fn forward(start: &gtk::TextIter, characters: usize) -> gtk::TextIter {
    let mut at = *start;
    at.forward_chars(i32::try_from(characters).unwrap_or(i32::MAX));
    at
}

/// Where the sentence of `at` starts.
fn sentence_start(text: &PageText, at: &gtk::TextIter) -> gtk::TextIter {
    let (start, paragraph) = paragraph_of(at);
    let place = usize::try_from(at.line_offset()).unwrap_or(0);
    let sentence = sentence_at(&paragraph, place, &text.language);
    forward(&start, sentence.start)
}

/// The first sentence with something to say from `from` on, which stands where one
/// starts; `None` at the end of the book.
fn sentence_from(text: &PageText, from: gtk::TextIter) -> Option<Found> {
    let mut at = from;
    // Goes over what has no words, such as a scene break or an empty line.
    loop {
        let (start, paragraph) = paragraph_of(&at);
        let place = usize::try_from(at.line_offset()).ok()?;
        let characters: Vec<char> = paragraph.chars().collect();
        if place < characters.len() {
            let end = sentence_at(&paragraph, place, &text.language).end;
            let sentence = &characters[place..end];
            let spaces = sentence.iter().rev().take_while(|c| c.is_whitespace());
            let written = &sentence[..sentence.len() - spaces.count()];
            let after = forward(&start, end);
            if written.iter().any(|c| c.is_alphanumeric()) {
                // A widget and an invisible place to break a word say nothing.
                let is_said = |c: &&char| !matches!(**c, '\u{FFFC}' | '\u{AD}');
                return Some(Found {
                    start: at,
                    end: forward(&at, written.len()),
                    after,
                    words: written.iter().filter(is_said).collect(),
                });
            }
            at = after;
        }
        if at.ends_line() && !at.forward_line() {
            return None;
        }
    }
}
