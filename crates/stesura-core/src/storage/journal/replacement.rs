//! Replacing the chapters of a book by those of a snapshot, or by the same ones in
//! another arrangement, as one journaled change (STO-09, OUT-06, OUT-07).
//!
//! One [`record::Intent`] writes the chapters whose text differs, an archive for
//! every chapter that leaves the book, and then the manifest. A chapter that
//! leaves is therefore deleted as [`Library::delete_chapter`] would: its Markdown
//! stays in place and its archive brings it back. A chapter that comes back loses
//! the archive it had. Only the `chapters` of the manifest change; the title of the
//! book and its other details are those of now.

use super::deletion::{archive_source, archived_entry, DeletedChapter};
use super::record::{self, FileWrite, OperationKind};
use super::*;
use crate::document::fragment::{collect_identifiers, with_fresh_identifiers};
use crate::storage::chapter_files::{carried, carried_as_read, files_of, from_carried, text_file};
use crate::storage::snapshots::Snapshot;
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use toml_edit::{DocumentMut, Item};

/// The chapters of a book: how `book.toml` lists them, and their texts.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ChapterSet {
    chapters: Vec<Chapter>,
    /// A manifest with these chapters, for the keys this build does not know.
    source: String,
    texts: BTreeMap<Uuid, String>,
}

impl ChapterSet {
    /// The chapters of `book` as they were last read or written.
    fn of(book: &OpenedBook) -> Result<Self> {
        let text = |file| {
            let text = book.baseline.text(file);
            text.map(str::to_owned).ok_or(Error::InvalidBook)
        };
        let mut texts = BTreeMap::new();
        for (entry, chapter) in book.manifest.chapters.iter().zip(book.document.chapters()) {
            let text = carried_as_read(entry, &book.baseline, chapter)?;
            texts.insert(entry.id, text);
        }
        Ok(Self {
            chapters: book.manifest.chapters.clone(),
            source: text(BookFile::Manifest)?,
            texts,
        })
    }
}

/// A reversible replacement of all the chapters of a book: titles, order and
/// texts. It holds both states whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChapterReplacement {
    before: ChapterSet,
    after: ChapterSet,
}

impl ChapterReplacement {
    /// Prepares to give `book` the chapters of `snapshot`. Writes nothing.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidSnapshot`] when the text of a chapter is missing;
    /// [`Error::InvalidBook`] when the baseline of `book` lacks a text.
    pub fn whole_book(book: &OpenedBook, snapshot: &Snapshot) -> Result<Self> {
        if !snapshot.is_whole() {
            return Err(Error::InvalidSnapshot);
        }
        Ok(Self {
            before: ChapterSet::of(book)?,
            after: ChapterSet {
                chapters: snapshot.chapters().to_vec(),
                source: snapshot.manifest_text().to_owned(),
                texts: snapshot.texts().clone(),
            },
        })
    }

    /// Prepares to give one chapter of `book` the text it has in `snapshot`.
    /// Writes nothing.
    ///
    /// The chapter keeps its present title, kind and place. Only when it has become
    /// the Contents, a page that shows no text of its own, does it get its old kind
    /// back too, so that no word is hidden. One the book does not have any
    /// more comes back with its old title, after the nearest chapter that came
    /// before it in the snapshot and is still in the book. An identifier that
    /// another chapter holds by now, because text moved, stays with that one.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidLocation`] for a chapter the snapshot does not list;
    /// [`Error::InvalidSnapshot`] when its text is missing; [`Error::InvalidBook`]
    /// when the baseline of `book` lacks a text.
    pub fn one_chapter(book: &OpenedBook, snapshot: &Snapshot, id: Uuid) -> Result<Self> {
        let old = snapshot.chapters();
        let place = old.iter().position(|chapter| chapter.id == id);
        let place = place.ok_or(Error::InvalidLocation)?;
        let document = snapshot.chapter(id).ok_or(Error::InvalidSnapshot)?;
        let mut taken = HashSet::new();
        for other in book.document.chapters().filter(|other| other.id() != id) {
            collect_identifiers(other.body(), &mut taken);
        }
        let mut own = HashSet::new();
        collect_identifiers(document.body(), &mut own);
        // The text goes back byte for byte unless something in it has moved.
        let text = if own.is_disjoint(&taken) {
            snapshot.texts()[&id].clone()
        } else {
            let body = with_fresh_identifiers(document.body(), &taken)?;
            carried(&document.with_body(body)?)
        };

        let before = ChapterSet::of(book)?;
        let mut after = before.clone();
        after.texts.insert(id, text);
        if let Ok(index) = book.chapter_index(id) {
            let writes_text = !document.body().visible_text().is_empty();
            if after.chapters[index].kind == ChapterKind::Contents && writes_text {
                after.chapters[index].kind = old[place].kind;
                let mut manifest = book.manifest.clone();
                manifest.chapters.clone_from(&after.chapters);
                after.source = manifest.render(&before.source, &[])?;
            }
        } else {
            let earlier = old[..place].iter().rev();
            let found = earlier.map(|chapter| book.chapter_index(chapter.id));
            let index = found.flatten().next().map_or(0, |index| index + 1);
            after.chapters.insert(index, old[place].clone());
            after.source = with_chapter(&before.source, snapshot.manifest_text(), index, id)?;
        }
        Ok(Self { before, after })
    }

