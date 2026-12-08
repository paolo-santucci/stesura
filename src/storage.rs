//! Local book storage. The UI never constructs a path from a title.
//! Ordered multi-chapter storage. Chapter identity is independent of order and title.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;

mod journal;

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
    markdown: Vec<String>,
}

impl OpenedBook {
    /// Compatibility with the one-chapter UI. Never silently omit other chapters.
    pub fn prose(&self) -> io::Result<String> {
        if self.manifest.chapters.len() != 1 {
            return Err(invalid("The current editor only supports one chapter"));
        }
        self.chapter_prose(self.manifest.chapters[0].id)
    }

    pub fn chapter_prose(&self, id: Uuid) -> io::Result<String> {
        crate::markdown::decode(&self.markdown[self.chapter_index(id)?])
    }

    fn chapter_index(&self, id: Uuid) -> io::Result<usize> {
        self.manifest
            .chapters
            .iter()
            .position(|chapter| chapter.id == id)
            .ok_or_else(|| invalid("Unknown chapter"))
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
            markdown: vec![String::new()],
        })
    }

    pub fn load(&self, id: Uuid) -> io::Result<OpenedBook> {
        let _lock = self.lock_book(id)?;
        self.require_no_pending(id)?;
        let manifest = self.manifest(id)?;
        let mut markdown = Vec::with_capacity(manifest.chapters.len());
        for chapter in &manifest.chapters {
            let source = regular_text(&self.chapter_path(id, chapter.id)?)?;
            crate::markdown::decode(&source)?;
            markdown.push(source);
        }
        Ok(OpenedBook { manifest, markdown })
    }

    /// The old single-chapter editor is fail-closed for multi-chapter books.
    pub fn save(&self, opened: &mut OpenedBook, prose: &str) -> io::Result<()> {
        if opened.manifest.chapters.len() != 1 {
            return Err(invalid("The current editor only supports one chapter"));
        }
        let id = opened.manifest.chapters[0].id;
        self.save_chapter(opened, id, prose)
    }

    /// Persist only the changed chapter, preserving the other files' mtimes.
    pub fn save_chapter(&self, opened: &mut OpenedBook, id: Uuid, prose: &str) -> io::Result<()> {
        let _lock = self.lock_book(opened.manifest.book.id)?;
        let next = crate::markdown::encode(prose)?;
        let index = opened.chapter_index(id)?;
        self.verify(opened)?;
        let path = self.chapter_path(opened.manifest.book.id, id)?;
        let parent = path
            .parent()
            .ok_or_else(|| invalid("Missing chapter directory"))?;
        if next == opened.markdown[index] {
            return sync_directory(parent);
        }
        let temp = prepared_file(parent, next.as_bytes())?;
        self.verify(opened)?;
        temp.persist(&path).map_err(|error| error.error)?;
        // Retain the new comparison baseline even if directory fsync fails.
        opened.markdown[index] = next;
        sync_directory(parent)
    }

    /// Append without moving or overwriting any existing chapter. The new
    /// content is durable before the manifest references it. A failure before
    /// manifest commit can leave an orphan file; never delete it automatically.
    pub fn append_chapter(
        &self,
        opened: &mut OpenedBook,
        title: Option<&str>,
        prose: &str,
    ) -> io::Result<Uuid> {
        let _lock = self.lock_book(opened.manifest.book.id)?;
        let title = chapter_title(title)?;
        let source = crate::markdown::encode(prose)?;
        self.verify(opened)?;
        let id = Uuid::new_v4();
        let path = self.chapter_path(opened.manifest.book.id, id)?;
        let parent = path
            .parent()
            .ok_or_else(|| invalid("Missing chapter directory"))?;
        durable_create(&path, source.as_bytes())?;
        sync_directory(parent)?;
        let mut next = opened.manifest.clone();
        next.chapters.push(Chapter {
            id,
            kind: "chapter".into(),
            title,
            file: chapter_file(id),
        });
        let mut markdown = opened.markdown.clone();
        markdown.push(source);
        self.commit_manifest(opened, next, markdown)?;
        Ok(id)
    }

    pub fn set_chapter_title(
        &self,
        opened: &mut OpenedBook,
        id: Uuid,
        title: Option<&str>,
    ) -> io::Result<()> {
        let _lock = self.lock_book(opened.manifest.book.id)?;
        let index = opened.chapter_index(id)?;
        let mut next = opened.manifest.clone();
        next.chapters[index].title = chapter_title(title)?;
        let markdown = opened.markdown.clone();
        self.commit_manifest(opened, next, markdown)
    }

    /// Reorder by stable ID; no chapter file is renamed or rewritten.
    pub fn move_chapter(
        &self,
        opened: &mut OpenedBook,
        id: Uuid,
        destination: usize,
    ) -> io::Result<()> {
        let _lock = self.lock_book(opened.manifest.book.id)?;
        let index = opened.chapter_index(id)?;
        if destination >= opened.manifest.chapters.len() {
            return Err(invalid("Invalid chapter destination"));
        }
        let mut next = opened.manifest.clone();
        let mut markdown = opened.markdown.clone();
        let chapter = next.chapters.remove(index);
        next.chapters.insert(destination, chapter);
        let source = markdown.remove(index);
        markdown.insert(destination, source);
        self.commit_manifest(opened, next, markdown)
    }

    /// A comparison protocol, not a distributed lock: external applications
    /// can still race the final rename. Full conflict recovery remains a gate.
    fn verify(&self, opened: &OpenedBook) -> io::Result<()> {
        self.require_no_pending(opened.manifest.book.id)?;
        if self.manifest(opened.manifest.book.id)? != opened.manifest
            || opened.markdown.len() != opened.manifest.chapters.len()
        {
            return Err(conflict());
        }
        for (chapter, source) in opened.manifest.chapters.iter().zip(&opened.markdown) {
            let path = self.chapter_path(opened.manifest.book.id, chapter.id)?;
            if regular_text(&path)? != *source {
                return Err(conflict());
            }
        }
        Ok(())
    }

    fn commit_manifest(
        &self,
        opened: &mut OpenedBook,
        next: Manifest,
        markdown: Vec<String>,
    ) -> io::Result<()> {
        self.verify(opened)?;
        let parent = self.books.join(opened.manifest.book.id.to_string());
        if next == opened.manifest {
            return sync_directory(&parent);
        }
        let source = toml::to_string_pretty(&next).map_err(invalid)?;
        let temp = prepared_file(&parent, source.as_bytes())?;
        self.verify(opened)?;
        temp.persist(parent.join("book.toml"))
            .map_err(|error| error.error)?;
        // Update both parts of the snapshot once the manifest is visible.
        opened.manifest = next;
        opened.markdown = markdown;
        sync_directory(&parent)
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
            || manifest.chapters.is_empty()
        {
            return Err(invalid(
                "Unsupported book schema or structure; original files untouched",
            ));
        }
        let mut ids = HashSet::new();
        for chapter in &manifest.chapters {
            if chapter.kind != "chapter"
                || chapter.file != chapter_file(chapter.id)
                || !ids.insert(chapter.id)
                || chapter_title(chapter.title.as_deref())? != chapter.title
            {
                return Err(invalid("Invalid chapter path, title, type or duplicate ID"));
            }
        }
        Ok(manifest)
    }

    fn chapter_path(&self, book_id: Uuid, chapter_id: Uuid) -> io::Result<PathBuf> {
        let book = self.books.join(book_id.to_string());
        directory(&book)?;
        let dir = book.join("manuscript");
        directory(&dir)?;
        Ok(dir.join(format!("{chapter_id}.md")))
    }
}

