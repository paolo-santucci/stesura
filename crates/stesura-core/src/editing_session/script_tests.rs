use super::*;
use crate::document::model::{ScriptElement, SectionMark, TitleField};
use crate::fountain;
use ScriptElement::{Action, Character, Dialogue, PageBreak, Parenthetical};

const HEADING: ScriptElement = ScriptElement::SceneHeading(SectionMark::Unmarked);

struct Rig {
    _root: tempfile::TempDir,
    session: EditingSession,
    caret: Position,
}

/// A screenplay with the caret at its end.
fn rig(source: &str) -> Rig {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let body = fountain::parse(source);
    let book = library
        .create_screenplay(&body, "Low Tide", None, "en")
        .unwrap();
    let session = EditingSession::open(library, book).unwrap();
    let page = &session.manuscript().chapters()[0];
    let caret = Position {
        chapter: page.id(),
        offset: page.body().visible_text().chars().count(),
    };
    Rig {
        _root: root,
        session,
        caret,
    }
}

impl Rig {
    fn took(&mut self, outcome: Result<EditOutcome>) -> bool {
        match outcome.unwrap() {
            EditOutcome::Applied { caret, report } => {
                self.caret = caret;
                assert!(!report.chapters.is_empty());
                true
            }
            _ => false,
        }
    }

    /// Types as the page does: each character, and then what it means.
    fn write(&mut self, text: &str) {
        for c in text.chars() {
            let caret = self.caret;
            if c == '\n' {
                let entered = self.session.script_enter(caret);
                assert!(self.took(entered), "Enter always does something");
                continue;
            }
            let typed = self.session.replace(TextEdit {
                start: caret,
                end: caret,
                text: &c.to_string(),
                source: EditSource::Typing,
            });
            self.took(typed);
            let meant = self.session.script_typed(self.caret);
            self.took(meant);
        }
    }

    fn undo(&mut self) {
        let step = self.session.undo().unwrap().unwrap();
        self.caret = step.caret;
    }

    fn element(&self) -> ScriptElement {
        self.session.script_element(self.caret).unwrap().bare()
    }

    fn source(&self) -> String {
        let page = &self.session.manuscript().chapters()[0];
        // Every step leaves a text that its file gives back.
        let source = fountain::write(page.body(), fountain::Identities::Apart);
        let read = fountain::parse(&source);
        assert_eq!(fountain::write(&read, fountain::Identities::Apart), source);
        source
    }
}

#[test]
fn a_scene_is_written_with_the_keyboard_alone() {
    let mut rig = rig("");
    rig.write("INT. Ferry - night\nMARTA waits.\nELIO\n(quiet\nYou missed it.\nThe light turns.\n");
    assert_eq!(rig.element(), Action);
    rig.write("\n");
    assert_eq!(rig.element(), Character);
    assert_eq!(
        rig.source(),
        "INT. FERRY - NIGHT\n\nMARTA waits.\n\nELIO\n(quiet)\nYou missed it.\n\nThe light turns.\n\n@\n"
    );
}

#[test]
fn undo_takes_back_a_guess_and_the_author_is_believed() {
    let mut rig = rig("");
    rig.write("SILENCE\n");
    assert_eq!(rig.element(), Dialogue);
    rig.undo();
    assert_eq!((rig.element(), rig.caret.offset), (Action, 7));
    rig.write("\n");
    assert_eq!(rig.element(), Action);
    assert_eq!(rig.session.manuscript().project().text, "SILENCE\n");
}

#[test]
fn backspace_on_the_empty_speech_says_that_it_was_no_name() {
    let mut rig = rig("");
    rig.write("BANG\n");
    let taken = rig.session.script_backspace(rig.caret);
    assert!(rig.took(taken));
    assert_eq!((rig.element(), rig.caret.offset), (Action, 4));
    rig.write("\n");
    assert_eq!(rig.element(), Action, "the same line is not a name again");
    let nothing = rig.session.script_backspace(rig.caret);
    assert!(!rig.took(nothing), "the key deletes");
}

#[test]
fn undo_after_a_heading_leaves_action_and_typing_goes_on() {
    let mut rig = rig("");
    rig.write("INT.");
    assert_eq!(rig.element(), HEADING);
    rig.undo();
    assert_eq!(rig.element(), Action);
    rig.write(" is a word");
    assert_eq!(rig.element(), Action);
}

