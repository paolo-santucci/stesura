//! Local book storage. The UI never constructs a path from a title.
//! This first increment deliberately accepts only a single chapter.

use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;

const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Book {
    pub id: Uuid,
    pub title: String,
    pub language: String,
    pub format: String,
    pub restart_numbering_by_part: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chapter {
    pub id: Uuid,
    pub kind: String,
    pub title: Option<String>,
    pub file: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema_version: u32,
    pub book: Book,
    pub chapters: Vec<Chapter>,
}

pub struct OpenedBook {
    pub manifest: Manifest,
    markdown: String,
}

impl OpenedBook {
    pub fn prose(&self) -> io::Result<String> {
        crate::markdown::decode(&self.markdown)
    }
}

pub struct Library {
    books: PathBuf,
}

impl Library {
    pub fn open(root: &Path) -> io::Result<Self> {
        fs::create_dir_all(root)?;
        directory(root)?;
        let books = root.join("books");
        fs::create_dir_all(&books)?;
        directory(&books)?;
        Ok(Self { books })
    }

    pub fn list(&self) -> io::Result<Vec<Manifest>> {
        directory(&self.books)?;
        let mut books = Vec::new();
        for entry in fs::read_dir(&self.books)? {
            let entry = entry?;
            if let Some(id) = entry
                .file_name()
                .to_str()
                .and_then(|s| Uuid::parse_str(s).ok())
            {
                books.push(self.manifest(id)?);
            }
        }
        books.sort_by(|a, b| {
            a.book
                .title
                .to_lowercase()
                .cmp(&b.book.title.to_lowercase())
                .then_with(|| a.book.id.cmp(&b.book.id))
        });
        Ok(books)
    }

    pub fn create(&self, title: &str, language: &str) -> io::Result<OpenedBook> {
        directory(&self.books)?;
        let title = title.trim();
        if title.is_empty() || title.chars().any(char::is_control) {
            return Err(invalid("Enter a nonempty book title"));
        }
        let book_id = Uuid::new_v4();
        let chapter_id = Uuid::new_v4();
        let manifest = Manifest {
            schema_version: SCHEMA_VERSION,
            book: Book {
                id: book_id,
                title: title.into(),
                language: language.into(),
                format: "novel".into(),
                restart_numbering_by_part: false,
            },
            chapters: vec![Chapter {
                id: chapter_id,
                kind: "chapter".into(),
                title: None,
                file: chapter_file(chapter_id),
            }],
        };
        let stage = tempfile::tempdir_in(&self.books)?;
        let manuscript = stage.path().join("manuscript");
        fs::create_dir(&manuscript)?;
        durable_create(&stage.path().join(&manifest.chapters[0].file), b"")?;
        let source = toml::to_string_pretty(&manifest).map_err(invalid)?;
        durable_create(&stage.path().join("book.toml"), source.as_bytes())?;
        sync_directory(&manuscript)?;
        sync_directory(stage.path())?;
        fs::rename(stage.path(), self.books.join(book_id.to_string()))?;
        sync_directory(&self.books)?;
        Ok(OpenedBook {
            manifest,
            markdown: String::new(),
        })
    }

    pub fn load(&self, id: Uuid) -> io::Result<OpenedBook> {
        let manifest = self.manifest(id)?;
        let markdown = regular_text(&self.chapter_path(&manifest)?)?;
        crate::markdown::decode(&markdown)?;
        Ok(OpenedBook { manifest, markdown })
    }

    /// Compare the currently persisted manifest and text to the open version.
    /// No overwrite of a detected external change and no rewrite if unchanged.
    /// External writers that ignore the application can still race a rename:
    /// a complete journal/locking/conflict protocol is a later required gate.
    pub fn save(&self, opened: &mut OpenedBook, prose: &str) -> io::Result<()> {
        let next = crate::markdown::encode(prose)?;
        if self.manifest(opened.manifest.book.id)? != opened.manifest {
            return Err(conflict());
        }
        let path = self.chapter_path(&opened.manifest)?;
        if regular_text(&path)? != opened.markdown {
            return Err(conflict());
        }
        let parent = path
            .parent()
            .ok_or_else(|| invalid("Missing chapter directory"))?;
        if next == opened.markdown {
            return sync_directory(parent);
        }
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        temp.write_all(next.as_bytes())?;
        temp.as_file().sync_all()?;
        if regular_text(&path)? != opened.markdown {
            return Err(conflict());
        }
        temp.persist(&path).map_err(|error| error.error)?;
        // The rename happened even if directory fsync fails. Retain the new
        // comparison baseline so the user can retry a directory sync.
        opened.markdown = next;
        sync_directory(parent)?;
        Ok(())
    }

    fn manifest(&self, id: Uuid) -> io::Result<Manifest> {
        directory(&self.books)?;
        let book_dir = self.books.join(id.to_string());
        directory(&book_dir)?;
        let manifest: Manifest =
            toml::from_str(&regular_text(&book_dir.join("book.toml"))?).map_err(invalid)?;
        if manifest.schema_version != SCHEMA_VERSION
            || manifest.book.id != id
            || manifest.book.format != "novel"
            || manifest.chapters.len() != 1
        {
            return Err(invalid(
                "Unsupported book schema or structure; original files untouched",
            ));
        }
        let chapter = &manifest.chapters[0];
        if chapter.kind != "chapter" || chapter.file != chapter_file(chapter.id) {
            return Err(invalid("Invalid chapter path or type"));
        }
        Ok(manifest)
    }

    fn chapter_path(&self, manifest: &Manifest) -> io::Result<PathBuf> {
        let book = self.books.join(manifest.book.id.to_string());
        directory(&book)?;
        let dir = book.join("manuscript");
        directory(&dir)?;
        Ok(dir.join(format!("{}.md", manifest.chapters[0].id)))
    }
}

fn chapter_file(id: Uuid) -> String {
    format!("manuscript/{id}.md")
}

fn invalid(error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}

fn conflict() -> io::Error {
    io::Error::new(
        io::ErrorKind::AlreadyExists,
        "Book changed externally. Save stopped; copy your unsaved text before leaving.",
    )
}

fn directory(path: &Path) -> io::Result<()> {
    if !fs::symlink_metadata(path)?.file_type().is_dir() {
        return Err(invalid("Expected a real directory, not a symlink"));
    }
    Ok(())
}

fn regular_text(path: &Path) -> io::Result<String> {
    if !fs::symlink_metadata(path)?.file_type().is_file() {
        return Err(invalid("Expected a regular file, not a symlink"));
    }
    fs::read_to_string(path)
}

fn durable_create(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)?;
    file.write_all(data)?;
    file.sync_all()
}

