//! The import of a library of NEO (FR-34, IMP-04, ADR-07).
//!
//! [`NeoLibrary::open`] looks at a folder of NEO and [`Library::import_from_neo`]
//! adds its books to a library of Stesura. The folder of NEO is only read, never
//! written, so the author can go on using it.
//!
//! What Stesura has a place for is translated: pages, titles, sketches, notes,
//! placeholders, Darlings, loose cards, snapshots, shelves, word goals with the words of
//! each day, and the words added to the spelling. What it has none for yet is kept as it was, in the `imported/` folder of
//! the book or of the library, and the [`ImportReport`] says so: nothing is dropped
//! in silence (AD-11). The identifiers follow from the names in NEO, so a book that
//! was imported before is recognised and never touched.

mod book;
mod darlings;
mod files;
mod goals;
mod history;
mod identity;
mod markup;
mod prose;
mod report;
#[cfg(test)]
mod tests;

pub use report::{BookReport, DailyGoal, ImportReport, Inventory, Remark, SetAside, Tally};

use crate::document::CutDate;
use crate::manuscript::count_words;
use crate::spelling::Language;
use crate::storage::{Library, OriginalFile, ShelfPlace};
use crate::{Error, Result};
use book::{author, without_controls, Source};
use files::{is_safe_name, list, string, strings, Folder, Found};
use identity::Identities;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// The folder NEO makes in the documents of the author.
const FOLDER_NAME: &str = "NEO Library";
const SETTINGS: &str = "library.json";

/// What an import needs to know from the application.
#[derive(Clone, Copy)]
pub struct ImportOptions<'a> {
    /// The title of a book that has none.
    pub untitled: &'a str,
    /// The language of the books when NEO does not say it, as a BCP 47 tag.
    pub language: &'a str,
    /// The day of the calendar at a time in seconds since the epoch, where the author is.
    pub day_of: fn(i64) -> Option<CutDate>,
    /// The writing day at that time, which starts later than the calendar day.
    pub writing_day_of: fn(i64) -> Option<CutDate>,
}

/// How far an import is: the book it reads now, from 0, of how many.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    pub book: usize,
    pub books: usize,
    pub title: String,
}

/// What a folder of NEO holds, before anything is imported.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Contents {
    /// The books that can be imported now.
    pub new_books: usize,
    /// The books that were imported before.
    pub already_here: usize,
    /// Everything else: screenplays, bound covers and folders that cannot be read.
    pub others: usize,
}

/// A book folder of the library: its content, or only its name when nothing in it can
/// be read.
enum Listed {
    Readable(Source),
    Unreadable(String),
}

/// A library of NEO, as found on disk. Only `library.json` and each `book.json` were read.
pub struct NeoLibrary {
    settings: Value,
    /// The books on the shelves, in order, then those no shelf names.
    books: Vec<Listed>,
}

impl NeoLibrary {
    /// Opens the library in `folder`, or in its `NEO Library` folder. Writes nothing.
    ///
    /// # Errors
    /// [`Error::InvalidSource`] when neither is a library of NEO, and [`Error::Io`]
    /// when the folder cannot be listed.
    pub fn open(folder: &Path) -> Result<Self> {
        let chosen = Folder::new(folder);
        for folder in [chosen.child(FOLDER_NAME), Some(chosen)] {
            if let Some(library) = folder.map(Self::in_folder).transpose()?.flatten() {
                return Ok(library);
            }
        }
        Err(Error::InvalidSource)
    }

    fn in_folder(folder: Folder) -> Result<Option<Self>> {
        let settings = folder.json(SETTINGS);
        let found: Vec<String> = folder
            .folders()?
            .into_iter()
            .filter(|name| name.starts_with("book-"))
            .collect();
        let settings = match settings {
            // Another application can have a `library.json` too.
            Found::Whole(settings) if settings.get("shelves").is_some_and(Value::is_array) => {
                settings
            }
            // The books are there without the file that arranges them.
            _ if !found.is_empty() => Value::Null,
            _ => return Ok(None),
        };
        let shelved = list(&settings, "shelves")
            .iter()
            .flat_map(|shelf| strings(shelf, "bookIds"));
        let mut seen = BTreeSet::new();
        let mut books = Vec::new();
        for name in shelved.chain(found.iter().map(String::as_str)) {
            if is_safe_name(name) && seen.insert(name.to_owned()) {
                let unreadable = || Listed::Unreadable(name.to_owned());
                books.push(source(&folder, name).map_or_else(unreadable, Listed::Readable));
            }
        }
        Ok(Some(Self { settings, books }))
    }

    /// What an import into `library` would do.
    #[must_use]
    pub fn contents(&self, library: &Library) -> Contents {
        let mut contents = Contents::default();
        for book in &self.books {
            match book {
                Listed::Readable(book) if set_aside(book).is_none() => {
                    if library.has_book(Identities::new(&book.name).book()) {
                        contents.already_here += 1;
                    } else {
                        contents.new_books += 1;
                    }
                }
                _ => contents.others += 1,
            }
        }
        contents
    }
}

