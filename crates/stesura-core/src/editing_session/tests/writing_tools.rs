//! Notes, placeholders and Darlings through the session: one history, one save,
//! and recovery of every interrupted write (milestone 7, MC-01 to MC-03).

use super::*;
use crate::document::model::{DarlingId, NoteId};
use crate::document::{CutDate, DarlingKind, FootnoteWords, NoteRole, NoteTarget};
use crate::storage::journal_fault as fault;
use std::time::Duration;

const FERRY: &str = "Il traghetto partì *senza* di lei nella nebbia.";

struct Desk {
    root: tempfile::TempDir,
    library: Library,
    book: Uuid,
    chapters: Vec<Uuid>,
    session: EditingSession,
    clock: Arc<clock::ManualClock>,
}

/// A book with one untitled chapter per entry of `prose`, open in a session.
fn desk(prose: &[&str]) -> Desk {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let mut book = library.create("Libro", "it-IT").unwrap();
    for _ in &prose[1..] {
        library.append_chapter(&mut book, None, "").unwrap();
    }
    let id = book.manifest.book.id;
    let chapters: Vec<Uuid> = book.manifest.chapters.iter().map(|c| c.id).collect();
    for (chapter, text) in chapters.iter().zip(prose) {
        let path = book_path(root.path(), id).join(format!("manuscript/{chapter}.md"));
        fs::write(path, text).unwrap();
    }
    let clock = Arc::new(clock::ManualClock::new());
    let session = EditingSession::open_with_clock(library.clone(), id, clock.clone()).unwrap();
    Desk {
        root,
        library,
        book: id,
        chapters,
        session,
        clock,
    }
}

fn book_path(root: &Path, id: Uuid) -> PathBuf {
    root.join("books").join(id.to_string())
}

impl Desk {
    fn at(&self, chapter: usize, offset: usize) -> Position {
        Position {
            chapter: self.chapters[chapter],
            offset,
        }
    }

    /// The visible text of each chapter as the session holds it.
    fn texts(&self) -> Vec<String> {
        texts(self.session.manuscript())
    }

    fn darlings(&self) -> Vec<String> {
        let items = self.session.manuscript().items();
        items
            .darlings()
            .iter()
            .map(|darling| darling.body.visible_text())
            .collect()
    }

    /// Ends the session and opens the book again, as a restart does.
    fn restart(&mut self) {
        self.session.flush_and_wait().unwrap();
        let library = Library::open(self.root.path()).unwrap();
        self.session = EditingSession::open(library, self.book).unwrap();
    }

    fn note(
        &mut self,
        target: NoteTarget,
        role: NoteRole,
        id: Option<NoteId>,
        text: &str,
    ) -> Option<NoteId> {
        let slot = NoteSlot {
            subject: NoteSubject { target, role },
            id,
        };
        match self.session.write_note(slot, text).unwrap() {
            NoteOutcome::Written(id) => id,
            NoteOutcome::Unchanged => panic!("the note had that text"),
        }
    }

    fn first_darling(&self) -> DarlingId {
        self.session.manuscript().items().darlings()[0].id
    }
}

fn texts(manuscript: &Manuscript) -> Vec<String> {
    manuscript
        .chapters()
        .iter()
        .map(|chapter| chapter.body().visible_text())
        .collect()
}

fn day() -> Option<CutDate> {
    CutDate::new(2026, 12, 22)
}

fn restored(outcome: DarlingRestore) -> HistoryStep {
    match outcome {
        DarlingRestore::Restored(step) => step,
        DarlingRestore::NeedsPlace => panic!("the place is known"),
    }
}

// Placeholders.

#[test]
fn a_placeholder_and_its_first_reminder_are_one_undo_step() {
    let mut desk = desk(&["uno due"]);
    let (id, outcome) = desk.session.insert_placeholder(desk.at(0, 3), "").unwrap();
    assert_eq!(caret_of(outcome), Some(desk.at(0, 4)));
    let _ = desk.session.set_reminder(id, " chi\n è? ").unwrap();
    assert_eq!(
        desk.session.manuscript().placeholders()[0].reminder,
        "chi è?"
    );
    assert_eq!(
        desk.session.set_reminder(id, "chi è?").unwrap(),
        EditOutcome::Unchanged
    );
    assert!(undo(&mut desk.session));
    assert_eq!(desk.texts(), ["uno due"]);
    assert!(redo(&mut desk.session));
    assert_eq!(
        desk.session.manuscript().placeholders()[0].reminder,
        "chi è?"
    );
    // A later wording is a step of its own.
    let _ = desk.session.set_reminder(id, "Marta").unwrap();
    assert!(undo(&mut desk.session));
    assert_eq!(
        desk.session.manuscript().placeholders()[0].reminder,
        "chi è?"
    );
}

