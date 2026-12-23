use super::tests::{durable, edit, redo, typed, undo};
use super::*;
use crate::document::model::{SectionId, SectionMark};
use crate::editing_session::clock::ManualClock;
use crate::markdown::parse_body;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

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

    edit(&mut session, start, start, "X");
    session.flush_and_wait().unwrap();
    let identified = fixture.text(0);
    assert_eq!(marked(&identified), 2);

    for _ in 0..2 {
        assert!(undo(&mut session));
        session.flush_and_wait().unwrap();
        assert_eq!(
            fixture.text(0),
            BARE,
            "Undo writes the bytes before the edit"
        );
        assert!(redo(&mut session));
        session.flush_and_wait().unwrap();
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

    assert!(session.replace(typed(start, start, "a\rb")).is_err());

    assert!(!session.requires_reopen());
    assert!(!session.can_undo());
    edit(&mut session, start, start, "X");
    assert!(session.can_undo());
}

#[test]
fn a_change_behind_the_session_invalidates_it() {
    let fixture = Fixture::with(&[BARE]);
    let mut session = fixture.session();
    let start = fixture.start(0);
    fs::write(fixture.chapter_path(0), "other").unwrap();

    // Recording touches memory only: the change behind the session shows
    // when the text is flushed, and the session stays usable (FR-24).
    edit(&mut session, start, start, "X");
    let result = session.flush_and_wait();

    assert!(
        matches!(result, Err(StorageFailure::ExternalChange)),
        "{result:?}"
    );
    assert!(matches!(
        session.flush_state(),
        FlushState::Failed(StorageFailure::ExternalChange)
    ));
    assert!(!session.requires_reopen());
    assert_eq!(fixture.text(0), "other");
    assert!(session.can_undo());
}

#[test]
fn redo_after_an_external_change_fails_and_requires_reopening() {
    let fixture = Fixture::with(&[BARE]);
    let mut session = fixture.session();
    let start = fixture.start(0);
    edit(&mut session, start, start, "X");
    undo(&mut session);
    fs::write(fixture.chapter_path(0), "other").unwrap();

    // Redo of text is in memory too; the flush reports the change.
    assert!(redo(&mut session));
    let result = session.flush_and_wait();

    assert!(
        matches!(result, Err(StorageFailure::ExternalChange)),
        "{result:?}"
    );
    assert!(!session.requires_reopen());
    assert_eq!(fixture.text(0), "other");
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

    edit(&mut session, start, start, "X");
    let [reassignment] = *durable(&mut session).section_reassignments() else {
        panic!("one reassignment expected");
    };
    let copy = format!("sections/{}.md", reassignment.to);
    assert_eq!(fs::read_to_string(fixture.dir().join(&copy)).unwrap(), CARD);

    undo(&mut session);
    session.flush_and_wait().unwrap();

    assert_eq!(fixture.text(1), format!("{marker}\n\ntwo"));
    assert_eq!(fs::read_to_string(fixture.dir().join(&copy)).unwrap(), CARD);
    let reopened = fixture.library.load(fixture.id).unwrap();
    assert_eq!(reopened.load_report().orphan_sections, [reassignment.to]);
    assert_eq!(reopened.load_report().duplicate_sections.len(), 1);
    redo(&mut session);
    session.flush_and_wait().unwrap();
    assert_eq!(marked(&fixture.text(1)), 1);
    assert!(fixture
        .library
        .load(fixture.id)
        .unwrap()
        .load_report()
        .orphan_sections
        .is_empty());
}

#[test]
fn a_chapter_edited_before_the_reply_is_not_folded_back_and_is_identified_at_the_next_flush() {
    let fixture = Fixture::with(&[BARE]);
    let clock = Arc::new(ManualClock::new());
    let mut session =
        EditingSession::open_with_clock(fixture.library.clone(), fixture.id, clock.clone())
            .unwrap();
    let start = fixture.start(0);
    let (open, gate) = std::sync::mpsc::channel();
    session.worker.next_hooks.gate = Some(gate);
    edit(&mut session, start, start, "X");
    clock.advance(Duration::from_millis(800));
    session.poll();
    assert_eq!(session.worker.in_flight, Some(1));

    // The same chapter is edited while the job holds the book (EC-44).
    edit(&mut session, start, start, "Y");
    open.send(()).unwrap();
    while session.worker.in_flight.is_some() {
        session.poll();
        std::thread::yield_now();
    }

    let first = fixture.text(0);
    assert_eq!(marked(&first), 2, "the snapshot got its identifiers");
    assert!(session.identify.contains(&fixture.chapters[0]));
    assert!(matches!(session.flush_state(), FlushState::Dirty));
    session.flush_and_wait().unwrap();
    let second = fixture.text(0);
    assert!(second.contains("YXa"), "{second}");
    assert_eq!(marked(&second), 2);
    assert!(session.identify.is_empty());
    let reopened = fixture.library.load(fixture.id).unwrap();
    assert!(reopened.load_report().orphan_sections.is_empty());
    // Undo and Redo still write what the second flush persisted.
    assert!(undo(&mut session));
    assert!(redo(&mut session));
    session.flush_and_wait().unwrap();
    assert_eq!(fixture.text(0), second);
}
