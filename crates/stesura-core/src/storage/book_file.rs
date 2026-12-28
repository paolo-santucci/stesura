//! The typed names of the files inside a book directory, and the one place
//! that reads them.
//!
//! A path inside a book is never built from a string. It is derived here, from
//! the fixed literals of the format layout and the hyphenated form of a UUID, so
//! a title, an imported name or a hostile manifest cannot steer a path outside
//! the book (FR-14). The read side maps the on-disk condition of a file (absent,
//! symlink or directory, not UTF-8) to one typed error, the same way for every
//! caller (FR-11, spec 5.1.6).

use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Parses the file-name form of an identifier: lowercase, hyphenated, 36
/// characters, and nothing else.
///
/// `Uuid`'s own parser also accepts the simple, braced and URN forms and
/// uppercase digits. A path built from such a value would differ from the name
/// on disk, and one built from raw text could leave the book, so an identifier
/// that enters from outside (an intent read from disk, a folder entry) is
/// accepted only in the one form the layout writes (FR-29, FR-45, EC-44).
pub(crate) fn parse_canonical_uuid(text: &str) -> Option<Uuid> {
    let id = Uuid::try_parse(text).ok()?;
    (id.hyphenated().to_string() == text).then_some(id)
}

/// Serde adapter for the identifiers of [`Tagged`]: written hyphenated, read
/// only in the canonical form. The error carries no part of the text.
mod canonical_id {
    use super::parse_canonical_uuid;
    use serde::de::Error as _;
    use serde::{Deserialize, Deserializer, Serializer};
    use uuid::Uuid;

    pub(super) fn serialize<S: Serializer>(id: &Uuid, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&id.hyphenated())
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Uuid, D::Error> {
        let text = String::deserialize(deserializer)?;
        parse_canonical_uuid(&text)
            .ok_or_else(|| D::Error::custom("identifier is not lowercase and hyphenated"))
    }
}

/// A folder of a book whose set of entry names the baseline records (MR-11).
///
/// A folder is the unit of change detection for files the book does not name
/// in advance: a file another tool adds, removes or renames there is an
/// external change even when no recorded file differs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum BookDir {
    /// `manuscript/`.
    Manuscript,
    /// `sections/`.
    Sections,
    /// `notes/`.
    Notes,
    /// `darlings/`.
    Darlings,
    /// `loose/`.
    Loose,
}

impl BookDir {
    /// Every folder the baseline tracks.
    pub(crate) const ALL: [Self; 5] = [
        Self::Manuscript,
        Self::Sections,
        Self::Notes,
        Self::Darlings,
        Self::Loose,
    ];

    /// Path of the folder relative to its book directory.
    pub(crate) fn relative_path(self) -> PathBuf {
        PathBuf::from(match self {
            Self::Manuscript => "manuscript",
            Self::Sections => "sections",
            Self::Notes => "notes",
            Self::Darlings => "darlings",
            Self::Loose => "loose",
        })
    }

    /// The names of the entries of the folder below `book_dir`, sorted.
    ///
    /// Only names are read, never content, and every kind of entry counts: a
    /// file, a directory or a symlink another tool leaves there is a change.
    /// Names that start with `.tmp` are the orphans of an interrupted staging
    /// step and belong to no version of the book, so they are skipped (FR-57,
    /// EC-48). An absent folder is the empty set, so a folder that was never
    /// created, or that sync removed while empty, is not a change (FR-39,
    /// EC-05, EC-06).
    ///
    /// # Errors
    ///
    /// [`Error::InvalidBook`] when the folder is a symlink or any non-directory;
    /// [`Error::Io`] for an OS failure other than "not found". No error text
    /// carries a path.
    pub(crate) fn read_names(self, book_dir: &Path) -> Result<BTreeSet<OsString>> {
        let path = book_dir.join(self.relative_path());
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.file_type().is_dir() => {}
            Ok(_) => return Err(Error::InvalidBook),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
            Err(error) => return Err(error.into()),
        }
        let mut names = BTreeSet::new();
        for entry in fs::read_dir(&path)? {
            let name = entry?.file_name();
            if !name.as_encoded_bytes().starts_with(b".tmp") {
                names.insert(name);
            }
        }
        Ok(names)
    }
}

