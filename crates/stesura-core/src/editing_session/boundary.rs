//! Decisions about edits that touch the virtual chapter separator.
//!
//! The decision is pure: it reads a [`Manuscript`] and a [`Manifest`] and keeps
//! no session state. A range that is exactly one separator, reached by Backspace
//! at the start of a chapter or by Delete at the end of the previous one, has a
//! [`BoundaryKey`] (OQ-M5-07). A merge that would absorb a titled chapter or a
//! chapter that opens with a marked section, or join pages of different kinds, is
//! refused with a typed
//! [`BoundaryRefusal`] (OQ-01, OQ-02).
//!
//! Callers decide whether to ask: typing over exactly a separator (EC-26) never
//! asks for a key, and a range that holds text next to the separator (EC-25) has
//! none because it is not exactly the separator.

use super::change_report::HistoryStep;
use super::failure::SessionError;
use super::structure::StructuralRequest;
use super::EditingSession;
use crate::document::model::SectionMark;
use crate::manuscript::{Manuscript, Position};
use crate::page_kind::ChapterKind;
use crate::storage::Manifest;
use crate::{Error, Result};
use uuid::Uuid;

/// The two chapters on either side of one virtual separator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundaryKey {
    /// The chapter before the separator, which stays.
    pub retained: Uuid,
    /// The chapter after the separator, which a merge would absorb.
    pub removed: Uuid,
}

/// Why a merge across a separator is not allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundaryRefusal {
    /// The chapter that would be absorbed has a title.
    TitledChapter,
    /// The chapter that would be absorbed opens with a marked section.
    MarkedSection,
    /// One of the two is a page of its own, such as a Part or a prologue, not a
    /// chapter that goes on in the other.
    OtherKind,
}

/// What joining two chapters across a separator did.
#[derive(Debug, PartialEq, Eq)]
pub enum BoundaryOutcome {
    /// The chapters were merged as one history entry.
    Joined(HistoryStep),
    /// The merge is not allowed; nothing changed.
    Refused(BoundaryRefusal),
}

impl EditingSession {
    /// Merge the chapter after the separator of `key` into the one before it,
    /// as one history entry with the caret at the join (FR-11), or say why it
    /// is not allowed (FR-12). The open group is closed first.
    ///
    /// The title and the opening section of the absorbed chapter are read from
    /// the manifest and the live text, so a refusal costs no flush and changes
    /// nothing. Otherwise every earlier edit is made durable, and the merge
    /// runs like [`EditingSession::execute`] with a merge request.
    ///
    /// # Errors
    /// [`SessionError::Rejected`] with [`Error::InvalidLocation`] when the two
    /// chapters are not adjacent in this order (EC-27), or with
    /// [`Error::DuplicateIdentifier`] or [`Error::ProtectedContent`] when
    /// `Body::merged` cannot join the bodies (EC-23). [`SessionError::Storage`]
    /// when the barrier or the merge write fails; memory and history are then as
    /// before the call.
    pub fn join_at_boundary(
        &mut self,
        key: BoundaryKey,
    ) -> std::result::Result<BoundaryOutcome, SessionError> {
        self.close_group();
        let reason = refusal(&self.manifest, &self.live, key).map_err(SessionError::Rejected)?;
        if let Some(reason) = reason {
            return Ok(BoundaryOutcome::Refused(reason));
        }
        self.flush_and_wait().map_err(SessionError::Storage)?;
        // The flush can give the absorbed chapter's first section an identity,
        // which makes it a marked section.
        let reason = refusal(&self.manifest, &self.live, key).map_err(SessionError::Rejected)?;
        if let Some(reason) = reason {
            return Ok(BoundaryOutcome::Refused(reason));
        }
        let request = StructuralRequest::Merge {
            retained: key.retained,
            removed: key.removed,
        };
        match self.apply_request(&request)? {
            Some(step) => Ok(BoundaryOutcome::Joined(step)),
            // A merge of two chapters always removes one from the manifest.
            None => Err(SessionError::Rejected(Error::InvalidStructuralEdit)),
        }
    }
}

