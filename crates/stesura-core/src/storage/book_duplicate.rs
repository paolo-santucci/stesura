//! An independent copy of a book in its own library (LIB-04).
//!
//! The copy has the text, the notes and everything else the author wrote, under
//! identifiers of its own, so that nothing done to one book ever reaches the other. It
//! does not have the past of the original: its snapshots, the records of its deletions
//! and of its conflicts are of another book, and the words of a writing day were written
//! once.

use super::book_details::book_title;
use super::progress::{FOLDER as PROGRESS, GOAL_FILE};
use super::{durable_create, sync_directory, Library};
use crate::{Error, Result};
use std::fs;
use std::path::Path;
use uuid::Uuid;

/// The snapshots of a book, and the versions kept after a save met another change.
const HISTORY: &str = "history";
const CONFLICTS: &str = "conflicts";
/// Files kept as another application wrote them: copied byte by byte.
const IMPORTED: &str = super::imported_book::IMPORTED;

impl Library {
    /// Makes a copy of book `id` called `title`, complete or not at all, and returns its
    /// identifier. The copy is on no shelf yet, as after [`Library::create`]. The book
    /// is only read, under its lock.
    ///
    /// Reads and writes every file of the book: a long one takes a moment.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidTitle`]: `title` cannot be one.
    /// - [`Error::RecoveryRequired`]: an interrupted save is pending.
    /// - Those of [`Library::load`], for a book that is not whole and for a copy that
    ///   would not be. Nothing is left on disk then.
    pub fn duplicate_book(&self, id: Uuid, title: &str) -> Result<Uuid> {
        let title = book_title(title)?;
        let _lock = self.lock_book(id)?;
        self.require_no_pending(id)?;
        let from = self.book_folder(id);
        let copy = Uuid::new_v4();
        let mut renames = vec![(id.to_string(), copy.to_string())];
        name_items(&from, &mut renames)?;

        // Staged beside the books and read back as one of them before it appears.
        let stage = tempfile::tempdir_in(&self.books)?;
        let shelf = Library {
            root: self.root.clone(),
            books: stage.path().to_path_buf(),
        };
        let folder = shelf.book_folder(copy);
        fs::create_dir(&folder)?;
        copy_renamed(&from, &folder, &renames, true)?;
        shelf.change_book_details(copy, |details| details.title = title)?;
        shelf.load(copy)?;
        // The lock of the check stays behind.
        match fs::remove_file(folder.join(".write-lock")) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        fs::rename(&folder, self.book_folder(copy))?;
        sync_directory(&self.books)?;
        Ok(copy)
    }
}

/// Gives a new identifier to every file below `folder` that is named by one: the
/// chapters, their sections, the notes, the Darlings and the loose cards.
fn name_items(folder: &Path, renames: &mut Vec<(String, String)>) -> Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name();
        if entry.file_type()?.is_dir() {
            if ![HISTORY, CONFLICTS, IMPORTED]
                .iter()
                .any(|own| name == *own)
            {
                name_items(&entry.path(), renames)?;
            }
            continue;
        }
        let stem = name.to_str().and_then(|name| {
            let script = || name.strip_suffix(".fountain");
            name.strip_suffix(".md").or_else(script)
        });
        if let Some(id) = stem.filter(|stem| Uuid::parse_str(stem).is_ok()) {
            renames.push((id.to_owned(), Uuid::new_v4().to_string()));
        }
    }
    Ok(())
}

/// Copies the files below `from` into the existing folder `to` with `renames` applied to
/// their names and text. `is_top` is true for the folder of the book itself.
///
/// The identifiers are random, so an equal text elsewhere is the same identifier.
fn copy_renamed(from: &Path, to: &Path, renames: &[(String, String)], is_top: bool) -> Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        // Hidden files are the working files of Stesura and the records of deletions.
        let is_past = name.as_encoded_bytes().starts_with(b".")
            || (is_top && (name == HISTORY || name == CONFLICTS));
        if is_past {
            continue;
        }
        let kind = entry.file_type()?;
        if is_top && name == PROGRESS && kind.is_dir() {
            let goal = entry.path().join(GOAL_FILE);
            if fs::symlink_metadata(&goal).is_ok_and(|entry| entry.is_file()) {
                fs::create_dir(to.join(&name))?;
                durable_create(&to.join(&name).join(GOAL_FILE), &fs::read(goal)?)?;
                sync_directory(&to.join(&name))?;
            }
            continue;
        }
        let is_original = is_top && name == IMPORTED;
        let renames = if is_original { &[] } else { renames };
        let target = match name.to_str() {
            Some(name) => to.join(renamed(name, renames)),
            None => to.join(&name),
        };
        if kind.is_dir() {
            fs::create_dir(&target)?;
            copy_renamed(&entry.path(), &target, renames, false)?;
        } else if kind.is_file() {
            // A file that is not text is one the book could not read either.
            let data = match String::from_utf8(fs::read(entry.path())?) {
                Ok(text) => renamed(&text, renames).into_bytes(),
                Err(raw) => raw.into_bytes(),
            };
            durable_create(&target, &data)?;
        } else {
            return Err(Error::InvalidBook);
        }
    }
    sync_directory(to)?;
    Ok(())
}

