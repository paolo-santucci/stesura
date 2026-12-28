//! The shelves of a library, `shelves.toml` at the library root: which books
//! stand on which shelf and in what order, and the name new books are signed with.
//!
//! The file never decides which books exist: the folders under `books/` do. A
//! book that no shelf names stands on the first one, and a name without a book is
//! kept, because a sync tool may bring the book later.

use super::book_details::{author_name, book_title};
use super::{settings_file, Library};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use uuid::Uuid;

const FILE_NAME: &str = "shelves.toml";
const SCHEMA_VERSION: u32 = 1;

/// One shelf and its books, in order.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Shelf {
    pub id: Uuid,
    /// The label; `None` for the first shelf of a library until it is renamed, so
    /// that the interface names it in its own language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default)]
    pub books: Vec<Uuid>,
}

/// Where a book goes on a shelf.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShelfPlace {
    /// In front of that book of the shelf.
    Before(Uuid),
    /// After the last book.
    End,
}

/// The shelves of a library; there is always one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shelves {
    author: Option<String>,
    shelves: Vec<Shelf>,
}

/// The accepted and written shape of the file. An unknown key is refused, so that
/// nothing a later version wrote is dropped.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ShelvesFile {
    schema_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    author: Option<String>,
    #[serde(default)]
    shelves: Vec<Shelf>,
}

impl Default for Shelves {
    /// A library without the file: one shelf without a name.
    fn default() -> Self {
        Self {
            author: None,
            shelves: vec![Shelf {
                id: Uuid::nil(),
                name: None,
                books: Vec::new(),
            }],
        }
    }
}

impl Shelves {
    /// The name that signs new books.
    #[must_use]
    pub fn author(&self) -> Option<&str> {
        self.author.as_deref()
    }

    /// # Errors
    /// [`Error::InvalidTitle`] when the name holds a control character.
    pub fn set_author(&mut self, name: Option<&str>) -> Result<()> {
        self.author = author_name(name)?;
        Ok(())
    }

    /// The shelves from the top, with every book the file names.
    #[must_use]
    pub fn all(&self) -> &[Shelf] {
        &self.shelves
    }

    /// The shelves with exactly the books of `present`: names without a book are
    /// left out, and books without a shelf lead the first one, in the order given.
    #[must_use]
    pub fn arranged(&self, present: &[Uuid]) -> Vec<Shelf> {
        let mut arranged = self.clone();
        arranged.adopt(present);
        let present: HashSet<_> = present.iter().collect();
        for shelf in &mut arranged.shelves {
            shelf.books.retain(|book| present.contains(book));
        }
        arranged.shelves
    }

    /// Puts the books of `present` that no shelf names at the front of the first.
    fn adopt(&mut self, present: &[Uuid]) {
        let named: HashSet<Uuid> = self.shelves.iter().flat_map(|s| s.books.clone()).collect();
        let new = present.iter().filter(|book| !named.contains(book)).copied();
        let first = &mut self.shelves[0].books;
        first.splice(0..0, new);
    }

    /// Adds an empty shelf below the others and returns its identifier.
    ///
    /// # Errors
    /// [`Error::InvalidTitle`] for an empty name or one with a control character.
    pub fn add_shelf(&mut self, name: &str) -> Result<Uuid> {
        let shelf = Shelf {
            id: Uuid::new_v4(),
            name: Some(book_title(name)?),
            books: Vec::new(),
        };
        let id = shelf.id;
        self.shelves.push(shelf);
        Ok(id)
    }

    /// Adds an empty shelf called `id` below the others, which the interface names, as
    /// it does with the first one of a library.
    pub(super) fn add_unnamed_shelf(&mut self, id: Uuid) {
        self.shelves.push(Shelf {
            id,
            name: None,
            books: Vec::new(),
        });
    }

    /// # Errors
    /// [`Error::InvalidTitle`] as in [`Shelves::add_shelf`], and
    /// [`Error::InvalidLocation`] for an unknown shelf.
    pub fn rename_shelf(&mut self, id: Uuid, name: &str) -> Result<()> {
        let index = self.index_of(id)?;
        self.shelves[index].name = Some(book_title(name)?);
        Ok(())
    }

    /// Moves a shelf to position `to`, counted without the shelf itself.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for an unknown shelf or position.
    pub fn move_shelf(&mut self, id: Uuid, to: usize) -> Result<()> {
        let index = self.index_of(id)?;
        if to >= self.shelves.len() {
            return Err(Error::InvalidLocation);
        }
        let shelf = self.shelves.remove(index);
        self.shelves.insert(to, shelf);
        Ok(())
    }

    /// Puts a shelf in the place of `neighbour`, which moves over by one: what Move Up
    /// and Move Down do among the shelves on screen, whatever stands between the two.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for an unknown shelf.
    pub fn move_shelf_to(&mut self, id: Uuid, neighbour: Uuid) -> Result<()> {
        let to = self.index_of(neighbour)?;
        self.move_shelf(id, to)
    }

