//! Moving, adding and deleting cards: where they go, what goes along, and that
//! each edit is one Undo step that survives the files.

use super::*;
use crate::storage::Library;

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
        let folder = root.path().join("books");
        let folder = folder.join(book.manifest.book.id.to_string());
        let path = folder.join("manuscript").join(format!("{id}.md"));
        std::fs::write(path, text).unwrap();
        book = library.load(book.manifest.book.id).unwrap();
    }
    let mut session = EditingSession::open(library.clone(), book.manifest.book.id).unwrap();
    let delete = StructuralRequest::Delete { chapter: blank };
    session.execute(delete).unwrap();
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

    fn section(&self, chapter: usize, index: usize) -> Card {
        Card::Section(self.at(chapter, index))
    }

    fn chapter(&self, chapter: usize) -> Card {
        Card::Chapter(self.ids[chapter])
    }

    fn loose(&self, index: usize) -> Card {
        Card::Loose(self.session.manuscript().items().loose()[index].id)
    }

    fn sketch(&mut self, of: SketchOf, text: &str) {
        assert!(self.session.write_sketch(of, text).unwrap());
    }

    fn moved(&mut self, cards: &[Card], to: CardPlace) -> Arranged {
        self.session.move_cards(cards, to).unwrap().unwrap()
    }

    /// The live book, checked to be the one a save leaves in the files.
    fn shape(&mut self) -> Vec<String> {
        self.session.flush_and_wait().unwrap();
        let id = self.session.manifest().book.id;
        let book = self.library.load(id).unwrap();
        assert!(book.document().section_issues().duplicates.is_empty());
        let saved = shape(&Manuscript::from_book(&book).unwrap());
        assert_eq!(saved, shape(self.session.manuscript()));
        saved
    }

    /// The words the author wrote, as a goal counts them.
    fn written(&self) -> i64 {
        let words = self.session.manuscript().story_words();
        i64::try_from(words).unwrap() - self.session.carried_words()
    }

    /// Checks that `edit` is one step of the history, both ways, and never writing.
    fn one_step(&mut self, edit: impl FnOnce(&mut Self)) -> Vec<String> {
        let (before, written) = (self.shape(), self.written());
        edit(self);
        let after = self.shape();
        assert_eq!(self.written(), written, "no word was written");
        self.session.undo().unwrap().unwrap();
        assert_eq!(self.shape(), before);
        assert_eq!(self.written(), written, "nor by Undo");
        self.session.redo().unwrap().unwrap();
        assert_eq!(self.shape(), after);
        assert_eq!(self.written(), written, "nor by Redo");
        after
    }
}

/// A line for each chapter, each part of its text, each loose card and each
/// Darling: its title, its sketch in brackets and its text.
fn shape(book: &Manuscript) -> Vec<String> {
    let line = |mark: &str, sketch: &str, text: &str| format!("{mark} [{sketch}] {text}");
    let mut lines = Vec::new();
    for (chapter, entry) in book.chapters().iter().zip(book.outline()) {
        let title = entry.title.as_deref().unwrap_or("-");
        lines.push(line(title, &entry.sketch, ""));
        for section in chapter.section_blocks() {
            let id = match section.mark {
                SectionMark::Marked(id) => book.items().section(id),
                SectionMark::Unmarked => None,
            };
            let sketch = id.map(|record| record.card.visible_text());
            let text = Body::new(SectionMark::Unmarked, section.blocks, LineEnding::None);
            let text = text.unwrap().visible_text();
            lines.push(line(" ", &sketch.unwrap_or_default(), &text));
        }
    }
    for card in book.loose_outline() {
        let mark = match &card.kind {
            LooseKind::Section => "loose",
            LooseKind::Chapter { .. } => "loose chapter",
        };
        lines.push(line(mark, &card.sketch, &card.opening));
    }
    for darling in book.items().darlings() {
        let text = darling.body.visible_text().replace('\n', "/");
        lines.push(line("darling", "", &text));
    }
    lines
}