#[test]
fn an_edit_between_insertion_and_reminder_keeps_the_steps_apart() {
    let mut desk = desk(&["uno due"]);
    let (id, _) = desk.session.insert_placeholder(desk.at(0, 3), "").unwrap();
    let at = desk.at(0, 0);
    edit(&mut desk.session, at, at, "x");
    let _ = desk.session.set_reminder(id, "nota").unwrap();
    assert!(undo(&mut desk.session));
    assert_eq!(desk.texts(), ["xuno\u{FFFC} due"]);
}

// Footnotes.

/// The number, the place and the words of each footnote of the book.
fn footnotes(desk: &Desk) -> Vec<(usize, Position, String)> {
    let footnotes = desk.session.manuscript().footnotes().into_iter();
    footnotes
        .map(|note| (note.number, note.at, note.words.text()))
        .collect()
}

#[test]
fn a_footnote_and_its_first_words_are_one_undo_step() {
    let mut desk = desk(&["uno due"]);
    let at = desk.at(0, 3);
    let outcome = desk.session.insert_footnote(at).unwrap();
    assert_eq!(caret_of(outcome), Some(desk.at(0, 4)));
    let words = FootnoteWords::plain(" vedi\n qui ");
    let _ = desk.session.set_footnote(at, &words).unwrap();
    assert_eq!(footnotes(&desk), [(1, at, "vedi  qui".to_owned())]);
    let same = FootnoteWords::plain("vedi  qui");
    assert_eq!(
        desk.session.set_footnote(at, &same).unwrap(),
        EditOutcome::Unchanged
    );
    assert!(undo(&mut desk.session));
    assert_eq!(desk.texts(), ["uno due"]);
    assert!(redo(&mut desk.session));
    assert_eq!(footnotes(&desk)[0].2, "vedi  qui");
}

#[test]
fn an_edit_between_a_footnote_and_its_words_keeps_the_steps_apart() {
    let mut desk = desk(&["uno due"]);
    let at = desk.at(0, 3);
    let _ = desk.session.insert_footnote(at).unwrap();
    let end = desk.at(0, 8);
    edit(&mut desk.session, end, end, "x");
    desk.session.close_group();
    let _ = desk
        .session
        .set_footnote(at, &FootnoteWords::plain("n"))
        .unwrap();
    assert!(undo(&mut desk.session));
    assert_eq!(desk.texts(), ["uno\u{FFFC} duex"]);
    assert_eq!(footnotes(&desk)[0].2, "");
}

#[test]
fn footnotes_follow_their_text_and_are_counted_through_the_book() {
    let mut desk = desk(&["a^[uno] b^[due] c", "d^[tre]"]);
    let chapter = desk.chapters[0];
    run(
        &mut desk.session,
        StructuralRequest::Split { chapter, offset: 4 },
    );
    let seen: Vec<_> = footnotes(&desk).into_iter().map(|n| (n.0, n.2)).collect();
    let expected = [(1, "uno"), (2, "due"), (3, "tre")];
    assert_eq!(seen, expected.map(|(n, words)| (n, words.to_owned())));
}

#[test]
fn a_removed_footnote_waits_in_the_darlings_and_goes_back_to_its_place() {
    let mut desk = desk(&["Il ponte vecchio^[del *Trecento*] sul fiume."]);
    let at = desk.at(0, 16);
    let _ = desk.session.remove_footnote(at, day()).unwrap();
    assert_eq!(desk.texts(), ["Il ponte vecchio sul fiume."]);
    let darling = desk.session.manuscript().items().darlings()[0].clone();
    assert_eq!(darling.reading_text(), "[del Trecento]");
    restored(desk.session.restore_darling(darling.id, None).unwrap());
    assert_eq!(footnotes(&desk), [(1, at, "del Trecento".to_owned())]);
    // One Undo for the restore and one for the removal.
    assert!(undo(&mut desk.session));
    assert!(undo(&mut desk.session));
    assert_eq!(footnotes(&desk).len(), 1);
    assert!(desk.darlings().is_empty());
}