/// The book in the folder `name`; `None` when nothing in it can be read.
fn source(library: &Folder, name: &str) -> Option<Source> {
    let folder = library.child(name)?;
    let meta = match folder.json("book.json") {
        Found::Whole(meta) if meta.is_object() => meta,
        _ => rebuilt(library, &folder, name)?,
    };
    Some(Source {
        name: name.to_owned(),
        folder,
        meta,
    })
}

/// A book without a readable `book.json`, as NEO builds it again: its pages by name
/// and the title in the catalogue.
fn rebuilt(library: &Folder, folder: &Folder, name: &str) -> Option<Value> {
    let files = folder.child("chapters")?.files().ok()?;
    let pages: Vec<&str> = files
        .iter()
        .filter_map(|f| f.strip_suffix(".html"))
        .collect();
    if pages.is_empty() {
        return None;
    }
    let catalogue = library.text("_catalog.txt").whole().unwrap_or_default();
    let here = format!("  —  {name}  —  ");
    let line = catalogue.lines().find(|line| line.contains(&here));
    let title = line.and_then(|line| line.split("  —  ").next());
    Some(serde_json::json!({ "title": title.unwrap_or_default(), "chapterOrder": pages }))
}

/// Why `book` cannot be a book here.
fn set_aside(book: &Source) -> Option<SetAside> {
    if book.is_screenplay() {
        Some(SetAside::Screenplay)
    } else if book.bound_page() == Some("cover") {
        Some(SetAside::CoverOfBoundShelf)
    } else {
        None
    }
}

impl Library {
    /// Adds the books of `source` that this library does not have, with their shelves,
    /// the words added to the spelling and, when it has none, the name of the author and
    /// the daily goal.
    /// `progress` is called before each book and can end the import there: the books
    /// before it stay, and a later import goes on from it.
    ///
    /// Reads and writes every file of the books: call it off the main thread.
    ///
    /// # Errors
    ///
    /// The first failure to write here. The books added before it stay, and the next
    /// import goes on from there. A file of NEO that cannot be read is no error: the
    /// report names it.
    pub fn import_from_neo(
        &self,
        source: &NeoLibrary,
        options: &ImportOptions,
        progress: &mut dyn FnMut(Progress) -> ControlFlow<()>,
    ) -> Result<ImportReport> {
        let mut report = ImportReport::default();
        let spelling = string(&source.settings, "spellLanguage");
        // The value comes from a file anyone can edit, and goes into each book.
        let is_tag = |tag: &&str| tag.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        let language = spelling
            .filter(is_tag)
            .map_or(options.language, language_tag);
        let counts_words = goals::counts_words(&source.settings);
        for (index, book) in source.books.iter().enumerate() {
            let title = match book {
                Listed::Readable(book) => book.title(options.untitled),
                Listed::Unreadable(name) => name.clone(),
            };
            let at = Progress {
                book: index,
                books: source.books.len(),
                title: title.clone(),
            };
            if progress(at).is_break() {
                report.is_stopped = true;
                return Ok(report);
            }
            let Listed::Readable(book) = book else {
                report.set_aside.push((title, SetAside::Unreadable));
                continue;
            };
            if let Some(reason) = set_aside(book) {
                self.keep_originals(&format!("neo-{}", book.name), &whole(&book.folder))?;
                report.set_aside.push((title, reason));
                continue;
            }
            if self.has_book(Identities::new(&book.name).book()) {
                report.set_aside.push((title, SetAside::AlreadyHere));
                continue;
            }
            let mut read = book::read(book, language, counts_words, options);
            match self.add_imported_book(&read.book) {
                Ok(()) => {}
                // The disk is at fault, and would be for the next book too.
                Err(error @ (Error::Io(_) | Error::Serialization)) => return Err(error),
                Err(_) => {
                    self.keep_originals(&format!("neo-{}", book.name), &whole(&book.folder))?;
                    report.set_aside.push((title, SetAside::NotConverted));
                    continue;
                }
            }
            self.count_arrived(&mut read.report)?;
            // At once, so that an import that stops leaves each book on its shelf.
            self.shelve(source, book, read.report.id)?;
            report.books.push(read.report);
        }
        self.import_settings(source, &mut report)?;
        Ok(report)
    }

    /// Fills in the side of this library in the inventory of a new book, from the
    /// files as they are on disk now.
    fn count_arrived(&self, report: &mut BookReport) -> Result<()> {
        let book = self.load(report.id)?;
        let document = book.document();
        let inventory = &mut report.inventory;
        for chapter in document.chapters() {
            inventory.pages.here += 1;
            if chapter.kind().tells_story() {
                inventory.words.here += count_words(&prose::words_of(chapter.body()));
            }
            inventory.placeholders.here += prose::placeholders_in(chapter.body());
        }
        for note in document.notes() {
            match note.role {
                crate::document::NoteRole::Outline => inventory.sketches.here += 1,
                crate::document::NoteRole::Page => inventory.notes.here += 1,
            }
        }
        inventory.sketches.here += document
            .sections()
            .iter()
            .filter(|section| !prose::words_of(&section.card).trim().is_empty())
            .count();
        inventory.darlings.here = document.darlings().len();
        inventory.loose_cards.here = self.count_loose_cards(report.id)?;
        inventory.snapshots.here = self.snapshots(report.id)?.snapshots.len();
        Ok(())
    }

