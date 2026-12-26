//! The outline edits of the session: what moves, what is refused, and that each
//! is one Undo step that survives the files.

use super::*;
use crate::manuscript::{NoteRole, NoteTarget, OutlineChapter, SectionPlace};

struct Fixture {
    _root: tempfile::TempDir,
    library: Library,
    session: EditingSession,
    ids: Vec<Uuid>,
}

/// A book with a chapter per entry; `***` in a text is a break.
fn fixture(chapters: &[(Option<&str>, &str)]) -> Fixture {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let mut book = library.create("Book", "it-IT").unwrap();
    let blank = book.manifest.chapters[0].id;
    for (title, text) in chapters {
        library.append_chapter(&mut book, *title, "").unwrap();
        let id = book.manifest.chapters.last().unwrap().id;
        let path = root
            .path()
            .join("books")
            .join(book.manifest.book.id.to_string())
            .join("manuscript")
            .join(format!("{id}.md"));
        std::fs::write(path, text).unwrap();
        book = library.load(book.manifest.book.id).unwrap();
    }
    let mut session = EditingSession::open(library.clone(), book.manifest.book.id).unwrap();
    session
        .execute(StructuralRequest::Delete { chapter: blank })
        .unwrap();
    let ids = session.manifest().chapters.iter().map(|c| c.id).collect();
    Fixture {
        _root: root,
        library,
        session,
        ids,
    }
}

impl Fixture {
    fn at(&self, chapter: usize, index: usize) -> SectionPlace {
        SectionPlace {
            chapter: self.ids[chapter],
            index,
        }
    }

    fn sketch(&mut self, chapter: usize, index: usize, text: &str) {
        let of = SketchOf::Section(self.at(chapter, index));
        assert!(self.session.write_sketch(of, text).unwrap());
    }

    /// The outline as the files hold it, after a save, next to the live one.
    fn saved(&mut self) -> Vec<OutlineChapter> {
        self.session.flush_and_wait().unwrap();
        let book = self.session.manifest().book.id;
        let saved = Manuscript::from_book(&self.library.load(book).unwrap()).unwrap();
        assert_eq!(
            shape(&saved.outline()),
            shape(&self.session.manuscript().outline())
        );
        saved.outline()
    }
}

/// Title, sketch, opening words and sections of every chapter; a section is its
/// sketch and its opening words.
type Shape = Vec<(Option<String>, String, String, Vec<(String, String)>)>;

fn shape(outline: &[OutlineChapter]) -> Shape {
    let section = |s: &crate::manuscript::OutlineSection| (s.sketch.clone(), s.opening.clone());
    outline
        .iter()
        .map(|c| {
            let sections = c.sections.iter().map(section).collect();
            (
                c.title.clone(),
                c.sketch.clone(),
                c.opening.clone(),
                sections,
            )
        })
        .collect()
}

/// The section of `chapter` that is this part of its text.
fn part(chapter: &OutlineChapter, index: usize) -> &crate::manuscript::OutlineSection {
    let place = SectionPlace {
        chapter: chapter.id,
        index,
    };
    chapter
        .section(place)
        .expect("the chapter lists the section")
}

/// The first words of every part of each chapter, listed as a section or not.
fn openings(outline: &[OutlineChapter]) -> Vec<Vec<String>> {
    let of = |chapter: &OutlineChapter| {
        // The text that is the chapter's own, unless a section shows it.
        let is_listed = chapter.sections.first().is_some_and(|s| s.place.index == 0);
        let own = (!is_listed).then(|| chapter.opening.clone());
        let sections = chapter.sections.iter().map(|s| s.opening.clone());
        own.into_iter().chain(sections).collect()
    };
    outline.iter().map(of).collect()
}

const THREE: &str = "one\n\n***\n\ntwo\n\n***\n\nthree";