#[test]
fn a_footnote_without_words_leaves_no_darling() {
    let mut desk = desk(&["uno due"]);
    let at = desk.at(0, 3);
    let _ = desk.session.insert_footnote(at).unwrap();
    let _ = desk.session.remove_footnote(at, day()).unwrap();
    assert_eq!(desk.texts(), ["uno due"]);
    assert!(desk.darlings().is_empty());
    assert!(desk.session.remove_footnote(at, day()).is_err());
}

#[test]
fn a_placeholder_follows_its_text_and_resolves_with_one_undo() {
    let mut desk = desk(&["prima parte seconda parte", "altro capitolo"]);
    let (id, _) = desk
        .session
        .insert_placeholder(desk.at(0, 12), "nome")
        .unwrap();
    let place = |session: &EditingSession| {
        let all = session.manuscript().placeholders();
        assert_eq!(all.len(), 1);
        assert_eq!((all[0].id, all[0].reminder.as_str()), (id, "nome"));
        all[0].at
    };
    // Typing before it, splitting, reordering and joining chapters.
    let start = desk.at(0, 0);
    edit(&mut desk.session, start, start, "La ");
    assert_eq!(place(&desk.session), desk.at(0, 15));
    let chapter = desk.chapters[0];
    run(
        &mut desk.session,
        StructuralRequest::Split { chapter, offset: 9 },
    );
    let second = desk.session.manifest().chapters[1].id;
    assert_eq!(place(&desk.session).chapter, second);
    run(
        &mut desk.session,
        StructuralRequest::Reorder {
            chapter: second,
            destination: 2,
        },
    );
    assert_eq!(place(&desk.session).chapter, second);
    desk.restart();
    let moved = place(&desk.session);
    assert_eq!(moved.chapter, second);

    // Cut and pasted into another chapter.
    let end = Position {
        offset: moved.offset + 4,
        ..moved
    };
    let passage = desk.session.passage(moved, end).unwrap();
    let caret = edit(&mut desk.session, moved, end, "");
    assert!(desk.session.manuscript().placeholders().is_empty());
    let target = desk.at(1, 5);
    let _ = desk
        .session
        .insert_passage(target, target, &passage, true)
        .unwrap();
    assert_eq!(place(&desk.session), target);
    // Pasting again cannot repeat the identity.
    let _ = desk
        .session
        .insert_passage(caret, caret, &passage, true)
        .unwrap();
    assert_eq!(desk.session.manuscript().placeholders().len(), 2);
    assert!(undo(&mut desk.session));

    let _ = desk.session.resolve_placeholder(id).unwrap();
    assert!(desk.session.manuscript().placeholders().is_empty());
    assert!(undo(&mut desk.session));
    assert_eq!(place(&desk.session), target);
    assert!(matches!(
        desk.session.resolve_placeholder(PlaceholderId::new()),
        Err(Error::InvalidLocation)
    ));
}

#[test]
fn a_copied_passage_gets_its_own_placeholders_and_replaces_the_selection() {
    let mut desk = desk(&["uno *due* tre"]);
    let (id, _) = desk
        .session
        .insert_placeholder(desk.at(0, 5), "nota")
        .unwrap();
    let passage = desk.session.passage(desk.at(0, 4), desk.at(0, 8)).unwrap();
    assert_eq!(passage.text(), "due");
    let (from, to) = (desk.at(0, 9), desk.at(0, 12));
    let _ = desk
        .session
        .insert_passage(from, to, &passage, false)
        .unwrap();
    assert_eq!(desk.texts(), ["uno d\u{FFFC}ue d\u{FFFC}ue"]);
    let all = desk.session.manuscript().placeholders();
    assert_eq!(all[0].id, id);
    assert_ne!(all[1].id, id);
    let markdown = crate::markdown::serialise_chapter(&desk.session.manuscript().chapters()[0]);
    assert_eq!(markdown.matches('*').count(), 4, "{markdown}");
    assert!(undo(&mut desk.session));
    assert_eq!(desk.texts(), ["uno d\u{FFFC}ue tre"]);
}