    /// Prepares to give `book` the chapters `target`: some of its own, in any order
    /// and with any text, and others that were not in it. Writes nothing.
    ///
    /// A chapter that was in the book once and comes back gets the manifest entry
    /// its archive holds, with the keys this build does not know.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidBook`] when the baseline of `book` lacks a text, and the
    /// errors of reading an archive.
    pub(crate) fn rearranged(
        library: &Library,
        book: &OpenedBook,
        target: &[Arc<ChapterDocument>],
    ) -> Result<Self> {
        let book_dir = library.books.join(book.manifest.book.id.to_string());
        let before = ChapterSet::of(book)?;
        let mut manifest = book.manifest.clone();
        manifest.chapters.clear();
        let mut restored = Vec::new();
        let mut texts = BTreeMap::new();
        for chapter in target {
            let id = chapter.id();
            let mut own = book.document.chapters();
            // The text goes back byte for byte unless something in it has changed.
            let text = match own.find(|own| own.id() == id) {
                Some(own) if own.body() == chapter.body() => before.texts[&id].clone(),
                Some(_) => carried(chapter),
                None => {
                    let archive = on_disk(&book_dir, BookFile::DeletedChapter(id))?;
                    restored.extend(archive.as_deref().map(archived_entry).transpose()?);
                    carried(chapter)
                }
            };
            texts.insert(id, text);
            manifest.chapters.push(Chapter {
                id,
                kind: chapter.kind(),
                title: chapter.title().map(str::to_owned),
                file: chapter_file(chapter.kind(), id),
            });
        }
        let after = ChapterSet {
            chapters: manifest.chapters.clone(),
            source: manifest.render(&before.source, &restored)?,
            texts,
        };
        Ok(Self { before, after })
    }

    /// The chapters that leave the book, in its order.
    #[must_use]
    pub fn leaving(&self) -> Vec<Uuid> {
        let kept = |id: &Uuid| !self.after.texts.contains_key(id);
        let chapters = self.before.chapters.iter().map(|chapter| chapter.id);
        chapters.filter(kept).collect()
    }

    /// Whether both states are the same, so that there is nothing to do.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.before.chapters == self.after.chapters && self.before.texts == self.after.texts
    }

    /// Applies or redoes the replacement.
    ///
    /// # Errors
    ///
    /// [`Error::ExternalChange`] when the book does not list the expected chapters
    /// or a file changed on disk; the other errors of the journal.
    pub fn apply(&self, library: &Library, book: &mut OpenedBook) -> Result<()> {
        library.replace_chapters(book, &self.before, &self.after)
    }

    /// Undoes the replacement.
    ///
    /// # Errors
    ///
    /// As [`ChapterReplacement::apply`].
    pub fn revert(&self, library: &Library, book: &mut OpenedBook) -> Result<()> {
        library.replace_chapters(book, &self.after, &self.before)
    }
}