fn renamed(text: &str, renames: &[(String, String)]) -> String {
    let mut text = text.to_owned();
    for (from, to) in renames {
        if text.contains(from) {
            text = text.replace(from, to);
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_session::{EditingSession, NoteSlot, NoteSubject};
    use crate::manuscript::{Manuscript, NoteRole, NoteTarget};
    use crate::storage::tests::snapshot;
    use std::collections::HashSet;

    fn library() -> (tempfile::TempDir, Library) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        (root, library)
    }

    /// The names of every file below `folder`.
    fn names(folder: &Path) -> HashSet<String> {
        let paths = snapshot(folder).into_iter();
        let name = |path: &Path| path.file_name().unwrap().to_string_lossy().into_owned();
        paths
            .map(|(path, _)| name(Path::new(&path)))
            .filter(|name| name.ends_with(".md"))
            .collect()
    }

    #[test]
    fn a_copy_of_a_screenplay_is_a_screenplay_with_a_file_of_its_own() {
        let (_root, library) = library();
        let body = crate::fountain::parse("INT. BAR - NIGHT\n\nRain.\n");
        let id = library
            .create_screenplay(&body, "Night Ferry", None, "en-US")
            .unwrap();
        let before = snapshot(&library.book_folder(id));

        let copy = library.duplicate_book(id, "Night Ferry (copy)").unwrap();

        assert_eq!(snapshot(&library.book_folder(id)), before);
        let (one, two) = (library.load(id).unwrap(), library.load(copy).unwrap());
        assert_ne!(one.manifest.chapters[0].id, two.manifest.chapters[0].id);
        assert_ne!(one.manifest.chapters[0].file, two.manifest.chapters[0].file);
        assert!(*two.load_report() == Default::default());
        let text = |book| Manuscript::from_book(book).unwrap().project().text;
        assert_eq!(text(&one), text(&two));
    }

    #[test]
    fn a_copy_has_the_whole_text_under_identifiers_of_its_own() {
        let (_root, library) = library();
        let mut book = library.create("Il ponte", "it-IT").unwrap();
        library.save(&mut book, "Elisa arrivò. 🌱").unwrap();
        library
            .append_chapter(&mut book, Some("Le scale"), "Buio.")
            .unwrap();
        let id = book.manifest.book.id;
        let chapter = book.manifest.chapters[0].id;
        let mut session = EditingSession::open(library.clone(), id).unwrap();
        let slot = NoteSlot {
            subject: NoteSubject {
                target: NoteTarget::Chapter(chapter),
                role: NoteRole::Page,
            },
            id: None,
        };
        let _ = session.write_note(slot, "Da rivedere").unwrap();
        session.flush_and_wait().unwrap();
        drop(session);
        library.set_book_goal(id, Some(80_000)).unwrap();
        let before = snapshot(&library.book_folder(id));

        let copy = library.duplicate_book(id, " Il ponte (copia) ").unwrap();

        assert_eq!(snapshot(&library.book_folder(id)), before);
        let (one, two) = (library.load(id).unwrap(), library.load(copy).unwrap());
        assert_eq!(two.manifest.book.title, "Il ponte (copia)");
        assert_eq!(two.manifest.chapters[1].title.as_deref(), Some("Le scale"));
        assert!(*two.load_report() == Default::default());
        let text = |book| Manuscript::from_book(book).unwrap().project().text;
        assert_eq!(text(&one), text(&two));
        assert_eq!(two.document().notes().len(), 1);
        let (own, others) = (
            names(&library.book_folder(copy)),
            names(&library.book_folder(id)),
        );
        assert_eq!(own.len(), others.len());
        assert!(own.is_disjoint(&others), "{own:?}");
        assert_eq!(library.book_goal(copy).unwrap(), Some(80_000));
        assert!(!library.book_folder(copy).join(HISTORY).exists());
        assert_eq!(library.list().unwrap().books.len(), 2);
    }

    #[test]
    fn a_copy_has_the_covers_of_the_book() {
        use crate::storage::CoverChoice;
        let (_root, library) = library();
        let id = library.create("Il ponte", "it-IT").unwrap();
        let id = id.manifest.book.id;
        let picture = b"\x89PNG\r\n\x1a\n\xff synthetic";
        library
            .add_book_cover(id, CoverChoice::Picture, picture)
            .unwrap();

        let copy = library.duplicate_book(id, "Copia").unwrap();

        let covers = library.book_covers(copy).unwrap();
        let (choice, file) = covers.shown().unwrap();
        assert_eq!(choice, CoverChoice::Picture);
        assert_eq!(library.read_book_cover(copy, file).unwrap(), picture);
        assert_ne!(library.cover_path(copy, file), library.cover_path(id, file));
    }

    #[test]
    fn a_refused_copy_leaves_the_library_as_it_was() {
        let (_root, library) = library();
        let id = library
            .create("Il ponte", "it-IT")
            .unwrap()
            .manifest
            .book
            .id;
        assert!(library.duplicate_book(id, " ").is_err());
        let folder = library.book_folder(id);
        fs::write(folder.join("manuscript").join("x"), [0xff]).unwrap();
        fs::remove_file(folder.join(&library.load(id).unwrap().manifest.chapters[0].file)).unwrap();
        assert!(library.duplicate_book(id, "Copia").is_err());
        fs::write(folder.join(".pending-save.toml"), "x").unwrap();
        assert!(matches!(
            library.duplicate_book(id, "Copia"),
            Err(Error::RecoveryRequired)
        ));
        assert_eq!(fs::read_dir(&library.books).unwrap().count(), 1);
    }
}
