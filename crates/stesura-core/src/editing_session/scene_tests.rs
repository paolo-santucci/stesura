//! The scenes of a screenplay as cards of its outline (SCR-05, ROW-06).

use super::arrange::{Card, CardPlace};
use super::outline::SketchOf;
use super::*;
use crate::fountain;
use crate::manuscript::{OutlineChapter, SectionPlace};

const TEXT: &str = "Title: Low Tide\n\nEXT. HARBOUR - DAY\n\nBoats.\n\nELIO (O.S.)\nWe are late.\n\n\
    MARTA\nGo.\n\nELIO (CONT'D)\nNow.\n\nINT. FERRY - NIGHT\n\nDark. **Cold.**\n\nEXT. SEA - DAWN\n\nLight.\n";

struct Rig {
    _root: tempfile::TempDir,
    library: Library,
    book: Uuid,
    session: EditingSession,
}

fn rig() -> Rig {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let body = fountain::parse(TEXT);
    let book = library
        .create_screenplay(&body, "Low Tide", None, "en")
        .unwrap();
    let session = EditingSession::open(library.clone(), book).unwrap();
    Rig {
        _root: root,
        library,
        book,
        session,
    }
}

impl Rig {
    fn outline(&self) -> OutlineChapter {
        self.session.manuscript().outline().remove(0)
    }

    fn headings(&self) -> Vec<String> {
        let scenes = self.outline().sections.into_iter();
        scenes
            .map(|section| section.scene.unwrap().heading)
            .collect()
    }

    fn place(&self, index: usize) -> SectionPlace {
        SectionPlace {
            chapter: self.outline().id,
            index,
        }
    }

    fn source(&self) -> String {
        let chapter = &self.session.manuscript().chapters()[0];
        fountain::write(chapter.body(), fountain::Identities::Apart)
    }
}

#[test]
fn the_outline_lists_the_scenes_and_never_the_title_page() {
    let rig = rig();
    let outline = rig.outline();
    assert_eq!(
        rig.headings(),
        [
            "EXT. HARBOUR - DAY",
            "INT. FERRY - NIGHT",
            "EXT. SEA - DAWN"
        ]
    );
    let first = &outline.sections[0];
    assert_eq!((first.ordinal, first.place.index), (0, 1));
    assert_eq!(first.scene.as_ref().unwrap().cast, ["ELIO", "MARTA"]);
    assert!(first.opening.starts_with("Boats."), "{}", first.opening);
    let text: Vec<char> = rig.session.manuscript().chapters()[0]
        .body()
        .visible_text()
        .chars()
        .collect();
    let at: String = text[first.start..first.start + 4].iter().collect();
    assert_eq!(at, "EXT.");
    // The heading belongs to its scene, and the title page to none.
    assert_eq!(outline.section_at(0), None);
    assert_eq!(outline.section_at(first.start).unwrap().place, first.place);
    let second = &outline.sections[1];
    assert_eq!(
        outline.section_at(second.start - 1).unwrap().place,
        first.place
    );
    assert_eq!(
        outline.section_at(second.start).unwrap().place,
        second.place
    );
}

#[test]
fn a_scene_moves_with_its_lines_its_note_and_its_identity() {
    let mut rig = rig();
    let (first, last) = (rig.place(1), rig.place(3));
    rig.session
        .write_sketch(SketchOf::Section(first), "They wait.")
        .unwrap();
    let id = rig.outline().sections[0].id;
    assert!(id.is_some());
    let before = rig.source();
    let _ = rig.session.move_section(first, last).unwrap();
    assert_eq!(
        rig.headings(),
        [
            "INT. FERRY - NIGHT",
            "EXT. SEA - DAWN",
            "EXT. HARBOUR - DAY"
        ]
    );
    let moved = &rig.outline().sections[2];
    assert_eq!((moved.id, moved.sketch.as_str()), (id, "They wait."));
    assert!(rig.source().contains("**Cold.**"));
    rig.session.undo().unwrap();
    assert_eq!(rig.source(), before);
    rig.session.redo().unwrap();
    rig.session.flush_and_wait().unwrap();
    let again = EditingSession::open(rig.library.clone(), rig.book).unwrap();
    let outline = again.manuscript().outline().remove(0);
    assert_eq!(outline.sections[2].id, id);
    assert_eq!(outline.sections[2].sketch, "They wait.");
}

#[test]
fn a_new_scene_is_an_empty_heading() {
    let mut rig = rig();
    let end = rig.place(rig.outline().parts);
    let _ = rig.session.insert_section(end).unwrap();
    let _ = rig.session.insert_section(rig.place(1)).unwrap();
    assert_eq!(
        rig.headings(),
        [
            "",
            "EXT. HARBOUR - DAY",
            "INT. FERRY - NIGHT",
            "EXT. SEA - DAWN",
            ""
        ]
    );
    let refused = rig.session.insert_section(rig.place(0));
    assert!(matches!(refused, Err(Error::InvalidStructuralEdit)));
    rig.session.flush_and_wait().unwrap();
    let again = EditingSession::open(rig.library.clone(), rig.book).unwrap();
    assert_eq!(again.manuscript().outline()[0].sections.len(), 5);
}