fn chapter_title(title: Option<&str>) -> io::Result<Option<String>> {
    match title.map(str::trim).filter(|title| !title.is_empty()) {
        Some(title) if title.chars().any(char::is_control) => Err(invalid("Invalid chapter title")),
        Some(title) => Ok(Some(title.to_owned())),
        None => Ok(None),
    }
}

fn prepared_file(parent: &Path, data: &[u8]) -> io::Result<tempfile::NamedTempFile> {
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(data)?;
    temp.as_file().sync_all()?;
    Ok(temp)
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
        let path = library
            .chapter_path(book.manifest.book.id, book.manifest.chapters[0].id)
            .unwrap();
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
        let path = library
            .chapter_path(book.manifest.book.id, book.manifest.chapters[0].id)
            .unwrap();
        fs::write(&path, "outside").unwrap();
        let error = library.save(&mut book, "local").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(path).unwrap(), "outside");
    }

    #[test]
    fn symlink_chapter_is_rejected() {
        let (root, library) = library();
        let mut book = library.create("Book", "en").unwrap();
        let path = library
            .chapter_path(book.manifest.book.id, book.manifest.chapters[0].id)
            .unwrap();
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
        let path = library
            .chapter_path(book.manifest.book.id, book.manifest.chapters[0].id)
            .unwrap();
        fs::write(&path, "*existing formatting*").unwrap();
        assert!(library.load(book.manifest.book.id).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "*existing formatting*");
    }

    #[test]
    fn chapters_reopen_in_order_and_keep_ids_and_file_names() {
        let (root, library) = library();
        let mut book = library.create("Il ponte", "it-IT").unwrap();
        let id = book.manifest.book.id;
        let first = book.manifest.chapters[0].id;
        library
            .save_chapter(&mut book, first, "Prima scena.")
            .unwrap();
        let second = library
            .append_chapter(&mut book, Some("Il ritorno"), "È l’alba. 🌱\n")
            .unwrap();
        let first_path = library.chapter_path(id, first).unwrap();
        let second_path = library.chapter_path(id, second).unwrap();
        let first_time = fs::metadata(&first_path).unwrap().modified().unwrap();
        let second_time = fs::metadata(&second_path).unwrap().modified().unwrap();
        library
            .set_chapter_title(&mut book, first, Some("Il ponte"))
            .unwrap();
        library.move_chapter(&mut book, second, 0).unwrap();
        assert_eq!(
            fs::metadata(&first_path).unwrap().modified().unwrap(),
            first_time
        );
        assert_eq!(
            fs::metadata(&second_path).unwrap().modified().unwrap(),
            second_time
        );
        let reopened = Library::open(root.path()).unwrap().load(id).unwrap();
        assert_eq!(reopened.manifest.chapters[0].id, second);
        assert_eq!(reopened.manifest.chapters[1].id, first);
        assert_eq!(
            reopened.manifest.chapters[1].title.as_deref(),
            Some("Il ponte")
        );
        assert_eq!(reopened.chapter_prose(first).unwrap(), "Prima scena.");
        assert_eq!(reopened.chapter_prose(second).unwrap(), "È l’alba. 🌱\n");
        assert!(reopened.prose().is_err());
    }

    #[test]
    fn chapter_save_does_not_rewrite_other_chapters_or_manifest() {
        let (_root, library) = library();
        let mut book = library.create("Book", "en").unwrap();
        let first = book.manifest.chapters[0].id;
        let second = library.append_chapter(&mut book, None, "Two").unwrap();
        let first_path = library.chapter_path(book.manifest.book.id, first).unwrap();
        let manifest_path = library
            .books
            .join(book.manifest.book.id.to_string())
            .join("book.toml");
        let first_time = fs::metadata(&first_path).unwrap().modified().unwrap();
        let manifest_time = fs::metadata(&manifest_path).unwrap().modified().unwrap();
        assert!(library
            .save(&mut book, "unsafe single-chapter save")
            .is_err());
        library.save_chapter(&mut book, second, "Updated").unwrap();
        assert_eq!(
            fs::metadata(&first_path).unwrap().modified().unwrap(),
            first_time
        );
        assert_eq!(
            fs::metadata(&manifest_path).unwrap().modified().unwrap(),
            manifest_time
        );
        assert_eq!(
            library
                .load(book.manifest.book.id)
                .unwrap()
                .chapter_prose(second)
                .unwrap(),
            "Updated"
        );
    }

    #[test]
    fn external_change_in_another_chapter_blocks_mutations() {
        let (_root, library) = library();
        let mut book = library.create("Book", "en").unwrap();
        let first = book.manifest.chapters[0].id;
        let second = library.append_chapter(&mut book, None, "Two").unwrap();
        let path = library.chapter_path(book.manifest.book.id, second).unwrap();
        fs::write(&path, "outside").unwrap();
        assert!(library.save_chapter(&mut book, first, "local").is_err());
        assert!(library.move_chapter(&mut book, first, 1).is_err());
        assert!(library.append_chapter(&mut book, None, "Three").is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "outside");
        assert_eq!(book.chapter_prose(first).unwrap(), "");
    }

    #[test]
    fn missing_chapter_and_duplicate_manifest_id_are_rejected() {
        let (_root, library) = library();
        let mut book = library.create("Book", "en").unwrap();
        let id = book.manifest.book.id;
        let second = library.append_chapter(&mut book, None, "Two").unwrap();
        fs::remove_file(library.chapter_path(id, second).unwrap()).unwrap();
        assert!(library.load(id).is_err());
        assert!(library
            .set_chapter_title(&mut book, second, Some("new"))
            .is_err());
        let mut duplicate = book.manifest.clone();
        duplicate.chapters.push(duplicate.chapters[0].clone());
        fs::write(
            library.books.join(id.to_string()).join("book.toml"),
            toml::to_string_pretty(&duplicate).unwrap(),
        )
        .unwrap();
        assert!(library.manifest(id).is_err());
    }
}
