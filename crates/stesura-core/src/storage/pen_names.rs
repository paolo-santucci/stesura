//! The pen names of a library, `pen-names.toml` at the library root: who the shelves
//! belong to (LIB-05).
//!
//! The file only says which shelves are whose. The shelves, their order and their books
//! stay in `shelves.toml`, and the name in use is the author that file signs new books
//! with. A build without pen names therefore shows every shelf and every book, and what
//! it changes needs no repair here: [`PenNames::settled`] gives a shelf nobody owns to
//! the first name.
//!
//! A book is signed in its own manifest. A command that gives books to another name
//! signs them again only where the old name stands: another signature is the author's.

use super::book_details::author_name;
use super::shelves_file::{ShelfPlace, Shelves};
use super::{settings_file, Library};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use uuid::Uuid;

pub(super) const FILE_NAME: &str = "pen-names.toml";
const SCHEMA_VERSION: u32 = 1;

/// A name the author writes under, and its shelves from the top.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PenName {
    /// `None` for a library that signs its books with no name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default)]
    pub shelves: Vec<Uuid>,
}

/// The pen names of a library; there is always one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PenNames(Vec<PenName>);

/// The accepted and written shape of the file. An unknown key is refused, so that
/// nothing a later version wrote is dropped.
#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PenNamesFile {
    schema_version: u32,
    #[serde(default)]
    names: Vec<PenName>,
}

impl PenNames {
    /// The names in the order they were made.
    #[must_use]
    pub fn all(&self) -> &[PenName] {
        &self.0
    }

    /// The shelves of `name`; none for a name that is not there.
    #[must_use]
    pub fn shelves_of(&self, name: Option<&str>) -> &[Uuid] {
        let found = self.0.iter().find(|own| own.name.as_deref() == name);
        found.map_or(&[], |own| &own.shelves)
    }

    /// The names as `shelves` allows them: the author of new books is one of them, each
    /// shelf has one owner and stands in the order of the library. A shelf without an
    /// owner goes to the first name, and one that is gone to nobody.
    fn settled(stored: Vec<PenName>, shelves: &Shelves) -> Self {
        let mut names: Vec<PenName> = Vec::new();
        // Two entries of one name, after a merge by hand, are one name.
        for own in stored {
            match names.iter_mut().find(|kept| kept.name == own.name) {
                Some(kept) => kept.shelves.extend(own.shelves),
                None => names.push(own),
            }
        }
        let author = shelves.author();
        if !names.iter().any(|own| own.name.as_deref() == author) {
            names.push(PenName {
                name: author.map(str::to_owned),
                shelves: Vec::new(),
            });
        }
        let owner = |shelf: Uuid| names.iter().position(|own| own.shelves.contains(&shelf));
        let owners: Vec<_> = shelves.all().iter().map(|s| (s.id, owner(s.id))).collect();
        for own in &mut names {
            own.shelves.clear();
        }
        for (shelf, owner) in owners {
            names[owner.unwrap_or(0)].shelves.push(shelf);
        }
        Self(names)
    }

    fn index_of(&self, name: Option<&str>) -> Result<usize> {
        let mut names = self.0.iter();
        let found = names.position(|own| own.name.as_deref() == name);
        found.ok_or(Error::InvalidLocation)
    }
}

/// What a command did to the books of a pen name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SignedBooks {
    /// The books that carry the new name.
    pub signed: Vec<Uuid>,
    /// The books whose manifest could not be written. They kept the old signature and
    /// lost nothing.
    pub kept: Vec<Uuid>,
}

impl Library {
    /// The pen names, settled with `shelves`. Takes no lock and creates nothing.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidRegistry`]: `pen-names.toml` is not a regular file, or its
    ///   content is not a file of this version. It is not touched.
    /// - [`Error::Io`]: the read failed for another reason.
    pub fn pen_names(&self, shelves: &Shelves) -> Result<PenNames> {
        Ok(PenNames::settled(self.stored_pen_names()?, shelves))
    }

    fn stored_pen_names(&self) -> Result<Vec<PenName>> {
        let Some(source) = settings_file::read(&self.root, FILE_NAME)? else {
            return Ok(Vec::new());
        };
        let file: PenNamesFile = toml::from_str(&source).map_err(|_| Error::InvalidRegistry)?;
        if file.schema_version != SCHEMA_VERSION {
            return Err(Error::InvalidRegistry);
        }
        Ok(file.names)
    }