    /// Takes a shelf away. Its books go to the end of the shelf `heir` when that is
    /// above it, or to the front when it is below: no book is ever removed.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for an unknown shelf, or when both are the same.
    pub fn remove_shelf(&mut self, id: Uuid, heir: Uuid) -> Result<()> {
        let (index, to) = (self.index_of(id)?, self.index_of(heir)?);
        if index == to {
            return Err(Error::InvalidLocation);
        }
        let books = std::mem::take(&mut self.shelves[index].books);
        let at = if to < index {
            self.shelves[to].books.len()
        } else {
            0
        };
        self.shelves[to].books.splice(at..at, books);
        self.shelves.remove(index);
        Ok(())
    }

    /// Puts `book` on `shelf`, taking it from where it stood.
    ///
    /// # Errors
    /// [`Error::InvalidLocation`] for an unknown shelf, or when the book it should
    /// precede is not on it. Nothing is changed then.
    pub fn place(&mut self, book: Uuid, shelf: Uuid, place: ShelfPlace) -> Result<()> {
        let target = self.index_of(shelf)?;
        if place == ShelfPlace::Before(book) {
            return Ok(());
        }
        if let ShelfPlace::Before(other) = place {
            if !self.shelves[target].books.contains(&other) {
                return Err(Error::InvalidLocation);
            }
        }
        for shelf in &mut self.shelves {
            shelf.books.retain(|other| *other != book);
        }
        let books = &mut self.shelves[target].books;
        let at = match place {
            ShelfPlace::Before(other) => books.iter().position(|b| *b == other),
            ShelfPlace::End => None,
        };
        books.insert(at.unwrap_or(books.len()), book);
        Ok(())
    }

    fn index_of(&self, id: Uuid) -> Result<usize> {
        self.shelves
            .iter()
            .position(|shelf| shelf.id == id)
            .ok_or(Error::InvalidLocation)
    }

    fn from_file(file: ShelvesFile) -> Result<Self> {
        if file.schema_version != SCHEMA_VERSION {
            return Err(Error::InvalidRegistry);
        }
        if file.shelves.is_empty() {
            return Ok(Self {
                author: file.author,
                ..Self::default()
            });
        }
        let mut shelves = file.shelves;
        let mut ids = HashSet::new();
        let mut books = HashSet::new();
        for shelf in &mut shelves {
            if !ids.insert(shelf.id) {
                return Err(Error::InvalidRegistry);
            }
            // A book named twice, after a merge by hand, stands where it is named first.
            shelf.books.retain(|book| books.insert(*book));
        }
        Ok(Self {
            author: file.author,
            shelves,
        })
    }
}