    /// Puts the new book `id` at the end of the shelf that has the name of its shelf in
    /// NEO, which is made when it is not there. A book on no shelf leads the first one.
    fn shelve(&self, source: &NeoLibrary, book: &Source, id: Uuid) -> Result<()> {
        let shelves = list(&source.settings, "shelves");
        let holds = |shelf: &&Value| strings(shelf, "bookIds").contains(&book.name.as_str());
        let name = shelves.iter().find(holds).and_then(|s| string(s, "name"));
        let name = name.map(without_controls).filter(|name| !name.is_empty());
        let Some(name) = name else {
            return Ok(());
        };
        self.change_shelves(&[id], |shelves| {
            let same = |shelf: &&crate::storage::Shelf| shelf.name.as_deref() == Some(&name);
            let shelf = match shelves.all().iter().find(same).map(|shelf| shelf.id) {
                Some(shelf) => shelf,
                None => shelves.add_shelf(&name)?,
            };
            shelves.place(id, shelf, ShelfPlace::End)
        })?;
        Ok(())
    }

    /// Takes over what belongs to the library and not to a book.
    fn import_settings(&self, source: &NeoLibrary, report: &mut ImportReport) -> Result<()> {
        let settings = &source.settings;
        if settings.is_null() {
            return Ok(());
        }
        let name = author(settings, "authorName");
        if name.is_some() && self.shelves()?.author().is_none() {
            self.change_shelves(&[], |shelves| shelves.set_author(name.as_deref()))?;
        }
        if let Some(goal) = goals::goal(settings, "dailyGoal") {
            // The author's own goal wins, and a file that cannot be read is not replaced.
            let here = self.daily_goal();
            if goals::counts_words(settings) && matches!(here, Ok(None)) {
                self.set_daily_goal(Some(goal))?;
                report.daily_goal = Some(DailyGoal::Taken(goal));
            } else if !matches!(here, Ok(Some(here)) if here == goal) {
                report.daily_goal = Some(DailyGoal::Kept);
            }
        }
        let words = strings(settings, "customWords");
        self.change_spelling_settings(|spelling| {
            for word in &words {
                report.personal_words += usize::from(spelling.add_personal_word(word));
            }
        })?;
        let names: BTreeSet<String> = list(settings, "authors")
            .iter()
            .filter_map(|entry| author(entry, "name"))
            .chain(
                strings(settings, "penNames")
                    .into_iter()
                    .map(without_controls),
            )
            .filter(|other| !other.is_empty() && Some(other) != name.as_ref())
            .collect();
        report.pen_names = names.len();
        report.bound_shelves = list(settings, "shelves")
            .iter()
            .filter(|shelf| shelf.pointer("/binding/bound") == Some(&Value::Bool(true)))
            .filter_map(|shelf| string(shelf, "name").map(without_controls))
            .collect();
        // Named after its content: the settings of a later import stand beside it.
        let bytes = serde_json::to_vec_pretty(settings).map_err(|_| Error::Serialization)?;
        let hash = Sha256::digest(&bytes);
        let folder = format!(
            "neo-library-{:02x}{:02x}{:02x}{:02x}",
            hash[0], hash[1], hash[2], hash[3]
        );
        let file = OriginalFile {
            path: PathBuf::from(SETTINGS),
            bytes,
        };
        self.keep_originals(&folder, &[file])?;
        Ok(())
    }
}

/// The tag Stesura uses for a language of NEO: one it has a dictionary for has a
/// country.
fn language_tag(tag: &str) -> &str {
    match tag {
        "en" => Language::EnglishUnitedStates.tag(),
        "it" => Language::Italian.tag(),
        tag => tag,
    }
}

/// Every file of `folder` that can be read, those of its folders included.
fn whole(folder: &Folder) -> Vec<OriginalFile> {
    let mut files = Vec::new();
    let mut waiting = vec![(PathBuf::new(), folder.clone())];
    // Each turn takes the files of one folder; links are never followed.
    while let Some((path, folder)) = waiting.pop() {
        for name in folder.files().unwrap_or_default() {
            if let Found::Whole(bytes) = folder.bytes(&name) {
                files.push(OriginalFile {
                    path: path.join(&name),
                    bytes,
                });
            }
        }
        for name in folder.folders().unwrap_or_default() {
            if let Some(child) = folder.child(&name) {
                waiting.push((path.join(&name), child));
            }
        }
    }
    files
}