/// The key of the separator that `start..end` selects, when it selects exactly
/// that separator and nothing else.
///
/// Backspace at the start of a chapter and Delete at the end of the previous
/// one both arrive as the same range, so they share one key (OQ-M5-07). There
/// is no key for the start of the first chapter, the end of the last, a
/// single-chapter book (EC-06, EC-07), or a range with text beside the
/// separator (EC-25). The manifest order must also list the two chapters next
/// to each other, otherwise there is no key.
#[must_use]
pub fn decide(
    manuscript: &Manuscript,
    manifest: &Manifest,
    start: Position,
    end: Position,
) -> Option<BoundaryKey> {
    let (retained, removed) = manuscript.separator_only(start, end)?;
    let index = manifest.chapters.iter().position(|c| c.id == retained)?;
    let next = manifest.chapters.get(index + 1)?;
    (next.id == removed).then_some(BoundaryKey { retained, removed })
}

/// Why merging across `key` is refused, or `None` when it may proceed.
///
/// The title is read from the manifest only, with no storage access. When the
/// absorbed chapter has a title and also opens with a marked section, the
/// title is reported (OQ-M5-29b).
///
/// # Errors
/// [`Error::InvalidLocation`] when a chapter of the key is unknown or the two
/// are not adjacent in manifest order, in that order (EC-27).
pub fn refusal(
    manifest: &Manifest,
    manuscript: &Manuscript,
    key: BoundaryKey,
) -> Result<Option<BoundaryRefusal>> {
    let index = manifest
        .chapters
        .iter()
        .position(|chapter| chapter.id == key.retained)
        .ok_or(Error::InvalidLocation)?;
    let absorbed = manifest
        .chapters
        .get(index + 1)
        .filter(|chapter| chapter.id == key.removed)
        .ok_or(Error::InvalidLocation)?;
    let retained = manifest.chapters[index].kind;
    if absorbed.kind != ChapterKind::Chapter || !retained.tells_story() {
        return Ok(Some(BoundaryRefusal::OtherKind));
    }
    if absorbed.title.is_some() {
        return Ok(Some(BoundaryRefusal::TitledChapter));
    }
    let body = manuscript
        .chapters()
        .iter()
        .find(|chapter| chapter.id() == key.removed)
        .ok_or(Error::InvalidLocation)?
        .body();
    if matches!(body.first_section(), SectionMark::Marked(_)) {
        return Ok(Some(BoundaryRefusal::MarkedSection));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::model::{Body, ChapterDocument, SectionId};
    use crate::markdown::parse_body;
    use crate::storage::{Book, BookFormat, Chapter, ChapterKind};

    fn at(chapter: Uuid, offset: usize) -> Position {
        Position { chapter, offset }
    }

    fn chapter(id: Uuid, title: Option<&str>, body: Body) -> ChapterDocument {
        ChapterDocument::new(id, title.map(str::to_owned), body)
    }

    fn marked(text: &str) -> Body {
        let plain = parse_body(text);
        Body::new(
            SectionMark::Marked(SectionId::from_uuid(Uuid::new_v4())),
            plain.blocks().to_vec(),
            plain.ending(),
        )
        .unwrap()
    }

    fn manifest_of(chapters: &[ChapterDocument]) -> Manifest {
        Manifest {
            schema_version: 2,
            book: Book {
                id: Uuid::new_v4(),
                title: "Book".into(),
                language: "en".into(),
                format: BookFormat::Novel,
                restart_numbering_by_part: false,
                author: None,
                cover_seed: None,
            },
            chapters: chapters
                .iter()
                .map(|c| Chapter {
                    id: c.id(),
                    kind: ChapterKind::Chapter,
                    title: c.title().map(str::to_owned),
                    file: format!("manuscript/{}.md", c.id()),
                })
                .collect(),
        }
    }

    /// c1 "ab", c2 "cd" untitled, c3 titled "Three".
    fn book(c2_body: Option<Body>, c2_title: Option<&str>) -> (Manuscript, Manifest, [Uuid; 3]) {
        let ids = [Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4()];
        let chapters = vec![
            chapter(ids[0], None, parse_body("ab")),
            chapter(
                ids[1],
                c2_title,
                c2_body.unwrap_or_else(|| parse_body("cd")),
            ),
            chapter(ids[2], Some("Three"), parse_body("ef")),
        ];
        let manifest = manifest_of(&chapters);
        (Manuscript::new(chapters).unwrap(), manifest, ids)
    }

    #[test]
    fn exact_separator_gives_a_key_and_an_untitled_chapter_is_not_refused() {
        let (manuscript, manifest, [c1, c2, _]) = book(None, None);
        let key = decide(&manuscript, &manifest, at(c1, 2), at(c2, 0)).unwrap();
        assert_eq!(
            key,
            BoundaryKey {
                retained: c1,
                removed: c2
            }
        );
        assert_eq!(refusal(&manifest, &manuscript, key).unwrap(), None);
    }

    #[test]
    fn absorbing_a_titled_chapter_is_refused() {
        let (manuscript, manifest, [_, c2, c3]) = book(None, None);
        let key = decide(&manuscript, &manifest, at(c2, 2), at(c3, 0)).unwrap();
        assert_eq!(
            refusal(&manifest, &manuscript, key).unwrap(),
            Some(BoundaryRefusal::TitledChapter)
        );
    }

    #[test]
    fn absorbing_a_chapter_that_opens_with_a_marked_section_is_refused() {
        let (manuscript, manifest, [c1, c2, _]) = book(Some(marked("cd")), None);
        let key = decide(&manuscript, &manifest, at(c1, 2), at(c2, 0)).unwrap();
        assert_eq!(
            refusal(&manifest, &manuscript, key).unwrap(),
            Some(BoundaryRefusal::MarkedSection)
        );
    }

    #[test]
    fn titled_and_marked_reports_the_title() {
        let (manuscript, manifest, [c1, c2, _]) = book(Some(marked("cd")), Some("Two"));
        let key = decide(&manuscript, &manifest, at(c1, 2), at(c2, 0)).unwrap();
        assert_eq!(
            refusal(&manifest, &manuscript, key).unwrap(),
            Some(BoundaryRefusal::TitledChapter)
        );
    }

    #[test]
    fn separator_with_text_on_either_side_has_no_key() {
        let (manuscript, manifest, [c1, c2, _]) = book(None, None);
        assert_eq!(decide(&manuscript, &manifest, at(c1, 1), at(c2, 0)), None);
        assert_eq!(decide(&manuscript, &manifest, at(c1, 2), at(c2, 1)), None);
    }

    #[test]
    fn first_chapter_start_and_single_chapter_book_have_no_key() {
        let (manuscript, manifest, [c1, ..]) = book(None, None);
        assert_eq!(decide(&manuscript, &manifest, at(c1, 0), at(c1, 0)), None);
        let id = Uuid::new_v4();
        let only = vec![chapter(id, None, parse_body("ab"))];
        let manifest = manifest_of(&only);
        let manuscript = Manuscript::new(only).unwrap();
        assert_eq!(decide(&manuscript, &manifest, at(id, 0), at(id, 0)), None);
        assert_eq!(decide(&manuscript, &manifest, at(id, 2), at(id, 2)), None);
    }

    #[test]
    fn last_chapter_end_has_no_key() {
        let (manuscript, manifest, [.., c3]) = book(None, None);
        assert_eq!(decide(&manuscript, &manifest, at(c3, 2), at(c3, 2)), None);
    }

    #[test]
    fn key_for_chapters_that_are_not_adjacent_is_an_invalid_location() {
        let (manuscript, manifest, [c1, _, c3]) = book(None, None);
        let key = BoundaryKey {
            retained: c1,
            removed: c3,
        };
        assert!(matches!(
            refusal(&manifest, &manuscript, key),
            Err(Error::InvalidLocation)
        ));
        let reversed = BoundaryKey {
            retained: c3,
            removed: c1,
        };
        assert!(matches!(
            refusal(&manifest, &manuscript, reversed),
            Err(Error::InvalidLocation)
        ));
        let unknown = BoundaryKey {
            retained: c1,
            removed: Uuid::new_v4(),
        };
        assert!(matches!(
            refusal(&manifest, &manuscript, unknown),
            Err(Error::InvalidLocation)
        ));
    }
}