const THREE: &str = "one\n\n***\n\ntwo *words*\n\n***\n\nthree";

#[test]
fn a_section_goes_out_of_the_manuscript_with_its_words_and_sketch_and_back() {
    let mut book = fixture(&[(Some("A"), THREE), (None, "four")]);
    book.sketch(SketchOf::Section(book.at(0, 1)), "He leaves");
    let start = book.shape();
    let words = book.session.manuscript().outline()[0].words;

    let out = book.one_step(|book| {
        let moved = book.moved(&[book.section(0, 1)], CardPlace::Loose(0));
        assert_eq!(moved.first, Some(book.loose(0)));
    });
    assert_eq!(
        out,
        [
            "A [] ",
            "  [] one",
            "  [] three",
            "- [] ",
            "  [] four",
            "loose [He leaves] two words"
        ]
    );
    assert_eq!(book.session.manuscript().outline()[0].words, words - 2);
    assert_eq!(book.session.manuscript().loose_outline()[0].words, 2);

    let to = CardPlace::Section(book.at(0, 1));
    let back = book.one_step(|book| {
        let moved = book.moved(&[book.loose(0)], to);
        assert_eq!(moved.first, Some(book.section(0, 1)));
    });
    assert_eq!(back, start);
    // The formatting came back too.
    let chapter = &book.session.manuscript().chapters()[0];
    let source = crate::markdown::serialise_chapter(chapter);
    assert!(source.contains("two *words*"), "{source}");
}

#[test]
fn a_footnote_goes_out_with_its_section_and_back() {
    let mut book = fixture(&[(Some("A"), "one\n\n***\n\ntwo^[del *Trecento*] words")]);
    let notes = |book: &Fixture| book.session.manuscript().footnotes().to_vec();
    let start = notes(&book);
    assert_eq!(start.len(), 1);
    book.one_step(|book| {
        book.moved(&[book.section(0, 1)], CardPlace::Loose(0));
    });
    let card = &book.session.manuscript().items().loose()[0];
    assert_eq!(card.body.atomic_inlines().len(), 1);
    let place = CardPlace::Section(book.at(0, 1));
    book.one_step(|book| {
        book.moved(&[book.loose(0)], place);
    });
    assert_eq!(notes(&book), start);
}

#[test]
fn a_chapter_goes_out_and_comes_back_whole_only_between_chapters() {
    let mut book = fixture(&[(Some("A"), "one"), (Some("B"), THREE), (Some("C"), "four")]);
    book.sketch(SketchOf::Chapter(book.ids[1]), "Tide");
    book.sketch(SketchOf::Section(book.at(1, 2)), "Rain");
    let start = book.shape();
    let out = book.one_step(|book| {
        book.moved(&[book.chapter(1)], CardPlace::Loose(0));
    });
    assert_eq!(
        out,
        [
            "A [] ",
            "  [] one",
            "C [] ",
            "  [] four",
            "loose chapter [Tide] one two words three"
        ]
    );

    let card = book.loose(0);
    let refused = book
        .session
        .move_cards(&[card], CardPlace::Section(book.at(0, 0)));
    assert!(matches!(
        refused,
        Err(SessionError::Rejected(Error::InvalidStructuralEdit))
    ));
    assert_eq!(book.shape(), out);

    let back = book.one_step(|book| {
        book.moved(&[card], CardPlace::Chapter(1));
    });
    assert_eq!(back, start);
    assert_eq!(book.session.manuscript().chapters()[1].id(), book.ids[1]);
}

