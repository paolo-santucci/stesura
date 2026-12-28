//! One book of NEO, read and turned into a book of Stesura.

use super::files::{is_safe_name, list, string, strings, Folder, Found};
use super::history;
use super::identity::Identities;
use super::markup::{self, Look, Page, SourceParagraph};
use super::prose::{self, one_line, plain_item, Reminders, SourceSketch};
use super::report::{BookReport, Inventory, Remark};
use super::{darlings, goals, ImportOptions};
use crate::document::model::{Body, NoteId, SectionId};
use crate::document::{LooseCard, LooseKind, Note, NoteRole, NoteTarget, SectionNote};
use crate::manuscript::count_words;
use crate::markdown::{parse_body, serialise_body};
use crate::page_kind::ChapterKind;
use crate::storage::{
    chapter_file, Book, BookFormat, Chapter, ImportedBook, ImportedProgress, Manifest, OriginalFile,
};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const SCHEMA_VERSION: u32 = 2;
const CHAPTERS: &str = "chapters";
/// What NEO signs a book without an author with, in its languages.
const ANONYMOUS: [&str; 15] = [
    "Anonymous",
    "Anonimo",
    "Anonym",
    "Anonyme",
    "Anónimo",
    "Anônimo",
    "Anoniem",
    "Anonim",
    "Ανώνυμος",
    "Аноним",
    "Анонім",
    "Névtelen",
    "匿名",
    "익명",
    "Khuyết danh",
];

/// A book of NEO before its text is read.
pub(super) struct Source {
    /// The name of its folder, which is its identity.
    pub(super) name: String,
    pub(super) folder: Folder,
    /// The content of `book.json`.
    pub(super) meta: Value,
}

impl Source {
    pub(super) fn is_screenplay(&self) -> bool {
        string(&self.meta, "format") == Some("screenplay")
    }

    /// The kind of page this is of a shelf bound into one book, if it is one.
    pub(super) fn bound_page(&self) -> Option<&str> {
        string(&self.meta, "kind")
    }

    pub(super) fn title(&self, untitled: &str) -> String {
        let title = without_controls(string(&self.meta, "title").unwrap_or_default());
        if title.is_empty() {
            untitled.to_owned()
        } else {
            title
        }
    }
}

/// `text` on one line and without control characters, as a title has to be.
pub(super) fn without_controls(text: &str) -> String {
    let spaced: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    one_line(&spaced)
}

/// The name of an author, `None` for the one NEO writes when there is none.
pub(super) fn author(value: &Value, key: &str) -> Option<String> {
    let name = without_controls(string(value, key)?);
    (!name.is_empty() && !ANONYMOUS.contains(&name.as_str())).then_some(name)
}

/// The kind of page NEO calls `name`; one it does not know is a chapter, as there.
fn kind_named(name: &str) -> ChapterKind {
    match name {
        "unnumbered" => ChapterKind::UnnumberedChapter,
        "part" => ChapterKind::Part,
        "prologue" => ChapterKind::Prologue,
        "epilogue" => ChapterKind::Epilogue,
        "copyright" => ChapterKind::Copyright,
        "dedication" => ChapterKind::Dedication,
        "epigraph" => ChapterKind::Epigraph,
        "contents" => ChapterKind::Contents,
        "acknowledgments" => ChapterKind::Acknowledgments,
        "about" => ChapterKind::AboutTheAuthor,
        _ => ChapterKind::Chapter,
    }
}

