//! The hits of a search on the page (`mark.search-hit` of the bible).
//!
//! A hit carries a text tag and nothing else: the tags are never part of the
//! session, the history or the saved text. A long book can have thousands of
//! hits, so the tags are applied for at most [`SLICE`] in a row, the rest on idles.

use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::glib;
use gtk::prelude::*;

use super::format_tags::{SEARCH_CURRENT, SEARCH_HIT};

/// How long tags are applied before the main loop runs again.
const SLICE: Duration = Duration::from_millis(5);

/// A part of the page, in buffer offsets.
pub(super) type Place = Range<i32>;

/// The tags of the hits in one buffer.
pub(super) struct FindMarks {
    buffer: gtk::TextBuffer,
    hit: gtk::TextTag,
    current: gtk::TextTag,
    /// The hits asked for, in order, and how many of them have their tag.
    hits: RefCell<Vec<Place>>,
    done: Cell<usize>,
    /// An idle is there to tag the rest.
    queued: Cell<bool>,
}

impl FindMarks {
    /// # Panics
    /// When `buffer` does not have the tag table of `format_tags`.
    pub(super) fn new(buffer: &gtk::TextBuffer) -> Rc<Self> {
        let tag = |name| {
            let tag = buffer.tag_table().lookup(name);
            tag.expect("the page has the tags of format_tags")
        };
        Rc::new(Self {
            hit: tag(SEARCH_HIT),
            current: tag(SEARCH_CURRENT),
            buffer: buffer.clone(),
            hits: RefCell::default(),
            done: Cell::new(0),
            queued: Cell::new(false),
        })
    }

    /// Shows `hits`, which are in order, in place of those before.
    pub(super) fn show(self: &Rc<Self>, hits: Vec<Place>) {
        self.remove(&self.hit);
        self.hits.replace(hits);
        self.done.set(0);
        if self.tag_slice() || self.queued.replace(true) {
            return;
        }
        let weak = Rc::downgrade(self);
        glib::idle_add_local(move || match weak.upgrade() {
            Some(this) if this.tag_slice() => {
                this.queued.set(false);
                glib::ControlFlow::Break
            }
            Some(_) => glib::ControlFlow::Continue,
            None => glib::ControlFlow::Break,
        });
    }

    /// Shows `place` as the hit the author is at, and no other.
    pub(super) fn show_current(&self, place: Option<Place>) {
        self.remove(&self.current);
        if let Some(place) = place {
            self.apply(&self.current, &place);
        }
    }

    /// Whether every hit has its tag, for the smoke.
    pub(super) fn is_done(&self) -> bool {
        self.done.get() == self.hits.borrow().len()
    }

    /// Tags hits until none is left, which it returns, or [`SLICE`] has passed.
    fn tag_slice(&self) -> bool {
        let started = Instant::now();
        let hits = self.hits.borrow();
        while let Some(place) = hits.get(self.done.get()) {
            if started.elapsed() >= SLICE {
                return false;
            }
            self.apply(&self.hit, place);
            self.done.set(self.done.get() + 1);
        }
        true
    }

    fn apply(&self, tag: &gtk::TextTag, place: &Place) {
        let (start, end) = (
            self.buffer.iter_at_offset(place.start),
            self.buffer.iter_at_offset(place.end),
        );
        self.buffer.apply_tag(tag, &start, &end);
    }

    fn remove(&self, tag: &gtk::TextTag) {
        let (start, end) = self.buffer.bounds();
        self.buffer.remove_tag(tag, &start, &end);
    }
}