#[test]
fn the_grey_name_is_text_only_when_it_is_accepted() {
    let mut rig = rig("INT. A - DAY\n\nELIO\nYes.\n\nMARTA\nNo.\n\nLights.\n");
    rig.write("\n\n");
    let source = rig.source();
    let found = rig.session.script_suggestion(rig.caret).unwrap();
    assert_eq!(found.rest, "ELIO");
    assert_eq!(rig.source(), source);
    let accepted = rig.session.accept_script_suggestion(rig.caret);
    assert!(rig.took(accepted));
    rig.write("\nAgain.");
    assert!(rig.source().ends_with("ELIO\nAgain.\n"));
    rig.write("\n\nmar");
    let accepted = rig.session.accept_script_suggestion(rig.caret);
    assert!(rig.took(accepted));
    assert!(rig.source().contains("MARTA\n"), "{}", rig.source());
}

#[test]
fn tab_goes_on_in_a_heading_and_changes_a_line_elsewhere() {
    let mut rig = rig("");
    rig.write("INT");
    for expected in ["INT. ", "INT. SEA - "] {
        let tabbed = rig.session.script_tab(rig.caret, false);
        assert!(rig.took(tabbed));
        assert_eq!(rig.session.manuscript().project().text, expected);
        assert_eq!(rig.element(), HEADING);
        if expected == "INT. " {
            rig.write("SEA");
        }
    }
    rig.write("DAY\n");
    let tabbed = rig.session.script_tab(rig.caret, false);
    assert!(rig.took(tabbed));
    assert_eq!(rig.element(), Character);
    let tabbed = rig.session.script_tab(rig.caret, true);
    assert!(rig.took(tabbed));
    assert_eq!(rig.element(), Action);
}

#[test]
fn an_element_is_chosen_for_every_line_of_a_selection() {
    let mut rig = rig("Title: A\n\nINT. A - DAY\n\nquiet\n\nLights.\n");
    let quiet = rig
        .session
        .manuscript()
        .project()
        .text
        .find("quiet")
        .unwrap();
    let range = quiet..quiet;
    let caret = Position {
        offset: quiet + 2,
        ..rig.caret
    };
    let chosen = rig
        .session
        .set_script_element(range.clone(), caret, Parenthetical);
    assert!(rig.took(chosen));
    assert_eq!(rig.caret.offset, quiet + 3);
    assert!(rig.source().contains("(quiet)"));
    let chosen = rig.session.set_script_element(range, rig.caret, Dialogue);
    assert!(rig.took(chosen));
    assert_eq!(rig.caret.offset, quiet + 2);
    assert!(!rig.source().contains("(quiet)"));
    // The title page is not made of these elements.
    let chosen = rig.session.set_script_element(0..quiet, caret, Action);
    assert!(!rig.took(chosen));
}

#[test]
fn a_heading_keeps_its_scene_when_it_is_chosen_again() {
    let mut rig = rig("INT. A - DAY\n\nLights.\n");
    let before = rig.session.manuscript().clone();
    let end = rig.caret.offset;
    let chosen = rig.session.set_script_element(0..end, rig.caret, HEADING);
    assert!(rig.took(chosen));
    let sections = |book: &Manuscript| -> Vec<_> { book.chapters()[0].body().sections().collect() };
    let (old, new) = (sections(&before), sections(rig.session.manuscript()));
    assert_eq!(old[1], new[1]);
    assert_eq!(new.len(), old.len() + 1);
}

#[test]
fn a_page_break_stands_between_two_lines_and_goes_away() {
    let mut rig = rig("INT. A - DAY\n\nLights.\n\nDark.\n");
    let text = rig.session.manuscript().project().text;
    let at = |offset| Position {
        offset,
        ..rig.caret
    };
    let dark = at(text.find("Dark").unwrap());
    let broken = rig.session.insert_page_break(dark);
    assert!(rig.took(broken));
    assert_eq!(rig.element(), Action);
    assert_eq!(rig.source(), "INT. A - DAY\n\nLights.\n\n===\n\nDark.\n");
    let again = rig.session.insert_page_break(rig.caret);
    assert!(!rig.took(again));
    let removed = rig.session.replace(TextEdit {
        start: Position {
            offset: rig.caret.offset - 1,
            ..rig.caret
        },
        end: rig.caret,
        text: "",
        source: EditSource::Typing,
    });
    assert!(rig.took(removed));
    assert_eq!(rig.source(), "INT. A - DAY\n\nLights.\n\nDark.\n");
    rig.undo();
    rig.undo();
    // At the end of the screenplay the caret goes to a line of the new page.
    rig.caret.offset = text.chars().count();
    let broken = rig.session.insert_page_break(rig.caret);
    assert!(rig.took(broken));
    assert_eq!(rig.element(), Action);
    rig.caret.offset -= 1;
    assert_eq!(rig.element(), PageBreak);
}

