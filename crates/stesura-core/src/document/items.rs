//! The notes and Darlings of a book as one shared, immutable value.
//!
//! The editing history keeps a whole manuscript before and after every group.
//! Notes and Darlings travel in it as two shared lists, so an undo step that
//! moves a passage to the Darlings holds both sides of the move, and a step
//! that does not touch them costs two pointers.

use super::book::{check_distinct, check_item_bodies};
use super::records::{Darling, Note};
use crate::Result;
use std::sync::Arc;
use uuid::Uuid;

/// The notes and the Darlings of a book, each listed by `(order, id)`.
///
/// Identifiers are unique per list and no body holds a typed identifier of the
/// text, so a value can be saved as it is. Cloning shares both lists.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ItemLists {
    notes: Arc<Vec<Note>>,
    darlings: Arc<Vec<Darling>>,
}

impl ItemLists {
    /// The lists of a book read from storage, whose parts are checked already.
    pub(super) fn from_checked(mut notes: Vec<Note>, mut darlings: Vec<Darling>) -> Self {
        notes.sort_by_key(|note| (note.order, note.id));
        darlings.sort_by_key(|darling| (darling.order, darling.id));
        Self {
            notes: Arc::new(notes),
            darlings: Arc::new(darlings),
        }
    }

    /// The notes, listed by `(order, id)`.
    #[must_use]
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    /// The Darlings, listed by `(order, id)`: the oldest first.
    #[must_use]
    pub fn darlings(&self) -> &[Darling] {
        &self.darlings
    }

    /// Whether both lists are the same allocations as those of `other`, so
    /// nothing was edited between the two. Lists rebuilt with equal content are
    /// reported as different.
    #[must_use]
    pub fn shares(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.notes, &other.notes) && Arc::ptr_eq(&self.darlings, &other.darlings)
    }

    /// These lists with other notes.
    ///
    /// # Errors
    ///
    /// - [`crate::Error::DuplicateIdentifier`]: a `NoteId` occurs twice.
    /// - [`crate::Error::InvalidDocument`]: a note body holds a typed identifier.
    pub(crate) fn with_notes(&self, mut notes: Vec<Note>) -> Result<Self> {
        check_distinct(notes.iter().map(|note| note.id))?;
        check_item_bodies(&notes, &[], &[])?;
        notes.sort_by_key(|note| (note.order, note.id));
        Ok(Self {
            notes: Arc::new(notes),
            darlings: Arc::clone(&self.darlings),
        })
    }

    /// These lists with other Darlings.
    ///
    /// # Errors
    ///
    /// - [`crate::Error::DuplicateIdentifier`]: a `DarlingId` occurs twice.
    /// - [`crate::Error::InvalidDocument`]: a Darling body holds a typed
    ///   identifier.
    pub(crate) fn with_darlings(&self, mut darlings: Vec<Darling>) -> Result<Self> {
        check_distinct(darlings.iter().map(|darling| darling.id))?;
        check_item_bodies(&[], &darlings, &[])?;
        darlings.sort_by_key(|darling| (darling.order, darling.id));
        Ok(Self {
            notes: Arc::clone(&self.notes),
            darlings: Arc::new(darlings),
        })
    }

    /// The order that puts a new note after every other one.
    pub(crate) fn next_note_order(&self) -> i64 {
        next_order(self.notes.last().map(|note| note.order))
    }

    /// The order that puts a new Darling after every other one.
    pub(crate) fn next_darling_order(&self) -> i64 {
        next_order(self.darlings.last().map(|darling| darling.order))
    }

    /// `theirs`, the lists now on disk, with what the session changed since
    /// `known` put on top.
    ///
    /// An item only one side touched takes that side's state. An item both sides
    /// changed keeps the disk version and gains the session version beside it
    /// under a fresh identifier; one the session changed and the disk removed
    /// comes back; one the session removed and the disk changed stays. No text
    /// is ever dropped.
    ///
    /// # Errors
    ///
    /// None for valid lists: the result has the invariants of the inputs.
    pub(crate) fn reapplied(&self, known: &Self, theirs: &Self) -> Result<Self> {
        let notes = merge(&known.notes, &self.notes, &theirs.notes, |note, id| {
            note.id = super::model::NoteId::from_uuid(id);
        });
        let darlings = merge(
            &known.darlings,
            &self.darlings,
            &theirs.darlings,
            |darling, id| darling.id = super::model::DarlingId::from_uuid(id),
        );
        theirs.with_notes(notes)?.with_darlings(darlings)
    }
}

