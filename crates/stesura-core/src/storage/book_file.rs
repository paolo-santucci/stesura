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
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// A file that belongs to a book, named by kind and identifier.
///
/// There is no constructor from a string or a path: the only way to name a file
/// is to pick a variant. Serialised (journal intents, retained-copy records) as
/// a table with a `kind` and, where the file has one, an `id`.
///
/// `Note` and `Darling` carry a plain `Uuid` until the document model's
/// `NoteId` and `DarlingId` exist; swapping the field type is the only change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(from = "Tagged", into = "Tagged")]
pub(crate) enum BookFile {
    /// `book.toml`.
    Manifest,
    /// `manuscript/<id>.md`.
    Chapter(Uuid),
    /// `.deleted-<id>.toml`, the retained record of a deleted chapter.
    DeletedChapter(Uuid),
    /// `annotations.toml`.
    Annotations,
    /// `notes/index.toml`.
    NotesIndex,
    /// `notes/<id>.md`.
    Note(Uuid),
    /// `darlings/index.toml`.
    DarlingsIndex,
    /// `darlings/<id>.md`.
    Darling(Uuid),
}

/// Serialised shape of [`BookFile`]: an internally tagged table. Kept private
/// so the wire format cannot grow a variant the file type does not have.
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
enum Tagged {
    Manifest,
    Chapter { id: Uuid },
    DeletedChapter { id: Uuid },
    Annotations,
    NotesIndex,
    Note { id: Uuid },
    DarlingsIndex,
    Darling { id: Uuid },
}

impl From<Tagged> for BookFile {
    fn from(tagged: Tagged) -> Self {
        match tagged {
            Tagged::Manifest => Self::Manifest,
            Tagged::Chapter { id } => Self::Chapter(id),
            Tagged::DeletedChapter { id } => Self::DeletedChapter(id),
            Tagged::Annotations => Self::Annotations,
            Tagged::NotesIndex => Self::NotesIndex,
            Tagged::Note { id } => Self::Note(id),
            Tagged::DarlingsIndex => Self::DarlingsIndex,
            Tagged::Darling { id } => Self::Darling(id),
        }
    }
}