// Notes.

/// The whole text as it leaves Stesura, for MC-01: neither the reminder, nor its
/// identity, nor the scalar that stands for it on the page.
#[test]
fn a_placeholder_never_reaches_text_that_leaves_the_book() {
    let mut desk = desk(&["Uno due.\n\n***\n\nTre.", "Quattro."]);
    let (id, _) = desk.session.insert_placeholder(desk.at(0, 3), "").unwrap();
    let _ = desk.session.set_reminder(id, "chi parla?").unwrap();
    let _ = desk
        .session
        .insert_placeholder(desk.at(1, 8), "fine?")
        .unwrap();
    let end = desk.at(1, 9);
    let export = desk.session.passage(desk.at(0, 0), end).unwrap().text();
    assert_eq!(export, "Uno due.\n***\nTre.\nQuattro.");
}

#[test]
fn a_note_lives_while_it_has_text_and_types_into_the_one_history() {
    let mut desk = desk(&["testo", "due"]);
    let chapter = NoteTarget::Chapter(desk.chapters[1]);
    let mut id = None;
    for text in ["E", "El", "Eli", "Elis", "Elisa"] {
        id = desk.note(chapter, NoteRole::Page, id, text);
    }
    let start = desk.at(0, 0);
    edit(&mut desk.session, start, start, "x");
    let step = desk.session.undo().unwrap().unwrap();
    assert_eq!(step.note, None);
    // The five characters are one step, and it says where to show it.
    let step = desk.session.undo().unwrap().unwrap();
    let subject = NoteSubject {
        target: chapter,
        role: NoteRole::Page,
    };
    assert_eq!(
        step.note,
        Some(NotePlace {
            note: subject,
            offset: 0
        })
    );
    assert_eq!(step.caret, desk.at(1, 0));
    assert!(step.report.chapters.is_empty());
    assert!(desk.session.manuscript().items().notes().is_empty());
    let step = desk.session.redo().unwrap().unwrap();
    assert_eq!(step.note.unwrap().offset, 5);

    desk.restart();
    let notes = desk.session.manuscript().items().notes().to_vec();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].body.visible_text(), "Elisa");
    let file =
        book_path(desk.root.path(), desk.book).join(format!("notes/{}.md", notes[0].id.uuid()));
    assert!(file.exists());
    // Emptied, it is gone; Undo after the save brings it back.
    assert_eq!(
        desk.note(chapter, NoteRole::Page, Some(notes[0].id), ""),
        None
    );
    desk.session.flush_and_wait().unwrap();
    assert!(!file.exists());
    assert!(undo(&mut desk.session));
    desk.session.flush_and_wait().unwrap();
    assert!(file.exists());
}

#[test]
fn note_text_is_changed_only_where_it_differs() {
    let mut desk = desk(&["testo"]);
    let id = desk.note(NoteTarget::Book, NoteRole::Page, None, "aa bb aa");
    let slot = |id| NoteSlot {
        subject: NoteSubject {
            target: NoteTarget::Book,
            role: NoteRole::Page,
        },
        id,
    };
    for text in ["aa aa", "a", "aaa", "riga\n# due\n\n* tre", "riga"] {
        assert_eq!(desk.note(NoteTarget::Book, NoteRole::Page, id, text), id);
        desk.session.flush_and_wait().unwrap();
        let stored = desk.library.load(desk.book).unwrap();
        assert_eq!(stored.document().notes()[0].body.visible_text(), text);
        assert_eq!(
            desk.session.write_note(slot(id), text).unwrap(),
            NoteOutcome::Unchanged
        );
    }
    assert!(desk.session.write_note(slot(id), "a\u{FFFC}").is_err());
    assert!(desk
        .session
        .write_note(slot(Some(NoteId::new())), "a")
        .is_err());
}

