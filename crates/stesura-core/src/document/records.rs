//! Stored record types of a document: placeholders, notes and darlings.
//!
//! A record is stored apart from the text it belongs to (placeholders in
//! `annotations.toml`, notes and darlings in their own files). Constructors check
//! only the record itself. They never look at chapter text, so a record whose
//! identifier occurs in no text is accepted unchanged; reconciling records with
//! the text is a later concern (M7).

use super::model::{AnchorId, Body, DarlingId, NoteId, PlaceholderId};
use crate::{Error, Result};
use uuid::Uuid;

/// The stored side of a placeholder inline: its label text and resolved flag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceholderRecord {
    id: PlaceholderId,
    text: String,
    resolved: bool,
}

impl PlaceholderRecord {
    /// Builds a record, taking ownership of `text` only on success.
    ///
    /// Tabs, newlines and any other Unicode are kept as given. The record does
    /// not have to match any placeholder in the text.
    ///
    /// # Errors
    ///
    /// - [`Error::UnsupportedText`]: `text` contains `'\r'` or NUL, which the
    ///   storage format cannot round-trip.
    pub fn new(id: PlaceholderId, text: String, resolved: bool) -> Result<Self> {
        if text.contains(['\r', '\0']) {
            return Err(Error::UnsupportedText);
        }
        Ok(Self { id, text, resolved })
    }

    /// The identifier of the placeholder this record describes.
    #[must_use]
    pub fn id(&self) -> PlaceholderId {
        self.id
    }

    /// The placeholder's label text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether the author marked the placeholder as resolved.
    #[must_use]
    pub fn resolved(&self) -> bool {
        self.resolved
    }
}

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
    use crate::document::model::{Block, Inline, LineEnding, Paragraph, ParagraphStyle};

    fn body(text: &str) -> Body {
        let paragraph =
            Paragraph::new(ParagraphStyle::Body, vec![Inline::Text(text.to_owned())]).unwrap();
        Body::new(vec![Block::Paragraph(paragraph)], LineEnding::None).unwrap()
    }

    #[test]
    fn placeholder_accepts_tab_and_unicode() {
        let id = PlaceholderId::new();
        let record = PlaceholderRecord::new(id, "a\tb \u{e8}\u{1F600}".to_owned(), true).unwrap();
        assert_eq!(record.id(), id);
        assert_eq!(record.text(), "a\tb \u{e8}\u{1F600}");
        assert!(record.resolved());
    }

    #[test]
    fn placeholder_refuses_cr_and_nul() {
        for text in ["a\rb", "a\0b"] {
            let result = PlaceholderRecord::new(PlaceholderId::new(), text.to_owned(), false);
            assert!(matches!(result, Err(Error::UnsupportedText)), "{text:?}");
        }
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

    #[test]
    fn record_with_id_absent_from_any_text_is_accepted_unchanged() {
        let id = PlaceholderId::new();
        let record = PlaceholderRecord::new(id, String::new(), false).unwrap();
        assert_eq!(record.id(), id);
        assert_eq!(record.text(), "");
        assert!(!record.resolved());
    }
}
