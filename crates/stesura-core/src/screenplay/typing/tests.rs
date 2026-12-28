use super::*;

/// The line `text` with the caret where `|` is.
fn line(element: ScriptElement, text: &str) -> (ScriptElement, String, usize) {
    let caret = text.find('|').expect("the caret is marked");
    let caret = text[..caret].chars().count();
    (element, text.replace('|', ""), caret)
}

fn typed(line: &(ScriptElement, String, usize)) -> Typed<'_> {
    Typed {
        element: line.0,
        text: &line.1,
        caret: line.2,
    }
}

fn enter(element: ScriptElement, text: &str) -> Enter {
    Enter::in_line(typed(&line(element, text)), true)
}

fn split(own: ScriptElement, next: ScriptElement) -> Enter {
    Enter::Break {
        own,
        next,
        whole: false,
    }
}

#[test]
fn enter_goes_from_an_element_to_the_one_that_follows() {
    assert_eq!(enter(HEADING, "INT. A - DAY|"), split(HEADING, Action));
    assert_eq!(enter(Action, "He waits.|"), split(Action, Action));
    assert_eq!(enter(Character, "ELIO|"), split(Character, Dialogue));
    assert_eq!(enter(Dialogue, "Now.|"), split(Dialogue, Action));
    assert_eq!(enter(Transition, "CUT TO:|"), split(Transition, Action));
    assert_eq!(enter(Shot, "ANGLE ON THE DOOR|"), split(Shot, Action));
    let whole = Enter::Break {
        own: Parenthetical,
        next: Dialogue,
        whole: true,
    };
    assert_eq!(enter(Parenthetical, "(beat|)"), whole);
    assert_eq!(enter(Parenthetical, "(beat)|"), whole);
}

#[test]
fn enter_on_an_empty_line_asks_for_a_name_and_then_for_action() {
    assert_eq!(enter(Action, "|"), Enter::Become(Character));
    for element in [Character, Dialogue, Transition, HEADING, Shot] {
        assert_eq!(enter(element, "|"), Enter::Become(Action));
    }
    assert_eq!(enter(Parenthetical, "(|)"), Enter::Become(Action));
}

#[test]
fn a_line_in_capitals_is_a_name_unless_the_author_said_no() {
    assert_eq!(enter(Action, "ELIO|"), split(Character, Dialogue));
    assert_eq!(enter(Action, "ELIO (O.S.)|"), split(Character, Dialogue));
    assert_eq!(enter(Action, "BANG!|"), split(Action, Action));
    assert_eq!(enter(Action, "EL|IO"), split(Action, Action));
    let own = line(Action, "SILENCE|");
    assert_eq!(Enter::in_line(typed(&own), false), split(Action, Action));
}

#[test]
fn enter_inside_a_line_keeps_the_second_part_what_it_was() {
    assert_eq!(enter(Dialogue, "Now. |Go."), split(Dialogue, Dialogue));
    assert_eq!(enter(HEADING, "|INT. A"), split(Action, HEADING));
    assert_eq!(enter(PageBreak, "|"), split(PageBreak, Action));
}

#[test]
fn what_is_typed_says_what_the_line_is() {
    let of = |element, text: &str| inferred(typed(&line(element, text)));
    let heading = Some(Inferred::Element(HEADING));
    for text in ["INT.|", "int.|", "EXT |", "INT/EXT.|", "I/E |", "EST.|"] {
        assert_eq!(of(Action, text), heading, "{text}");
    }
    for text in ["int |", "INTO |", "INT. |", "INT. A|", "INT. A |", "Est |"] {
        assert_eq!(of(Action, text), None, "{text}");
    }
    let transition = Some(Inferred::Element(Transition));
    assert_eq!(of(Action, "SMASH CUT TO:|"), transition);
    assert_eq!(of(Action, "He goes to:|"), None);
    assert_eq!(of(Dialogue, "(|"), Some(Inferred::Remark));
    assert_eq!(of(Dialogue, "Now (|"), None);
    assert_eq!(of(Parenthetical, "(beat)|)"), Some(Inferred::Closed));
}

#[test]
fn tab_completes_a_heading_and_steps_through_the_elements_elsewhere() {
    let tab = |element, text: &str| Tab::in_line(typed(&line(element, text)), false);
    let back = |element, text: &str| Tab::in_line(typed(&line(element, text)), true);
    assert_eq!(tab(Action, "INT|"), Tab::Heading(". "));
    assert_eq!(tab(HEADING, "INT.|"), Tab::Heading(" "));
    assert_eq!(tab(HEADING, "INT. FERRY|"), Tab::Heading(" - "));
    assert_eq!(tab(HEADING, "INT. FERRY - DAY|"), Tab::Nothing);
    assert_eq!(tab(Action, "|"), Tab::Become(Character));
    assert_eq!(tab(Dialogue, "|"), Tab::Become(Transition));
    assert_eq!(tab(Shot, "|"), Tab::Become(HEADING));
    assert_eq!(back(Action, "|"), Tab::Become(HEADING));
    assert_eq!(back(HEADING, "|"), Tab::Become(Shot));
    let title = Title(crate::document::model::TitleField::Author);
    assert_eq!(tab(title, "E. Marini|"), Tab::Nothing);
}

#[test]
fn backspace_takes_a_guess_back() {
    let on =
        |element, text: &str, before| Backspace::in_line(typed(&line(element, text)), Some(before));
    assert_eq!(on(Dialogue, "|", Character), Some(Backspace::NoName));
    assert_eq!(on(Dialogue, "|", Dialogue), Some(Backspace::Become(Action)));
    assert_eq!(
        on(Parenthetical, "(|)", Character),
        Some(Backspace::Become(Dialogue))
    );
    assert_eq!(on(Character, "|", Action), Some(Backspace::Become(Action)));
    assert_eq!(on(Dialogue, "N|", Character), None);
    assert_eq!(on(Action, "|", Dialogue), None);
}

#[test]
fn a_name_keeps_the_capitals_of_its_own() {
    assert!(settled_capitals(Character, "marta"));
    assert!(settled_capitals(Character, "Signora Ferri"));
    assert!(!settled_capitals(Character, "McCOY"));
    assert!(settled_capitals(HEADING, "Int. ferry"));
    assert!(!settled_capitals(Action, "ferry"));
}
