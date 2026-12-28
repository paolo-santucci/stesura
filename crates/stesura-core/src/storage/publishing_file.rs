//! What the author tells agents, printers and themselves about their books, in two
//! files named `publishing.toml` (EXP-04, EXP-06, EXP-07).
//!
//! The one at the root of the library has what is the same for every book: the address
//! on a manuscript, the titles and the links of each author, and the address of the
//! email draft. The one in the folder of a book has what is its own. Neither is part of
//! the text: loading a book does not read them, and a book without them is whole.
//!
//! The ids of fonts, sizes and papers are kept as words. Which exist is the business of
//! the export: one that a build does not have is not proposed.

use super::toml_doc::parse_versioned;
use super::{prepared_file, settings_file, sync_directory, Library, SCHEMA_VERSION};
use crate::{Error, Result};
use std::collections::BTreeMap;
use toml_edit::{value, DocumentMut, Item, Table, TableLike, Value};
use uuid::Uuid;

const FILE_NAME: &str = "publishing.toml";
/// The version of the file of the library. That of a book has [`SCHEMA_VERSION`].
const LIBRARY_VERSION: u32 = 1;
const MANUSCRIPT: &str = "manuscript";
const PAPERBACK: &str = "paperback";
const AUTHORS: &str = "authors";
const EMAIL_DRAFT: &str = "email_draft";

/// What is the same for every book. A field is `None` until the author sets it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Publishing {
    pub manuscript: ManuscriptDetails,
    /// By the name of the author on the book.
    pub authors: BTreeMap<String, AuthorPages>,
    /// Where the email draft goes.
    pub draft_to: Option<String>,
}

/// The title page and the layout of a manuscript.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ManuscriptDetails {
    pub name: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    /// The id of the font.
    pub font: Option<String>,
    /// The id of the kind of file.
    pub file: Option<String>,
    /// Whether a word closes the manuscript.
    pub writes_end: Option<bool>,
}

/// What the last page of every paperback of an author says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AuthorPages {
    /// The titles of the other books, as the author wrote them; empty for none.
    pub also_by: Option<String>,
    pub links: Option<String>,
}

/// What belongs to one book.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BookPublishing {
    /// The author on the title page of a manuscript, where it is not that of the book.
    pub byline: Option<String>,
    /// The name in the header of a manuscript, where it is not the proposed one.
    pub header_name: Option<String>,
    /// The id of the size of a paperback.
    pub trim: Option<String>,
    /// The id of its paper.
    pub paper: Option<String>,
    pub isbn: Option<String>,
    pub asks_for_review: Option<bool>,
    pub has_fiction_notice: Option<bool>,
}

impl Library {
    /// Reads what is the same for every book. Takes no lock and creates nothing.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidRegistry`]: the entry is not a regular file, or its content is
    ///   not what it should be. It is not touched.
    /// - [`Error::UnsupportedVersion`]: a later version wrote it.
    /// - [`Error::Io`]: the read failed for another reason.
    pub fn publishing(&self) -> Result<Publishing> {
        let Some(source) = settings_file::read(&self.root, FILE_NAME)? else {
            return Ok(Publishing::default());
        };
        let document = parse_versioned(&source, LIBRARY_VERSION, Error::InvalidRegistry)?;
        publishing_of(&document).ok_or(Error::InvalidRegistry)
    }

    /// Runs `change` on what the file holds and keeps the result, atomically and
    /// durably. Keys of a later version stay, and nothing is written without a change.
    ///
    /// # Errors
    ///
    /// Those of [`Library::publishing`]: a file that cannot be trusted is not replaced.
    /// [`Error::Io`] when the write failed; the old file or the new one is on disk.
    pub fn change_publishing(&self, change: impl FnOnce(&mut Publishing)) -> Result<()> {
        settings_file::replace(&self.root, FILE_NAME, || {
            let source = settings_file::read(&self.root, FILE_NAME)?
                .unwrap_or_else(|| format!("schema_version = {LIBRARY_VERSION}\n"));
            let mut document = parse_versioned(&source, LIBRARY_VERSION, Error::InvalidRegistry)?;
            let before = publishing_of(&document).ok_or(Error::InvalidRegistry)?;
            let mut after = before.clone();
            change(&mut after);
            if after == before {
                return Ok(None);
            }
            write_publishing(&mut document, &after);
            Ok(Some(document.to_string()))
        })
    }

    /// Reads what belongs to book `id`. Takes no lock and creates nothing.
    ///
    /// # Errors
    ///
    /// Those of [`Library::publishing`], with [`Error::InvalidItem`] for a file that is
    /// not what it should be.
    pub fn book_publishing(&self, id: Uuid) -> Result<BookPublishing> {
        let document = self.book_document(id)?;
        book_of(&document).ok_or(Error::InvalidItem)
    }