#[test]
fn a_sketch_is_written_saved_and_undone_like_a_note() {
    let mut book = fixture(&[(None, THREE)]);
    book.sketch(0, 1, "He");
    book.sketch(0, 1, "He leaves");
    assert_eq!(part(&book.saved()[0], 1).sketch, "He leaves");
    let chapter = SketchOf::Chapter(book.ids[0]);
    assert!(book.session.write_sketch(chapter, "Tide").unwrap());
    assert!(!book.session.write_sketch(chapter, "Tide").unwrap());
    assert_eq!(book.saved()[0].sketch, "Tide");

    let step = book.session.undo().unwrap().unwrap();
    assert_eq!(
        step.note.unwrap().note.target,
        NoteTarget::Chapter(book.ids[0])
    );
    let step = book.session.undo().unwrap().unwrap();
    let NotePlace { note, .. } = step.note.unwrap();
    assert!(matches!(note.target, NoteTarget::Section(_)));
    assert_eq!(note.role, NoteRole::Outline);
    book.session.redo().unwrap();
    book.sketch(0, 1, "");
    assert_eq!(part(&book.saved()[0], 1).sketch, "");
}

#[test]
fn a_new_section_is_blank_and_one_undo_step() {
    let mut book = fixture(&[(None, "one"), (None, "")]);
    let (place, _) = book.session.insert_section(book.at(0, 1)).unwrap();
    assert_eq!(place, book.at(0, 1));
    assert_eq!(openings(&book.saved())[0], ["one", ""]);
    book.session.undo().unwrap();
    assert_eq!(book.saved()[0].sections.len(), 0);

    // A blank chapter is the section itself, and only the second adds a break.
    let (place, _) = book.session.insert_section(book.at(1, 1)).unwrap();
    assert_eq!(place, book.at(1, 0));
    assert_eq!(book.saved()[1].sections.len(), 1);
    book.sketch(1, 0, "x");
    book.sketch(1, 0, "");
    assert_eq!(book.saved()[1].sections.len(), 1);
    let _ = book.session.insert_section(book.at(1, 1)).unwrap();
    assert_eq!(book.saved()[1].sections.len(), 2);
    let past = book.at(1, 9);
    assert!(book.session.insert_section(past).is_err());
}

#[test]
fn a_section_moves_with_its_sketch_within_and_between_chapters() {
    let mut book = fixture(&[(None, THREE), (None, "four"), (None, "")]);
    book.sketch(0, 0, "S1");
    book.sketch(0, 2, "S3");
    let before = shape(&book.saved());
    let (from, to) = (book.at(0, 2), book.at(0, 0));
    let _ = book.session.move_section(from, to).unwrap();
    let outline = book.saved();
    assert_eq!(openings(&outline)[0], ["three", "one", "two"]);
    assert_eq!(outline[0].sections[0].sketch, "S3");
    book.session.undo().unwrap();
    assert_eq!(shape(&book.saved()), before);

    let (from, to) = (book.at(0, 0), book.at(1, 1));
    let _ = book.session.move_section(from, to).unwrap();
    let outline = book.saved();
    assert_eq!(
        openings(&outline)[..2],
        [vec!["two", "three"], vec!["four", "one"]]
    );
    assert_eq!(part(&outline[1], 1).sketch, "S1");
    // A blank chapter takes the section as its text.
    let (from, to) = (book.at(1, 1), book.at(2, 1));
    let _ = book.session.move_section(from, to).unwrap();
    let outline = book.saved();
    assert_eq!(openings(&outline)[1..], [vec!["four"], vec!["one"]]);
    book.session.undo().unwrap();
    book.session.undo().unwrap();
    assert_eq!(shape(&book.saved()), before);

    let same = book.at(0, 1);
    assert_eq!(
        book.session.move_section(same, same).unwrap(),
        EditOutcome::Unchanged
    );
    let (missing, past) = (book.at(0, 3), book.at(1, 3));
    assert!(book.session.move_section(missing, same).is_err());
    assert!(book.session.move_section(same, past).is_err());
}

#[test]
fn moving_a_section_keeps_every_word_and_the_words_of_the_book() {
    let mut book = fixture(&[(None, THREE), (None, "four\n\n***\n\nfive\n")]);
    let words = |book: &Fixture| {
        let outline = book.session.manuscript().outline();
        outline.iter().map(|chapter| chapter.words).sum::<usize>()
    };
    for (from, to) in [
        ((0, 1), (1, 1)),
        ((1, 0), (0, 2)),
        ((1, 0), (0, 0)),
        ((1, 0), (0, 1)),
    ] {
        let (from, to) = (book.at(from.0, from.1), book.at(to.0, to.1));
        let _ = book.session.move_section(from, to).unwrap();
        assert_eq!(words(&book), 5);
        book.saved();
    }
    let outline = book.saved();
    assert_eq!(outline[0].parts, 5);
    assert_eq!((outline[1].words, outline[1].sections.len()), (0, 0));
}