/// The pages of a book, or of a snapshot of it, as `meta` lists them: the name, the
/// kind and the title NEO stores for each.
pub(super) fn listed_pages(meta: &Value) -> Vec<(String, ChapterKind, Option<String>)> {
    let mut seen = BTreeSet::new();
    let order: Vec<&str> = strings(meta, "chapterOrder")
        .into_iter()
        .filter(|name| is_safe_name(name) && seen.insert(*name))
        .collect();
    let of = |key: &str, name: &str| meta.get(key).and_then(|map| string(map, name));
    let mut has_contents = false;
    let mut pages = Vec::new();
    for (index, name) in order.iter().enumerate() {
        // NEO 1.0 had two roles in the place of the kinds, for the ends of the book.
        let is_role = |role: &str, at: usize| {
            order.len() >= 2 && index == at && string(meta, role) == Some(*name)
        };
        let mut kind = match of("chapterKinds", name) {
            Some(kind) => kind_named(kind),
            None if is_role("prologue", 0) => ChapterKind::Prologue,
            None if is_role("epilogue", order.len() - 1) => ChapterKind::Epilogue,
            // The whole book is one page of a bound shelf.
            None => string(meta, "kind").map_or(ChapterKind::Chapter, kind_named),
        };
        if kind == ChapterKind::Contents && std::mem::replace(&mut has_contents, true) {
            kind = ChapterKind::UnnumberedChapter;
        }
        let title = of("chapterTitles", name).map(without_controls);
        pages.push((
            (*name).to_owned(),
            kind,
            title.filter(|title| !title.is_empty()),
        ));
    }
    pages
}

/// The page file `html` for a page of `kind` that NEO titles `title`: the title it
/// shows, and the text without it. The first line of a Part is its title.
pub(super) fn titled(
    kind: ChapterKind,
    title: Option<String>,
    html: &str,
) -> (Option<String>, Page) {
    let mut page = markup::read(html);
    if kind.tells_story() {
        return (title, page);
    }
    if kind != ChapterKind::Part {
        return (None, page);
    }
    let first = page.paragraphs.iter().position(|p| !p.is_blank());
    let Some(at) = first else {
        return (None, page);
    };
    let line = &page.paragraphs[at];
    let words = without_controls(&line.text());
    if matches!(line.look, Look::Break | Look::Ghost) || line.has_marks() || words.len() > 200 {
        return (None, page);
    }
    page.paragraphs.drain(..=at);
    (Some(words), page)
}

/// The words of the author on a page, title of a Part included.
pub(super) fn source_words(page: &Page) -> usize {
    let is_text = |p: &&SourceParagraph| !matches!(p.look, Look::Break | Look::Ghost);
    let texts = page.paragraphs.iter().filter(is_text);
    let texts: Vec<String> = texts.map(SourceParagraph::text).collect();
    count_words(&texts.join("\n"))
}

/// The sketches in the list `notes` of a chapter.
fn sketches(notes: &[Value]) -> Vec<SourceSketch> {
    let sketch = |note: &Value| {
        Some(SourceSketch {
            id: string(note, "id")?.to_owned(),
            text: string(note, "text").unwrap_or_default().to_owned(),
            dismissed: note.get("dismissed").and_then(Value::as_bool) == Some(true),
        })
    };
    notes.iter().filter_map(sketch).collect()
}

/// A book read whole, with what the report says of it.
pub(super) struct Read {
    pub(super) book: ImportedBook,
    pub(super) report: BookReport,
}