fn sync_directory(path: &Path) -> io::Result<()> {
    File::open(path)?.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library() -> (tempfile::TempDir, Library) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        (root, library)
    }

    #[test]
    fn create_save_reopen_and_identical_save() {
        let (root, library) = library();
        let mut book = library.create("Il ponte", "it-IT").unwrap();
        let id = book.manifest.book.id;
        let prose = "Elisa arrivò.\n«Sono qui». 🌱\n";
        library.save(&mut book, prose).unwrap();
        let path = library.chapter_path(&book.manifest).unwrap();
        let before = fs::metadata(&path).unwrap().modified().unwrap();
        library.save(&mut book, prose).unwrap();
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), before);
        let reopened = Library::open(root.path()).unwrap().load(id).unwrap();
        assert_eq!(reopened.prose().unwrap(), prose);
        assert_eq!(reopened.manifest, book.manifest);
        assert_eq!(library.list().unwrap(), vec![book.manifest]);
    }

    #[test]
    fn detected_external_change_is_not_overwritten() {
        let (_root, library) = library();
        let mut book = library.create("Book", "en").unwrap();
        let path = library.chapter_path(&book.manifest).unwrap();
        fs::write(&path, "outside").unwrap();
        let error = library.save(&mut book, "local").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(path).unwrap(), "outside");
    }

    #[test]
    fn symlink_chapter_is_rejected() {
        let (root, library) = library();
        let mut book = library.create("Book", "en").unwrap();
        let path = library.chapter_path(&book.manifest).unwrap();
        let outside = root.path().join("outside");
        fs::write(&outside, "untouched").unwrap();
        fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink(&outside, &path).unwrap();
        assert!(library.load(book.manifest.book.id).is_err());
        assert!(library.save(&mut book, "local").is_err());
        assert_eq!(fs::read_to_string(outside).unwrap(), "untouched");
    }

    #[test]
    fn title_is_never_used_as_path() {
        let (_root, library) = library();
        let first = library.create("../same", "it-IT").unwrap();
        let second = library.create("../same", "it-IT").unwrap();
        assert_ne!(first.manifest.book.id, second.manifest.book.id);
        assert_eq!(library.list().unwrap().len(), 2);
    }

    #[test]
    fn unknown_markdown_is_not_opened_for_writing() {
        let (_root, library) = library();
        let book = library.create("Book", "en").unwrap();
        let path = library.chapter_path(&book.manifest).unwrap();
        fs::write(&path, "*existing formatting*").unwrap();
        assert!(library.load(book.manifest.book.id).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "*existing formatting*");
    }
}