    /// Lets `change` edit the names, settled with the shelves on disk, and writes them.
    fn change_pen_names(&self, change: impl FnOnce(&mut Vec<PenName>) -> Result<()>) -> Result<()> {
        settings_file::replace(&self.root, FILE_NAME, || {
            let mut names = self.pen_names(&self.shelves()?)?.0;
            change(&mut names)?;
            let file = PenNamesFile {
                schema_version: SCHEMA_VERSION,
                names,
            };
            let source = toml::to_string_pretty(&file).map_err(|_| Error::Serialization)?;
            Ok(Some(source))
        })
    }

    /// Adds a pen name with an empty shelf, and signs new books with it.
    ///
    /// # Errors
    /// [`Error::InvalidTitle`] for a blank name, one with a control character or one
    /// that is there already; otherwise those of [`Library::pen_names`] and
    /// [`Library::change_shelves`]. An interruption can leave the name without being in
    /// use, or its shelf with the first name; no book is concerned.
    pub fn add_pen_name(&self, name: &str) -> Result<()> {
        let name = author_name(Some(name))?.ok_or(Error::InvalidTitle)?;
        let shelf = Uuid::new_v4();
        self.change_pen_names(|names| {
            if names.iter().any(|own| own.name.as_ref() == Some(&name)) {
                return Err(Error::InvalidTitle);
            }
            names.push(PenName {
                name: Some(name.clone()),
                shelves: vec![shelf],
            });
            Ok(())
        })?;
        self.change_shelves(&[], |shelves| {
            shelves.add_unnamed_shelf(shelf);
            shelves.set_author(Some(&name))
        })?;
        Ok(())
    }

    /// Signs new books with `name`, one of [`Library::pen_names`], and gives it a shelf
    /// when it has none.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for a name that is not there; otherwise as
    /// [`Library::add_pen_name`].
    pub fn use_pen_name(&self, name: Option<&str>) -> Result<()> {
        let names = self.pen_names(&self.shelves()?)?;
        let index = names.index_of(name)?;
        let missing = names.0[index].shelves.is_empty().then(Uuid::new_v4);
        // Written also without a new shelf: the name of now may be known only as the
        // author, and would be forgotten with it.
        self.change_pen_names(|names| {
            let own = names.iter_mut().find(|own| own.name.as_deref() == name);
            let own = own.ok_or(Error::InvalidLocation)?;
            own.shelves.extend(missing);
            Ok(())
        })?;
        self.change_shelves(&[], |shelves| {
            if let Some(shelf) = missing {
                shelves.add_unnamed_shelf(shelf);
            }
            shelves.set_author(name)
        })?;
        Ok(())
    }

    /// Records that `shelf`, just added, belongs to `name`.
    ///
    /// # Errors
    /// As [`Library::use_pen_name`].
    pub fn give_shelf(&self, shelf: Uuid, name: Option<&str>) -> Result<()> {
        self.change_pen_names(|names| {
            for own in names.iter_mut() {
                own.shelves.retain(|other| *other != shelf);
            }
            let own = names.iter_mut().find(|own| own.name.as_deref() == name);
            own.ok_or(Error::InvalidLocation)?.shelves.push(shelf);
            Ok(())
        })
    }

    /// Calls the pen name `from` by another name, and signs its books with it. `present`
    /// are the books of the library.
    ///
    /// # Errors
    /// Those of [`Library::add_pen_name`], and [`Error::InvalidLocation`] for a name that
    /// is not there. A book that cannot be signed is reported, not an error.
    pub fn rename_pen_name(
        &self,
        from: Option<&str>,
        to: &str,
        present: &[Uuid],
    ) -> Result<SignedBooks> {
        let to = author_name(Some(to))?.ok_or(Error::InvalidTitle)?;
        if from == Some(&to) {
            return Ok(SignedBooks::default());
        }
        let books = self.books_of(from, present)?;
        let volumes = self.volumes_of(from)?;
        self.change_pen_names(|names| {
            if names.iter().any(|own| own.name.as_ref() == Some(&to)) {
                return Err(Error::InvalidTitle);
            }
            let own = names.iter_mut().find(|own| own.name.as_deref() == from);
            own.ok_or(Error::InvalidLocation)?.name = Some(to.clone());
            Ok(())
        })?;
        self.change_shelves(&[], |shelves| {
            if shelves.author() == from {
                shelves.set_author(Some(&to))?;
            }
            Ok(())
        })?;
        self.volume_pages().sign(&volumes, from, Some(&to));
        Ok(self.sign(&books, from, Some(&to)))
    }

