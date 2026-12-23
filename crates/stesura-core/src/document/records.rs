//! Stored record types of a document: notes, darlings and section data.
//!
//! A record is stored apart from the text it belongs to (one file per item, in
//! its own folder). A placeholder is not a record: it lives in the text as an
//! inline. The types here never look at chapter text, so a record whose
//! identifier occurs in no text is accepted unchanged; reconciling records with
//! the text is a later concern (M7), except that a section note with no marker is
//! reported as an orphan by `BookDocument::section_issues` (FR-37).
//!
//! Every item body is read with `parse_item_body`: it holds no typed anchor,
//! placeholder or section marker (MR-07).

use super::model::{AnchorId, Body, DarlingId, NoteId, SectionId};
use uuid::Uuid;

/// What a note is attached to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteTarget {
    /// The whole book.
    Book,
    /// One chapter, by its UUID.
    Chapter(Uuid),
    /// One section, by its identifier. The section need not exist in the text.
    Section(SectionId),
    /// One anchor inside a chapter's text.
    Anchor(AnchorId),
}

/// An author's note and the target it is attached to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// Identity of the note.
    pub id: NoteId,
    /// What the note is attached to.
    pub target: NoteTarget,
    /// Position in the list of notes: notes are listed by `(order, id)` (FR-32).
    pub order: i64,
    /// The note's content.
    pub body: Body,
}

/// Where a darling was set aside from (FR-33). It marks nothing in the chapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DarlingOrigin {
    /// The chapter the passage came from.
    pub chapter: Uuid,
    /// The section it came from, if the chapter had a marked one there.
    pub section: Option<SectionId>,
    /// The words just before the passage; empty when none were kept.
    pub before: String,
    /// The words just after the passage; empty when none were kept.
    pub after: String,
}

/// A passage the author set aside (a "darling") and where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Darling {
    /// Identity of the darling.
    pub id: DarlingId,
    /// Where it came from; `None` when the origin is unknown.
    pub origin: Option<DarlingOrigin>,
    /// Position in the list of Darlings: listed by `(order, id)`.
    pub order: i64,
    /// The set-aside content.
    pub body: Body,
}

/// The data stored for one section of a chapter (FR-31).
///
/// The identifier is the file name of `sections/<uuid>.md` and is never repeated
/// inside the file. Whether the text still holds the marker is not checked here:
/// a card whose marker is gone is an orphan, kept and reported (FR-37).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionNote {
    /// The section this data belongs to.
    pub id: SectionId,
    /// The section's card note.
    pub card: Body,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::model::{
        Block, Inline, LineEnding, Paragraph, ParagraphStyle, SectionMark,
    };

    fn body(text: &str) -> Body {
        let paragraph =
            Paragraph::new(ParagraphStyle::Body, vec![Inline::Text(text.to_owned())]).unwrap();
        Body::new(
            SectionMark::Unmarked,
            vec![Block::Paragraph(paragraph)],
            LineEnding::None,
        )
        .unwrap()
    }

    #[test]
    fn note_and_darling_bodies_are_body_values() {
        let note = Note {
            id: NoteId::new(),
            target: NoteTarget::Book,
            order: 0,
            body: body("n"),
        };
        let darling = Darling {
            id: DarlingId::new(),
            origin: None,
            order: 0,
            body: body("d"),
        };
        let _: &Body = &note.body;
        let _: &Body = &darling.body;
        assert_eq!(note.body, body("n"));
        assert_eq!(darling.body, body("d"));
    }

    #[test]
    fn note_target_covers_book_chapter_section_anchor() {
        let chapter = Uuid::new_v4();
        let section = SectionId::new();
        let anchor = AnchorId::new();
        let targets = [
            NoteTarget::Book,
            NoteTarget::Chapter(chapter),
            NoteTarget::Section(section),
            NoteTarget::Anchor(anchor),
        ];
        assert_eq!(targets[1], NoteTarget::Chapter(chapter));
        assert_eq!(targets[2], NoteTarget::Section(section));
        assert_eq!(targets[3], NoteTarget::Anchor(anchor));
        assert_ne!(targets[0], targets[1]);
    }

    #[test]
    fn darling_origin_holds_chapter_section_and_nearby_words() {
        let origin = DarlingOrigin {
            chapter: Uuid::new_v4(),
            section: Some(SectionId::new()),
            before: "the words before".to_owned(),
            after: String::new(),
        };
        assert_eq!(origin.clone(), origin);
        assert!(origin.after.is_empty());
    }

    #[test]
    fn section_note_is_an_identifier_and_a_card_body() {
        let id = SectionId::new();
        let section = SectionNote {
            id,
            card: body("card"),
        };
        assert_eq!(section.id, id);
        assert_eq!(section.card, body("card"));
    }
}