/// An item of either list, by its identifier.
trait Identified {
    fn uuid(&self) -> Uuid;
}

impl Identified for Note {
    fn uuid(&self) -> Uuid {
        self.id.uuid()
    }
}

impl Identified for Darling {
    fn uuid(&self) -> Uuid {
        self.id.uuid()
    }
}

fn next_order(last: Option<i64>) -> i64 {
    last.map_or(0, |order| order.saturating_add(1))
}

/// The three-way merge of [`ItemLists::reapplied`] over one list. `rename` gives
/// an item another identifier.
fn merge<T: Identified + Clone + PartialEq>(
    known: &[T],
    mine: &[T],
    theirs: &[T],
    rename: impl Fn(&mut T, Uuid),
) -> Vec<T> {
    fn find<T: Identified>(list: &[T], id: Uuid) -> Option<&T> {
        list.iter().find(|item| item.uuid() == id)
    }
    // Start from the disk, without the items the session removed and nobody
    // else changed.
    let mut merged: Vec<T> = theirs
        .iter()
        .filter(|item| {
            let removed_here = find(known, item.uuid()).is_some_and(|was| was == *item)
                && find(mine, item.uuid()).is_none();
            !removed_here
        })
        .cloned()
        .collect();
    // Then every item the session added or changed.
    for item in mine {
        let was = find(known, item.uuid());
        if was == Some(item) {
            continue;
        }
        match merged.iter().position(|other| other.uuid() == item.uuid()) {
            Some(at) if Some(&merged[at]) == was => merged[at] = item.clone(),
            Some(at) if merged[at] == *item => {}
            Some(_) => {
                let mut copy = item.clone();
                rename(&mut copy, Uuid::new_v4());
                merged.push(copy);
            }
            None => merged.push(item.clone()),
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::model::NoteId;
    use crate::document::{NoteRole, NoteTarget};
    use crate::markdown::parse_item_body;

    fn note(id: u128, text: &str) -> Note {
        Note {
            id: NoteId::from_uuid(Uuid::from_u128(id)),
            target: NoteTarget::Book,
            role: NoteRole::Page,
            order: i64::try_from(id).unwrap(),
            body: parse_item_body(text),
        }
    }

    fn lists(notes: &[Note]) -> ItemLists {
        ItemLists::default().with_notes(notes.to_vec()).unwrap()
    }

    fn texts(lists: &ItemLists) -> Vec<String> {
        lists
            .notes()
            .iter()
            .map(|note| note.body.visible_text())
            .collect()
    }

    #[test]
    fn a_change_on_one_side_only_is_taken_from_that_side() {
        let known = lists(&[note(1, "a"), note(2, "b"), note(3, "c"), note(4, "d")]);
        // The session edits 1, removes 2 and adds 5; the disk edits 3, removes 4.
        let mine = lists(&[note(1, "A"), note(3, "c"), note(4, "d"), note(5, "e")]);
        let theirs = lists(&[note(1, "a"), note(2, "b"), note(3, "C")]);
        let merged = mine.reapplied(&known, &theirs).unwrap();
        assert_eq!(texts(&merged), ["A", "C", "e"]);
    }

    #[test]
    fn a_change_on_both_sides_keeps_both_texts() {
        let known = lists(&[note(1, "a"), note(2, "b"), note(3, "c")]);
        // 1 edited twice, 2 edited here and removed there, 3 the other way round.
        let mine = lists(&[note(1, "mia"), note(2, "mia due")]);
        let theirs = lists(&[note(1, "loro"), note(3, "loro tre")]);
        let merged = mine.reapplied(&known, &theirs).unwrap();
        let mut all = texts(&merged);
        all.sort();
        assert_eq!(all, ["loro", "loro tre", "mia", "mia due"]);
        // The same edit on both sides is one edit.
        let same = mine.reapplied(&known, &mine).unwrap();
        assert_eq!(texts(&same), ["mia", "mia due"]);
    }

    #[test]
    fn new_items_go_last() {
        assert_eq!(ItemLists::default().next_note_order(), 0);
        assert_eq!(lists(&[note(7, "x")]).next_note_order(), 8);
    }
}
