//! `BoundaryGuard`: keeps a `GtkTextBuffer` equal to the projection of a
//! mirrored `Manuscript` while the user edits across chapter separators
//! (experiment (a), FR-05, EC-07, EC-22).
//!
//! The buffer holds the whole manuscript, with one virtual newline between
//! chapters that the core never lets an edit remove. The guard listens to
//! `insert-text` and `delete-range` before GTK's own handler runs:
//!
//! - An edit inside one chapter passes through, and the mirror is updated in
//!   place by `Manuscript::replace`, which changes nothing when it fails.
//! - A delete that touches several chapters is resolved on a clone of the
//!   mirror. When the core accepts it, the default emission is stopped and the
//!   result is applied as one deletion per chapter inside one user action; the
//!   separators are never part of a deleted range. The clone then replaces the
//!   mirror.
//! - An edit the core refuses, or one whose chapter cannot be located, is
//!   stopped and counted. The buffer and the mirror are left as they were.
//!
//! Re-entrancy: the nested per-chapter deletions emit `delete-range` again.
//! The `applying` flag makes those nested emissions pass through untouched,
//! and no `RefCell` borrow is held while the buffer is edited, so the nested
//! handler can never meet a held borrow (EC-22).
//!
//! The closures hold the mirror and weak references to the chapter marks, not
//! the buffer (the signal hands it over), so the guard creates no cycle.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::glib;
use gtk::prelude::*;
use stesura_core::manuscript::{Manuscript, Position};

/// State shared by the two signal handlers.
struct Shared {
    mirror: Rc<RefCell<Manuscript>>,
    /// One left-gravity mark per chapter, at its first character.
    starts: Vec<glib::WeakRef<gtk::TextMark>>,
    /// True while the guard itself deletes per chapter.
    applying: Cell<bool>,
    rejections: Cell<u32>,
}

/// Handle on an attached guard. The handlers live as long as the buffer;
/// dropping the handle does not detach them.
pub struct BoundaryGuard {
    shared: Rc<Shared>,
}

impl BoundaryGuard {
    /// Connects the guard to `buffer`.
    ///
    /// `mirror` must project exactly the buffer text, and `starts` must hold
    /// one left-gravity mark per chapter at its first character, in order.
    /// Attach after the buffer is filled: loading text through an attached
    /// guard would be read as a cross-chapter edit.
    pub fn attach(
        buffer: &gtk::TextBuffer,
        mirror: Rc<RefCell<Manuscript>>,
        starts: Vec<gtk::TextMark>,
    ) -> Self {
        let shared = Rc::new(Shared {
            mirror,
            starts: starts.iter().map(|mark| mark.downgrade()).collect(),
            applying: Cell::new(false),
            rejections: Cell::new(0),
        });
        let on_insert = Rc::clone(&shared);
        buffer.connect_insert_text(move |buffer, at, text| on_insert.insert(buffer, at, text));
        let on_delete = Rc::clone(&shared);
        buffer.connect_delete_range(move |buffer, from, to| on_delete.delete(buffer, from, to));
        Self { shared }
    }

    /// Edits refused so far: the core rejected them or no chapter fit.
    pub fn rejections(&self) -> u32 {
        self.shared.rejections.get()
    }
}

impl Shared {
    /// Stops GTK's default handler and counts the refusal.
    fn reject(&self, buffer: &gtk::TextBuffer, signal: &str) {
        buffer.stop_signal_emission_by_name(signal);
        self.rejections.set(self.rejections.get() + 1);
    }

    /// Character offset of each chapter start, or `None` when a mark is gone
    /// or the marks no longer match the mirror.
    fn start_offsets(&self, buffer: &gtk::TextBuffer) -> Option<Vec<usize>> {
        if self.starts.len() != self.mirror.borrow().chapters().len() {
            return None;
        }
        self.starts
            .iter()
            .map(|weak| {
                // A deleted mark still upgrades while someone holds it, but
                // asking the buffer for its iterator would raise a critical.
                let mark = weak.upgrade().filter(|mark| !mark.is_deleted())?;
                usize::try_from(buffer.iter_at_mark(&mark).offset()).ok()
            })
            .collect()
    }

    /// Logical position of buffer offset `at`. A chapter owns the offsets from
    /// its first character up to and including the separator that follows it.
    fn position(&self, offsets: &[usize], at: usize) -> Option<(usize, Position)> {
        let index = offsets
            .partition_point(|start| *start <= at)
            .checked_sub(1)?;
        let chapter = self.mirror.borrow().chapters().get(index)?.id();
        Some((
            index,
            Position {
                chapter,
                offset: at - offsets[index],
            },
        ))
    }

    fn insert(&self, buffer: &gtk::TextBuffer, at: &mut gtk::TextIter, text: &str) {
        if self.applying.get() {
            return;
        }
        let Some(offsets) = self.start_offsets(buffer) else {
            return self.reject(buffer, "insert-text");
        };
        let Some((_, position)) = usize::try_from(at.offset())
            .ok()
            .and_then(|offset| self.position(&offsets, offset))
        else {
            return self.reject(buffer, "insert-text");
        };
        // The borrow ends with this statement, before GTK edits the buffer.
        let replaced = self.mirror.borrow_mut().replace(position, position, text);
        if replaced.is_err() {
            self.reject(buffer, "insert-text");
        }
    }

    fn delete(&self, buffer: &gtk::TextBuffer, from: &gtk::TextIter, to: &gtk::TextIter) {
        if self.applying.get() {
            return;
        }
        let (Some(offsets), Ok(from), Ok(to)) = (
            self.start_offsets(buffer),
            usize::try_from(from.offset()),
            usize::try_from(to.offset()),
        ) else {
            return self.reject(buffer, "delete-range");
        };
        let (Some((first, start)), Some((last, end))) =
            (self.position(&offsets, from), self.position(&offsets, to))
        else {
            return self.reject(buffer, "delete-range");
        };
        if first == last {
            let replaced = self.mirror.borrow_mut().replace(start, end, "");
            if replaced.is_err() {
                self.reject(buffer, "delete-range");
            }
            return;
        }

        // Across chapters: let the core decide on a clone, then mirror its
        // answer into the buffer as per-chapter deletions.
        let mut candidate = self.mirror.borrow().clone();
        if candidate.replace(start, end, "").is_err() {
            return self.reject(buffer, "delete-range");
        }
        buffer.stop_signal_emission_by_name("delete-range");

        // Pieces without their separators, last chapter first so that the
        // offsets of the earlier pieces stay valid while deleting.
        let mut pieces = vec![(offsets[last], to)];
        for middle in (first + 1..last).rev() {
            pieces.push((offsets[middle], offsets[middle + 1] - 1));
        }
        pieces.push((from, offsets[first + 1] - 1));

        self.applying.set(true);
        buffer.begin_user_action();
        for (piece_from, piece_to) in pieces.into_iter().filter(|(a, b)| a < b) {
            buffer.delete(
                &mut buffer.iter_at_offset(piece_from as i32),
                &mut buffer.iter_at_offset(piece_to as i32),
            );
        }
        buffer.place_cursor(&buffer.iter_at_offset(from as i32));
        buffer.end_user_action();
        self.applying.set(false);

        *self.mirror.borrow_mut() = candidate;
    }
}
