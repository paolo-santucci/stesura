//! Where each note of the book is shown.
//!
//! A note names its target by identity, and the target may be gone: a section
//! removed from the text, a chapter deleted by another program. Every note must
//! still have one place where the author finds it, so placing is decided here,
//! once, for every view.

use super::Manuscript;
use crate::document::model::SectionMark;
use crate::document::{DarlingKind, LooseCard, Note, NoteRole, NoteTarget};
use crate::markdown::demote::InTextId;
use std::collections::HashSet;
use uuid::Uuid;

impl Manuscript {
    /// The short note shown under `chapter` in the BOOK pane.
    #[must_use]
    pub fn outline_note(&self, chapter: Uuid) -> Option<&Note> {
        self.items().notes().iter().find(|note| {
            note.role == NoteRole::Outline && note.target == NoteTarget::Chapter(chapter)
        })
    }

    /// The notes of the page of `chapter`, or of the book for `None`, in order.
    ///
    /// The notes page of the target comes first when there is one. A chapter page
    /// also shows the notes on its sections and anchors, and any short note beyond
    /// the one under its row. The book page also shows every note whose target
    /// cannot be found, except the notes of a chapter that waits in the Darlings
    /// and those of a loose card: they come back with it.
    #[must_use]
    pub fn page_notes(&self, chapter: Option<Uuid>) -> Vec<&Note> {
        let outline = chapter
            .and_then(|chapter| self.outline_note(chapter))
            .map(|note| note.id);
        let is_page = |note: &Note| {
            note.role == NoteRole::Page
                && match chapter {
                    Some(chapter) => note.target == NoteTarget::Chapter(chapter),
                    None => note.target == NoteTarget::Book,
                }
        };
        let mut notes: Vec<&Note> = self
            .items()
            .notes()
            .iter()
            .filter(|note| Some(note.id) != outline && self.is_shown_on(note, chapter))
            .collect();
        // Stable, so the notes keep their order behind the page itself.
        notes.sort_by_key(|note| !is_page(note));
        notes
    }

    /// Whether the page of `chapter` (or of the book) is where `note` belongs.
    fn is_shown_on(&self, note: &Note, chapter: Option<Uuid>) -> bool {
        let home = match note.target {
            NoteTarget::Book => return chapter.is_none(),
            NoteTarget::Chapter(id) => self
                .chapters()
                .iter()
                .map(|chapter| chapter.id())
                .find(|candidate| *candidate == id),
            NoteTarget::Section(id) => self.chapter_where(|body| {
                body.sections()
                    .any(|section| section == SectionMark::Marked(id))
            }),
            NoteTarget::Anchor(id) => self.chapter_where(|body| {
                let mut ids = HashSet::new();
                crate::document::fragment::collect_identifiers(body, &mut ids);
                ids.contains(&InTextId::Anchor(id))
            }),
        };
        if home.is_none() && chapter.is_none() {
            let is_loose = |card: &LooseCard| card.holds(note.target);
            return !self.waits_in_darlings(note) && !self.items().loose().iter().any(is_loose);
        }
        home.is_some() && home == chapter
    }

    fn chapter_where(&self, holds: impl Fn(&crate::document::model::Body) -> bool) -> Option<Uuid> {
        self.chapters()
            .iter()
            .find(|chapter| holds(chapter.body()))
            .map(|chapter| chapter.id())
    }

    /// Whether the chapter of `note` was deleted into the Darlings.
    fn waits_in_darlings(&self, note: &Note) -> bool {
        self.items().darlings().iter().any(|darling| {
            darling.kind == DarlingKind::Chapter
                && darling
                    .origin
                    .as_ref()
                    .is_some_and(|origin| note.target == NoteTarget::Chapter(origin.chapter))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::model::{AnchorId, DarlingId, NoteId, SectionId};
    use crate::document::{Darling, DarlingOrigin, ItemLists};
    use crate::markdown::{parse_chapter, parse_item_body};

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(0x4000_8000_0000_0000_0000 + n)
    }

    fn note(n: u128, target: NoteTarget, role: NoteRole) -> Note {
        Note {
            id: NoteId::from_uuid(id(n)),
            target,
            role,
            order: i64::try_from(n).unwrap(),
            body: parse_item_body(&n.to_string()),
        }
    }

    #[test]
    fn every_note_has_exactly_one_place() {
        let source = format!("a\n\n***\n\n[]{{#s-{}}}\n\nb[]{{#a-{}}}", id(50), id(51));
        let mut book = Manuscript::new(vec![
            parse_chapter(id(100), None, &source),
            parse_chapter(id(101), None, "c"),
        ])
        .unwrap();
        let chapter = |n| NoteTarget::Chapter(id(n));
        let notes = vec![
            note(1, chapter(100), NoteRole::Outline),
            note(2, chapter(100), NoteRole::Outline),
            note(
                3,
                NoteTarget::Section(SectionId::from_uuid(id(50))),
                NoteRole::Page,
            ),
            note(4, chapter(100), NoteRole::Page),
            note(
                5,
                NoteTarget::Anchor(AnchorId::from_uuid(id(51))),
                NoteRole::Page,
            ),
            note(
                6,
                NoteTarget::Section(SectionId::from_uuid(id(99))),
                NoteRole::Page,
            ),
            note(7, NoteTarget::Book, NoteRole::Page),
            note(8, chapter(200), NoteRole::Page),
            note(9, chapter(201), NoteRole::Page),
        ];
        let deleted = Darling {
            id: DarlingId::from_uuid(id(300)),
            kind: DarlingKind::Chapter,
            cut: None,
            origin: Some(DarlingOrigin {
                chapter: id(200),
                title: None,
                section: None,
                before: String::new(),
                after: String::new(),
            }),
            order: 0,
            body: parse_item_body("x"),
        };
        let items = ItemLists::default()
            .with_notes(notes)
            .and_then(|items| items.with_darlings(vec![deleted]))
            .unwrap();
        book.set_items(items);
        let orders = |chapter: Option<Uuid>| -> Vec<i64> {
            book.page_notes(chapter).iter().map(|n| n.order).collect()
        };
        assert_eq!(book.outline_note(id(100)).unwrap().order, 1);
        assert!(book.outline_note(id(101)).is_none());
        assert_eq!(orders(Some(id(100))), [4, 2, 3, 5]);
        assert_eq!(orders(Some(id(101))), [0; 0]);
        // The book page: its own note first, then those without a place.
        assert_eq!(orders(None), [7, 6, 9]);
    }
}
