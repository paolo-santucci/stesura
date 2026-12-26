//! Caret, selection and scroll snapshot and restore (FR-50, FR-57).
//!
//! A [`Snapshot`] records the insertion offset, the selection-bound offset
//! and the vertical scroll value, so a pane, popover, menu or dialog excursion
//! returns the user to exactly where they were (bible 6.1 focus return rule,
//! NAT-04). The decision part ([`plan_restore`]) is pure and testable without
//! GTK; [`capture`] and [`restore`] are the thin widget calls around it.
//! [`CaretMemory`] keeps one snapshot per book id for the library return
//! within a single run; nothing is persisted.

use gtk::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;

/// Insertion and selection-bound offsets (Unicode scalar values, as GTK
/// counts them) plus the vertical adjustment value. `insert` may be after
/// `bound`: a backwards selection is kept as it was made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Snapshot {
    pub(super) insert: i32,
    pub(super) bound: i32,
    pub(super) scroll: f64,
    /// The page layout whose scroll value it is.
    pub(super) layout: &'static str,
}

/// Whether a snapshot fitted the buffer it is restored into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fit {
    Exact,
    /// At least one offset was beyond the buffer and moved to its end.
    Clamped,
}

/// What to apply to the widgets: offsets already valid for the buffer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct RestorePlan {
    pub(super) insert: i32,
    pub(super) bound: i32,
    pub(super) scroll: f64,
    pub(super) fit: Fit,
}

/// Decide how `snapshot` applies to a buffer of `char_count` characters.
/// Offsets beyond the end clamp to the end and report [`Fit::Clamped`]; a
/// negative scroll value becomes zero.
pub(super) fn plan_restore(snapshot: Snapshot, char_count: i32) -> RestorePlan {
    let insert = snapshot.insert.clamp(0, char_count);
    let bound = snapshot.bound.clamp(0, char_count);
    let fit = if insert == snapshot.insert && bound == snapshot.bound {
        Fit::Exact
    } else {
        Fit::Clamped
    };
    RestorePlan {
        insert,
        bound,
        scroll: snapshot.scroll.max(0.0),
        fit,
    }
}

/// Capture the caret, the selection bound and the scroll value now.
pub(super) fn capture(
    buffer: &gtk::TextBuffer,
    vertical: &gtk::Adjustment,
    layout: &'static str,
) -> Snapshot {
    Snapshot {
        insert: buffer.iter_at_mark(&buffer.get_insert()).offset(),
        bound: buffer.iter_at_mark(&buffer.selection_bound()).offset(),
        scroll: vertical.value(),
        layout,
    }
}

/// Put the caret, the selection and the scroll value back. The buffer text is
/// not touched. Returns whether the snapshot fitted or had to be clamped.
pub(super) fn restore(
    snapshot: Snapshot,
    buffer: &gtk::TextBuffer,
    vertical: &gtk::Adjustment,
) -> Fit {
    let plan = plan_restore(snapshot, buffer.char_count());
    buffer.select_range(
        &buffer.iter_at_offset(plan.insert),
        &buffer.iter_at_offset(plan.bound),
    );
    vertical.set_value(plan.scroll);
    plan.fit
}

/// One snapshot per book id, for the library return within one run (FR-57).
/// The map is borrowed only inside `remember` and `recall`, never across a
/// buffer or adjustment call.
#[derive(Default)]
pub(super) struct CaretMemory {
    books: RefCell<HashMap<String, Snapshot>>,
}

impl CaretMemory {
    /// Store `snapshot` for `book_id`, replacing an earlier one.
    pub(super) fn remember(&self, book_id: &str, snapshot: Snapshot) {
        self.books.borrow_mut().insert(book_id.to_owned(), snapshot);
    }

    /// The snapshot last remembered for `book_id`, if any.
    pub(super) fn recall(&self, book_id: &str) -> Option<Snapshot> {
        self.books.borrow().get(book_id).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SNAPSHOT: Snapshot = Snapshot {
        insert: 120,
        bound: 80,
        scroll: 340.0,
        layout: "continuous",
    };

    #[test]
    fn backwards_selection_and_scroll_are_preserved() {
        let plan = plan_restore(SNAPSHOT, 500);
        assert_eq!((plan.insert, plan.bound, plan.scroll), (120, 80, 340.0));
        assert_eq!(plan.fit, Fit::Exact);
    }

    #[test]
    fn offsets_beyond_the_buffer_clamp_to_the_end() {
        let plan = plan_restore(SNAPSHOT, 100);
        assert_eq!((plan.insert, plan.bound), (100, 80));
        assert_eq!(plan.fit, Fit::Clamped);
    }

    #[test]
    fn both_offsets_clamp_and_scroll_never_goes_negative() {
        let snapshot = Snapshot {
            insert: 900,
            bound: 800,
            scroll: -5.0,
            layout: "continuous",
        };
        let plan = plan_restore(snapshot, 10);
        assert_eq!((plan.insert, plan.bound, plan.scroll), (10, 10, 0.0));
        assert_eq!(plan.fit, Fit::Clamped);
    }

    #[test]
    fn books_are_remembered_independently() {
        let memory = CaretMemory::default();
        let other = Snapshot {
            insert: 3,
            bound: 3,
            scroll: 0.0,
            layout: "continuous",
        };
        memory.remember("book-a", SNAPSHOT);
        memory.remember("book-b", other);
        assert_eq!(memory.recall("book-a"), Some(SNAPSHOT));
        assert_eq!(memory.recall("book-b"), Some(other));
        assert_eq!(memory.recall("book-c"), None);
    }

    #[test]
    fn remembering_a_book_again_replaces_its_snapshot() {
        let memory = CaretMemory::default();
        memory.remember("book-a", SNAPSHOT);
        let later = Snapshot {
            insert: 7,
            bound: 7,
            scroll: 1.0,
            layout: "continuous",
        };
        memory.remember("book-a", later);
        assert_eq!(memory.recall("book-a"), Some(later));
    }
}
