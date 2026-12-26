//! What stands on a page that has no words of its own (DOC-04, mockup 07).
//!
//! An empty Dedication shows how one starts, and the Contents show the titles of
//! the book: they are generated and never typed. Neither is part of the text, so
//! every layout draws them in the place of the text, like the sketch of an empty
//! section. The PDF has the Contents from the page composer, with page numbers.

use gettextrs::{gettext, pgettext};
use stesura_core::manuscript::{Manuscript, SectionId};
use stesura_core::page_kind::{ChapterKind, PageGroup};
use uuid::Uuid;

use super::chapter_label;

/// The space before a title that is under a Part.
const UNDER_A_PART: &str = "\u{2003}\u{2003}";

/// What a note on a page belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NoteKey {
    /// The sketch of a section, which the author can close.
    Section(SectionId),
    /// The words in the place of the text of a page.
    Page(Uuid),
}

/// How a note is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NoteLook {
    /// Italics, from the edge of the text.
    Sketch,
    /// Italics in the middle, where the text of the page will be.
    Prompt,
    /// Upright lines, as many as the page holds.
    Contents,
}

/// The words in the place of the text of one page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct StandIn {
    pub(super) page: Uuid,
    pub(super) text: String,
    pub(super) look: NoteLook,
    /// What it is, for assistive technology.
    pub(super) name: String,
}

/// The words for every page of `book` that needs them, in reading order.
pub(super) fn stand_ins(book: &Manuscript) -> Vec<StandIn> {
    let pages = book.chapters().iter();
    let empty = pages.filter(|page| page.body().offsets().len() == 0);
    empty
        .filter_map(|page| {
            let (text, look) = match page.kind() {
                ChapterKind::Dedication => (
                    pgettext("the start of a dedication", "For…"),
                    NoteLook::Prompt,
                ),
                ChapterKind::Contents => {
                    let lines = titles(book);
                    if lines.is_empty() {
                        let prompt = gettext("The titles of the chapters appear here.");
                        (prompt, NoteLook::Prompt)
                    } else {
                        (lines.join("\n"), NoteLook::Contents)
                    }
                }
                _ => return None,
            };
            Some(StandIn {
                page: page.id(),
                text,
                look,
                name: chapter_label::kind_name(page.kind()),
            })
        })
        .collect()
}

/// One line for each page after the front of the book that has a heading, those
/// of the chapters after a Part a step to the right, as in the PDF.
fn titles(book: &Manuscript) -> Vec<String> {
    let mut is_in_part = false;
    let pages = book.chapters().iter().zip(book.page_roles());
    pages
        .filter(|(_, role)| role.kind.group() != PageGroup::Front)
        .filter_map(|(page, role)| {
            is_in_part |= role.kind == ChapterKind::Part;
            let is_under = is_in_part
                && matches!(
                    role.kind,
                    ChapterKind::Chapter | ChapterKind::UnnumberedChapter
                );
            let title = chapter_label::entry(role, page.title())?;
            Some(if is_under {
                format!("{UNDER_A_PART}{title}")
            } else {
                title
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::editing_session::{EditingSession, StructuralRequest};
    use stesura_core::storage::Library;

    fn session(titles: &[Option<&str>]) -> (tempfile::TempDir, EditingSession) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "en-US").unwrap();
        for title in &titles[1..] {
            library.append_chapter(&mut book, *title, "text").unwrap();
        }
        let first = book.manifest.chapters[0].id;
        library.save_chapter(&mut book, first, "text").unwrap();
        let mut session = EditingSession::open(library, book.manifest.book.id).unwrap();
        let rename = StructuralRequest::Rename {
            chapter: first,
            title: titles[0].map(str::to_owned),
        };
        session.execute(rename).unwrap();
        (root, session)
    }

    fn add(session: &mut EditingSession, kind: ChapterKind, beside: usize) {
        let current = session.manuscript().chapters()[beside].id();
        session.add_page(kind, current).unwrap();
    }

    #[test]
    fn the_contents_list_the_titles_after_the_front() {
        let (_root, mut session) = session(&[Some("Ferry"), None]);
        add(&mut session, ChapterKind::Part, 0);
        add(&mut session, ChapterKind::Epilogue, 0);
        add(&mut session, ChapterKind::Contents, 0);
        add(&mut session, ChapterKind::Dedication, 0);
        let found = stand_ins(session.manuscript());
        let texts: Vec<_> = found.iter().map(|own| (own.look, &*own.text)).collect();
        let contents =
            "Part I\n\u{2003}\u{2003}Chapter 1 – Ferry\n\u{2003}\u{2003}Chapter 2\nEpilogue";
        assert_eq!(
            texts,
            [(NoteLook::Prompt, "For…"), (NoteLook::Contents, contents)]
        );
    }

    #[test]
    fn the_contents_of_one_untitled_story_say_what_they_are_for() {
        let (_root, mut session) = session(&[None]);
        add(&mut session, ChapterKind::Contents, 0);
        let found = stand_ins(session.manuscript());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].look, NoteLook::Prompt);
    }

    #[test]
    fn a_page_with_words_and_an_empty_chapter_have_nothing_in_their_place() {
        let (_root, mut session) = session(&[None]);
        add(&mut session, ChapterKind::Chapter, 0);
        assert_eq!(stand_ins(session.manuscript()), []);
    }
}