/// A file that belongs to a book, named by kind and identifier.
///
/// There is no constructor from a string or a path: the only way to name a file
/// is to pick a variant. Serialised (journal intents, retained-copy records) as
/// a table with a `kind` and, where the file has one, an `id`.
///
/// `Section`, `Note` and `Darling` carry a plain `Uuid` until the document
/// model's typed identifiers replace it; swapping the field type is the only
/// change. The identifier of every variant is a `Uuid`, never text, so a path
/// is built only from a kind and a validated identifier; text enters through
/// [`parse_canonical_uuid`].
///
/// Every note, Darling, section and loose card is a file of its own. There is no variant for
/// an index of them: a file that is not named here is no part of the format and
/// is neither read nor written (FR-35).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(from = "Tagged", into = "Tagged")]
pub(crate) enum BookFile {
    /// `book.toml`.
    Manifest,
    /// `manuscript/<id>.md`.
    Chapter(Uuid),
    /// `manuscript/<id>.fountain`, the text of a screenplay.
    Script(Uuid),
    /// `script.toml`, the identities of the scenes and placeholders of a screenplay.
    ScriptIndex,
    /// `.deleted-<id>.toml`, the retained record of a deleted chapter.
    DeletedChapter(Uuid),
    /// `sections/<id>.md`.
    Section(Uuid),
    /// `notes/<id>.md`.
    Note(Uuid),
    /// `darlings/<id>.md`.
    Darling(Uuid),
    /// `loose/<id>.md`.
    Loose(Uuid),
}

/// Serialised shape of [`BookFile`]: an internally tagged table. Kept private
/// so the wire format cannot grow a variant the file type does not have.
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
enum Tagged {
    Manifest,
    Chapter {
        #[serde(with = "canonical_id")]
        id: Uuid,
    },
    Script {
        #[serde(with = "canonical_id")]
        id: Uuid,
    },
    ScriptIndex,
    DeletedChapter {
        #[serde(with = "canonical_id")]
        id: Uuid,
    },
    Section {
        #[serde(with = "canonical_id")]
        id: Uuid,
    },
    Note {
        #[serde(with = "canonical_id")]
        id: Uuid,
    },
    Darling {
        #[serde(with = "canonical_id")]
        id: Uuid,
    },
    Loose {
        #[serde(with = "canonical_id")]
        id: Uuid,
    },
}

impl From<Tagged> for BookFile {
    fn from(tagged: Tagged) -> Self {
        match tagged {
            Tagged::Manifest => Self::Manifest,
            Tagged::Chapter { id } => Self::Chapter(id),
            Tagged::Script { id } => Self::Script(id),
            Tagged::ScriptIndex => Self::ScriptIndex,
            Tagged::DeletedChapter { id } => Self::DeletedChapter(id),
            Tagged::Section { id } => Self::Section(id),
            Tagged::Note { id } => Self::Note(id),
            Tagged::Darling { id } => Self::Darling(id),
            Tagged::Loose { id } => Self::Loose(id),
        }
    }
}

impl From<BookFile> for Tagged {
    fn from(file: BookFile) -> Self {
        match file {
            BookFile::Manifest => Self::Manifest,
            BookFile::Chapter(id) => Self::Chapter { id },
            BookFile::Script(id) => Self::Script { id },
            BookFile::ScriptIndex => Self::ScriptIndex,
            BookFile::DeletedChapter(id) => Self::DeletedChapter { id },
            BookFile::Section(id) => Self::Section { id },
            BookFile::Note(id) => Self::Note { id },
            BookFile::Darling(id) => Self::Darling { id },
            BookFile::Loose(id) => Self::Loose { id },
        }
    }
}

/// File name of an item or chapter body: the hyphenated identifier and `.md`.
fn item_name(id: &Uuid) -> String {
    format!("{}.md", id.hyphenated())
}

/// The manifest of a listed book could not be read as text. The listing reports
/// every cause the same way (spec 5.1.6, "Manifest in `list`" column).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ManifestUnreadable;