#[test]
fn the_title_page_gets_the_lines_it_lacks() {
    let mut rig = rig("Title: Low Tide\nDraft date: One\n\nINT. A - DAY\n");
    let chapter = rig.caret.chapter;
    let opened = rig.session.open_title_page(chapter);
    assert!(rig.took(opened));
    let elements: Vec<_> = rig.session.manuscript().chapters()[0]
        .body()
        .blocks()
        .iter()
        .filter_map(|block| block.element())
        .collect();
    use crate::document::model::TitleField::{Author, Contact, Credit, Draft, Title};
    let title = [Title, Credit, Author, Contact, Draft].map(ScriptElement::Title);
    assert_eq!(elements[..5], title);
    let again = rig.session.open_title_page(chapter);
    assert!(!rig.took(again));
}

#[test]
fn a_book_of_prose_has_no_such_keys() {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let book = library.create("Tide", "en").unwrap().manifest.book.id;
    let mut session = EditingSession::open(library, book).unwrap();
    let caret = Position {
        chapter: session.manuscript().chapters()[0].id(),
        offset: 0,
    };
    assert_eq!(session.script_element(caret), None);
    assert_eq!(session.script_enter(caret).unwrap(), EditOutcome::Unchanged);
    assert_eq!(
        session.script_tab(caret, false).unwrap(),
        EditOutcome::Unchanged
    );
}

/// The lines of the screenplay, each with its element.
fn all_lines(rig: &Rig) -> Vec<(ScriptElement, String)> {
    let page = &rig.session.manuscript().chapters()[0];
    let printed = crate::screenplay::printed::printed(page.body());
    let line =
        |own: &crate::screenplay::printed::PrintedParagraph| (own.element.bare(), own.text());
    printed.iter().map(line).collect()
}

#[test]
fn a_pasted_screenplay_is_sorted_into_its_elements_in_one_step() {
    let mut rig = rig("INT. OFFICE - DAY\n\nElio waits.\n");
    let before = all_lines(&rig);
    let caret = rig.caret;
    let text = "\n\nEXT. QUAY - NIGHT\n\nThe *lamp* turns.\n\nMARTA\n(low)\nCome.\n";
    let pasted = rig.session.paste_script(caret, caret, text, Pasting::PLAIN);
    let pasted = pasted.map(|own| own.expect("it is a screenplay"));
    assert!(rig.took(pasted));
    let line = |element, text: &str| (element, text.to_owned());
    let added = [
        line(HEADING, "EXT. QUAY - NIGHT"),
        line(Action, "The lamp turns."),
        line(Character, "MARTA"),
        line(Parenthetical, "(low)"),
        line(Dialogue, "Come."),
    ];
    let after = all_lines(&rig);
    assert!(after.ends_with(&added), "{after:?}");
    rig.undo();
    assert_eq!(all_lines(&rig), before);
}

#[test]
fn a_whole_screenplay_takes_the_place_of_an_empty_one_and_nothing_else() {
    let source = "Title: Low Tide\nCredit: Written by\n\nEXT. QUAY - DAY\n\nRain.\n";
    let mut empty = rig("Credit: Written by\n\n");
    let caret = empty.caret;
    let pasted = empty
        .session
        .paste_script(caret, caret, source, Pasting::PLAIN);
    assert!(empty.took(pasted.map(Option::unwrap)));
    let title = ScriptElement::Title;
    let line = |element, text: &str| (element, text.to_owned());
    assert_eq!(
        all_lines(&empty),
        [
            line(title(TitleField::Title), "Low Tide"),
            line(title(TitleField::Credit), "Written by"),
            line(HEADING, "EXT. QUAY - DAY"),
            line(Action, "Rain."),
        ]
    );
    // In one that has words, the title page would be a second one.
    let caret = empty.caret;
    let pasted = empty
        .session
        .paste_script(caret, caret, source, Pasting::PLAIN);
    assert!(empty.took(pasted.map(Option::unwrap)));
    let titles = all_lines(&empty);
    assert_eq!(titles.iter().filter(|own| own.0.is_title()).count(), 2);
    assert!(titles.contains(&line(Action, "Written by")), "{titles:?}");
}

#[test]
fn one_pasted_line_is_only_text() {
    let mut rig = rig("INT. OFFICE - DAY\n\nElio waits.\n");
    let caret = rig.caret;
    let pasted = rig
        .session
        .paste_script(caret, caret, "MARTA\n", Pasting::PLAIN);
    assert_eq!(pasted.unwrap(), None);
}
