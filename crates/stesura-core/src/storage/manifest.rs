//! Manifest types of `book.toml` and the rules that make a manifest valid.

use super::book_details::author_name;
use super::toml_doc::{parse_versioned, unknown_key_count};
use super::{chapter_file, chapter_title};
use crate::document::model::Alignment;
use crate::page_kind::ChapterKind;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use toml_edit::{value, ArrayOfTables, DocumentMut, Item, Table, Value};
use uuid::Uuid;

pub(super) const SCHEMA_VERSION: u32 = 2;

/// What a book is. It never changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BookFormat {
    #[serde(rename = "novel")]
    Novel,
    /// A screenplay: one page of kind [`ChapterKind::Screenplay`] and no other (SCR-01).
    #[serde(rename = "screenplay")]
    Screenplay,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Book {
    pub id: Uuid,
    pub title: String,
    pub language: String,
    pub format: BookFormat,
    pub restart_numbering_by_part: bool,
    /// The name on the cover and the title page; absent for an anonymous book.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// The seed of the generated cover; absent, the identifier of the book decides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_seed: Option<u32>,
    /// Where the prose stands; absent, it is justified (EDT-05).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alignment: Option<Alignment>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chapter {
    pub id: Uuid,
    pub kind: ChapterKind,
    pub title: Option<String>,
    pub file: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub schema_version: u32,
    pub book: Book,
    pub chapters: Vec<Chapter>,
}

const BOOK_KEYS: [&str; 8] = [
    "id",
    "title",
    "language",
    "format",
    "restart_numbering_by_part",
    "author",
    "cover_seed",
    "alignment",
];
const CHAPTER_KEYS: [&str; 4] = ["id", "kind", "title", "file"];

/// The `id` of a `[[chapters]]` entry, when it is a string.
fn entry_id(entry: &Table) -> Option<&str> {
    entry.get("id").and_then(Item::as_str)
}

/// A new `[[chapters]]` entry, written the way `toml::to_string_pretty` writes one.
fn fresh_entry(chapter: &Chapter) -> Table {
    let mut entry = Table::new();
    entry.insert("id", value(chapter.id.to_string()));
    entry.insert("kind", value(chapter.kind.key()));
    entry.insert("file", value(chapter.file.as_str()));
    entry
}

/// Sets `key` to `new` only when it differs, keeping the comment and spacing
/// around the stored value.
fn set_string(table: &mut Table, key: &str, new: &str) {
    if table.get(key).and_then(Item::as_str) == Some(new) {
        return;
    }
    let Some(stored) = table.get_mut(key).and_then(Item::as_value_mut) else {
        table.insert(key, value(new));
        return;
    };
    let decor = stored.decor().clone();
    *stored = Value::from(new);
    *stored.decor_mut() = decor;
}

/// A copy of `entry` that no longer carries the document position of the file
/// it was read from, so it sorts where it is inserted.
fn detached(entry: &Table) -> Table {
    let mut copy = Table::new();
    *copy.decor_mut() = entry.decor().clone();
    for (key, item) in entry.iter() {
        if let Some((original_key, _)) = entry.get_key_value(key) {
            copy.insert_formatted(original_key, item.clone());
        }
    }
    copy
}

/// Hands the baseline's entry positions to the entries in their new order.
///
/// A document prints its tables sorted by position, so entries moved or
/// inserted without this step would be printed where they used to be. Entries
/// from the baseline take the baseline's positions in ascending order, which
/// keeps any other table between them where it was; a new entry takes the
/// position of the entry before it (the first, that of the baseline's first).
fn assign_positions(baseline: &ArrayOfTables, entries: &mut [Table], from_baseline: &[bool]) {
    let mut positions: Vec<usize> = baseline.iter().filter_map(Table::position).collect();
    positions.sort_unstable();
    let mut available = positions.iter().copied();
    let mut previous = positions.first().copied();
    // Entries are visited in manifest order; each one either consumes the
    // next free baseline position or shares the previous entry's.
    for (entry, kept) in entries.iter_mut().zip(from_baseline) {
        let position = if *kept { available.next() } else { previous };
        if let Some(position) = position {
            entry.set_position(position);
            previous = Some(position);
        }
    }
}