#[test]
fn notes_follow_a_moved_and_a_joined_chapter() {
    let mut desk = desk(&["uno", "due", "tre"]);
    let [first, second, _] = desk.chapters[..] else {
        panic!()
    };
    for (chapter, role, text) in [
        (first, NoteRole::Page, "pagina uno"),
        (second, NoteRole::Page, "pagina due"),
        (second, NoteRole::Outline, "breve due"),
    ] {
        desk.note(NoteTarget::Chapter(chapter), role, None, text);
    }
    run(
        &mut desk.session,
        StructuralRequest::Reorder {
            chapter: second,
            destination: 0,
        },
    );
    let shown = |session: &EditingSession, chapter| -> Vec<String> {
        let live = session.manuscript();
        live.outline_note(chapter)
            .into_iter()
            .chain(live.page_notes(Some(chapter)))
            .map(|note| note.body.visible_text())
            .collect()
    };
    assert_eq!(shown(&desk.session, second), ["breve due", "pagina due"]);
    run(
        &mut desk.session,
        StructuralRequest::Reorder {
            chapter: second,
            destination: 1,
        },
    );
    run(
        &mut desk.session,
        StructuralRequest::Merge {
            retained: first,
            removed: second,
        },
    );
    assert_eq!(
        shown(&desk.session, first),
        ["breve due", "pagina uno\npagina due"]
    );
    assert!(undo(&mut desk.session));
    assert_eq!(shown(&desk.session, first), ["pagina uno"]);
    assert_eq!(shown(&desk.session, second), ["breve due", "pagina due"]);
    assert_eq!(desk.texts(), ["uno", "due", "tre"]);
}

// Darlings.

#[test]
fn a_passage_goes_to_the_darlings_and_back_with_its_formatting() {
    let mut desk = desk(&[FERRY]);
    let title = Some("Il traghetto".to_owned());
    let chapter = desk.chapters[0];
    run(
        &mut desk.session,
        StructuralRequest::Rename {
            chapter,
            title: title.clone(),
        },
    );
    // "partì *senza* di lei "
    let (from, to) = (desk.at(0, 13), desk.at(0, 32));
    let outcome = desk.session.cut_to_darlings(from, to, day()).unwrap();
    assert_eq!(caret_of(outcome), Some(from));
    assert_eq!(desk.texts(), ["Il traghetto nella nebbia."]);
    let darling = desk.session.manuscript().items().darlings()[0].clone();
    assert_eq!(darling.body.visible_text(), "partì senza di lei ");
    assert_eq!((darling.kind, darling.cut), (DarlingKind::Passage, day()));
    let origin = darling.origin.unwrap();
    assert_eq!((origin.chapter, origin.title), (chapter, title));
    assert_eq!(
        (origin.before.as_str(), origin.after.as_str()),
        ("Il traghetto ", "nella nebbia.")
    );

    desk.restart();
    // The text around the place changed since.
    let start = desk.at(0, 0);
    edit(&mut desk.session, start, start, "Quella sera ");
    let step = restored(desk.session.restore_darling(darling.id, None).unwrap());
    assert_eq!(step.place.range, 25..44);
    let source = crate::markdown::serialise_chapter(&desk.session.manuscript().chapters()[0]);
    assert_eq!(source, format!("Quella sera {FERRY}"));
    assert!(desk.darlings().is_empty());
    assert!(undo(&mut desk.session));
    assert_eq!(desk.darlings().len(), 1);
    assert_eq!(desk.texts(), ["Quella sera Il traghetto nella nebbia."]);
    assert!(matches!(
        desk.session.restore_darling(DarlingId::new(), None),
        Err(SessionError::Rejected(Error::InvalidLocation))
    ));
}

#[test]
fn a_darling_finds_its_place_after_a_split_and_a_merge() {
    let mut desk = desk(&[
        "Prima riga del capitolo.",
        "Attesa sul molo, poi la partenza verso il mare aperto.",
    ]);
    let (from, to) = (desk.at(1, 17), desk.at(1, 21));
    let _ = desk.session.cut_to_darlings(from, to, None).unwrap();
    let id = desk.first_darling();
    let [first, second] = desk.chapters[..] else {
        panic!()
    };
    run(
        &mut desk.session,
        StructuralRequest::Merge {
            retained: first,
            removed: second,
        },
    );
    restored(desk.session.restore_darling(id, None).unwrap());
    assert_eq!(
        desk.texts(),
        ["Prima riga del capitolo.\nAttesa sul molo, poi la partenza verso il mare aperto."]
    );
    // Undo the restore and the merge, then cut the chapter in two at the place.
    assert!(undo(&mut desk.session) && undo(&mut desk.session));
    run(
        &mut desk.session,
        StructuralRequest::Split {
            chapter: second,
            offset: 17,
        },
    );
    restored(desk.session.restore_darling(id, None).unwrap());
    assert_eq!(desk.texts()[1], "Attesa sul molo, poi ");
}