/// `source` with the entry `id` of the manifest `from` added at `index`.
fn with_chapter(source: &str, from: &str, index: usize, id: Uuid) -> Result<String> {
    let name = id.to_string();
    let from = from
        .parse::<DocumentMut>()
        .map_err(|_| Error::InvalidBook)?;
    let entries = from.get("chapters").and_then(Item::as_array_of_tables);
    let entry = entries
        .into_iter()
        .flatten()
        .find(|entry| entry.get("id").and_then(Item::as_str) == Some(name.as_str()))
        .ok_or(Error::InvalidBook)?;
    let mut document = source
        .parse::<DocumentMut>()
        .map_err(|_| Error::InvalidBook)?;
    let listed = document
        .get_mut("chapters")
        .and_then(Item::as_array_of_tables_mut)
        .ok_or(Error::InvalidBook)?;
    let mut entries: Vec<_> = listed.iter().cloned().collect();
    entries.insert(index.min(entries.len()), entry.clone());
    *listed = entries.into_iter().collect();
    Ok(document.to_string())
}

/// What a file of the book that the baseline may not cover holds now: `None`
/// without the file.
fn on_disk(book_dir: &Path, file: BookFile) -> Result<Option<String>> {
    match file.read_text(book_dir) {
        Err(Error::Io(error)) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        read => read,
    }
}

impl Library {
    /// Gives `book` the chapters of `target`, when it lists those of `expected`.
    ///
    /// The texts of now are not compared with those of `expected`: the first save of
    /// a chapter can add the identifiers of its sections, and the history of the
    /// session has already put back every edit made since.
    fn replace_chapters(
        &self,
        book: &mut OpenedBook,
        expected: &ChapterSet,
        target: &ChapterSet,
    ) -> Result<()> {
        if book.manifest.chapters != expected.chapters {
            return Err(Error::ExternalChange);
        }
        let id = book.manifest.book.id;
        let book_dir = self.books.join(id.to_string());
        let mut writes = Vec::new();
        let mut archives = Vec::new();
        let mut unwritten = Vec::new();
        // The chapters of the target: writes those whose text is another, and takes
        // away the archive of one that comes back.
        for chapter in &target.chapters {
            let after = target.texts.get(&chapter.id).ok_or(Error::InvalidBook)?;
            if chapter.kind == ChapterKind::Screenplay {
                // It never leaves its book, so all its files are in the baseline.
                for (file, after) in files_of(&from_carried(chapter, after))? {
                    let before = book.baseline.text(file).map(str::to_owned);
                    if before.as_ref() != Some(&after) {
                        writes.push(FileWrite {
                            file,
                            before,
                            after: Some(after),
                        });
                    }
                }
                continue;
            }
            let file = BookFile::Chapter(chapter.id);
            let listed = book.chapter_index(chapter.id).is_ok();
            let before = if listed {
                book.baseline.text(file).map(str::to_owned)
            } else {
                let archive = BookFile::DeletedChapter(chapter.id);
                if let Some(before) = on_disk(&book_dir, archive)? {
                    archives.push(FileWrite {
                        file: archive,
                        before: Some(before),
                        after: None,
                    });
                }
                on_disk(&book_dir, file)?
            };
            if before.as_ref() == Some(after) {
                unwritten.push((file, after.clone()));
                continue;
            }
            writes.push(FileWrite {
                file,
                before,
                after: Some(after.clone()),
            });
        }
        let manifest_before = book.baseline.text(BookFile::Manifest);
        let manifest_before = manifest_before.ok_or(Error::InvalidBook)?;
        let current = manifest_before
            .parse::<DocumentMut>()
            .map_err(|_| Error::InvalidBook)?;
        let entries = current.get("chapters").and_then(Item::as_array_of_tables);
        for (index, chapter) in book.manifest.chapters.iter().enumerate() {
            if target.texts.contains_key(&chapter.id) {
                continue;
            }
            let entry = entries.and_then(|entries| entries.get(index));
            let after = archive_source(index, entry.ok_or(Error::InvalidBook)?)?;
            let file = BookFile::DeletedChapter(chapter.id);
            let before = on_disk(&book_dir, file)?;
            if before.as_ref() != Some(&after) {
                archives.push(FileWrite {
                    file,
                    before,
                    after: Some(after),
                });
            }
        }
        writes.extend(archives);
        if book.manifest.chapters != target.chapters {
            writes.push(FileWrite {
                file: BookFile::Manifest,
                before: Some(manifest_before.to_owned()),
                after: Some(Manifest::with_chapters_of(manifest_before, &target.source)?),
            });
        }
        if writes.is_empty() {
            return Ok(());
        }
        let intent = record::Intent::new(OperationKind::Replace, writes);

        // Built before the write, so that nothing can fail once it is published.
        let mut manifest = book.manifest.clone();
        manifest.chapters.clone_from(&target.chapters);
        let chapters = target
            .chapters
            .iter()
            .map(|chapter| {
                let text = &target.texts[&chapter.id];
                // A chapter with the text it has is not read again.
                let mut own = book.document.chapters();
                let own = own.find(|own| own.id() == chapter.id);
                let same = book.baseline.text(text_file(chapter.kind, chapter.id)) == Some(text);
                if let Some(own) = own.filter(|_| same) {
                    let title = chapter.title.clone();
                    return ChapterDocument::new(chapter.id, title, own.body().clone())
                        .of_kind(chapter.kind);
                }
                from_carried(chapter, text)
            })
            .collect();
        let document = book.document.with_repeating_chapters(chapters)?;
        self.apply_intent(id, &mut book.baseline, &intent)?;
        for (file, text) in unwritten {
            book.baseline.record(file, Some(text));
        }
        book.manifest = manifest;
        book.document = document;
        Ok(())
    }
}

