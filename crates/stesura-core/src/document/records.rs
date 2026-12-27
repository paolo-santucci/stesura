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

use super::fragment::collect_identifiers;
use super::model::{AnchorId, Body, DarlingId, NoteId, SectionId};
use super::plain_text::{plain_text, Reminders};
use crate::markdown::demote::InTextId;
use crate::markdown::{parse_body, serialise_body};
use crate::page_kind::ChapterKind;
use std::collections::HashSet;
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

/// Which of the two notes of a target a note is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum NoteRole {
    /// The notes page: free text shown in the Notes view.
    #[default]
    Page,
    /// The short note shown under a chapter in the BOOK pane and on its card.
    Outline,
}

/// An author's note and the target it is attached to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// Identity of the note.
    pub id: NoteId,
    /// What the note is attached to.
    pub target: NoteTarget,
    /// Which note of that target it is.
    pub role: NoteRole,
    /// Position in the list of notes: notes are listed by `(order, id)` (FR-32).
    pub order: i64,
    /// The note's content.
    pub body: Body,
}

impl Note {
    /// The visible text, in the offsets a history step answers with.
    #[must_use]
    pub fn text(&self) -> String {
        self.body.visible_text()
    }
}

/// The calendar day a passage was cut, in the author's own time zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CutDate {
    year: u16,
    month: u8,
    day: u8,
}

impl CutDate {
    /// A day of the Gregorian calendar, or `None` when there is no such day.
    #[must_use]
    pub fn new(year: u16, month: u8, day: u8) -> Option<Self> {
        let leap =
            year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
        let days = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if leap => 29,
            2 => 28,
            _ => return None,
        };
        ((1..=9999).contains(&year) && (1..=days).contains(&day)).then_some(Self {
            year,
            month,
            day,
        })
    }

    /// The year, from 1 to 9999.
    #[must_use]
    pub fn year(self) -> u16 {
        self.year
    }

    /// The month, from 1 to 12.
    #[must_use]
    pub fn month(self) -> u8 {
        self.month
    }

    /// The day of the month, from 1.
    #[must_use]
    pub fn day(self) -> u8 {
        self.day
    }
}

/// What was set aside.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum DarlingKind {
    /// A passage cut from the text.
    #[default]
    Passage,
    /// The text of a deleted chapter. The chapter itself waits in the deletion
    /// archive of the book, so restoring brings back its identity too.
    Chapter,
}

/// Where a darling was set aside from (FR-33). It marks nothing in the chapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DarlingOrigin {
    /// The chapter the passage came from.
    pub chapter: Uuid,
    /// The title of that chapter when the passage was cut, if it had one. The
    /// chapter may be gone when the author reads the origin.
    pub title: Option<String>,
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
    /// What it is: a passage, or the text of a deleted chapter.
    pub kind: DarlingKind,
    /// The day it was cut; `None` when the file does not say.
    pub cut: Option<CutDate>,
    /// Where it came from; `None` when the origin is unknown.
    pub origin: Option<DarlingOrigin>,
    /// Position in the list of Darlings: listed by `(order, id)`.
    pub order: i64,
    /// The set-aside content.
    pub body: Body,
}

impl Darling {
    /// The words of the Darling for its author to read: a scene break is three
    /// asterisks, a placeholder is its reminder in brackets and so is a footnote.
    #[must_use]
    pub fn reading_text(&self) -> String {
        // The stored body keeps identifiers as source; reading types them again.
        plain_text(&parse_body(&serialise_body(&self.body)), Reminders::Shown)
    }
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
    /// The sketch of the section: what happens in it, in the author's words.
    pub card: Body,
    /// The author closed the sketch shown beside the text of the section.
    pub dismissed: bool,
}

/// What a loose card holds, and so where it can go back to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LooseKind {
    /// A section, or an idea for one.
    Section,
    /// A whole chapter.
    Chapter {
        /// The title it had.
        title: Option<String>,
        /// What page of the book it was.
        page: ChapterKind,
    },
}

/// A section or a chapter that waits outside the manuscript (OUT-07).
///
/// It keeps the identifier it had in the text, so its sketch and its notes stay
/// where they are stored: a [`SectionNote`] for a section, a [`Note`] that targets
/// it for a chapter. A card without prose is an idea. Its words are not counted
/// and not exported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LooseCard {
    /// The identifier of the section or of the chapter.
    pub id: Uuid,
    /// What it is.
    pub kind: LooseKind,
    /// Position in the list of loose cards: listed by `(order, id)`.
    pub order: i64,
    /// The prose, as an item body: identifiers inside it are kept as source.
    pub body: Body,
}

impl LooseCard {
    /// The prose with its identifiers typed, as a chapter holds it.
    #[must_use]
    pub fn text_body(&self) -> Body {
        parse_body(&serialise_body(&self.body))
    }

    /// The prose for its author to read: a scene break is three asterisks and a
    /// placeholder is its reminder in brackets.
    #[must_use]
    pub fn reading_text(&self) -> String {
        plain_text(&self.text_body(), Reminders::Shown)
    }

    /// Every identifier of the text that waits with the card, its own included
    /// when it is a section.
    pub(crate) fn identifiers(&self) -> HashSet<InTextId> {
        let mut ids = HashSet::new();
        collect_identifiers(&self.text_body(), &mut ids);
        if self.kind == LooseKind::Section {
            ids.insert(InTextId::Section(SectionId::from_uuid(self.id)));
        }
        ids
    }

    /// Whether what `target` names waits with this card.
    pub(crate) fn holds(&self, target: NoteTarget) -> bool {
        match target {
            NoteTarget::Book => false,
            NoteTarget::Chapter(id) => self.kind != LooseKind::Section && self.id == id,
            NoteTarget::Section(id) => self.identifiers().contains(&InTextId::Section(id)),
            NoteTarget::Anchor(id) => self.identifiers().contains(&InTextId::Anchor(id)),
        }
    }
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
            role: NoteRole::Page,
            id: NoteId::new(),
            target: NoteTarget::Book,
            order: 0,
            body: body("n"),
        };
        let darling = Darling {
            kind: DarlingKind::Passage,
            cut: None,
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
    fn a_cut_date_is_a_real_day() {
        for (year, month, day) in [(2026, 12, 25), (2024, 2, 29), (2000, 2, 29), (1, 1, 1)] {
            let date = CutDate::new(year, month, day).unwrap();
            assert_eq!((date.year(), date.month(), date.day()), (year, month, day));
        }
        for (year, month, day) in [
            (2026, 2, 29),
            (1900, 2, 29),
            (2026, 4, 31),
            (2026, 13, 1),
            (2026, 0, 1),
            (2026, 1, 0),
            (0, 1, 1),
        ] {
            assert_eq!(CutDate::new(year, month, day), None);
        }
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
            title: None,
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
            dismissed: false,
        };
        assert_eq!(section.id, id);
        assert_eq!(section.card, body("card"));
    }
}