    /// Takes the pen name `name` away. Its shelves go below those of `heir`, with their
    /// books, which are signed again: nothing is deleted.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] when one of the two is not there or both are the same,
    /// so the last name always stays; otherwise as [`Library::rename_pen_name`].
    pub fn remove_pen_name(
        &self,
        name: Option<&str>,
        heir: Option<&str>,
        present: &[Uuid],
    ) -> Result<SignedBooks> {
        let books = self.books_of(name, present)?;
        let volumes = self.volumes_of(name)?;
        let mut moved = Vec::new();
        self.change_pen_names(|names| {
            let settled = PenNames(names.clone());
            let (index, to) = (settled.index_of(name)?, settled.index_of(heir)?);
            if index == to {
                return Err(Error::InvalidLocation);
            }
            moved = names[index].shelves.clone();
            names[to].shelves.extend(moved.iter().copied());
            names.remove(index);
            Ok(())
        })?;
        self.change_shelves(&[], |shelves| {
            let last = shelves.all().len() - 1;
            for shelf in &moved {
                shelves.move_shelf(*shelf, last)?;
            }
            if shelves.author() == name {
                shelves.set_author(heir)?;
            }
            Ok(())
        })?;
        self.volume_pages().sign(&volumes, name, heir);
        Ok(self.sign(&books, name, heir))
    }

    /// Puts `book` in front of the first shelf of `name`, and signs it again when it
    /// carries the name it leaves.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for a name that is not there or has no shelf; otherwise
    /// as [`Library::change_shelves`]. A book that cannot be signed is reported.
    pub fn move_to_pen_name(
        &self,
        book: Uuid,
        name: Option<&str>,
        present: &[Uuid],
    ) -> Result<SignedBooks> {
        let shelves = self.shelves()?;
        let names = self.pen_names(&shelves)?;
        let first = names.shelves_of(name).first().copied();
        let shelf = first.ok_or(Error::InvalidLocation)?;
        let arranged = shelves.arranged(present);
        let from = arranged.iter().find(|shelf| shelf.books.contains(&book));
        let from = from.map(|shelf| shelf.id).ok_or(Error::InvalidLocation)?;
        let mut names = names.0.into_iter();
        let old = names.find(|own| own.shelves.contains(&from));
        let old = old.and_then(|own| own.name);
        self.change_shelves(present, |shelves| {
            let target = shelves.all().iter().find(|own| own.id == shelf);
            let leader = target.and_then(|own| own.books.iter().find(|other| **other != book));
            let place = leader.map_or(ShelfPlace::End, |leader| ShelfPlace::Before(*leader));
            shelves.place(book, shelf, place)
        })?;
        Ok(self.sign(&[book], old.as_deref(), name))
    }

    /// The books that stand on the shelves of `name`.
    fn books_of(&self, name: Option<&str>, present: &[Uuid]) -> Result<Vec<Uuid>> {
        let shelves = self.shelves()?;
        let names = self.pen_names(&shelves)?;
        let own: HashSet<_> = names.shelves_of(name).iter().copied().collect();
        let arranged = shelves.arranged(present).into_iter();
        let books = arranged.filter(|shelf| own.contains(&shelf.id));
        Ok(books.flat_map(|shelf| shelf.books).collect())
    }

    /// The volumes of the shelves of `name`, bound or not.
    fn volumes_of(&self, name: Option<&str>) -> Result<Vec<Uuid>> {
        let names = self.pen_names(&self.shelves()?)?;
        let own = names.shelves_of(name);
        let volumes = self.volumes()?.into_iter();
        let volumes = volumes.filter(|volume| own.contains(&volume.shelf));
        Ok(volumes.map(|volume| volume.id).collect())
    }