impl Manifest {
    /// Parses the text of a `book.toml`, checking the format version first.
    ///
    /// Keys this build does not know are accepted; they are kept by
    /// `Manifest::render` and counted by [`Manifest::unknown_key_count`].
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnsupportedVersion`] for a non-negative integer
    /// version other than the supported one, and [`Error::InvalidBook`] for
    /// text that is not TOML, a missing, negative or non-integer version, or
    /// a version-2 manifest whose known fields do not match the schema.
    pub fn parse(source: &str) -> Result<Self> {
        parse_versioned(source, SCHEMA_VERSION, Error::InvalidBook)?;
        toml::from_str(source).map_err(|_| Error::InvalidBook)
    }

    /// Counts the keys of a `book.toml` that this build does not know: at the
    /// top level, in `[book]` and in each `[[chapters]]` entry. Counts only,
    /// never names or values (NFR-09).
    ///
    /// # Errors
    ///
    /// The errors of [`Manifest::parse`] for the version gate and the syntax;
    /// the known fields are not checked here.
    pub fn unknown_key_count(source: &str) -> Result<usize> {
        let document = parse_versioned(source, SCHEMA_VERSION, Error::InvalidBook)?;
        let mut count =
            unknown_key_count(document.as_table(), &["schema_version", "book", "chapters"]);
        if let Some(book) = document.get("book").and_then(Item::as_table) {
            count += unknown_key_count(book, &BOOK_KEYS);
        }
        if let Some(chapters) = document.get("chapters").and_then(Item::as_array_of_tables) {
            // Each chapter entry is checked on its own; the total is what is reported.
            for entry in chapters {
                count += unknown_key_count(entry, &CHAPTER_KEYS);
            }
        }
        Ok(count)
    }

    /// Writes this manifest by editing `baseline`, the text it was read from,
    /// so unknown keys, comments and the order of entries survive and a value
    /// equal to the stored one leaves its bytes untouched.
    ///
    /// Chapter entries are matched by ID. An entry absent from the baseline is
    /// taken from `restored` (a deleted chapter's archived entry, verbatim)
    /// when one has its ID, and written fresh otherwise. Entries of the
    /// baseline that this manifest no longer lists are dropped.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidBook`] when `baseline` is not a manifest document.
    pub(super) fn render(&self, baseline: &str, restored: &[Table]) -> Result<String> {
        let mut document = baseline
            .parse::<DocumentMut>()
            .map_err(|_| Error::InvalidBook)?;
        let book = document
            .get_mut("book")
            .and_then(Item::as_table_mut)
            .ok_or(Error::InvalidBook)?;
        set_string(book, "id", &self.book.id.to_string());
        set_string(book, "title", &self.book.title);
        set_string(book, "language", &self.book.language);
        let restart = self.book.restart_numbering_by_part;
        if book
            .get("restart_numbering_by_part")
            .and_then(Item::as_bool)
            != Some(restart)
        {
            book.insert("restart_numbering_by_part", value(restart));
        }
        match &self.book.author {
            Some(author) => set_string(book, "author", author),
            None => {
                book.remove("author");
            }
        }
        match self.book.alignment {
            Some(alignment) => set_string(book, "alignment", alignment.word()),
            None => {
                book.remove("alignment");
            }
        }
        let seed = self.book.cover_seed.map(i64::from);
        if book.get("cover_seed").and_then(Item::as_integer) != seed {
            match seed {
                Some(seed) => book.insert("cover_seed", value(seed)),
                None => book.remove("cover_seed"),
            };
        }
        let listed = document
            .get_mut("chapters")
            .and_then(Item::as_array_of_tables_mut)
            .ok_or(Error::InvalidBook)?;
        *listed = self.chapter_entries(listed, restored);
        Ok(document.to_string())
    }

    /// The text `current` with the chapters of the manifest text `source`, entry
    /// for entry as they stand there, and everything else as it is.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidBook`] when either text is not a manifest.
    pub(super) fn with_chapters_of(current: &str, source: &str) -> Result<String> {
        let parse = |text: &str| text.parse::<DocumentMut>().map_err(|_| Error::InvalidBook);
        let (mut document, source) = (parse(current)?, parse(source)?);
        let wanted = source
            .get("chapters")
            .and_then(Item::as_array_of_tables)
            .ok_or(Error::InvalidBook)?;
        let listed = document
            .get_mut("chapters")
            .and_then(Item::as_array_of_tables_mut)
            .ok_or(Error::InvalidBook)?;
        let mut entries: Vec<Table> = wanted.iter().map(detached).collect();
        // The entries take the places of the present ones in the file, and those
        // beyond them follow the last.
        let placed: Vec<bool> = (0..entries.len())
            .map(|index| index < listed.len())
            .collect();
        assign_positions(listed, &mut entries, &placed);
        *listed = entries.into_iter().collect();
        Ok(document.to_string())
    }

    /// The `[[chapters]]` array for this manifest, built from the baseline's
    /// entries, the restored entries and fresh ones, in manifest order.
    fn chapter_entries(&self, baseline: &ArrayOfTables, restored: &[Table]) -> ArrayOfTables {
        let mut entries = Vec::with_capacity(self.chapters.len());
        // Whether each entry is one of the baseline's (it keeps a document
        // position that the reordering below must hand out again).
        let mut from_baseline = Vec::with_capacity(self.chapters.len());
        for chapter in &self.chapters {
            let id = chapter.id.to_string();
            let found = baseline
                .iter()
                .find(|entry| entry_id(entry) == Some(id.as_str()));
            let mut entry = match (
                found,
                restored.iter().find(|e| entry_id(e) == Some(id.as_str())),
            ) {
                (Some(entry), _) => entry.clone(),
                (None, Some(archived)) => detached(archived),
                (None, None) => fresh_entry(chapter),
            };
            from_baseline.push(found.is_some());
            set_string(&mut entry, "kind", chapter.kind.key());
            set_string(&mut entry, "file", &chapter.file);
            match &chapter.title {
                Some(title) => set_string(&mut entry, "title", title),
                None => {
                    entry.remove("title");
                }
            }
            entries.push(entry);
        }
        assign_positions(baseline, &mut entries, &from_baseline);
        let mut array = ArrayOfTables::new();
        for entry in entries {
            array.push(entry);
        }
        array
    }

    /// Checks every rule a manifest must satisfy on its own, without a disk.
    ///
    /// The rules are: the supported schema version, a
    /// non-empty chapter list, an author name that is already normalised, unique chapter IDs, a
    /// file name derived from the ID (`manuscript/<id>.md`, or `.fountain`), a
    /// screenplay alone in its book and a stored title
    /// that is already normalised. That the book ID matches its directory
    /// depends on the disk and is checked by the caller that read the file.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidBook`] for the first violated rule.
    pub fn validate(&self) -> Result<()> {
        if self.schema_version != SCHEMA_VERSION || self.chapters.is_empty() {
            return Err(Error::InvalidBook);
        }
        if !matches!(author_name(self.book.author.as_deref()), Ok(name) if name == self.book.author)
        {
            return Err(Error::InvalidBook);
        }
        let has_script = |chapter: &Chapter| chapter.kind == ChapterKind::Screenplay;
        let is_sound = match self.book.format {
            BookFormat::Novel => !self.chapters.iter().any(has_script),
            BookFormat::Screenplay => matches!(self.chapters.as_slice(), [one] if has_script(one)),
        };
        if !is_sound {
            return Err(Error::InvalidBook);
        }
        // Each chapter ID must appear once; the set remembers those seen.
        let mut ids = HashSet::new();
        for chapter in &self.chapters {
            if chapter.file != chapter_file(chapter.kind, chapter.id)
                || !ids.insert(chapter.id)
                // A stored title that is rejected or not normalised makes the
                // book invalid; it is not a title the caller typed.
                || !matches!(
                    chapter_title(chapter.title.as_deref()),
                    Ok(title) if title == chapter.title
                )
            {
                return Err(Error::InvalidBook);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::metadata_change::metadata_intent;
    use crate::storage::Library;

    fn created() -> (tempfile::TempDir, Library, Manifest) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let manifest = library.create("Book", "en").unwrap().manifest;
        (root, library, manifest)
    }

    fn manifest_source(version: &str, extra: &str) -> String {
        let (_root, _library, manifest) = created();
        let source = toml::to_string_pretty(&manifest).unwrap();
        let source = source.replacen(
            "schema_version = 2",
            &format!("schema_version = {version}"),
            1,
        );
        format!("{extra}{source}")
    }

    #[test]
    fn probe_version_1_and_3_with_unknown_fields_is_unsupported() {
        for version in ["1", "3", "0", "99"] {
            let source = manifest_source(version, "future_field = \"x\"\n");
            let source = source.replacen("[book]", "[book]\nmystery = true", 1);
            assert!(
                matches!(Manifest::parse(&source), Err(Error::UnsupportedVersion)),
                "{version}"
            );
        }
    }

    #[test]
    fn probe_version_2_with_unknown_field_loads() {
        let top = manifest_source("2", "future_field = \"x\"\n");
        let nested = manifest_source("2", "").replacen("[book]", "[book]\nmystery = true", 1);
        for source in [top, nested] {
            assert!(Manifest::parse(&source).is_ok());
        }
    }

    #[test]
    fn probe_missing_negative_string_float_is_invalid_book() {
        let missing = manifest_source("2", "").replacen("schema_version = 2\n", "", 1);
        let sources = [
            missing,
            manifest_source("-1", ""),
            manifest_source("\"2\"", ""),
            manifest_source("2.0", ""),
            manifest_source("true", ""),
            "not toml [".to_string(),
        ];
        for source in sources {
            assert!(
                matches!(Manifest::parse(&source), Err(Error::InvalidBook)),
                "{source}"
            );
        }
    }

    #[test]
    fn format_and_kind_accept_only_their_values() {
        let valid = manifest_source("2", "");
        for (from, to) in [
            ("format = \"novel\"", "format = \"essay\""),
            ("kind = \"chapter\"", "kind = \"appendix\""),
            ("format = \"novel\"", "format = \"Novel\""),
            ("kind = \"chapter\"", "kind = \"\""),
        ] {
            let source = valid.replacen(from, to, 1);
            assert_ne!(source, valid, "{from}");
            assert!(
                matches!(Manifest::parse(&source), Err(Error::InvalidBook)),
                "{to}"
            );
        }
    }

    #[test]
    fn a_new_kind_is_written_in_place_and_reads_back() {
        let (_root, _library, book, source) = annotated();
        for kind in ChapterKind::ALL {
            let mut next = book.manifest.clone();
            next.chapters[1].kind = kind;
            let text = next.render(&source, &[]).unwrap();
            assert!(text.contains("extra = \"kept\""), "{text}");
            assert_eq!(Manifest::parse(&text).unwrap(), next);
        }
    }

    /// A two-chapter book whose manifest on disk carries two unknown keys, a
    /// comment, and an unknown key inside the second chapter entry.
    fn annotated() -> (
        tempfile::TempDir,
        Library,
        crate::storage::OpenedBook,
        String,
    ) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "en").unwrap();
        library
            .append_chapter(&mut book, Some("Two"), "due")
            .unwrap();
        library
            .append_chapter(&mut book, Some("Three"), "tre")
            .unwrap();
        let id = book.manifest.book.id;
        let path = library.books.join(id.to_string()).join("book.toml");
        let source = std::fs::read_to_string(&path).unwrap();
        let second = book.manifest.chapters[1].id;
        let source = source
            .replacen(
                "schema_version = 2\n",
                "schema_version = 2\nfuture = \"x\"\n",
                1,
            )
            .replacen("[book]\n", "[book]\nmystery = true\n", 1)
            .replacen("[[chapters]]", "# keep me\n[[chapters]]", 1)
            .replacen(
                &format!("id = \"{second}\"\n"),
                &format!("id = \"{second}\"\nextra = \"kept\"\n"),
                1,
            );
        std::fs::write(&path, &source).unwrap();
        let book = library.load(id).unwrap();
        (root, library, book, source)
    }

    #[test]
    fn unknown_keys_load_and_are_counted() {
        let (_root, _library, book, source) = annotated();
        assert_eq!(Manifest::unknown_key_count(&source).unwrap(), 3);
        assert_eq!(book.manifest.chapters.len(), 3);
        assert_eq!(
            Manifest::unknown_key_count(&manifest_source("2", "")).unwrap(),
            0
        );
        assert!(matches!(
            Manifest::unknown_key_count("schema_version = 3\n"),
            Err(Error::UnsupportedVersion)
        ));
    }

    #[test]
    fn rename_changes_only_the_title_line() {
        let (_root, _library, book, source) = annotated();
        let mut target = book.manifest.clone();
        target.chapters[1].title = Some("Nuovo".into());
        let intent = metadata_intent(&book, &target).unwrap().unwrap();
        let after = intent.writes[0].after.clone().unwrap();
        let changed: Vec<_> = source
            .lines()
            .zip(after.lines())
            .filter(|(old, new)| old != new)
            .collect();
        assert_eq!(source.lines().count(), after.lines().count());
        assert_eq!(changed, [("title = \"Two\"", "title = \"Nuovo\"")]);
        assert_eq!(Manifest::unknown_key_count(&after).unwrap(), 3);
        assert!(after.contains("# keep me"));
    }

    #[test]
    fn rewriting_with_unchanged_values_keeps_the_bytes() {
        let (_root, _library, book, source) = annotated();
        assert_eq!(book.manifest.render(&source, &[]).unwrap(), source);
    }

    #[test]
    fn reorder_moves_entries_with_their_unknown_keys() {
        let (_root, _library, book, _source) = annotated();
        let second = book.manifest.chapters[1].id;
        let mut target = book.manifest.clone();
        let moved = target.chapters.remove(1);
        target.chapters.insert(0, moved);
        let intent = metadata_intent(&book, &target).unwrap().unwrap();
        let after = intent.writes[0].after.clone().unwrap();
        assert_eq!(Manifest::parse(&after).unwrap(), target);
        assert!(after.find("[book]").unwrap() < after.find("[[chapters]]").unwrap());
        let first_block = after.split("[[chapters]]").nth(1).unwrap();
        assert!(first_block.contains(&second.to_string()));
        assert!(first_block.contains("extra = \"kept\""));
        assert_eq!(after.matches("extra").count(), 1);
    }

    #[test]
    fn duplicate_keys_and_invalid_toml_are_invalid_books() {
        for source in [
            "schema_version = 2\nschema_version = 2\n",
            "[[chapters",
            "\u{0}",
        ] {
            assert!(matches!(Manifest::parse(source), Err(Error::InvalidBook)));
        }
    }

    #[test]
    fn deleting_then_restoring_a_chapter_keeps_its_unknown_keys() {
        let (_root, library, mut book, _source) = annotated();
        let id = book.manifest.book.id;
        let second = book.manifest.chapters[1].id;
        let path = library.books.join(id.to_string()).join("book.toml");
        let before = std::fs::read_to_string(&path).unwrap();

        library.delete_chapter(&mut book, second).unwrap();
        let archive = std::fs::read_to_string(
            library
                .books
                .join(id.to_string())
                .join(format!(".deleted-{second}.toml")),
        )
        .unwrap();
        assert!(archive.contains("extra = \"kept\""));
        assert!(!std::fs::read_to_string(&path).unwrap().contains("extra"));

        library.restore_deleted_chapter(&mut book, second).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
        assert_eq!(library.load(id).unwrap().manifest.chapters[1].id, second);
    }

    #[test]
    fn validate_accepts_created_book() {
        let (_root, _library, manifest) = created();
        assert!(manifest.validate().is_ok());
    }

    #[test]
    fn validate_rejects_duplicate_chapter_ids() {
        let (_root, _library, mut manifest) = created();
        manifest.chapters.push(manifest.chapters[0].clone());
        assert!(matches!(manifest.validate(), Err(Error::InvalidBook)));
    }

    #[test]
    fn validate_rejects_file_not_derived_from_id() {
        let (_root, _library, mut manifest) = created();
        manifest.chapters[0].file = "manuscript/other.md".into();
        assert!(matches!(manifest.validate(), Err(Error::InvalidBook)));
    }

    #[test]
    fn validate_rejects_empty_chapter_list() {
        let (_root, _library, mut manifest) = created();
        manifest.chapters.clear();
        assert!(matches!(manifest.validate(), Err(Error::InvalidBook)));
    }

    #[test]
    fn load_and_validate_agree() {
        let (_root, library, mut manifest) = created();
        let id = manifest.book.id;
        manifest.chapters.push(manifest.chapters[0].clone());
        let path = library.books.join(id.to_string()).join("book.toml");
        std::fs::write(&path, toml::to_string_pretty(&manifest).unwrap()).unwrap();
        assert!(matches!(manifest.validate(), Err(Error::InvalidBook)));
        assert!(matches!(library.load(id), Err(Error::InvalidBook)));
    }
}
