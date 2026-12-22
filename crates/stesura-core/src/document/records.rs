//! Stored record types of a document: notes and darlings.
//!
//! A record is stored apart from the text it belongs to (notes and darlings in
//! their own files). A placeholder is not a record: it lives in the text as an
//! inline. The types here never look at chapter text, so a record whose
//! identifier occurs in no text is accepted unchanged; reconciling records with
//! the text is a later concern (M7).

use super::model::{AnchorId, Body, DarlingId, NoteId};
use uuid::Uuid;

/// What a note is attached to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteTarget {
    /// The whole book.
    Book,
    /// One chapter, by its UUID.
    Chapter(Uuid),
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
    /// The note's content.
    pub body: Body,
}

/// Where a darling was set aside from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DarlingOrigin {
    /// The chapter the passage came from.
    pub chapter: Uuid,
    /// The anchor it was attached to, if any.
    pub anchor: Option<AnchorId>,
}

/// A passage the author set aside (a "darling") and where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Darling {
    /// Identity of the darling.
    pub id: DarlingId,
    /// Where it came from; `None` when the origin is unknown.
    pub origin: Option<DarlingOrigin>,
    /// The set-aside content.
    pub body: Body,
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
            body: body("n"),
        };
        let darling = Darling {
            id: DarlingId::new(),
            origin: None,
            body: body("d"),
        };
        let _: &Body = &note.body;
        let _: &Body = &darling.body;
        assert_eq!(note.body, body("n"));
        assert_eq!(darling.body, body("d"));
    }

    #[test]
    fn note_target_covers_book_chapter_anchor() {
        let chapter = Uuid::new_v4();
        let anchor = AnchorId::new();
        let targets = [
            NoteTarget::Book,
            NoteTarget::Chapter(chapter),
            NoteTarget::Anchor(anchor),
        ];
        assert_eq!(targets[1], NoteTarget::Chapter(chapter));
        assert_eq!(targets[2], NoteTarget::Anchor(anchor));
        assert_ne!(targets[0], targets[1]);
        let origin = DarlingOrigin {
            chapter,
            anchor: Some(anchor),
        };
        assert_eq!(origin.anchor, Some(anchor));
    }
}