/// Re-checks a replacement read from disk: chapters that are written are listed
/// afterwards, the book itself stays the same, a chapter that is archived was
/// listed at its index and is not any more, and one whose archive goes is listed.
///
/// # Errors
///
/// [`Error::UnsupportedVersion`] for an archive of another version;
/// [`Error::CorruptJournal`] for any other deviation.
pub(super) fn validate(intent: &record::Intent) -> Result<()> {
    let manifest = intent
        .writes
        .iter()
        .find(|write| write.file == BookFile::Manifest);
    let manifests = manifest.map(super::deletion::manifest_pair).transpose()?;
    if let Some((before, after)) = &manifests {
        if before.book != after.book {
            return Err(Error::CorruptJournal);
        }
    }
    for write in &intent.writes {
        let sound = match (write.file, &manifests) {
            (BookFile::Manifest, _) => true,
            // Without a manifest write only texts the book has can change.
            (BookFile::Chapter(_) | BookFile::Script(_), None) => write.before.is_some(),
            (BookFile::ScriptIndex, _) => write.after.is_some(),
            (BookFile::Chapter(id) | BookFile::Script(id), Some((_, after))) => lists(after, id),
            (BookFile::DeletedChapter(id), Some((before, after))) => match &write.after {
                Some(source) => {
                    let archive = DeletedChapter::parse(source)?;
                    let listed = before.chapters.get(archive.index);
                    listed == Some(&archive.chapter)
                        && archive.chapter.id == id
                        && !lists(after, id)
                }
                None => lists(after, id),
            },
            _ => false,
        };
        if !sound {
            return Err(Error::CorruptJournal);
        }
    }
    Ok(())
}

fn lists(manifest: &Manifest, id: Uuid) -> bool {
    manifest.chapters.iter().any(|chapter| chapter.id == id)
}

#[cfg(test)]
mod tests {
    use super::super::tests::fixture;
    use super::*;
    use crate::calendar::{parse_day, Moment};
    use crate::storage::SnapshotKind;

    fn snapshot(library: &Library, book: &OpenedBook) -> Snapshot {
        let moment = Moment {
            seconds: 0,
            day: parse_day("1970-01-01").unwrap(),
        };
        let taken = library
            .take_snapshot(book, SnapshotKind::BeforeRestore, moment)
            .unwrap()
            .unwrap();
        library
            .read_snapshot(book.manifest.book.id, &taken.id)
            .unwrap()
    }

    /// The titles and texts, as the handle holds them after checking that the disk
    /// holds the same.
    fn state(library: &Library, book: &OpenedBook) -> Vec<(Option<String>, String)> {
        let loaded = library.load(book.manifest.book.id).unwrap();
        assert_eq!(loaded.manifest, book.manifest);
        assert_eq!(loaded.document(), book.document());
        let chapters = book.document().chapters();
        chapters
            .map(|c| (c.title().map(str::to_owned), c.body().visible_text()))
            .collect()
    }

    fn change(library: &Library, book: &mut OpenedBook) {
        let ids: Vec<Uuid> = book.manifest.chapters.iter().map(|c| c.id).collect();
        library.save_chapter(book, ids[0], "uno").unwrap();
        library.delete_chapter(book, ids[1]).unwrap();
        library.move_chapter(book, ids[2], 0).unwrap();
        library
            .set_chapter_title(book, ids[2], Some("Tre"))
            .unwrap();
        library.append_chapter(book, Some("New"), "four").unwrap();
    }