impl From<BookFile> for Tagged {
    fn from(file: BookFile) -> Self {
        match file {
            BookFile::Manifest => Self::Manifest,
            BookFile::Chapter(id) => Self::Chapter { id },
            BookFile::DeletedChapter(id) => Self::DeletedChapter { id },
            BookFile::Annotations => Self::Annotations,
            BookFile::NotesIndex => Self::NotesIndex,
            BookFile::Note(id) => Self::Note { id },
            BookFile::DarlingsIndex => Self::DarlingsIndex,
            BookFile::Darling(id) => Self::Darling { id },
        }
    }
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
            Self::Chapter(id) => Path::new("manuscript").join(format!("{}.md", id.hyphenated())),
            Self::DeletedChapter(id) => PathBuf::from(format!(".deleted-{}.toml", id.hyphenated())),
            Self::Annotations => PathBuf::from("annotations.toml"),
            Self::NotesIndex => Path::new("notes").join("index.toml"),
            Self::Note(id) => Path::new("notes").join(format!("{}.md", id.hyphenated())),
            Self::DarlingsIndex => Path::new("darlings").join("index.toml"),
            Self::Darling(id) => Path::new("darlings").join(format!("{}.md", id.hyphenated())),
        }
    }

    /// Whether the file is a sidecar or index, whose absence means "no records".
    fn is_sidecar(&self) -> bool {
        matches!(
            self,
            Self::Annotations | Self::NotesIndex | Self::DarlingsIndex
        )
    }

    /// Reads the file below `book_dir` as UTF-8 text, never following a symlink.
    ///
    /// Returns `Ok(None)` only for an absent sidecar or index (a missing
    /// `notes/` or `darlings/` directory counts as absent). Every other file
    /// must exist. A symlinked or non-regular file, or a symlinked parent
    /// directory, is `InvalidSidecar` for a sidecar and `InvalidBook` for the
    /// manifest and for chapter and body files.
    ///
    /// # Errors
    ///
    /// `Io` (with `NotFound` for an absent required file, or any OS failure),
    /// `InvalidBook`, `InvalidSidecar` and `InvalidEncoding` as above. No error
    /// text carries a path. Version and TOML failures are the parser's concern
    /// and are not detected here.
    pub(crate) fn read_text(&self, book_dir: &Path) -> Result<Option<String>> {
        let not_regular = if self.is_sidecar() {
            Error::InvalidSidecar
        } else {
            Error::InvalidBook
        };
        let relative = self.relative_path();
        if let Some(parent) = relative.parent().filter(|p| !p.as_os_str().is_empty()) {
            match fs::symlink_metadata(book_dir.join(parent)) {
                Ok(metadata) if metadata.file_type().is_dir() => {}
                Ok(_) => return Err(not_regular),
                Err(error) if error.kind() == io::ErrorKind::NotFound && self.is_sidecar() => {
                    return Ok(None);
                }
                Err(error) => return Err(error.into()),
            }
        }
        let path = book_dir.join(relative);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.file_type().is_file() => {}
            Ok(_) => return Err(not_regular),
            Err(error) if error.kind() == io::ErrorKind::NotFound && self.is_sidecar() => {
                return Ok(None);
            }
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
            BookFile::DeletedChapter(id) => format!(".deleted-{id}.toml"),
            BookFile::Annotations => "annotations.toml".into(),
            BookFile::NotesIndex => "notes/index.toml".into(),
            BookFile::Note(id) => format!("notes/{id}.md"),
            BookFile::DarlingsIndex => "darlings/index.toml".into(),
            BookFile::Darling(id) => format!("darlings/{id}.md"),
        }
    }

    fn every_variant(id: Uuid) -> [BookFile; 8] {
        [
            BookFile::Manifest,
            BookFile::Chapter(id),
            BookFile::DeletedChapter(id),
            BookFile::Annotations,
            BookFile::NotesIndex,
            BookFile::Note(id),
            BookFile::DarlingsIndex,
            BookFile::Darling(id),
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
        const LITERALS: [&str; 7] = [
            "book.toml",
            "manuscript",
            "annotations.toml",
            "notes",
            "index.toml",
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
    fn sidecar_cells_of_the_mapping_table() {
        let dir = book_dir();
        let root = dir.path();
        let note = id();
        for file in [
            BookFile::Annotations,
            BookFile::NotesIndex,
            BookFile::DarlingsIndex,
        ] {
            // Absent file, and absent parent directory: no records.
            assert_eq!(file.read_text(root).unwrap(), None);
        }
        fs::create_dir(root.join("notes")).unwrap();
        assert_eq!(BookFile::NotesIndex.read_text(root).unwrap(), None);
        io_not_found(BookFile::Note(note).read_text(root), root);

        for file in [BookFile::Annotations, BookFile::NotesIndex] {
            let path = root.join(file.relative_path());
            let target = root.join("target");
            fs::write(&target, "").unwrap();
            symlink(&target, &path).unwrap();
            let error = file.read_text(root).unwrap_err();
            assert!(matches!(error, Error::InvalidSidecar), "{error:?}");
            assert_path_free(&error, root);
            fs::remove_file(&path).unwrap();

            fs::create_dir(&path).unwrap();
            assert!(matches!(
                file.read_text(root).unwrap_err(),
                Error::InvalidSidecar
            ));
            fs::remove_dir(&path).unwrap();

            fs::write(&path, [0xc3, 0x28]).unwrap();
            assert!(matches!(
                file.read_text(root).unwrap_err(),
                Error::InvalidEncoding
            ));

            fs::write(&path, "records").unwrap();
            assert_eq!(file.read_text(root).unwrap().as_deref(), Some("records"));
        }
    }

    #[test]
    fn symlinked_sidecar_directory_is_invalid_sidecar() {
        let dir = book_dir();
        let outside = tempfile::tempdir().unwrap();
        symlink(outside.path(), dir.path().join("darlings")).unwrap();
        assert!(matches!(
            BookFile::DarlingsIndex.read_text(dir.path()).unwrap_err(),
            Error::InvalidSidecar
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