#[test]
fn a_section_becomes_a_chapter_and_a_chapter_a_section_in_one_step_each() {
    let mut book = fixture(&[(Some("First"), THREE), (Some("Last"), "four")]);
    book.sketch(0, 1, "He leaves");
    let before = shape(&book.saved());
    let place = book.at(0, 1);
    let step = book.session.section_to_chapter(place).unwrap().unwrap();
    let promoted = shape(&book.saved());
    assert_eq!(promoted.len(), 3);
    assert_eq!(
        openings(&book.saved()),
        [vec!["one"], vec!["two", "three"], vec!["four"]]
    );
    assert_eq!(promoted[1].1, "He leaves");
    let new = book.session.manifest().chapters[1].id;
    assert_eq!((step.caret.chapter, step.caret.offset), (new, 0));

    let first = book.ids[0];
    let step = book
        .session
        .chapter_to_section(new, first)
        .unwrap()
        .unwrap();
    assert_eq!(shape(&book.saved()), before);
    assert_eq!(step.caret.chapter, first);
    let text = book.session.manuscript().project().text;
    let rest: String = text.chars().skip(step.caret.offset).collect();
    assert!(rest.starts_with("two"), "{rest:?}");

    book.session.undo().unwrap();
    assert_eq!(shape(&book.saved()), promoted);
    book.session.undo().unwrap();
    assert_eq!(shape(&book.saved()), before);
    book.session.redo().unwrap();
    assert_eq!(shape(&book.saved()), promoted);
}

/// The owner's report: Tab on a chapter showed two sections, and Shift+Tab made
/// one chapter of both.
#[test]
fn a_chapter_without_sections_takes_another_as_its_one_section() {
    for chapters in [
        [(None, "one"), (None, "two")],
        [(None, ""), (None, "two")],
        [(None, "one"), (None, "")],
        [(None, ""), (None, "")],
        [(Some("First"), "one"), (Some("Last"), "two")],
    ] {
        let mut book = fixture(&chapters);
        let texts = openings(&book.saved());
        let (first, last) = (book.ids[0], book.ids[1]);
        let _ = book.session.chapter_to_section(last, first).unwrap();
        let outline = book.saved();
        assert_eq!(outline.len(), 1);
        assert_eq!(outline[0].sections.len(), 1, "{chapters:?}");
        let section = outline[0].sections[0].clone();
        assert_eq!((section.place.index, section.ordinal), (1, 0));

        let _ = book.session.section_to_chapter(section.place).unwrap();
        let outline = book.saved();
        assert_eq!(openings(&outline), texts, "{chapters:?}");
        assert!(outline.iter().all(|chapter| chapter.sections.is_empty()));
    }
}

#[test]
fn a_section_alone_becomes_a_chapter_after_any_other_in_one_step() {
    let mut book = fixture(&[(Some("First"), THREE), (Some("Last"), "four")]);
    book.sketch(0, 0, "He arrives");
    let before = shape(&book.saved());
    let (first, last) = (book.ids[0], book.ids[1]);

    // Out of the start of a chapter, which keeps its title and the rest.
    let step = book
        .session
        .section_to_own_chapter(book.at(0, 0), last)
        .unwrap()
        .unwrap();
    let outline = book.saved();
    assert_eq!(
        openings(&outline),
        [vec!["two", "three"], vec!["four"], vec!["one"]]
    );
    assert_eq!(outline[0].title.as_deref(), Some("First"));
    assert_eq!(outline[2].sketch, "He arrives");
    assert_eq!(step.caret.chapter, outline[2].id);
    book.session.undo().unwrap();
    assert_eq!(shape(&book.saved()), before);

    // Right after its own chapter: the sections after it stay behind.
    book.session
        .section_to_own_chapter(book.at(0, 1), first)
        .unwrap()
        .unwrap();
    assert_eq!(
        openings(&book.saved()),
        [vec!["one", "three"], vec!["two"], vec!["four"]]
    );
    book.session.undo().unwrap();
    assert_eq!(shape(&book.saved()), before);

    // The only section of a chapter is that chapter.
    assert!(matches!(
        book.session.section_to_own_chapter(book.at(1, 0), last),
        Err(SessionError::Rejected(Error::InvalidStructuralEdit))
    ));
    assert_eq!(shape(&book.saved()), before);
}