/// Reads the book in `source`. `counts_words` is false when its numbers are characters.
pub(super) fn read(
    source: &Source,
    language: &str,
    counts_words: bool,
    options: &ImportOptions,
) -> Read {
    let mut reader = Reader {
        source,
        ids: Identities::new(&source.name),
        reminders: Reminders::default(),
        sections: Vec::new(),
        notes: Vec::new(),
        originals: Vec::new(),
        inventory: Inventory::default(),
        remarks: Vec::new(),
        rough: 0,
    };
    let resolved = reader.reminders();
    let pages = listed_pages(&source.meta);
    let (chapters, bodies) = reader.chapters(&pages);
    let loose = reader.loose_cards();
    let listed: BTreeSet<&str> = pages.iter().map(|(name, _, _)| name.as_str()).collect();
    reader.notes_pages(&listed);
    reader.unplaced_reminders(&listed);

    let title = source.title(options.untitled);
    let manifest = Manifest {
        schema_version: SCHEMA_VERSION,
        book: Book {
            id: reader.ids.book(),
            title: title.clone(),
            language: language.to_owned(),
            format: BookFormat::Novel,
            restart_numbering_by_part: source.meta.get("restartNumbering")
                == Some(&Value::Bool(true)),
            author: author(&source.meta, "author"),
            cover_seed: None,
            alignment: None,
        },
        chapters,
    };
    let cut = match source.folder.json("darlings.json") {
        Found::Whole(Value::Array(cards)) => {
            reader.inventory.darlings.in_neo = cards.len();
            let texts: Vec<_> = manifest.chapters.iter().zip(&bodies).collect();
            let read = darlings::read(&cards, &texts, &mut reader.ids, options);
            if read.rough > 0 {
                reader.rough += read.rough;
                reader.keep("darlings.json");
            }
            read.darlings
        }
        Found::Missing => Vec::new(),
        _ => {
            reader.unreadable("darlings.json");
            Vec::new()
        }
    };
    let past = history::read(
        source,
        &manifest.book,
        &reader.ids,
        &reader.reminders,
        options,
    );
    reader.inventory.snapshots.in_neo = past.found;
    reader.rough += past.originals.len();
    reader.originals.extend(past.originals);
    if past.incomplete > 0 {
        reader
            .remarks
            .push(Remark::IncompleteSnapshots(past.incomplete));
    }
    reader.unlisted_pages(&listed);
    reader.settings(&pages, resolved);

    let Reader {
        sections,
        notes,
        originals,
        inventory,
        mut remarks,
        rough,
        ..
    } = reader;
    if rough > 0 {
        remarks.push(Remark::KeptFormatting { texts: rough });
    }
    let mut progress = ImportedProgress {
        goal: goals::goal(&source.meta, "wordGoal"),
        days: goals::days(&source.meta),
    };
    if progress != ImportedProgress::default() {
        remarks.push(if counts_words {
            Remark::Goals
        } else {
            progress = ImportedProgress::default();
            Remark::GoalsInCharacters
        });
    }
    let report = BookReport {
        id: manifest.book.id,
        title,
        inventory,
        remarks,
    };
    let book = ImportedBook {
        manifest,
        chapters: bodies,
        sections,
        notes,
        darlings: cut,
        loose,
        snapshots: past.snapshots,
        progress,
        originals,
    };
    Read { book, report }
}

struct Reader<'a> {
    source: &'a Source,
    ids: Identities,
    reminders: Reminders,
    sections: Vec<SectionNote>,
    notes: Vec<Note>,
    originals: Vec<OriginalFile>,
    /// The side of NEO; the other one is counted in the new book.
    inventory: Inventory,
    remarks: Vec<Remark>,
    /// Texts that lost something and whose originals are kept.
    rough: usize,
}