    #[test]
    fn the_whole_book_goes_back_and_forth() {
        let (_root, library, mut book) = fixture();
        let old = state(&library, &book);
        let snapshot = snapshot(&library, &book);
        change(&library, &mut book);
        let new = state(&library, &book);
        let added = book.manifest.chapters[2].id;

        let command = ChapterReplacement::whole_book(&book, &snapshot).unwrap();
        assert_eq!(command.leaving(), [added]);
        assert!(!command.is_empty());
        // Twice, as Undo and Redo do.
        for _ in 0..2 {
            command.apply(&library, &mut book).unwrap();
            assert_eq!(state(&library, &book), old);
            command.revert(&library, &mut book).unwrap();
            assert_eq!(state(&library, &book), new);
        }
        // The chapter deleted before it all still comes back, and so does the one
        // the restore took out.
        let deleted = snapshot.chapters()[1].id;
        library.restore_deleted_chapter(&mut book, deleted).unwrap();
        library.delete_chapter(&mut book, deleted).unwrap();
        command.apply(&library, &mut book).unwrap();
        library.restore_deleted_chapter(&mut book, added).unwrap();
        assert_eq!(state(&library, &book).len(), 4);
        library.delete_chapter(&mut book, deleted).unwrap();
    }

    #[test]
    fn the_book_keeps_its_own_details_and_unknown_keys() {
        let (_root, library, book) = fixture();
        let id = book.manifest.book.id;
        let path = library.books.join(id.to_string()).join("book.toml");
        let source = fs::read_to_string(&path).unwrap();
        let old = source.replacen(
            "kind = \"chapter\"",
            "kind = \"chapter\"\nmood = \"old\"",
            1,
        );
        fs::write(&path, &old).unwrap();
        let snapshot = snapshot(&library, &library.load(id).unwrap());
        let new = source.replacen("title = \"Journal\"", "title = \"Diary\"\npen = \"red\"", 1);
        assert_ne!(new, source);
        fs::write(&path, &new).unwrap();
        let mut book = library.load(id).unwrap();
        change(&library, &mut book);

        let command = ChapterReplacement::whole_book(&book, &snapshot).unwrap();
        command.apply(&library, &mut book).unwrap();
        let restored = fs::read_to_string(&path).unwrap();
        for kept in ["title = \"Diary\"", "pen = \"red\"", "mood = \"old\""] {
            assert!(restored.contains(kept), "{kept} in\n{restored}");
        }
        assert_eq!(library.load(id).unwrap().manifest, book.manifest);
    }

    #[test]
    fn one_chapter_changes_alone() {
        let (_root, library, mut book) = fixture();
        let snapshot = snapshot(&library, &book);
        let ids: Vec<Uuid> = book.manifest.chapters.iter().map(|c| c.id).collect();
        change(&library, &mut book);
        let new = state(&library, &book);

        let first = ChapterReplacement::one_chapter(&book, &snapshot, ids[0]).unwrap();
        first.apply(&library, &mut book).unwrap();
        let now = state(&library, &book);
        assert_eq!(now[1].1, "one");
        assert_eq!((&now[0], &now[2]), (&new[0], &new[2]));
        // The deleted chapter comes back after the one it followed.
        let second = ChapterReplacement::one_chapter(&book, &snapshot, ids[1]).unwrap();
        second.apply(&library, &mut book).unwrap();
        let now = state(&library, &book);
        assert_eq!(now[2], (Some("Two".to_owned()), "two".to_owned()));
        assert_eq!(now.len(), 4);

        second.revert(&library, &mut book).unwrap();
        first.revert(&library, &mut book).unwrap();
        assert_eq!(state(&library, &book), new);
        let again = ChapterReplacement::one_chapter(&book, &snapshot, ids[2]).unwrap();
        assert!(again.is_empty(), "the text of the third did not change");
    }