#[test]
fn an_uncertain_place_is_asked_for_and_never_guessed() {
    let mut desk = desk(&["sì no sì no", "fine"]);
    let (from, to) = (desk.at(0, 3), desk.at(0, 5));
    let _ = desk.session.cut_to_darlings(from, to, None).unwrap();
    let id = desk.first_darling();
    let (start, end) = (desk.at(0, 0), desk.at(0, 9));
    edit(&mut desk.session, start, end, "tutto riscritto");
    let before = desk.session.manuscript().clone();
    assert_eq!(
        desk.session.restore_darling(id, None).unwrap(),
        DarlingRestore::NeedsPlace
    );
    assert_eq!(desk.session.manuscript(), &before);
    let chosen = desk.at(1, 4);
    let step = restored(desk.session.restore_darling(id, Some(chosen)).unwrap());
    assert_eq!(step.caret, desk.at(1, 6));
    assert_eq!(desk.texts(), ["tutto riscritto", "fineno"]);
}

#[test]
fn a_cut_across_chapters_keeps_every_part_and_is_one_step() {
    let mut desk = desk(&["uno due", "in mezzo", "tre quattro"]);
    let (from, to) = (desk.at(0, 4), desk.at(2, 3));
    let _ = desk.session.cut_to_darlings(from, to, None).unwrap();
    assert_eq!(desk.texts(), ["uno ", "", " quattro"]);
    assert_eq!(desk.darlings(), ["due", "in mezzo", "tre"]);
    assert!(undo(&mut desk.session));
    assert_eq!(desk.texts(), ["uno due", "in mezzo", "tre quattro"]);
    assert!(desk.darlings().is_empty());
    // A selection without a word is not a cut.
    let (from, to) = (desk.at(0, 3), desk.at(0, 4));
    assert_eq!(
        desk.session.cut_to_darlings(from, to, None).unwrap(),
        EditOutcome::Unchanged
    );
    assert!(redo(&mut desk.session));
}

#[test]
fn a_deleted_chapter_waits_in_the_darlings_and_comes_back_whole() {
    let mut desk = desk(&["uno", FERRY, "tre", ""]);
    let chapter = desk.chapters[1];
    let title = Some("Il traghetto".to_owned());
    run(
        &mut desk.session,
        StructuralRequest::Rename {
            chapter,
            title: title.clone(),
        },
    );
    desk.note(
        NoteTarget::Chapter(chapter),
        NoteRole::Page,
        None,
        "ricordare la nebbia",
    );
    let step = desk
        .session
        .delete_to_darlings(chapter, day())
        .unwrap()
        .unwrap();
    assert_eq!(step.caret, desk.at(2, 0));
    assert_eq!(desk.texts(), ["uno", "tre", ""]);
    let darling = desk.session.manuscript().items().darlings()[0].clone();
    assert_eq!(darling.kind, DarlingKind::Chapter);
    // Undo and Redo of the deletion carry the Darling with them.
    assert!(undo(&mut desk.session));
    assert_eq!(
        desk.texts()[1],
        "Il traghetto partì senza di lei nella nebbia."
    );
    assert!(desk.darlings().is_empty());
    assert!(redo(&mut desk.session));
    assert_eq!(desk.darlings().len(), 1);

    // After a restart and another deletion, its old place is past the end.
    desk.restart();
    let (first, last) = (desk.chapters[0], desk.chapters[3]);
    // A chapter without text leaves no Darling.
    desk.session
        .delete_to_darlings(last, day())
        .unwrap()
        .unwrap();
    desk.session
        .delete_to_darlings(first, day())
        .unwrap()
        .unwrap();
    assert_eq!(desk.darlings().len(), 2);
    desk.session
        .restore_darling(darling.id, None)
        .map(restored)
        .unwrap();
    assert_eq!(
        desk.texts(),
        ["tre", "Il traghetto partì senza di lei nella nebbia."]
    );
    let entry = &desk.session.manifest().chapters[1];
    assert_eq!((entry.id, &entry.title), (chapter, &title));
    assert_eq!(desk.session.manuscript().page_notes(Some(chapter)).len(), 1);
    assert_eq!(desk.darlings(), ["uno"]);
    // And the restore is one step of the history too.
    assert!(undo(&mut desk.session));
    assert_eq!(desk.texts(), ["tre"]);
    assert_eq!(desk.darlings().len(), 2);
}