    /// Signs those of `books` that carry `from` with `to`. One that cannot be written
    /// does not stop the others: the shelves are already right, and the signature of a
    /// book can be changed in its details.
    fn sign(&self, books: &[Uuid], from: Option<&str>, to: Option<&str>) -> SignedBooks {
        let mut result = SignedBooks::default();
        for book in books {
            let mut is_own = false;
            let written = self.change_book_details(*book, |details| {
                is_own = details.author.as_deref() == from;
                if is_own {
                    details.author = to.map(str::to_owned);
                }
            });
            match written {
                Ok(_) if is_own => result.signed.push(*book),
                Ok(_) => {}
                Err(_) => result.kept.push(*book),
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct Fixture {
        root: tempfile::TempDir,
        library: Library,
        books: Vec<Uuid>,
    }

    /// Two books signed by "E. Marini", who signs new ones too.
    fn fixture() -> Fixture {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let books = ["Il ponte", "Le maree"].map(|title| {
            let book = library.create(title, "it-IT").unwrap();
            let id = book.manifest.book.id;
            let sign = |details: &mut super::super::BookDetails| {
                details.author = Some("E. Marini".into());
            };
            library.change_book_details(id, sign).unwrap();
            id
        });
        library
            .change_shelves(&books, |shelves| shelves.set_author(Some("E. Marini")))
            .unwrap();
        Fixture {
            root,
            library,
            books: books.to_vec(),
        }
    }

    impl Fixture {
        /// Each name with the books on each of its shelves.
        fn names(&self) -> Vec<(Option<String>, Vec<Vec<Uuid>>)> {
            let shelves = self.library.shelves().unwrap();
            let names = self.library.pen_names(&shelves).unwrap();
            let arranged = shelves.arranged(&self.books);
            let books = |id: &Uuid| {
                let shelf = arranged.iter().find(|shelf| shelf.id == *id).unwrap();
                shelf.books.clone()
            };
            let names = names.0.into_iter();
            names
                .map(|own| (own.name, own.shelves.iter().map(books).collect()))
                .collect()
        }

        fn author_of(&self, book: Uuid) -> Option<String> {
            self.library.load(book).unwrap().manifest.book.author
        }
    }

    #[test]
    fn a_volume_is_signed_again_with_its_shelf() {
        let fixture = fixture();
        let library = &fixture.library;
        let shelf = library.shelves().unwrap().all()[0].id;
        let name = super::super::VolumeName {
            title: "Il mare",
            author: Some("E. Marini"),
            language: "it-IT",
        };
        let volume = library.bind_shelf(shelf, name).unwrap();
        library
            .rename_pen_name(Some("E. Marini"), "Elena Marini", &fixture.books)
            .unwrap();
        let pages = library.volume_pages().load(volume.id).unwrap();
        assert_eq!(pages.manifest.book.author, named("Elena Marini"));
    }

    fn named(name: &str) -> Option<String> {
        Some(name.to_owned())
    }

    #[test]
    fn a_library_without_the_file_has_the_name_it_signs_with_and_every_shelf() {
        let f = fixture();
        assert_eq!(f.names(), [(named("E. Marini"), vec![f.books.clone()])]);
        assert!(!f.root.path().join(FILE_NAME).exists());
    }

    #[test]
    fn a_new_name_has_a_shelf_of_its_own_and_signs_the_next_book() {
        let f = fixture();
        f.library.add_pen_name(" Livia Corsi ").unwrap();

        let names = f.names();
        assert_eq!(names[1], (named("Livia Corsi"), vec![vec![]]));
        assert_eq!(names[0].1[0].len(), 2);
        assert_eq!(f.library.shelves().unwrap().author(), Some("Livia Corsi"));
        for bad in ["Livia Corsi", " ", "a\nb"] {
            assert!(matches!(
                f.library.add_pen_name(bad),
                Err(Error::InvalidTitle)
            ));
        }
        f.library.use_pen_name(Some("E. Marini")).unwrap();
        assert_eq!(f.library.shelves().unwrap().author(), Some("E. Marini"));
        assert!(f.library.use_pen_name(Some("Nobody")).is_err());
    }

    #[test]
    fn a_book_moves_to_another_name_and_is_signed_with_it() {
        let f = fixture();
        f.library.add_pen_name("Livia Corsi").unwrap();
        let other = |details: &mut super::super::BookDetails| {
            details.author = Some("Anonimo".into());
        };
        f.library.change_book_details(f.books[1], other).unwrap();

        for book in &f.books {
            let livia = Some("Livia Corsi");
            f.library.move_to_pen_name(*book, livia, &f.books).unwrap();
        }

        let names = f.names();
        assert_eq!(names[0].1, [Vec::<Uuid>::new()]);
        assert_eq!(names[1].1, [vec![f.books[1], f.books[0]]]);
        assert_eq!(f.author_of(f.books[0]), named("Livia Corsi"));
        assert_eq!(f.author_of(f.books[1]), named("Anonimo"));
    }

    #[test]
    fn a_renamed_name_keeps_its_shelves_and_signs_its_books_again() {
        let f = fixture();
        f.library.add_pen_name("Livia Corsi").unwrap();
        assert!(f
            .library
            .rename_pen_name(Some("E. Marini"), "Livia Corsi", &f.books)
            .is_err());

        let result = f
            .library
            .rename_pen_name(Some("E. Marini"), "Elisa Marini", &f.books)
            .unwrap();

        assert_eq!(result.signed.len(), 2);
        assert!(result.kept.is_empty());
        assert_eq!(f.names()[0].0, named("Elisa Marini"));
        assert_eq!(f.names()[0].1[0].len(), 2);
        assert_eq!(f.author_of(f.books[0]), named("Elisa Marini"));
        // The name in use is another one.
        assert_eq!(f.library.shelves().unwrap().author(), Some("Livia Corsi"));
    }

    #[test]
    fn a_removed_name_leaves_its_shelves_and_books_to_its_heir() {
        let f = fixture();
        f.library.add_pen_name("Livia Corsi").unwrap();
        f.library.use_pen_name(Some("E. Marini")).unwrap();
        let remove = |heir| f.library.remove_pen_name(Some("E. Marini"), heir, &f.books);
        assert!(remove(Some("E. Marini")).is_err());
        assert!(remove(Some("Nobody")).is_err());

        remove(Some("Livia Corsi")).unwrap();

        let names = f.names();
        assert_eq!(names.len(), 1);
        assert_eq!(names[0].0, named("Livia Corsi"));
        assert_eq!(names[0].1.iter().map(Vec::len).collect::<Vec<_>>(), [0, 2]);
        assert_eq!(f.author_of(f.books[0]), named("Livia Corsi"));
        assert_eq!(f.library.shelves().unwrap().author(), Some("Livia Corsi"));
        assert!(f
            .library
            .remove_pen_name(Some("Livia Corsi"), None, &f.books)
            .is_err());
    }

    #[test]
    fn a_shelf_made_by_a_build_without_pen_names_goes_to_the_first_one() {
        let f = fixture();
        f.library.add_pen_name("Livia Corsi").unwrap();
        let mut added = Uuid::nil();
        f.library
            .change_shelves(&f.books, |shelves| {
                added = shelves.add_shelf("Finiti")?;
                Ok(())
            })
            .unwrap();
        assert_eq!(f.names()[0].1.len(), 2);

        f.library.give_shelf(added, Some("Livia Corsi")).unwrap();
        assert_eq!(f.names()[0].1.len(), 1);
        assert_eq!(f.names()[1].1.len(), 2);
    }

    #[test]
    fn a_book_that_cannot_be_signed_is_reported_and_still_moves() {
        let f = fixture();
        f.library.add_pen_name("Livia Corsi").unwrap();
        let folder = f.library.book_folder(f.books[0]);
        fs::write(folder.join(".pending-save.toml"), "x").unwrap();

        let result = f
            .library
            .move_to_pen_name(f.books[0], Some("Livia Corsi"), &f.books)
            .unwrap();

        assert_eq!(result.kept, [f.books[0]]);
        assert_eq!(f.names()[1].1, [vec![f.books[0]]]);
    }

    #[test]
    fn a_file_that_cannot_be_trusted_is_refused_and_left_as_it_was() {
        for source in ["", "schema_version = 2\n", "schema_version = 1\nx = 1\n"] {
            let f = fixture();
            let path = f.root.path().join(FILE_NAME);
            fs::write(&path, source).unwrap();
            assert!(f.library.add_pen_name("Livia Corsi").is_err(), "{source:?}");
            assert_eq!(fs::read_to_string(&path).unwrap(), source);
            assert_eq!(f.library.shelves().unwrap().all().len(), 1);
        }
    }
}