impl Reader<'_> {
    fn note(&mut self, name: &str, target: NoteTarget, role: NoteRole, body: Body) {
        let order = i64::try_from(self.notes.len()).unwrap_or(i64::MAX);
        self.notes.push(Note {
            id: NoteId::from_uuid(self.ids.claim("note", name)),
            target,
            role,
            order,
            body,
        });
    }

    fn unreadable(&mut self, name: &str) {
        self.remarks.push(Remark::UnreadableFile(name.to_owned()));
        self.keep(name);
    }

    /// Keeps the file `name` of the book as it is.
    fn keep(&mut self, name: &str) {
        if let Found::Whole(bytes) = self.source.folder.bytes(name) {
            let path = PathBuf::from("neo").join(name);
            if self.originals.iter().all(|original| original.path != path) {
                self.originals.push(OriginalFile { path, bytes });
            }
        }
    }

    fn keep_text(&mut self, folder: &str, name: &str, text: &str) {
        self.originals.push(OriginalFile {
            path: Path::new("neo").join(folder).join(name),
            bytes: text.as_bytes().to_vec(),
        });
    }

    /// Reads the notes of the placeholders and returns how many are resolved.
    fn reminders(&mut self) -> usize {
        let mut resolved = 0;
        match self.source.folder.json("stickies.json") {
            Found::Whole(Value::Array(stickies)) => {
                for sticky in &stickies {
                    let Some(id) = string(sticky, "id") else {
                        continue;
                    };
                    if sticky.get("resolved") == Some(&Value::Bool(true)) {
                        resolved += 1;
                        continue;
                    }
                    let text = string(sticky, "text").unwrap_or_default();
                    self.reminders.texts.insert(id.to_owned(), text.to_owned());
                    if let Some(chapter) = string(sticky, "chapterId") {
                        self.reminders
                            .chapters
                            .insert(id.to_owned(), chapter.to_owned());
                    }
                }
            }
            Found::Missing => {}
            _ => self.unreadable("stickies.json"),
        }
        resolved
    }

    /// The chapters of the manifest and their bodies, with their sketches.
    fn chapters(
        &mut self,
        pages: &[(String, ChapterKind, Option<String>)],
    ) -> (Vec<Chapter>, Vec<Body>) {
        let mut chapters = Vec::new();
        let mut bodies = Vec::new();
        let mut missing = Vec::new();
        let folder = self.source.folder.child(CHAPTERS);
        for (index, (name, kind, stored_title)) in pages.iter().enumerate() {
            let file = format!("{name}.html");
            let text = folder
                .as_ref()
                .map_or(Found::Missing, |folder| folder.text(&file));
            // The Contents are made from the titles, so their page holds no text.
            let is_generated = *kind == ChapterKind::Contents;
            let text = text.whole().unwrap_or_else(|| {
                if is_generated {
                    return String::new();
                }
                let label = stored_title.clone();
                missing.push(label.unwrap_or_else(|| (index + 1).to_string()));
                String::new()
            });
            let (title, page) = titled(*kind, stored_title.clone(), &text);
            if kind.tells_story() {
                self.inventory.words.in_neo += source_words(&page);
            }
            let id = self.ids.claim("chapter", name);
            let notes = self.source.meta.get("sectionNotes");
            let sketches = sketches(notes.map_or(&[], |notes| list(notes, name)));
            let has_text = |sketch: &&SourceSketch| !sketch.text.is_empty();
            self.inventory.sketches.in_neo += sketches.iter().filter(has_text).count();
            let flags = page.paragraphs.iter().flat_map(|p| &p.runs);
            self.inventory.placeholders.in_neo += flags
                .filter(|run| matches!(run, markup::Run::Flag(..)))
                .count();
            let converted = prose::chapter(&page, &sketches, &mut self.ids, &mut self.reminders);
            self.sections.extend(converted.sections);
            let holds_words = source_words(&page) > 0;
            if !converted.exact || is_generated && holds_words {
                self.rough += 1;
                self.keep_text(CHAPTERS, &file, &text);
            }
            bodies.push(if is_generated {
                parse_body("")
            } else {
                converted.body
            });
            chapters.push(Chapter {
                id,
                kind: *kind,
                title,
                file: chapter_file(ChapterKind::Chapter, id),
            });
            let outline = self.source.meta.get("chapterNotes");
            if let Some(text) = outline.and_then(|notes| string(notes, name)) {
                self.inventory.sketches.in_neo += 1;
                self.note(
                    &format!("outline {name}"),
                    NoteTarget::Chapter(id),
                    NoteRole::Outline,
                    plain_item(text),
                );
            }
        }
        self.inventory.pages.in_neo = pages.len();
        if chapters.is_empty() {
            // A book here has at least one chapter.
            self.inventory.pages.in_neo = 1;
            let id = self.ids.claim("chapter", "");
            bodies.push(parse_body(""));
            chapters.push(Chapter {
                id,
                kind: ChapterKind::Chapter,
                title: None,
                file: chapter_file(ChapterKind::Chapter, id),
            });
        }
        if !missing.is_empty() {
            self.remarks.push(Remark::MissingText { pages: missing });
        }
        (chapters, bodies)
    }

    /// The cards that wait outside the manuscript.
    fn loose_cards(&mut self) -> Vec<LooseCard> {
        let mut cards = Vec::new();
        let source = list(&self.source.meta, "looseCards");
        for (index, card) in source.iter().enumerate() {
            let name = string(card, "id").map_or_else(|| index.to_string(), str::to_owned);
            let html = string(card, "html").unwrap_or_default();
            let sketch = string(card, "text").unwrap_or_default();
            let is_chapter = string(card, "held") == Some("chapter");
            let sketches = sketches(list(card, "notes"));
            let converted = prose::chapter(
                &markup::read(html),
                &sketches,
                &mut self.ids,
                &mut self.reminders,
            );
            // `book.json`, which is always kept, has the original of a card.
            self.rough += usize::from(!converted.exact);
            let id = self.ids.claim("loose", &name);
            let has_text = |sketch: &&SourceSketch| !sketch.text.is_empty();
            self.inventory.sketches.in_neo +=
                sketches.iter().filter(has_text).count() + usize::from(!sketch.is_empty());
            self.sections.extend(converted.sections);
            let kind = if is_chapter {
                let title = string(card, "title").map(without_controls);
                LooseKind::Chapter {
                    title: title.filter(|title| !title.is_empty()),
                    page: string(card, "kind").map_or(ChapterKind::Chapter, kind_named),
                }
            } else {
                LooseKind::Section
            };
            if !sketch.is_empty() && is_chapter {
                self.note(
                    &format!("outline {name}"),
                    NoteTarget::Chapter(id),
                    NoteRole::Outline,
                    plain_item(sketch),
                );
            } else if !sketch.is_empty() {
                self.sections.push(SectionNote {
                    id: SectionId::from_uuid(id),
                    card: plain_item(sketch),
                    dismissed: false,
                });
            }
            cards.push(LooseCard {
                id,
                kind,
                order: i64::try_from(index).unwrap_or(i64::MAX),
                body: converted.body,
            });
        }
        self.inventory.loose_cards.in_neo = cards.len();
        cards
    }

    /// The notes pages of the book and of its chapters.
    fn notes_pages(&mut self, listed: &BTreeSet<&str>) {
        let mut files = vec![
            ("notes.html".to_owned(), NoteTarget::Book),
            // The outline page of an old version, which had no cards.
            ("outline.html".to_owned(), NoteTarget::Book),
        ];
        for name in listed {
            let chapter = NoteTarget::Chapter(self.ids.of("chapter", name));
            files.push((format!("notes-{name}.html"), chapter));
        }
        for (file, target) in files {
            let html = match self.source.folder.text(&file) {
                Found::Whole(html) => html,
                Found::Missing => continue,
                Found::Unreadable => {
                    self.unreadable(&file);
                    continue;
                }
            };
            let page = markup::read(&html);
            if page.paragraphs.iter().all(SourceParagraph::is_blank) {
                continue;
            }
            let (body, exact) = prose::item(&page, &mut self.ids, &mut self.reminders);
            if !exact {
                self.rough += 1;
                self.keep(&file);
            }
            self.inventory.notes.in_neo += 1;
            self.note(&file, target, NoteRole::Page, body);
        }
    }

    /// Makes a note of each reminder that no text shows.
    fn unplaced_reminders(&mut self, listed: &BTreeSet<&str>) {
        let texts = self.reminders.texts.clone();
        let mut unplaced = 0;
        for (name, text) in &texts {
            if self.reminders.placed.contains(name) || text.is_empty() {
                continue;
            }
            let chapter = self.reminders.chapters.get(name);
            let target = match chapter.filter(|chapter| listed.contains(chapter.as_str())) {
                Some(chapter) => NoteTarget::Chapter(self.ids.of("chapter", chapter)),
                None => NoteTarget::Book,
            };
            unplaced += 1;
            let name = format!("reminder {name}");
            self.note(&name, target, NoteRole::Page, plain_item(text));
        }
        self.inventory.notes.in_neo += unplaced;
        if unplaced > 0 {
            self.remarks.push(Remark::UnplacedReminders(unplaced));
        }
    }

    /// Keeps the pages in the folder that the book does not list and did not remove.
    fn unlisted_pages(&mut self, listed: &BTreeSet<&str>) {
        let Some(folder) = self.source.folder.child(CHAPTERS) else {
            return;
        };
        let removed: BTreeSet<&str> = strings(&self.source.meta, "removedChapters")
            .into_iter()
            .collect();
        let mut unlisted = 0;
        for file in folder.files().unwrap_or_default() {
            let Some(name) = file.strip_suffix(".html") else {
                continue;
            };
            if listed.contains(name) || removed.contains(name) {
                continue;
            }
            let text = folder.text(&file).whole().unwrap_or_default();
            if source_words(&markup::read(&text)) > 0 {
                unlisted += 1;
                self.keep_text(CHAPTERS, &file, &text);
            }
        }
        if unlisted > 0 {
            self.remarks.push(Remark::UnlistedPages(unlisted));
        }
    }

    /// Keeps what Stesura has no place for yet, and names what the author filled in.
    fn settings(&mut self, pages: &[(String, ChapterKind, Option<String>)], resolved: usize) {
        let meta = &self.source.meta;
        let holds = |key: &str| match meta.get(key) {
            Some(Value::Object(map)) => !map.is_empty(),
            Some(Value::Number(number)) => number.as_f64().is_some_and(|n| n > 0.0),
            Some(Value::String(text)) => !text.trim().is_empty(),
            _ => false,
        };
        let hidden = |(_, kind, title): &&(String, ChapterKind, Option<String>)| {
            title.is_some() && !kind.tells_story()
        };
        let hidden = pages.iter().filter(hidden).count();
        let pictures: Vec<String> = self
            .source
            .folder
            .files()
            .unwrap_or_default()
            .into_iter()
            .filter(|file| {
                let extension = Path::new(file).extension().and_then(|e| e.to_str());
                extension.is_some_and(|e| {
                    ["png", "jpg", "jpeg", "webp"].contains(&e.to_ascii_lowercase().as_str())
                })
            })
            .collect();
        let facts = [
            (!pictures.is_empty(), Remark::CoverPictures),
            (
                holds("subtitle") || holds("series"),
                Remark::SubtitleOrSeries,
            ),
            (hidden > 0, Remark::HiddenTitles(hidden)),
            (holds("print") || holds("manuscript"), Remark::PageSetup),
            (resolved > 0, Remark::ResolvedReminders(resolved)),
            (holds("kind"), Remark::PageOfBoundShelf),
        ];
        let named = facts.into_iter().filter(|(is_there, _)| *is_there);
        self.remarks.extend(named.map(|(_, remark)| remark));
        self.originals.push(OriginalFile {
            path: PathBuf::from("neo/book.json"),
            // The value as read, because the file can be the damaged one of its copies.
            bytes: serde_json::to_vec_pretty(meta).unwrap_or_default(),
        });
        if !pictures.is_empty() {
            self.keep("art.json");
        }
        for picture in &pictures {
            self.keep(picture);
        }
        if resolved > 0 {
            self.keep("stickies.json");
        }
    }
}

/// The Markdown of a body, for a snapshot.
pub(super) fn text_of(body: &Body) -> String {
    serialise_body(body)
}