#[test]
fn a_chapter_joins_any_other_and_loses_nothing() {
    let mut book = fixture(&[
        (Some("A"), "a"),
        (Some("B"), "b"),
        (Some("C"), "c\n\n***\n\nd"),
    ]);
    let [first, _, last] = book.ids[..] else {
        panic!("three chapters");
    };
    book.session
        .write_sketch(SketchOf::Chapter(last), "why")
        .unwrap();
    book.sketch(2, 0, "own");
    let subject = NoteSubject {
        target: NoteTarget::Chapter(last),
        role: NoteRole::Page,
    };
    let _ = book
        .session
        .write_note(NoteSlot { subject, id: None }, "page")
        .unwrap();
    let before = shape(&book.saved());

    book.session
        .chapter_to_section(last, first)
        .unwrap()
        .unwrap();
    let outline = book.saved();
    assert_eq!(openings(&outline), [vec!["a", "c", "d"], vec!["b"]]);
    assert_eq!(part(&outline[0], 1).sketch, "C\nwhy\nown");
    assert_eq!(book.session.manuscript().page_notes(Some(first)).len(), 1);
    book.session.undo().unwrap();
    assert_eq!(shape(&book.saved()), before);

    // The first chapter can join a later one.
    book.session
        .chapter_to_section(first, last)
        .unwrap()
        .unwrap();
    assert_eq!(openings(&book.saved()), [vec!["b"], vec!["c", "d", "a"]]);
    book.session.undo().unwrap();
    assert_eq!(shape(&book.saved()), before);
}

#[test]
fn a_conversion_that_means_nothing_is_refused_and_changes_nothing() {
    let mut book = fixture(&[(None, THREE)]);
    let before = shape(&book.saved());
    let (first, chapter) = (book.at(0, 0), book.ids[0]);
    assert!(matches!(
        book.session.section_to_chapter(first),
        Err(SessionError::Rejected(Error::InvalidStructuralEdit))
    ));
    assert!(matches!(
        book.session.chapter_to_section(chapter, chapter),
        Err(SessionError::Rejected(Error::InvalidStructuralEdit))
    ));
    assert!(matches!(
        book.session.chapter_to_section(Uuid::nil(), chapter),
        Err(SessionError::Rejected(Error::InvalidLocation))
    ));
    assert_eq!(shape(&book.saved()), before);
}

#[test]
fn a_dismissed_sketch_stays_and_undo_shows_it_again() {
    let mut book = fixture(&[(None, THREE)]);
    let _ = book.session.insert_section(book.at(0, 1)).unwrap();
    book.sketch(0, 1, "He leaves");
    let id = part(&book.session.manuscript().outline()[0], 1).id.unwrap();
    book.session.dismiss_sketch(id).unwrap();
    let section = |book: &mut Fixture| {
        let section = part(&book.saved()[0], 1).clone();
        (section.dismissed, section.sketch)
    };
    assert_eq!(section(&mut book), (true, "He leaves".to_owned()));
    book.session.undo().unwrap();
    assert_eq!(section(&mut book), (false, "He leaves".to_owned()));
}

#[test]
fn only_a_sketch_made_before_the_text_stands_on_the_page() {
    let mut book = fixture(&[(None, THREE)]);
    book.sketch(0, 1, "Too late");
    assert_eq!(book.session.manuscript().page_sketches(), []);
    assert_eq!(part(&book.saved()[0], 1).sketch, "Too late");

    let (place, _) = book.session.insert_section(book.at(0, 3)).unwrap();
    book.sketch(0, 3, "He leaves");
    let stands = |book: &Fixture| {
        let sketches = book.session.manuscript().page_sketches();
        sketches.iter().map(|s| s.is_blank).collect::<Vec<_>>()
    };
    assert_eq!(stands(&book), [true]);
    let start = part(&book.session.manuscript().outline()[0], 3).start;
    let at = Position {
        chapter: place.chapter,
        offset: start,
    };
    let typed = TextEdit {
        start: at,
        end: at,
        text: "He",
        source: EditSource::Typing,
    };
    let _ = book.session.replace(typed).unwrap();
    assert_eq!(stands(&book), [false], "it stays under the text");
    book.session.undo().unwrap();
    assert_eq!(stands(&book), [true]);
}