#[test]
fn a_screenplay_without_a_scene_gets_its_first() {
    let mut rig = rig();
    let scenes: Vec<Card> = (1..4)
        .map(|index| Card::Section(rig.place(index)))
        .collect();
    rig.session.delete_cards(&scenes, None).unwrap();
    assert_eq!(rig.source(), "Title: Low Tide\n");
    assert!(rig.outline().sections.is_empty());
    let _ = rig.session.insert_section(rig.place(1)).unwrap();
    assert_eq!(rig.headings(), [""]);
    // The words of the scenes wait in the Darlings, elements and all.
    let darlings = rig.session.manuscript().items().darlings().to_vec();
    assert_eq!(darlings.len(), 3);
    let end = rig.session.manuscript().chapters()[0]
        .body()
        .offsets()
        .len();
    let place = Position {
        chapter: rig.outline().id,
        offset: end,
    };
    rig.session
        .restore_darling(darlings[0].id, Some(place))
        .unwrap();
    assert!(
        rig.source()
            .contains("EXT. HARBOUR - DAY\n\nBoats.\n\nELIO (O.S.)\nWe are late."),
        "{}",
        rig.source()
    );
}

#[test]
fn a_scene_set_aside_comes_back_as_it_was() {
    let mut rig = rig();
    let scene = Card::Section(rig.place(2));
    let known = {
        rig.session
            .write_sketch(SketchOf::Section(rig.place(2)), "Cold.")
            .unwrap();
        rig.outline().sections[1].id
    };
    let before = rig.source();
    rig.session
        .move_cards(&[scene], CardPlace::Loose(0))
        .unwrap();
    assert_eq!(rig.headings().len(), 2);
    rig.session.flush_and_wait().unwrap();
    let again = EditingSession::open(rig.library.clone(), rig.book).unwrap();
    let loose = again.manuscript().items().loose()[0].clone();
    assert!(
        loose.reading_text().contains("INT. FERRY"),
        "{}",
        loose.reading_text()
    );
    rig.session = again;
    let back = CardPlace::Section(rig.place(2));
    rig.session
        .move_cards(&[Card::Loose(loose.id)], back)
        .unwrap();
    assert_eq!(rig.source(), before);
    assert_eq!(rig.outline().sections[1].id, known);
    assert_eq!(rig.outline().sections[1].sketch, "Cold.");
}

#[test]
fn a_scene_never_becomes_a_chapter() {
    let mut rig = rig();
    let place = rig.place(2);
    let above = place.chapter;
    let refused = |result: std::result::Result<_, SessionError>| {
        matches!(
            result,
            Err(SessionError::Rejected(Error::InvalidStructuralEdit))
        )
    };
    assert!(refused(rig.session.section_to_chapter(place).map(|_| ())));
    assert!(refused(
        rig.session.section_to_own_chapter(place, above).map(|_| ())
    ));
    let moved = rig
        .session
        .move_cards(&[Card::Section(place)], CardPlace::Chapter(0));
    assert!(refused(moved.map(|_| ())));
    let title = rig.session.move_section(rig.place(0), rig.place(2));
    assert!(matches!(title, Err(Error::InvalidStructuralEdit)));
    assert!(!rig.session.requires_reopen());
}

#[test]
fn a_card_writes_the_heading_of_its_scene() {
    let mut rig = rig();
    let (before, known) = (rig.source(), rig.outline().sections[1].id);
    let place = rig.outline().sections[1].place;
    let _ = rig
        .session
        .write_scene_heading(place, " int.  ferry, deck\n- night ")
        .unwrap();
    assert_eq!(rig.headings()[1], "INT. FERRY, DECK - NIGHT");
    assert_eq!(rig.outline().sections[1].id, known);
    rig.session.undo().unwrap();
    assert_eq!(rig.source(), before);
    let same = rig
        .session
        .write_scene_heading(place, "INT. FERRY - NIGHT")
        .unwrap();
    assert!(matches!(same, EditOutcome::Unchanged));
    let title = rig
        .session
        .write_scene_heading(rig.place(0), "INT. A - DAY");
    assert!(matches!(title, Err(Error::InvalidLocation)));
}

#[test]
fn a_scene_without_the_usual_words_stays_a_scene() {
    let mut rig = rig();
    let place = rig.outline().sections[0].place;
    for heading in ["", "THE HARBOUR"] {
        let _ = rig.session.write_scene_heading(place, heading).unwrap();
        assert_eq!(rig.headings()[0], heading);
        assert_eq!(rig.headings().len(), 3);
    }
    assert!(rig.source().contains("\n.THE HARBOUR\n"));
}