#[test]
fn several_cards_move_together_in_the_order_of_the_book() {
    let mut book = fixture(&[(Some("A"), THREE), (Some("B"), "four\n\n***\n\nfive")]);
    // Given in another order, and one section with its chapter.
    let cards = [book.section(1, 1), book.section(0, 2), book.section(0, 1)];
    let to = CardPlace::Section(book.at(1, 1));
    let after = book.one_step(|book| {
        let moved = book.moved(&cards, to);
        assert_eq!(moved.first, Some(book.section(1, 1)));
    });
    assert_eq!(
        after,
        [
            "A [] ",
            "  [] one",
            "B [] ",
            "  [] four",
            "  [] two words",
            "  [] three",
            "  [] five"
        ]
    );

    let mut book = fixture(&[(Some("A"), "one"), (Some("B"), "two"), (Some("C"), "three")]);
    let cards = [book.chapter(0), book.section(0, 0), book.chapter(1)];
    let after = book.one_step(|book| {
        book.moved(&cards, CardPlace::Chapter(3));
    });
    let titles = [
        "C [] ",
        "  [] three",
        "A [] ",
        "  [] one",
        "B [] ",
        "  [] two",
    ];
    assert_eq!(after, titles);
}

#[test]
fn a_move_to_where_the_cards_are_is_no_step() {
    let mut book = fixture(&[(Some("A"), THREE), (None, "four")]);
    book.shape();
    for (cards, to) in [
        (vec![book.section(0, 1)], CardPlace::Section(book.at(0, 1))),
        (vec![book.section(0, 1)], CardPlace::Section(book.at(0, 2))),
        (vec![book.chapter(0)], CardPlace::Chapter(1)),
        (vec![], CardPlace::Loose(0)),
    ] {
        assert_eq!(book.session.move_cards(&cards, to).unwrap(), None);
    }
}

#[test]
fn sections_become_chapters_and_chapters_sections() {
    let mut book = fixture(&[(Some("A"), THREE), (Some("B"), "four\n\n***\n\nfive")]);
    book.sketch(SketchOf::Section(book.at(0, 2)), "Rain");
    let cards = [book.section(0, 1), book.section(0, 2)];
    let after = book.one_step(|book| {
        book.moved(&cards, CardPlace::Chapter(0));
    });
    assert_eq!(
        after,
        [
            "- [] ",
            "  [] two words",
            "- [Rain] ",
            "  [] three",
            "A [] ",
            "  [] one",
            "B [] ",
            "  [] four",
            "  [] five"
        ]
    );

    let cards = [book.chapter(1)];
    let to = CardPlace::Section(book.at(0, 1));
    let after = book.one_step(|book| {
        book.moved(&cards, to);
    });
    assert_eq!(
        after[4..],
        ["A [] ", "  [] one", "  [B] four", "  [] five"],
        "{after:?}"
    );
}

#[test]
fn a_book_keeps_a_chapter_whatever_leaves_it() {
    let mut book = fixture(&[(Some("A"), "one")]);
    let after = book.one_step(|book| {
        book.moved(&[book.chapter(0)], CardPlace::Loose(0));
    });
    assert_eq!(after, ["- [] ", "  [] ", "loose chapter [] one"]);

    let mut book = fixture(&[(Some("A"), "one"), (None, "two")]);
    let cards = [book.chapter(0), book.chapter(1)];
    let after = book.one_step(|book| {
        book.session.delete_cards(&cards, None).unwrap().unwrap();
    });
    assert_eq!(
        after,
        ["- [] ", "  [] ", "darling [] one", "darling [] two"]
    );
}

#[test]
fn deleted_cards_leave_their_words_and_lonely_sketches_in_the_darlings() {
    let mut book = fixture(&[(Some("A"), THREE), (Some("B"), ""), (Some("C"), "four")]);
    book.sketch(SketchOf::Section(book.at(0, 1)), "He leaves");
    book.sketch(SketchOf::Chapter(book.ids[1]), "Tide");
    book.sketch(SketchOf::Chapter(book.ids[2]), "Stays");
    book.session.add_loose_card(0).unwrap();
    let Card::Loose(idea) = book.loose(0) else {
        panic!("a loose card");
    };
    book.sketch(SketchOf::Loose(idea), "An idea");
    let cards = [
        book.section(0, 1),
        book.chapter(1),
        book.chapter(2),
        Card::Loose(idea),
    ];
    let after = book.one_step(|book| {
        book.session.delete_cards(&cards, None).unwrap().unwrap();
    });
    assert_eq!(
        after,
        [
            "A [] ",
            "  [] one",
            "  [] three",
            "darling [] two words",
            "darling [] He leaves",
            "darling [] Tide",
            "darling [] four",
            "darling [] An idea"
        ]
    );
    // A chapter with words comes back with its sketch.
    let four = book.session.manuscript().items().darlings()[3].id;
    book.session.restore_darling(four, None).unwrap();
    let shape = book.shape();
    assert!(shape.contains(&"C [Stays] ".to_owned()), "{shape:?}");
}