/// Another program repeated a section: the save gives the copy an identity and
/// its own sketch, and the next saves must not take that sketch for removed.
#[test]
fn the_sketch_copied_for_a_repeated_section_survives_later_saves_and_undo() {
    let id = "0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d";
    let source = format!("[]{{#s-{id}}}\n\none\n\n***\n\n[]{{#s-{id}}}\n\ntwo");
    let mut book = fixture(&[(None, &source)]);
    book.sketch(0, 0, "Both");
    book.session.flush_and_wait().unwrap();
    let type_at_start = |book: &mut Fixture, text: &str| {
        let start = Position {
            chapter: book.ids[0],
            offset: 0,
        };
        let _ = book
            .session
            .replace(TextEdit {
                start,
                end: start,
                text,
                source: EditSource::Paste,
            })
            .unwrap();
    };
    type_at_start(&mut book, "x");
    book.session.flush_and_wait().unwrap();
    type_at_start(&mut book, "y");
    let sketches = |book: &mut Fixture| -> Vec<String> {
        let sections = book.saved()[0].sections.clone();
        sections.into_iter().map(|section| section.sketch).collect()
    };
    assert_eq!(sketches(&mut book), ["Both", "Both"]);
    book.session.undo().unwrap();
    assert_eq!(sketches(&mut book), ["Both", "Both"]);
}

/// Runs `edit`, undoes it and redoes it, and checks after each that the live text,
/// the files and the report a page follows say the same.
fn round_trip(
    name: &str,
    chapters: &[(Option<&str>, &str)],
    edit: impl Fn(&mut Fixture) -> HistoryStep,
) {
    let mut book = fixture(chapters);
    let blank = shape(&book.saved());
    let map = |book: &Fixture| SpanMap::from_manuscript(book.session.manuscript());
    let followed = |before: &SpanMap, book: &Fixture, report: &ChangeReport| {
        // The text of a page after the steps; `diff` checks the lengths itself.
        let steps = before.diff(book.session.manuscript(), report);
        assert!(steps.is_ok(), "{name}: a page cannot follow {report:?}");
    };

    let start = map(&book);
    let step = edit(&mut book);
    followed(&start, &book, &step.report);
    let done = shape(&book.saved());
    assert_ne!(done, blank, "{name} changes the book");

    for round in 0..2 {
        let before = map(&book);
        let step = book.session.undo().unwrap().unwrap();
        followed(&before, &book, &step.report);
        assert_eq!(shape(&book.saved()), blank, "{name}: undo {round}");

        let before = map(&book);
        let step = book.session.redo();
        let step = step.unwrap_or_else(|error| panic!("{name}: redo {round}: {error:?}"));
        followed(&before, &book, &step.unwrap().report);
        assert_eq!(shape(&book.saved()), done, "{name}: redo {round}");
    }
}

#[test]
fn every_structure_edit_can_be_undone_and_redone_again_and_again() {
    let outline = [(Some("First"), THREE), (Some("Last"), "four")];
    // Files of another editor: breaks and no section has an identifier yet.
    let broken = [
        (Some("First"), THREE),
        (Some("Last"), "four\n\n***\n\nfive"),
    ];
    for chapters in [&outline, &broken] {
        for index in 0..3 {
            for above in 0..2 {
                round_trip("a section to its own chapter", chapters, |book| {
                    let above = book.ids[above];
                    let place = book.at(0, index);
                    let step = book.session.section_to_own_chapter(place, above);
                    step.unwrap().unwrap()
                });
            }
        }
        for index in 1..3 {
            round_trip("a section to a chapter", chapters, |book| {
                let place = book.at(0, index);
                book.session.section_to_chapter(place).unwrap().unwrap()
            });
        }
        for (chapter, into) in [(1, 0), (0, 1)] {
            round_trip("a chapter to a section", chapters, |book| {
                let (chapter, into) = (book.ids[chapter], book.ids[into]);
                let step = book.session.chapter_to_section(chapter, into);
                step.unwrap().unwrap()
            });
        }
    }
}