impl BookFile {
    /// Path of the file relative to its book directory.
    ///
    /// Built only from fixed literals and the lowercase hyphenated UUID, so the
    /// result is always relative, has no `..` or NUL, and never depends on a
    /// title or on chapter order.
    pub(crate) fn relative_path(&self) -> PathBuf {
        match self {
            Self::Manifest => PathBuf::from("book.toml"),
            Self::Chapter(id) => BookDir::Manuscript.relative_path().join(item_name(id)),
            Self::Script(id) => BookDir::Manuscript
                .relative_path()
                .join(format!("{}.fountain", id.hyphenated())),
            Self::ScriptIndex => PathBuf::from("script.toml"),
            Self::DeletedChapter(id) => PathBuf::from(format!(".deleted-{}.toml", id.hyphenated())),
            Self::Section(id) => BookDir::Sections.relative_path().join(item_name(id)),
            Self::Note(id) => BookDir::Notes.relative_path().join(item_name(id)),
            Self::Darling(id) => BookDir::Darlings.relative_path().join(item_name(id)),
            Self::Loose(id) => BookDir::Loose.relative_path().join(item_name(id)),
        }
    }

    /// The folder whose name set guards this file, or `None` for a file that
    /// sits directly in the book directory.
    pub(crate) fn directory(&self) -> Option<BookDir> {
        match self {
            Self::Manifest | Self::ScriptIndex | Self::DeletedChapter(_) => None,
            Self::Chapter(_) | Self::Script(_) => Some(BookDir::Manuscript),
            Self::Section(_) => Some(BookDir::Sections),
            Self::Note(_) => Some(BookDir::Notes),
            Self::Darling(_) => Some(BookDir::Darlings),
            Self::Loose(_) => Some(BookDir::Loose),
        }
    }