#[test]
fn a_deleted_chapter_without_its_archive_can_still_be_placed() {
    let mut desk = desk(&["uno", "due parole"]);
    let chapter = desk.chapters[1];
    desk.session
        .delete_to_darlings(chapter, None)
        .unwrap()
        .unwrap();
    let archive = book_path(desk.root.path(), desk.book).join(format!(".deleted-{chapter}.toml"));
    fs::remove_file(archive).unwrap();
    desk.restart();
    let id = desk.first_darling();
    assert_eq!(
        desk.session.restore_darling(id, None).unwrap(),
        DarlingRestore::NeedsPlace
    );
    assert_eq!(desk.darlings(), ["due parole"]);
    let end = desk.at(0, 3);
    restored(desk.session.restore_darling(id, Some(end)).unwrap());
    assert_eq!(desk.texts(), ["unodue parole"]);
}

#[test]
fn an_external_change_does_not_lose_notes_or_darlings() {
    for choice in [Reconcile::KeepMine, Reconcile::ReloadAndReapply] {
        let mut desk = desk(&["uno due", "altro"]);
        desk.note(NoteTarget::Book, NoteRole::Page, None, "promemoria");
        let (from, to) = (desk.at(0, 4), desk.at(0, 7));
        let _ = desk.session.cut_to_darlings(from, to, None).unwrap();
        let path = book_path(desk.root.path(), desk.book)
            .join(format!("manuscript/{}.md", desk.chapters[1]));
        fs::write(path, "cambiato fuori").unwrap();
        assert!(desk.session.flush_and_wait().is_err());
        desk.session.reconcile(choice).unwrap().unwrap();
        desk.restart();
        assert_eq!(desk.darlings(), ["due"], "{choice:?}");
        assert_eq!(desk.session.manuscript().items().notes().len(), 1);
        assert_eq!(desk.texts()[1], "cambiato fuori");
    }
}

// Interruption (MC-03).

/// Runs `operate` on a copy of the book that `prepare` leaves, failing it after
/// each of its durable steps in turn, and hands the book a new process recovers
/// to `check`, with whether the operation reported success.
fn interrupted_everywhere(
    prose: &[&str],
    prepare: impl Fn(&mut Desk),
    operate: impl Fn(&mut Desk) -> bool,
    check: impl Fn(&mut Desk, &OpenedBook, bool),
) {
    let mut step = 1;
    loop {
        let mut desk = desk(prose);
        prepare(&mut desk);
        desk.session.flush_and_wait().unwrap();
        fault::fail_at(step);
        let succeeded = operate(&mut desk);
        let reached = fault::points();
        fault::fail_at(usize::MAX);
        let library = Library::open(desk.root.path()).unwrap();
        library.recover_pending(desk.book).unwrap();
        let book = library.load(desk.book).unwrap();
        check(&mut desk, &book, succeeded);
        if reached < step {
            assert!(succeeded, "the run without a fault completes");
            assert!(step > 4, "the operation writes more than one file");
            return;
        }
        step += 1;
    }
}

/// Writes the text the session holds on this thread, where the fault is armed.
fn write_here(desk: &mut Desk) -> bool {
    let mut book = desk.library.load(desk.book).unwrap();
    let live = desk.session.manuscript();
    desk.library
        .flush_manuscript(&mut book, live, &HashSet::new())
        .is_ok()
}

fn words(book: &OpenedBook) -> (String, String) {
    let live = Manuscript::from_book(book).unwrap();
    let darlings: Vec<_> = live
        .items()
        .darlings()
        .iter()
        .map(|darling| darling.body.visible_text())
        .collect();
    (texts(&live).join("|"), darlings.join("|"))
}