impl Library {
    /// Reads `shelves.toml`. Takes no lock and creates nothing. Without the file
    /// it is [`Shelves::default`].
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidRegistry`]: the entry is not a regular file, or its
    ///   content is not UTF-8, not valid TOML, of another version, or has an
    ///   unknown key or two shelves with one identifier. The file is not touched.
    /// - [`Error::Io`]: the read failed for another reason.
    pub fn shelves(&self) -> Result<Shelves> {
        let Some(source) = settings_file::read(&self.root, FILE_NAME)? else {
            return Ok(Shelves::default());
        };
        Shelves::from_file(toml::from_str(&source).map_err(|_| Error::InvalidRegistry)?)
    }

    /// Lets `change` edit the shelves as they are on disk now, under the library
    /// lock, and writes them back atomically and durably when they differ.
    /// `present` are the books of the library: those without a shelf get their
    /// place first, so `change` can name them. Returns the shelves now on disk.
    ///
    /// # Errors
    ///
    /// Those of [`Library::shelves`] and of `change`; nothing is written then.
    /// [`Error::Serialization`], and [`Error::Io`] when the write failed: the old
    /// file or the complete new one is on disk.
    pub fn change_shelves(
        &self,
        present: &[Uuid],
        change: impl FnOnce(&mut Shelves) -> Result<()>,
    ) -> Result<Shelves> {
        let mut changed = Shelves::default();
        settings_file::replace(&self.root, FILE_NAME, || {
            let before = self.shelves()?;
            changed = before.clone();
            changed.adopt(present);
            change(&mut changed)?;
            if changed == before {
                return Ok(None);
            }
            let file = ShelvesFile {
                schema_version: SCHEMA_VERSION,
                author: changed.author.clone(),
                shelves: changed.shelves.clone(),
            };
            let source = toml::to_string_pretty(&file).map_err(|_| Error::Serialization)?;
            Ok(Some(source))
        })?;
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const A: Uuid = Uuid::from_u128(0xa);
    const B: Uuid = Uuid::from_u128(0xb);
    const C: Uuid = Uuid::from_u128(0xc);

    fn library() -> (tempfile::TempDir, Library) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        (root, library)
    }

    fn first(shelves: &Shelves) -> Uuid {
        shelves.all()[0].id
    }

    fn books(shelves: &[Shelf]) -> Vec<Vec<Uuid>> {
        shelves.iter().map(|shelf| shelf.books.clone()).collect()
    }

    #[test]
    fn without_a_file_every_book_stands_on_one_unnamed_shelf() {
        let (root, library) = library();
        let shelves = library.shelves().unwrap().arranged(&[B, A]);

        assert_eq!(shelves.len(), 1);
        assert_eq!(shelves[0].name, None);
        assert_eq!(books(&shelves), [vec![B, A]]);
        assert!(!root.path().join(FILE_NAME).exists());
    }

    #[test]
    fn shelves_order_and_author_are_read_back() {
        let (_root, library) = library();
        let saved = library
            .change_shelves(&[A, B, C], |shelves| {
                shelves.set_author(Some(" Elisa Marini "))?;
                let done = shelves.add_shelf("Finiti")?;
                shelves.place(A, done, ShelfPlace::End)?;
                let top = first(shelves);
                shelves.place(C, top, ShelfPlace::Before(B))
            })
            .unwrap();

        assert_eq!(library.shelves().unwrap(), saved);
        assert_eq!(saved.author(), Some("Elisa Marini"));
        assert_eq!(books(saved.all()), [vec![C, B], vec![A]]);
    }

    #[test]
    fn a_new_book_leads_the_first_shelf_and_a_missing_one_keeps_its_place() {
        let (_root, library) = library();
        library.change_shelves(&[A, B], |_| Ok(())).unwrap();
        let shelves = library.shelves().unwrap();

        assert_eq!(books(&shelves.arranged(&[B, C])), [vec![C, B]]);
        // The change made meanwhile keeps the place of the book that is away.
        let kept = library.change_shelves(&[B, C], |_| Ok(())).unwrap();
        assert_eq!(books(kept.all()), [vec![C, A, B]]);
    }

    #[test]
    fn removing_a_shelf_keeps_its_books() {
        let mut shelves = Shelves::default();
        let top = first(&shelves);
        assert!(matches!(
            shelves.remove_shelf(top, top),
            Err(Error::InvalidLocation)
        ));
        let done = shelves.add_shelf("Finiti").unwrap();
        for (book, shelf) in [(A, top), (B, done), (C, done)] {
            shelves.place(book, shelf, ShelfPlace::End).unwrap();
        }

        let mut lower = shelves.clone();
        lower.remove_shelf(done, top).unwrap();
        assert_eq!(books(lower.all()), [vec![A, B, C]]);
        shelves.remove_shelf(top, done).unwrap();
        assert_eq!(books(shelves.all()), [vec![A, B, C]]);
    }

    #[test]
    fn a_refused_place_moves_nothing() {
        let mut shelves = Shelves::default();
        let top = first(&shelves);
        shelves.place(A, top, ShelfPlace::End).unwrap();
        let before = shelves.clone();

        assert!(shelves.place(A, top, ShelfPlace::Before(B)).is_err());
        assert!(shelves.place(A, C, ShelfPlace::End).is_err());
        shelves.place(A, top, ShelfPlace::Before(A)).unwrap();

        assert_eq!(shelves, before);
    }

    #[test]
    fn shelves_move_and_take_names() {
        let mut shelves = Shelves::default();
        let top = first(&shelves);
        let other = shelves.add_shelf("Finiti").unwrap();
        shelves.move_shelf_to(top, other).unwrap();
        assert_eq!(shelves.all()[0].id, other);
        shelves.move_shelf_to(top, other).unwrap();
        assert_eq!(shelves.all()[0].id, top);
        shelves.move_shelf(other, 0).unwrap();
        shelves.rename_shelf(top, "In corso").unwrap();

        let names: Vec<_> = shelves.all().iter().map(|s| s.name.as_deref()).collect();
        assert_eq!(names, [Some("Finiti"), Some("In corso")]);
        assert!(shelves.move_shelf(other, 2).is_err());
        assert!(shelves.rename_shelf(top, " ").is_err());
    }

    #[test]
    fn a_book_named_twice_stands_where_it_is_named_first() {
        let (root, library) = library();
        let source = format!(
            "schema_version = 1\n[[shelves]]\nid = \"{A}\"\nbooks = [\"{B}\", \"{B}\"]\n\
             [[shelves]]\nid = \"{C}\"\nname = \"x\"\nbooks = [\"{B}\"]\n"
        );
        fs::write(root.path().join(FILE_NAME), source).unwrap();

        assert_eq!(books(library.shelves().unwrap().all()), [vec![B], vec![]]);
    }

    #[test]
    fn a_file_that_cannot_be_trusted_is_refused_and_left_as_it_was() {
        let twice =
            format!("schema_version = 1\n[[shelves]]\nid = \"{A}\"\n[[shelves]]\nid = \"{A}\"\n");
        for source in [
            "",
            "schema_version = 2\n",
            "schema_version = 1\nx = 1\n",
            &twice,
        ] {
            let (root, library) = library();
            let path = root.path().join(FILE_NAME);
            fs::write(&path, source).unwrap();

            assert!(matches!(library.shelves(), Err(Error::InvalidRegistry)));
            let changed = library.change_shelves(&[A], |_| Ok(()));
            assert!(matches!(changed, Err(Error::InvalidRegistry)));
            assert_eq!(fs::read_to_string(&path).unwrap(), source);
        }
    }
}