    /// Runs `change` on what the file of book `id` holds and keeps the result, as
    /// [`Library::change_publishing`]. Blocks while the book is being saved.
    ///
    /// # Errors
    ///
    /// Those of [`Library::book_publishing`]: a file that cannot be trusted is not
    /// replaced. [`Error::Io`] when the book is not there or the write failed.
    pub fn change_book_publishing(
        &self,
        id: Uuid,
        change: impl FnOnce(&mut BookPublishing),
    ) -> Result<()> {
        let _lock = self.lock_book(id)?;
        let mut document = self.book_document(id)?;
        let before = book_of(&document).ok_or(Error::InvalidItem)?;
        let mut after = before.clone();
        change(&mut after);
        if after == before {
            return Ok(());
        }
        write_book(&mut document, &after);
        let folder = self.book_folder(id);
        prepared_file(&folder, document.to_string().as_bytes())?
            .persist(folder.join(FILE_NAME))
            .map_err(|error| error.error)?;
        sync_directory(&folder)?;
        Ok(())
    }

    /// The file of book `id`, or an empty one.
    fn book_document(&self, id: Uuid) -> Result<DocumentMut> {
        let source = match settings_file::read(&self.book_folder(id), FILE_NAME) {
            Err(Error::InvalidRegistry) => return Err(Error::InvalidItem),
            source => source?,
        };
        let source = source.unwrap_or_else(|| format!("schema_version = {SCHEMA_VERSION}\n"));
        parse_versioned(&source, SCHEMA_VERSION, Error::InvalidItem)
    }
}

/// `None` for a document in which a known key has a value of another type.
fn publishing_of(document: &DocumentMut) -> Option<Publishing> {
    let own = Fields::of(document.as_table(), MANUSCRIPT)?;
    let manuscript = ManuscriptDetails {
        name: own.text("name")?,
        address: own.text("address")?,
        phone: own.text("phone")?,
        email: own.text("email")?,
        font: own.text("font")?,
        file: own.text("file")?,
        writes_end: own.flag("end")?,
    };
    let mut authors = BTreeMap::new();
    if let Some(item) = document.get(AUTHORS) {
        let table = item.as_table_like()?;
        for (author, _) in table.iter() {
            let own = Fields::of(table, author)?;
            let pages = AuthorPages {
                also_by: own.text("also_by")?,
                links: own.text("links")?,
            };
            authors.insert(author.to_owned(), pages);
        }
    }
    Some(Publishing {
        manuscript,
        authors,
        draft_to: Fields::of(document.as_table(), EMAIL_DRAFT)?.text("to")?,
    })
}

fn write_publishing(document: &mut DocumentMut, publishing: &Publishing) {
    let own = &publishing.manuscript;
    write(
        document.as_table_mut(),
        MANUSCRIPT,
        [
            ("name", text(&own.name)),
            ("address", text(&own.address)),
            ("phone", text(&own.phone)),
            ("email", text(&own.email)),
            ("font", text(&own.font)),
            ("file", text(&own.file)),
            ("end", own.writes_end.map(Value::from)),
        ],
    );
    write(
        document.as_table_mut(),
        EMAIL_DRAFT,
        [("to", text(&publishing.draft_to))],
    );
    if publishing.authors.is_empty() {
        return;
    }
    let authors = document.entry(AUTHORS).or_insert_with(|| {
        // Only the tables of the authors get a header of their own.
        let mut table = Table::new();
        table.set_implicit(true);
        Item::Table(table)
    });
    let Some(authors) = authors.as_table_like_mut() else {
        return;
    };
    for (author, pages) in &publishing.authors {
        let fields = [
            ("also_by", text(&pages.also_by)),
            ("links", text(&pages.links)),
        ];
        write(authors, author, fields);
    }
}

/// As [`publishing_of`], for the file of a book.
fn book_of(document: &DocumentMut) -> Option<BookPublishing> {
    let manuscript = Fields::of(document.as_table(), MANUSCRIPT)?;
    let paperback = Fields::of(document.as_table(), PAPERBACK)?;
    Some(BookPublishing {
        byline: manuscript.text("author")?,
        header_name: manuscript.text("header")?,
        trim: paperback.text("trim")?,
        paper: paperback.text("paper")?,
        isbn: paperback.text("isbn")?,
        asks_for_review: paperback.flag("ask_for_review")?,
        has_fiction_notice: paperback.flag("fiction_notice")?,
    })
}

fn write_book(document: &mut DocumentMut, book: &BookPublishing) {
    write(
        document.as_table_mut(),
        MANUSCRIPT,
        [
            ("author", text(&book.byline)),
            ("header", text(&book.header_name)),
        ],
    );
    write(
        document.as_table_mut(),
        PAPERBACK,
        [
            ("trim", text(&book.trim)),
            ("paper", text(&book.paper)),
            ("isbn", text(&book.isbn)),
            ("ask_for_review", book.asks_for_review.map(Value::from)),
            ("fiction_notice", book.has_fiction_notice.map(Value::from)),
        ],
    );
}

/// The keys of a table that may not be there. Each read gives `None` for a value of
/// another type and `Some(None)` for a key that is not there.
struct Fields<'a>(Option<&'a dyn TableLike>);

impl<'a> Fields<'a> {
    fn of(parent: &'a dyn TableLike, name: &str) -> Option<Self> {
        match parent.get(name) {
            Some(item) => Some(Self(Some(item.as_table_like()?))),
            None => Some(Self(None)),
        }
    }