    #[test]
    fn a_mark_that_moved_to_another_chapter_stays_there() {
        let (_root, library, mut book) = fixture();
        let id = book.manifest.book.id;
        let ids: Vec<Uuid> = book.manifest.chapters.iter().map(|c| c.id).collect();
        let marked = "a [reminder]{#p-00000000-0000-4000-8000-000000000001 .placeholder} b";
        let write = |chapter: usize, text: &str| {
            let path = library.chapter_path(id, ids[chapter]).unwrap();
            fs::write(path, text).unwrap();
        };
        write(0, marked);
        let snapshot = snapshot(&library, &library.load(id).unwrap());
        write(0, "one");
        write(1, marked);
        book = library.load(id).unwrap();
        let command = ChapterReplacement::one_chapter(&book, &snapshot, ids[0]).unwrap();
        command.apply(&library, &mut book).unwrap();
        let loaded = library.load(id).unwrap();
        assert_eq!(loaded.document(), book.document());
        // Both chapters hold a reminder, and only the second the old identifier.
        let texts = [ids[0], ids[1]]
            .map(|chapter| fs::read_to_string(library.chapter_path(id, chapter).unwrap()).unwrap());
        assert!(texts[0].contains(".placeholder}") && !texts[0].contains("000000000001"));
        assert_eq!(texts[1], marked);
    }

    #[test]
    fn the_kinds_of_page_go_back_and_forth() {
        let (_root, library, mut book) = fixture();
        let ids: Vec<Uuid> = book.manifest.chapters.iter().map(|c| c.id).collect();
        let turn = |book: &mut OpenedBook, page, kind| {
            let change = ChapterMetadataChange::place(book, page, kind, 0).unwrap();
            change.apply(&library, book).unwrap();
        };
        turn(&mut book, ids[0], ChapterKind::Prologue);
        let snapshot = snapshot(&library, &book);
        let old = state(&library, &book);
        turn(&mut book, ids[0], ChapterKind::Epilogue);
        let command = ChapterReplacement::whole_book(&book, &snapshot).unwrap();
        command.apply(&library, &mut book).unwrap();
        assert_eq!(state(&library, &book), old);
        let id = book.manifest.book.id;
        assert_eq!(library.load(id).unwrap().document(), book.document());

        // One page keeps its kind, unless its text would be hidden.
        turn(&mut book, ids[0], ChapterKind::Epigraph);
        library.save_chapter(&mut book, ids[0], "").unwrap();
        let command = ChapterReplacement::one_chapter(&book, &snapshot, ids[0]).unwrap();
        assert_eq!(command.after.chapters[0].kind, ChapterKind::Epigraph);
        turn(&mut book, ids[0], ChapterKind::Contents);
        let command = ChapterReplacement::one_chapter(&book, &snapshot, ids[0]).unwrap();
        command.apply(&library, &mut book).unwrap();
        let loaded = library.load(id).unwrap();
        assert_eq!(loaded.manifest.chapters[0].kind, ChapterKind::Prologue);
        assert_eq!(loaded.document(), book.document());
        command.revert(&library, &mut book).unwrap();
        let loaded = library.load(id).unwrap();
        assert_eq!(loaded.manifest.chapters[0].kind, ChapterKind::Contents);
    }

    #[test]
    fn a_tampered_replacement_is_refused() {
        let (_root, library, mut book) = fixture();
        let snapshot = snapshot(&library, &book);
        change(&library, &mut book);
        let command = ChapterReplacement::whole_book(&book, &snapshot).unwrap();
        fault::fail_at(1);
        assert!(command.apply(&library, &mut book).is_err());
        let book_dir = library.books.join(book.manifest.book.id.to_string());
        let intent = record::Intent::read(&book_dir).unwrap().unwrap();
        assert!(validate(&intent).is_ok());

        let broken = |change: &dyn Fn(&mut record::Intent)| {
            let mut intent = intent.clone();
            change(&mut intent);
            assert!(matches!(validate(&intent), Err(Error::CorruptJournal)));
        };
        broken(&|intent| intent.writes[0].file = BookFile::Chapter(Uuid::from_u128(1)));
        broken(&|intent| intent.writes[0].file = BookFile::Note(Uuid::from_u128(1)));
        broken(&|intent| {
            intent.writes.pop();
        });
        broken(&|intent| {
            let after = intent.writes.last_mut().unwrap().after.as_mut().unwrap();
            *after = after.replacen("Journal", "Another", 1);
        });
        let archived = |write: &&mut FileWrite| {
            matches!(write.file, BookFile::DeletedChapter(_)) && write.after.is_some()
        };
        broken(&|intent| {
            let write = intent.writes.iter_mut().find(archived).unwrap();
            let after = write.after.as_mut().unwrap();
            *after = after.replacen("index = 2", "index = 0", 1);
        });
    }
}
