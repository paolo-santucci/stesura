use super::*;
use crate::document::model::{SectionId, SectionMark};
use crate::markdown::parse_body;
use std::fs;
use std::path::PathBuf;

const BARE: &str = "a\n\n***\n\nb";
const CARD: &str = "+++\nschema_version = 2\n+++\n\ncard";

struct Fixture {
    root: tempfile::TempDir,
    library: Library,
    id: Uuid,
    chapters: Vec<Uuid>,
}

impl Fixture {
    /// A book with one chapter file per entry of `texts`, not yet opened.
    fn with(texts: &[&str]) -> Self {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "en").unwrap();
        for _ in 1..texts.len() {
            library.append_chapter(&mut book, None, "x").unwrap();
        }
        let chapters: Vec<Uuid> = book.manifest.chapters.iter().map(|c| c.id).collect();
        let this = Self {
            root,
            library,
            id: book.manifest.book.id,
            chapters,
        };
        for (index, text) in texts.iter().enumerate() {
            fs::write(this.chapter_path(index), text).unwrap();
        }
        this
    }

    fn dir(&self) -> PathBuf {
        self.root.path().join("books").join(self.id.to_string())
    }

    fn chapter_path(&self, index: usize) -> PathBuf {
        self.dir()
            .join(format!("manuscript/{}.md", self.chapters[index]))
    }

    fn text(&self, index: usize) -> String {
        fs::read_to_string(self.chapter_path(index)).unwrap()
    }

    fn session(&self) -> EditingSession {
        EditingSession::open(self.library.clone(), self.id).unwrap()
    }

    fn start(&self, index: usize) -> Position {
        Position {
            chapter: self.chapters[index],
            offset: 0,
        }
    }
}

fn marked(text: &str) -> usize {
    parse_body(text)
        .sections()
        .filter(|mark| matches!(mark, SectionMark::Marked(_)))
        .count()
}

#[test]
fn undo_writes_the_bare_bytes_and_redo_the_same_identifiers() {
    let fixture = Fixture::with(&[BARE]);
    let mut session = fixture.session();
    let start = fixture.start(0);

    session.replace(start, start, "X").unwrap();
    let identified = fixture.text(0);
    assert_eq!(marked(&identified), 2);

    for _ in 0..2 {
        assert!(session.undo().unwrap());
        assert_eq!(
            fixture.text(0),
            BARE,
            "Undo writes the bytes before the edit"
        );
        assert!(session.redo().unwrap());
        assert_eq!(
            fixture.text(0),
            identified,
            "Redo writes the same identifiers"
        );
    }
    assert!(!session.requires_reopen());
}

#[test]
fn a_refusal_by_the_document_layer_leaves_the_session_active() {
    let fixture = Fixture::with(&[BARE]);
    let mut session = fixture.session();
    let start = fixture.start(0);

    assert!(session.replace(start, start, "a\rb").is_err());

    assert!(!session.requires_reopen());
    assert!(!session.can_undo());
    session.replace(start, start, "X").unwrap();
    assert!(session.can_undo());
}

#[test]
fn a_change_behind_the_session_invalidates_it() {
    let fixture = Fixture::with(&[BARE]);
    let mut session = fixture.session();
    let start = fixture.start(0);
    fs::write(fixture.chapter_path(0), "other").unwrap();

    let result = session.replace(start, start, "X");

    assert!(matches!(result, Err(Error::ExternalChange)), "{result:?}");
    assert!(session.requires_reopen());
}

#[test]
fn redo_after_an_external_change_fails_and_requires_reopening() {
    let fixture = Fixture::with(&[BARE]);
    let mut session = fixture.session();
    let start = fixture.start(0);
    session.replace(start, start, "X").unwrap();
    session.undo().unwrap();
    fs::write(fixture.chapter_path(0), "other").unwrap();

    let result = session.redo();

    assert!(matches!(result, Err(Error::ExternalChange)), "{result:?}");
    assert!(session.requires_reopen());
}

#[test]
fn a_section_file_copied_by_an_edit_is_an_orphan_after_undo() {
    let shared = SectionId::new();
    let marker = format!("[]{{#s-{}}}", shared.uuid().hyphenated());
    let fixture = Fixture::with(&[&format!("{marker}\n\none"), &format!("{marker}\n\ntwo")]);
    let card = format!("sections/{}.md", shared.uuid());
    fs::create_dir_all(fixture.dir().join("sections")).unwrap();
    fs::write(fixture.dir().join(&card), CARD).unwrap();
    let mut session = fixture.session();
    let start = fixture.start(1);

    session.replace(start, start, "X").unwrap();
    let [reassignment] = *session.book().section_reassignments() else {
        panic!("one reassignment expected");
    };
    let copy = format!("sections/{}.md", reassignment.to);
    assert_eq!(fs::read_to_string(fixture.dir().join(&copy)).unwrap(), CARD);

    session.undo().unwrap();

    assert_eq!(fixture.text(1), format!("{marker}\n\ntwo"));
    assert_eq!(fs::read_to_string(fixture.dir().join(&copy)).unwrap(), CARD);
    let reopened = fixture.library.load(fixture.id).unwrap();
    assert_eq!(reopened.load_report().orphan_sections, [reassignment.to]);
    assert_eq!(reopened.load_report().duplicate_sections.len(), 1);
    session.redo().unwrap();
    assert_eq!(marked(&fixture.text(1)), 1);
    assert!(fixture
        .library
        .load(fixture.id)
        .unwrap()
        .load_report()
        .orphan_sections
        .is_empty());
}