#[test]
fn a_deleted_loose_chapter_comes_back_from_the_darlings() {
    let mut book = fixture(&[(Some("A"), "one"), (Some("B"), "two")]);
    let start = book.shape();
    book.moved(&[book.chapter(1)], CardPlace::Loose(0));
    let card = book.loose(0);
    book.one_step(|book| {
        book.session.delete_cards(&[card], None).unwrap().unwrap();
    });
    let id = book.session.manuscript().items().darlings()[0].id;
    let restored = book.session.restore_darling(id, None).unwrap();
    assert!(matches!(restored, DarlingRestore::Restored(_)));
    assert_eq!(book.shape(), start);
}

#[test]
fn ideas_are_written_sorted_and_placed() {
    let mut book = fixture(&[(Some("A"), "one")]);
    for (index, text) in ["First", "Second"].into_iter().enumerate() {
        book.session.add_loose_card(index).unwrap().unwrap();
        let Card::Loose(id) = book.loose(index) else {
            panic!("a loose card");
        };
        book.sketch(SketchOf::Loose(id), text);
    }
    let after = book.one_step(|book| {
        book.moved(&[book.loose(1)], CardPlace::Loose(0));
    });
    assert_eq!(after[2..], ["loose [Second] ", "loose [First] "]);
    let cards = [book.loose(0), book.loose(1)];
    let after = book.one_step(|book| {
        book.moved(&cards, CardPlace::Chapter(1));
    });
    let chapters = [
        "A [] ",
        "  [] one",
        "- [Second] ",
        "  [] ",
        "- [First] ",
        "  [] ",
    ];
    assert_eq!(after, chapters);
}

fn entry(depth: usize, text: &str) -> OutlineEntry {
    OutlineEntry {
        text: text.to_owned(),
        depth,
    }
}

#[test]
fn a_pasted_outline_gives_chapters_and_sections_in_one_step() {
    let mut book = fixture(&[(Some("A"), "one"), (None, "")]);
    let entries = [
        entry(0, "Tide"),
        entry(1, "He *leaves*"),
        entry(2, "Rain"),
        entry(0, "End"),
    ];
    let on = book.chapter(1);
    let after = book.one_step(|book| {
        let pasted = book
            .session
            .insert_outline(&entries, CardPlace::Chapter(2), Some(on));
        pasted.unwrap().unwrap();
    });
    // The blank chapter it was pasted on is gone.
    assert_eq!(
        after,
        [
            "A [] ",
            "  [] one",
            "- [Tide] ",
            "  [He *leaves*] ",
            "  [Rain] ",
            "- [End] ",
            "  [] "
        ]
    );
    let outline = book.session.manuscript().outline();
    assert_eq!(outline[1].sections.len(), 2);

    let to = CardPlace::Section(book.at(0, 1));
    let on = Some(book.section(0, 0));
    let after = book.one_step(|book| {
        let pasted = book.session.insert_outline(&entries[..2], to, on);
        pasted.unwrap().unwrap();
    });
    assert_eq!(
        after[..4],
        ["A [] ", "  [] one", "  [Tide] ", "  [He *leaves*] "]
    );
    let after = book.one_step(|book| {
        let to = CardPlace::Loose(0);
        let pasted = book.session.insert_outline(&entries[1..3], to, None);
        pasted.unwrap().unwrap();
    });
    assert_eq!(
        after[after.len() - 2..],
        ["loose [He *leaves*] ", "loose [Rain] "]
    );
}

