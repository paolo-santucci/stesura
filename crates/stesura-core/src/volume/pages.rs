//! Adding a page to a volume and moving one, with the place of its books (BND-02).
//!
//! The pages are those of a book, so an [`EditingSession`] writes them, with its checks and
//! its recovery; the place of the books is in the line of the volume. When the second
//! write fails the pages are right and the books are where they usually go.

use super::{place_of_new, BooksPlace};
use crate::editing_session::{EditingSession, SessionError, StructuralRequest};
use crate::page_kind::ChapterKind;
use crate::storage::{Library, Volume};
use uuid::Uuid;

/// Adds an empty page of `kind` where a publisher puts it, and returns its identifier.
///
/// # Errors
/// As [`EditingSession::add_page`].
pub fn add_page(
    library: &Library,
    volume: &Volume,
    kind: ChapterKind,
) -> Result<Uuid, SessionError> {
    let mut session = open(library, volume)?;
    let old = pages_of(&session);
    let kinds: Vec<_> = old.iter().map(|(_, kind)| *kind).collect();
    let (index, before) = place_of_new(kind, &kinds, volume.books.index(&old));
    session.add_page(kind, old[0].0)?;
    let known = |id: Uuid| old.iter().any(|(page, _)| *page == id);
    let added = pages_of(&session).into_iter().find(|(id, _)| !known(*id));
    let (added, _) = added.ok_or(SessionError::Rejected(crate::Error::InvalidLocation))?;
    session.execute(StructuralRequest::Reorder {
        chapter: added,
        destination: index,
    })?;
    place_books(library, volume, &session, before)?;
    Ok(added)
}

/// Moves `page` to position `to` among the pages of `volume`, of which `before` then stand
/// before the books.
///
/// # Errors
/// As [`EditingSession::execute`].
pub fn move_page(
    library: &Library,
    volume: &Volume,
    page: Uuid,
    to: usize,
    before: usize,
) -> Result<(), SessionError> {
    let mut session = open(library, volume)?;
    session.execute(StructuralRequest::Reorder {
        chapter: page,
        destination: to,
    })?;
    place_books(library, volume, &session, before)
}

fn open(library: &Library, volume: &Volume) -> Result<EditingSession, SessionError> {
    EditingSession::open(library.volume_pages(), volume.id).map_err(SessionError::Rejected)
}

fn pages_of(session: &EditingSession) -> Vec<(Uuid, ChapterKind)> {
    let pages = session.manuscript().chapters().iter();
    pages.map(|page| (page.id(), page.kind())).collect()
}

fn place_books(
    library: &Library,
    volume: &Volume,
    session: &EditingSession,
    before: usize,
) -> Result<(), SessionError> {
    let books = BooksPlace::at(before, &pages_of(session));
    let written = library.change_volume(volume.id, |volume| volume.books = books);
    written.map(drop).map_err(SessionError::Rejected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::VolumeName;
    use ChapterKind::*;

    fn bound() -> (tempfile::TempDir, Library, Volume) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let name = VolumeName {
            title: "Fari",
            author: None,
            language: "it-IT",
        };
        let volume = library.bind_shelf(Uuid::new_v4(), name).unwrap();
        (root, library, volume)
    }

    /// The pages on disk and how many stand before the books.
    fn kinds(library: &Library) -> (Vec<ChapterKind>, usize) {
        let volume = library.volumes().unwrap()[0];
        let session = open(library, &volume).unwrap();
        let pages = pages_of(&session);
        let before = volume.books.index(&pages);
        (pages.into_iter().map(|(_, kind)| kind).collect(), before)
    }

    #[test]
    fn a_new_page_goes_where_a_publisher_puts_it() {
        let (_root, library, _) = bound();
        assert_eq!(kinds(&library), (vec![Copyright, AboutTheAuthor], 1));
        for (kind, pages, before) in [
            (Epigraph, vec![Copyright, Epigraph, AboutTheAuthor], 2),
            (
                Epilogue,
                vec![Copyright, Epigraph, Epilogue, AboutTheAuthor],
                2,
            ),
        ] {
            let volume = library.volumes().unwrap()[0];
            let added = add_page(&library, &volume, kind).unwrap();
            assert_eq!(kinds(&library), (pages, before));
            let book = library.volume_pages().load(volume.id).unwrap();
            assert!(book.manifest.chapters.iter().any(|page| page.id == added));
        }
    }

    #[test]
    fn a_page_moves_past_the_books_and_stays_there() {
        let (_root, library, volume) = bound();
        let book = library.volume_pages().load(volume.id).unwrap();
        let copyright = book.manifest.chapters[0].id;

        move_page(&library, &volume, copyright, 0, 0).unwrap();
        assert_eq!(kinds(&library), (vec![Copyright, AboutTheAuthor], 0));
        // A move among the pages keeps the books where they are.
        move_page(&library, &volume, copyright, 1, 2).unwrap();
        assert_eq!(kinds(&library), (vec![AboutTheAuthor, Copyright], 2));
    }
}