    fn text(&self, key: &str) -> Option<Option<String>> {
        match self.0.and_then(|table| table.get(key)) {
            Some(item) => Some(Some(item.as_str()?.to_owned())),
            None => Some(None),
        }
    }

    fn flag(&self, key: &str) -> Option<Option<bool>> {
        match self.0.and_then(|table| table.get(key)) {
            Some(item) => Some(Some(item.as_bool()?)),
            None => Some(None),
        }
    }
}

fn text(text: &Option<String>) -> Option<Value> {
    text.as_deref().map(Value::from)
}

/// Sets the `fields` of the table `name`, and takes away those that are `None`. A table
/// that is not there is made only for a field to set.
fn write<const N: usize>(
    parent: &mut dyn TableLike,
    name: &str,
    fields: [(&str, Option<Value>); N],
) {
    if parent.get(name).is_none() {
        if fields.iter().all(|(_, field)| field.is_none()) {
            return;
        }
        parent.insert(name, Item::Table(Table::new()));
    }
    let Some(table) = parent.get_mut(name).and_then(Item::as_table_like_mut) else {
        return;
    };
    for (key, field) in fields {
        match field {
            Some(field) => {
                table.insert(key, value(field));
            }
            None => {
                table.remove(key);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn library() -> (tempfile::TempDir, Library, Uuid) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let id = library
            .create("Il ponte", "it-IT")
            .unwrap()
            .manifest
            .book
            .id;
        (root, library, id)
    }

    fn own(text: &str) -> Option<String> {
        Some(text.to_owned())
    }

    #[test]
    fn what_is_the_same_for_every_book_is_read_back() {
        let (root, library, _) = library();
        assert_eq!(library.publishing().unwrap(), Publishing::default());
        library.change_publishing(|_| {}).unwrap();
        assert!(!root.path().join(FILE_NAME).exists());
        let mut kept = Publishing {
            draft_to: own("anna@example.org"),
            ..Publishing::default()
        };
        kept.manuscript.name = own("Anna \"Ninì\" Rossi 🌉");
        kept.manuscript.writes_end = Some(false);
        let pages = AuthorPages {
            also_by: own("Il faro, La città"),
            links: None,
        };
        kept.authors.insert("A. \"Rossi\"".to_owned(), pages);
        library
            .change_publishing(|own| *own = kept.clone())
            .unwrap();
        assert_eq!(library.publishing().unwrap(), kept);
        library
            .change_publishing(|own| own.manuscript.name = None)
            .unwrap();
        kept.manuscript.name = None;
        assert_eq!(library.publishing().unwrap(), kept);
    }

    #[test]
    fn what_belongs_to_a_book_stays_in_its_folder() {
        let (root, library, id) = library();
        assert_eq!(
            library.book_publishing(id).unwrap(),
            BookPublishing::default()
        );
        library
            .change_book_publishing(id, |book| {
                book.trim = own("6x9in");
                book.asks_for_review = Some(true);
            })
            .unwrap();
        let path = root.path().join(format!("books/{id}/{FILE_NAME}"));
        assert_eq!(
            fs::read_to_string(path).unwrap(),
            "schema_version = 2\n\n[paperback]\ntrim = \"6x9in\"\nask_for_review = true\n"
        );
        assert_eq!(library.book_publishing(id).unwrap().trim, own("6x9in"));
        assert!(library.load(id).is_ok());
    }

    #[test]
    fn a_key_of_a_later_version_stays() {
        let (root, library, _) = library();
        let path = root.path().join(FILE_NAME);
        let source =
            "schema_version = 1\n# mine\nfax = 3\n\n[manuscript]\nname = \"A\"\nagent = \"B\"\n\n\
            [authors.\"C\"]\nlinks = \"c.example\"\n";
        fs::write(&path, source).unwrap();
        library
            .change_publishing(|own| own.manuscript.name = Some("D".to_owned()))
            .unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            source.replace("name = \"A\"", "name = \"D\"")
        );
    }

    #[test]
    fn a_file_that_cannot_be_trusted_is_left_as_it_was() {
        let (root, library, id) = library();
        let paths: [PathBuf; 2] = [
            root.path().join(FILE_NAME),
            root.path().join(format!("books/{id}/{FILE_NAME}")),
        ];
        for source in [
            "schema_version = 9\n",
            "schema_version = 1\nmanuscript = 3\n",
            "schema_version = 1\n[manuscript]\nname = 4\n",
            "not toml [",
        ] {
            for path in &paths {
                fs::write(path, source).unwrap();
            }
            assert!(library.publishing().is_err(), "{source}");
            assert!(library.book_publishing(id).is_err(), "{source}");
            let changed = library.change_publishing(|own| own.draft_to = Some(String::new()));
            assert!(changed.is_err());
            let changed = library.change_book_publishing(id, |own| own.isbn = Some(String::new()));
            assert!(changed.is_err());
            for path in &paths {
                assert_eq!(fs::read_to_string(path).unwrap(), source);
            }
        }
    }
}