#[test]
fn an_unknown_card_or_place_changes_nothing() {
    let mut book = fixture(&[(Some("A"), "one")]);
    let start = book.shape();
    let lost = Card::Loose(Uuid::new_v4());
    let invalid = |result| {
        assert!(matches!(
            result,
            Err(SessionError::Rejected(Error::InvalidLocation))
        ));
    };
    invalid(book.session.move_cards(&[lost], CardPlace::Loose(0)));
    invalid(book.session.delete_cards(&[lost], None));
    let own = [book.chapter(0)];
    invalid(book.session.move_cards(&own, CardPlace::Loose(1)));
    invalid(book.session.move_cards(&own, CardPlace::Chapter(2)));
    let far = CardPlace::Section(book.at(0, 2));
    invalid(book.session.insert_outline(&[entry(0, "x")], far, None));
    let into_itself = CardPlace::Section(book.at(0, 0));
    assert!(matches!(
        book.session.move_cards(&own, into_itself),
        Err(SessionError::Rejected(Error::InvalidStructuralEdit))
    ));
    assert_eq!(book.shape(), start);
}

/// Pages as an import finds them: two chapters, the first with two sections.
fn imported() -> Manuscript {
    let page = |title: &str, text: &str| {
        ChapterDocument::new(Uuid::new_v4(), Some(title.to_owned()), parse_body(text))
    };
    let first = page("Arrivo", "Era ^[Una nota.] notte.\n\n***\n\n[Il ponte]{#p-1c8e4b5f-7d2e-4b63-8e8f-4a9b2d3c5e6f .placeholder} poi.");
    Manuscript::new(vec![
        first,
        page("Partenza", "Ultima.").of_kind(ChapterKind::Epilogue),
    ])
    .unwrap()
}

#[test]
fn the_pages_of_a_manuscript_join_the_book_as_one_step() {
    let mut book = fixture(&[(Some("Uno"), "a b"), (Some("Due"), "c")]);
    let pages = imported();
    let shape = book.one_step(|book| {
        let arranged = book.session.insert_pages(&pages, 1).unwrap().unwrap();
        let live = book.session.manuscript().chapters()[1].id();
        assert_eq!(arranged.first, Some(Card::Chapter(live)));
        assert_eq!(arranged.step.caret.chapter, live);
    });
    let titles: Vec<_> = shape.iter().filter(|line| !line.starts_with(' ')).collect();
    assert_eq!(titles, ["Uno [] ", "Arrivo [] ", "Partenza [] ", "Due [] "]);
    let kinds: Vec<_> = book
        .session
        .manuscript()
        .chapters()
        .iter()
        .map(|c| c.kind())
        .collect();
    assert_eq!(kinds[2], ChapterKind::Epilogue);
    // The same pages again: the book holds nothing twice, as `shape` checks on disk.
    book.one_step(|book| {
        book.session.insert_pages(&pages, 4).unwrap().unwrap();
    });
}

#[test]
fn pages_that_cannot_join_the_book_change_nothing() {
    let mut book = fixture(&[(Some("Uno"), "a")]);
    let before = book.shape();
    let refused = book.session.insert_pages(&imported(), 2);
    assert!(matches!(
        refused,
        Err(SessionError::Rejected(Error::InvalidLocation))
    ));
    let contents =
        |id| ChapterDocument::new(id, None, parse_body("")).of_kind(ChapterKind::Contents);
    let one = Manuscript::new(vec![contents(Uuid::new_v4())]).unwrap();
    book.session.insert_pages(&one, 0).unwrap().unwrap();
    let refused = book.session.insert_pages(&one, 0);
    assert!(matches!(
        refused,
        Err(SessionError::Rejected(Error::InvalidStructuralEdit))
    ));
    book.session.undo().unwrap().unwrap();
    assert_eq!(book.shape(), before);
}