#[test]
fn an_interrupted_cut_or_restore_never_loses_nor_doubles_the_passage() {
    let cut = |desk: &mut Desk| {
        let (from, to) = (desk.at(0, 4), desk.at(0, 7));
        let _ = desk.session.cut_to_darlings(from, to, day()).unwrap();
        write_here(desk)
    };
    interrupted_everywhere(
        &["uno due tre"],
        |_| {},
        cut,
        |_, book, _| {
            let state = words(book);
            let whole = ("uno due tre".to_owned(), String::new());
            let moved = ("uno  tre".to_owned(), "due".to_owned());
            assert!(state == whole || state == moved, "{state:?}");
        },
    );
    interrupted_everywhere(
        &["uno due tre"],
        |desk| {
            let (from, to) = (desk.at(0, 4), desk.at(0, 7));
            let _ = desk.session.cut_to_darlings(from, to, day()).unwrap();
        },
        |desk| {
            let id = desk.first_darling();
            restored(desk.session.restore_darling(id, None).unwrap());
            write_here(desk)
        },
        |_, book, _| {
            let state = words(book);
            let back = ("uno due tre".to_owned(), String::new());
            let archived = ("uno  tre".to_owned(), "due".to_owned());
            assert!(state == back || state == archived, "{state:?}");
        },
    );
}

#[test]
fn an_interrupted_note_and_placeholder_save_is_finished_or_absent() {
    interrupted_everywhere(
        &["uno due"],
        |_| {},
        |desk| {
            let at = desk.at(0, 3);
            let _ = desk.session.insert_placeholder(at, "nome").unwrap();
            let chapter = NoteTarget::Chapter(desk.chapters[0]);
            desk.note(chapter, NoteRole::Page, None, "da fare");
            desk.note(NoteTarget::Book, NoteRole::Page, None, "libro");
            write_here(desk)
        },
        |desk, book, _| {
            let live = Manuscript::from_book(book).unwrap();
            let state = (live.placeholders().len(), live.items().notes().len());
            assert!(state == (0, 0) || state == (1, 2), "{state:?}");
            if state.0 == 1 {
                assert_eq!(&live, desk.session.manuscript());
            }
        },
    );
}

#[test]
fn an_interrupted_chapter_deletion_or_return_keeps_the_text_readable() {
    let everywhere = |book: &OpenedBook| {
        let (text, darlings) = words(book);
        assert!(format!("{text}|{darlings}").contains("due parole"));
    };
    interrupted_everywhere(
        &["uno", "due parole"],
        |_| {},
        |desk| {
            let chapter = desk.chapters[1];
            desk.session.delete_to_darlings(chapter, day()).is_ok()
        },
        |_, book, succeeded| {
            everywhere(book);
            if succeeded {
                assert_eq!(words(book).0, "uno");
            }
        },
    );
    interrupted_everywhere(
        &["uno", "due parole"],
        |desk| {
            let chapter = desk.chapters[1];
            desk.session.delete_to_darlings(chapter, day()).unwrap();
        },
        |desk| {
            let id = desk.first_darling();
            desk.session.restore_darling(id, None).is_ok()
        },
        |desk, book, succeeded| {
            // Readable from the book itself, not only from the deletion archive.
            let (text, darlings) = words(book);
            assert!(text.contains("due parole") || darlings.contains("due parole"));
            if succeeded {
                assert_eq!(text, "uno|due parole");
                // The Darling leaves with the next save of the session.
                desk.session.flush_and_wait().unwrap();
                let saved = desk.library.load(desk.book).unwrap();
                assert_eq!(words(&saved), (text, String::new()));
            }
        },
    );
}

#[test]
fn typing_in_a_note_pauses_into_separate_steps() {
    let mut desk = desk(&["testo"]);
    let id = desk.note(NoteTarget::Book, NoteRole::Page, None, "a");
    desk.clock.advance(Duration::from_secs(2));
    desk.note(NoteTarget::Book, NoteRole::Page, id, "ab");
    assert!(undo(&mut desk.session));
    let notes = desk.session.manuscript().items().notes().to_vec();
    assert_eq!(notes[0].body.visible_text(), "a");
}