    /// Reads the file below `book_dir` as UTF-8 text, never following a symlink.
    ///
    /// Every file must exist: an absent file, or an absent parent folder, is
    /// `Io` with `NotFound`, so that a caller never reads a missing item file
    /// or folder as an empty one (FR-39). A symlinked or non-regular file, or a
    /// symlinked parent folder, is `InvalidBook`.
    ///
    /// The result is always `Some` on success. The `Option` is kept for the
    /// callers that predate the removal of the index files, which were the only
    /// files whose absence was a valid answer.
    ///
    /// # Errors
    ///
    /// `Io` (with `NotFound` for an absent file, or any OS failure),
    /// `InvalidBook` and `InvalidEncoding` as above. No error text carries a
    /// path. Version and TOML failures are the parser's concern and are not
    /// detected here.
    pub(crate) fn read_text(&self, book_dir: &Path) -> Result<Option<String>> {
        let relative = self.relative_path();
        if let Some(parent) = relative.parent().filter(|p| !p.as_os_str().is_empty()) {
            match fs::symlink_metadata(book_dir.join(parent)) {
                Ok(metadata) if metadata.file_type().is_dir() => {}
                Ok(_) => return Err(Error::InvalidBook),
                Err(error) => return Err(error.into()),
            }
        }
        let path = book_dir.join(relative);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.file_type().is_file() => {}
            Ok(_) => return Err(Error::InvalidBook),
            Err(error) => return Err(error.into()),
        }
        let bytes = fs::read(&path)?;
        String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| Error::InvalidEncoding)
    }

    /// Reads `book.toml` for the library listing, which reports an absent,
    /// non-regular, unreadable or non-UTF-8 manifest as one condition.
    pub(crate) fn read_manifest_for_listing(
        book_dir: &Path,
    ) -> std::result::Result<String, ManifestUnreadable> {
        match Self::Manifest.read_text(book_dir) {
            Ok(Some(text)) => Ok(text),
            Ok(None) | Err(_) => Err(ManifestUnreadable),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    use std::path::Component;

    fn id() -> Uuid {
        Uuid::new_v4()
    }

    /// Exhaustive on purpose: a new variant must get its expected path here.
    fn expected(file: &BookFile) -> String {
        match file {
            BookFile::Manifest => "book.toml".into(),
            BookFile::Chapter(id) => format!("manuscript/{id}.md"),
            BookFile::Script(id) => format!("manuscript/{id}.fountain"),
            BookFile::ScriptIndex => "script.toml".into(),
            BookFile::DeletedChapter(id) => format!(".deleted-{id}.toml"),
            BookFile::Section(id) => format!("sections/{id}.md"),
            BookFile::Note(id) => format!("notes/{id}.md"),
            BookFile::Darling(id) => format!("darlings/{id}.md"),
            BookFile::Loose(id) => format!("loose/{id}.md"),
        }
    }

    fn every_variant(id: Uuid) -> [BookFile; 9] {
        [
            BookFile::Manifest,
            BookFile::Chapter(id),
            BookFile::Script(id),
            BookFile::ScriptIndex,
            BookFile::DeletedChapter(id),
            BookFile::Section(id),
            BookFile::Note(id),
            BookFile::Darling(id),
            BookFile::Loose(id),
        ]
    }

    #[test]
    fn each_variant_has_its_exact_relative_path() {
        for file in every_variant(id()) {
            assert_eq!(file.relative_path(), PathBuf::from(expected(&file)));
        }
    }

    #[test]
    fn random_ids_never_escape_the_fixed_literals() {
        const LITERALS: [&str; 8] = [
            "script.toml",
            "loose",
            "book.toml",
            "manuscript",
            "sections",
            "notes",
            "darlings",
            "",
        ];
        for _ in 0..1000 {
            let id = id();
            let hyphenated = id.hyphenated().to_string();
            for file in every_variant(id) {
                let path = file.relative_path();
                assert!(path.is_relative(), "{path:?}");
                assert!(!path.to_string_lossy().contains('\0'), "{path:?}");
                for component in path.components() {
                    let Component::Normal(name) = component else {
                        panic!("non-normal component in {path:?}");
                    };
                    let name = name.to_str().unwrap();
                    let allowed = LITERALS.contains(&name)
                        || name == format!("{hyphenated}.md")
                        || name == format!("{hyphenated}.fountain")
                        || name == format!(".deleted-{hyphenated}.toml");
                    assert!(allowed, "{name} in {path:?}");
                }
            }
        }
    }

    #[test]
    fn serde_tagging_round_trips_every_variant() {
        #[derive(Serialize, Deserialize, PartialEq, Debug)]
        struct Wrapper {
            file: BookFile,
        }
        let chapter = id();
        let text = toml::to_string(&Wrapper {
            file: BookFile::Chapter(chapter),
        })
        .unwrap();
        assert!(text.contains("kind = \"chapter\""), "{text}");
        assert!(text.contains(&format!("id = \"{chapter}\"")), "{text}");
        for file in every_variant(id()) {
            let wrapper = Wrapper { file };
            let back: Wrapper = toml::from_str(&toml::to_string(&wrapper).unwrap()).unwrap();
            assert_eq!(back, wrapper);
        }
        assert!(toml::from_str::<Wrapper>("[file]\nkind = \"../etc\"").is_err());
    }

    #[test]
    fn item_kinds_build_their_paths_from_a_valid_uuid_only() {
        let id = id();
        assert_eq!(
            BookFile::Section(id).relative_path(),
            PathBuf::from(format!("sections/{id}.md"))
        );
        assert_eq!(
            BookFile::Note(id).relative_path(),
            PathBuf::from(format!("notes/{id}.md"))
        );
        assert_eq!(
            BookFile::Darling(id).relative_path(),
            PathBuf::from(format!("darlings/{id}.md"))
        );
    }

    #[test]
    fn canonical_uuid_text_is_lowercase_hyphenated_and_nothing_else() {
        let id = id();
        assert_eq!(parse_canonical_uuid(&id.to_string()), Some(id));
        let upper = id.to_string().to_uppercase();
        let hostile = [
            "../x",
            "../../etc/passwd",
            "a/b",
            "a\\b",
            "",
            "index",
            &upper,
            &id.simple().to_string(),
            &id.urn().to_string(),
            &id.braced().to_string(),
            &format!("{id}.md"),
            &format!("{id}\0"),
            &id.to_string()[1..],
            &format!("{id}0"),
        ];
        for text in hostile {
            assert_eq!(parse_canonical_uuid(text), None, "{text:?}");
        }
    }

    #[test]
    fn a_hostile_id_in_a_serialised_file_is_refused_at_construction() {
        #[derive(Serialize, Deserialize, Debug)]
        struct Wrapper {
            #[allow(dead_code)]
            file: BookFile,
        }
        let id = id();
        for kind in ["chapter", "deleted-chapter", "section", "note", "darling"] {
            let ok = format!("[file]\nkind = \"{kind}\"\nid = \"{id}\"\n");
            assert!(toml::from_str::<Wrapper>(&ok).is_ok(), "{ok}");
            for bad in [
                "../x",
                "a/b",
                &id.to_string().to_uppercase(),
                &id.simple().to_string(),
            ] {
                let text = format!("[file]\nkind = \"{kind}\"\nid = \"{bad}\"\n");
                assert!(toml::from_str::<Wrapper>(&text).is_err(), "{text}");
            }
        }
        for kind in ["annotations", "outline", "notes-index", "darlings-index"] {
            let text = format!("[file]\nkind = \"{kind}\"\n");
            assert!(toml::from_str::<Wrapper>(&text).is_err(), "{text}");
        }
    }

    #[test]
    fn each_file_belongs_to_the_folder_whose_name_set_guards_it() {
        let id = id();
        assert_eq!(BookFile::Manifest.directory(), None);
        assert_eq!(BookFile::DeletedChapter(id).directory(), None);
        assert_eq!(BookFile::Chapter(id).directory(), Some(BookDir::Manuscript));
        assert_eq!(BookFile::Section(id).directory(), Some(BookDir::Sections));
        assert_eq!(BookFile::Note(id).directory(), Some(BookDir::Notes));
        assert_eq!(BookFile::Darling(id).directory(), Some(BookDir::Darlings));
        assert_eq!(BookFile::Loose(id).directory(), Some(BookDir::Loose));
        for file in every_variant(id) {
            if let Some(dir) = file.directory() {
                assert_eq!(
                    file.relative_path().parent(),
                    Some(dir.relative_path().as_path()),
                    "{file:?}"
                );
            }
        }
    }

    #[test]
    fn folder_names_are_the_layout_literals() {
        let names: Vec<_> = BookDir::ALL.iter().map(|d| d.relative_path()).collect();
        assert_eq!(
            names,
            ["manuscript", "sections", "notes", "darlings", "loose"].map(PathBuf::from)
        );
    }

    #[test]
    fn folder_name_set_is_sorted_complete_and_skips_temporary_names() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        // An absent folder is the empty set.
        assert!(BookDir::Notes.read_names(root).unwrap().is_empty());

        let folder = root.join("notes");
        fs::create_dir(&folder).unwrap();
        assert!(BookDir::Notes.read_names(root).unwrap().is_empty());
        for name in ["b.md", "A.md", "index.toml", "my note.md"] {
            fs::write(folder.join(name), "x").unwrap();
        }
        fs::create_dir(folder.join("sub")).unwrap();
        symlink(root.join("elsewhere"), folder.join("dangling")).unwrap();
        // Orphan staging leftovers of every file type are not entries (EC-48).
        fs::write(folder.join(".tmpFile"), "x").unwrap();
        fs::create_dir(folder.join(".tmpDir")).unwrap();
        symlink(root.join("elsewhere"), folder.join(".tmpLink")).unwrap();

        let names: Vec<_> = BookDir::Notes
            .read_names(root)
            .unwrap()
            .into_iter()
            .map(|n| n.into_string().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "A.md",
                "b.md",
                "dangling",
                "index.toml",
                "my note.md",
                "sub"
            ]
        );
    }

    #[test]
    fn a_folder_that_is_not_a_real_directory_has_no_name_set() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("notes"), "file").unwrap();
        assert!(matches!(
            BookDir::Notes.read_names(root),
            Err(Error::InvalidBook)
        ));
        let outside = tempfile::tempdir().unwrap();
        symlink(outside.path(), root.join("darlings")).unwrap();
        assert!(matches!(
            BookDir::Darlings.read_names(root),
            Err(Error::InvalidBook)
        ));
    }

    fn book_dir() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("manuscript")).unwrap();
        dir
    }

    fn assert_path_free(error: &Error, dir: &Path) {
        let text = error.to_string();
        assert!(!text.contains(dir.to_str().unwrap()), "{text}");
        assert!(!text.contains(".md") && !text.contains(".toml"), "{text}");
    }

    fn io_not_found(result: Result<Option<String>>, dir: &Path) {
        match result {
            Err(error @ Error::Io(_)) => {
                assert_path_free(&error, dir);
                let Error::Io(source) = error else {
                    unreachable!()
                };
                assert_eq!(source.kind(), io::ErrorKind::NotFound);
            }
            other => panic!("expected Io(NotFound), got {other:?}"),
        }
    }

    #[test]
    fn required_file_cells_of_the_mapping_table() {
        let dir = book_dir();
        let root = dir.path();
        let chapter = BookFile::Chapter(id());
        let manifest = BookFile::Manifest;

        io_not_found(chapter.read_text(root), root);
        io_not_found(manifest.read_text(root), root);

        for file in [chapter, manifest] {
            let path = root.join(file.relative_path());
            let target = root.join("target");
            fs::write(&target, "text").unwrap();
            symlink(&target, &path).unwrap();
            let error = file.read_text(root).unwrap_err();
            assert!(matches!(error, Error::InvalidBook), "{error:?}");
            assert_path_free(&error, root);
            fs::remove_file(&path).unwrap();

            fs::create_dir(&path).unwrap();
            assert!(matches!(
                file.read_text(root).unwrap_err(),
                Error::InvalidBook
            ));
            fs::remove_dir(&path).unwrap();

            fs::write(&path, [0xff, 0xfe, b'a']).unwrap();
            let error = file.read_text(root).unwrap_err();
            assert!(matches!(error, Error::InvalidEncoding), "{error:?}");
            assert_path_free(&error, root);

            fs::write(&path, "caffè").unwrap();
            assert_eq!(file.read_text(root).unwrap().as_deref(), Some("caffè"));
        }
    }

    #[test]
    fn symlinked_parent_directory_is_not_followed() {
        let dir = book_dir();
        let root = dir.path();
        let outside = tempfile::tempdir().unwrap();
        let chapter = BookFile::Chapter(id());
        fs::write(
            outside.path().join(format!(
                "{}.md",
                match chapter {
                    BookFile::Chapter(id) => id,
                    _ => unreachable!(),
                }
            )),
            "x",
        )
        .unwrap();
        fs::remove_dir(root.join("manuscript")).unwrap();
        symlink(outside.path(), root.join("manuscript")).unwrap();
        assert!(matches!(
            chapter.read_text(root).unwrap_err(),
            Error::InvalidBook
        ));
    }

    #[test]
    fn item_file_cells_of_the_mapping_table() {
        let dir = book_dir();
        let root = dir.path();
        let note = id();
        // An absent file, and an absent folder, are `NotFound`: never "no items".
        io_not_found(BookFile::Note(note).read_text(root), root);
        fs::create_dir(root.join("notes")).unwrap();
        io_not_found(BookFile::Note(note).read_text(root), root);

        let path = root.join(BookFile::Note(note).relative_path());
        let target = root.join("target");
        fs::write(&target, "").unwrap();
        symlink(&target, &path).unwrap();
        let error = BookFile::Note(note).read_text(root).unwrap_err();
        assert!(matches!(error, Error::InvalidBook), "{error:?}");
        assert_path_free(&error, root);
        fs::remove_file(&path).unwrap();

        fs::write(&path, [0xc3, 0x28]).unwrap();
        assert!(matches!(
            BookFile::Note(note).read_text(root).unwrap_err(),
            Error::InvalidEncoding
        ));

        fs::write(&path, "records").unwrap();
        assert_eq!(
            BookFile::Note(note).read_text(root).unwrap().as_deref(),
            Some("records")
        );
    }

    #[test]
    fn symlinked_item_folder_is_invalid_book() {
        let dir = book_dir();
        let outside = tempfile::tempdir().unwrap();
        symlink(outside.path(), dir.path().join("darlings")).unwrap();
        assert!(matches!(
            BookFile::Darling(id()).read_text(dir.path()).unwrap_err(),
            Error::InvalidBook
        ));
    }

    #[test]
    fn listing_column_reports_every_manifest_failure_as_unreadable() {
        let dir = book_dir();
        let root = dir.path();
        let path = root.join("book.toml");
        let unreadable = Err(ManifestUnreadable);

        assert_eq!(BookFile::read_manifest_for_listing(root), unreadable);

        fs::write(root.join("target"), "x").unwrap();
        symlink(root.join("target"), &path).unwrap();
        assert_eq!(BookFile::read_manifest_for_listing(root), unreadable);
        fs::remove_file(&path).unwrap();

        fs::create_dir(&path).unwrap();
        assert_eq!(BookFile::read_manifest_for_listing(root), unreadable);
        fs::remove_dir(&path).unwrap();

        fs::write(&path, [0xff]).unwrap();
        assert_eq!(BookFile::read_manifest_for_listing(root), unreadable);

        fs::write(&path, "schema_version = 2").unwrap();
        assert_eq!(
            BookFile::read_manifest_for_listing(root),
            Ok("schema_version = 2".to_owned())
        );
    }
}
