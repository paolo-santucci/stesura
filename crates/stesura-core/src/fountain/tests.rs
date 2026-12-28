use super::*;
use crate::document::model::{
    Block, Body, ChapterDocument, Inline, LineEnding, Mark, Paragraph, ParagraphStyle,
    PlaceholderId, ScriptElement, SectionId, SectionMark, TitleField, UnknownBlock, UnknownInline,
};
use crate::document::script::{content_of, Leaf, LeafMarks};
use crate::testing::{mutate_delete, mutate_insert, mutate_swap, random_string, XorShift64};
use uuid::Uuid;

use ScriptElement as E;

const HEADING: E = E::SceneHeading(SectionMark::Unmarked);

fn elements(source: &str) -> Vec<(E, String)> {
    let body = parse(source);
    let of = |block: &Block| match block {
        Block::Paragraph(paragraph) => {
            let one = Body::new(
                SectionMark::Unmarked,
                vec![block.clone()],
                LineEnding::Newline,
            );
            (
                paragraph.element().unwrap().bare(),
                one.unwrap().visible_text(),
            )
        }
        other => panic!("{other:?}"),
    };
    body.blocks().iter().map(of).collect()
}

fn owned(expected: &[(E, &str)]) -> Vec<(E, String)> {
    let one = |(element, text): &(E, &str)| (*element, (*text).to_owned());
    expected.iter().map(one).collect()
}

const PIER: &str = "\
Title:
\t_**THE LAST FERRY**_
Credit: Written by
Author: Anna Verdi
Contact:
\tAnna Verdi
\tanna@example.org
Draft date: Second draft

EXT. PIER - DAY

Elio waits. The ferry is late.

MARTA (O.S.)
(quietly)
You came back.
  
I knew it.

ELIO
I never left.

CUT TO:

INT. FERRY, DECK - NIGHT

ANGLE ON THE BELL [[element: shot]]

!BANG.
";

#[test]
fn a_screenplay_is_read_element_by_element_and_written_back() {
    use TitleField as T;
    let expected = owned(&[
        (E::Title(T::Title), "THE LAST FERRY"),
        (E::Title(T::Credit), "Written by"),
        (E::Title(T::Author), "Anna Verdi"),
        (E::Title(T::Contact), "Anna Verdi"),
        (E::Title(T::Contact), "anna@example.org"),
        (E::Title(T::Draft), "Second draft"),
        (HEADING, "EXT. PIER - DAY"),
        (E::Action, "Elio waits. The ferry is late."),
        (E::Character, "MARTA (O.S.)"),
        (E::Parenthetical, "(quietly)"),
        (E::Dialogue, "You came back."),
        (E::Dialogue, ""),
        (E::Dialogue, "I knew it."),
        (E::Character, "ELIO"),
        (E::Dialogue, "I never left."),
        (E::Transition, "CUT TO:"),
        (HEADING, "INT. FERRY, DECK - NIGHT"),
        (E::Shot, "ANGLE ON THE BELL"),
        (E::Action, "BANG."),
    ]);
    assert_eq!(elements(PIER), expected);
    let written = write(&parse(PIER), Identities::Apart);
    assert_eq!(written, PIER.replacen("Title:\n\t", "Title: ", 1));
}

#[test]
fn the_shape_of_a_line_says_what_it_is() {
    for (source, expected) in [
        (
            "int./ext. car - day\n",
            vec![(HEADING, "int./ext. car - day")],
        ),
        ("I/E CAR\n", vec![(HEADING, "I/E CAR")]),
        ("INTERIOR\n", vec![(E::Action, "INTERIOR")]),
        (".SNIPER SCOPE\n", vec![(HEADING, "SNIPER SCOPE")]),
        ("...and then\n", vec![(E::Action, "...and then")]),
        ("BANG\n", vec![(E::Action, "BANG")]),
        (
            "BANG\nBOOM\n",
            vec![(E::Character, "BANG"), (E::Dialogue, "BOOM")],
        ),
        (
            "!BANG\nBOOM\n",
            vec![(E::Action, "BANG"), (E::ActionLine, "BOOM")],
        ),
        (
            "@McCLANE\nYippee\n",
            vec![(E::Character, "McCLANE"), (E::Dialogue, "Yippee")],
        ),
        (
            "ELENA (cont'd)\nHi\n",
            vec![(E::Character, "ELENA (cont'd)"), (E::Dialogue, "Hi")],
        ),
        ("DISSOLVE TO:\n", vec![(E::Transition, "DISSOLVE TO:")]),
        (
            "> Burn to white.\n",
            vec![(E::Transition, "Burn to white.")],
        ),
        ("> THE END <\n", vec![(E::Centered, "THE END")]),
        (
            "a\n\n===\n\nb\n",
            vec![(E::Action, "a"), (E::PageBreak, ""), (E::Action, "b")],
        ),
        (
            "FADE IN:\n\na\n",
            vec![(E::Action, "FADE IN:"), (E::Action, "a")],
        ),
        ("a\n\n\nb\n", vec![(E::Action, "a"), (E::Action, "b")]),
        (
            "a\n\n\n\nb\n",
            vec![(E::Action, "a"), (E::Action, ""), (E::Action, "b")],
        ),
        ("", vec![(E::Action, "")]),
        (
            "\u{FEFF}INT. A\r\n\r\nb\r\n",
            vec![(HEADING, "INT. A"), (E::Action, "b")],
        ),
    ] {
        assert_eq!(elements(source), owned(&expected), "{source:?}");
    }
}

#[test]
fn emphasis_can_close_where_another_opens() {
    for source in [
        "**a***b*\n",
        "*a***b**\n",
        "***a**b*\n",
        "**a*b***\n",
        "_**a**_ and *b*\n",
        "a \\* b \\_ c\n",
    ] {
        assert_eq!(write(&parse(source), Identities::Apart), source);
    }
    let bold = Inline::Marked(Mark::Strong, vec![Inline::Text("a".to_owned())]);
    let body = parse("**a** * b\n");
    let Block::Paragraph(paragraph) = &body.blocks()[0] else {
        panic!("a paragraph");
    };
    let plain = Inline::Text(" * b".to_owned());
    assert_eq!(paragraph.content(), [bold, plain]);
}

#[test]
fn what_a_screenplay_of_stesura_has_not_is_kept() {
    for source in [
        "# Act one\n\n= Elio meets Marta.\n\na\n",
        "/* cut\n\nEXT. SEA\n*/\n\na\n",
        "a /* why? */ b\n",
        "[[a note\nover two lines]]\n\na\n",
        "Title: A\nRevision: 3\nFont: Courier\n\na\n",
    ] {
        assert_eq!(write(&parse(source), Identities::Apart), source);
    }
}

#[test]
fn a_note_is_a_placeholder_and_its_identity_can_be_in_the_text() {
    let id = PlaceholderId::from_uuid(Uuid::from_u128(7));
    let scene = SectionId::from_uuid(Uuid::from_u128(8));
    let source = format!(
        "INT. A [[#{}]]\n\nHe says [[#{} the joke]] now.\n",
        scene.uuid(),
        id.uuid()
    );
    let body = parse(&source);
    let sections: Vec<SectionMark> = body.sections().collect();
    let expected = [SectionMark::Unmarked, SectionMark::Marked(scene)];
    assert_eq!(sections, expected);
    assert_eq!(write(&body, Identities::InText), source);
    let apart = write(&body, Identities::Apart);
    assert_eq!(apart, "INT. A\n\nHe says [[the joke]] now.\n");
    let restored = index::applied(&parse(&apart), &index::source(&body).unwrap());
    assert_eq!(restored, Some(body));
}

#[test]
fn identities_follow_their_scenes_in_a_text_another_application_changed() {
    let id = |n| format!("[[#{}]]", Uuid::from_u128(n));
    let source = format!(
        "INT. A {}\n\nINT. B {}\n\nINT. A {}\n\nINT. C {}\n",
        id(1),
        id(2),
        id(3),
        id(4)
    );
    let kept = index::source(&parse(&source)).unwrap();
    let ids = |text: &str| -> Vec<Option<u128>> {
        let body = index::applied(&parse(text), &kept).unwrap();
        let of = |mark| match mark {
            SectionMark::Marked(id) => Some(SectionId::uuid(id).as_u128()),
            SectionMark::Unmarked => None,
        };
        body.sections().skip(1).map(of).collect()
    };
    let all = |numbers: &[u128]| numbers.iter().map(|n| Some(*n)).collect::<Vec<_>>();
    // Moved, renamed, taken away, added.
    assert_eq!(
        ids("INT. C\n\nINT. A\n\nINT. B\n\nINT. A\n"),
        all(&[4, 1, 2, 3])
    );
    assert_eq!(
        ids("INT. A\n\nINT. Z\n\nINT. A\n\nINT. C\n"),
        all(&[1, 2, 3, 4])
    );
    assert_eq!(ids("INT. A\n\nINT. A\n\nINT. C\n"), all(&[1, 3, 4]));
    let added = [Some(1), None, Some(2), Some(3), Some(4)];
    assert_eq!(
        ids("INT. A\n\nINT. Z\n\nINT. B\n\nINT. A\n\nINT. C\n"),
        added
    );
    assert_eq!(index::applied(&parse("a"), "nonsense"), None);
}

/// A random line of characters that Fountain has a meaning for, with random marks.
fn random_content(rng: &mut XorShift64, words: &[&str]) -> Vec<Inline> {
    let mut leaves = Vec::new();
    let mut marks = LeafMarks::default();
    for _ in 0..rng.below(5) {
        match rng.below(8) {
            0 => marks.strong ^= true,
            1 => marks.emphasis ^= true,
            2 => marks.underline ^= true,
            3 => {
                let id = PlaceholderId::from_uuid(Uuid::from_u128(u128::from(rng.next_u64())));
                let reminder = words[rng.below(words.len())];
                leaves.push((marks, Leaf::Placeholder(id, reminder.into())));
            }
            4 if rng.below(4) == 0 => {
                let raw = UnknownInline::new("/* b *c* */".to_owned());
                leaves.push((marks, Leaf::Unknown(raw)));
            }
            _ => {
                let word = words[rng.below(words.len())];
                leaves.extend(word.chars().map(|c| (marks, Leaf::Char(c))));
            }
        }
    }
    content_of(leaves).unwrap()
}

const WORDS: &[&str] = &[
    "a",
    "ELIO",
    "INT. ",
    "EXT",
    "CUT TO:",
    " ",
    "  ",
    "\t",
    "*",
    "**",
    "_",
    "[",
    "[[",
    "]]",
    "]",
    "\\",
    "/",
    "/*",
    "*/",
    ".",
    "!",
    "@",
    ">",
    "<",
    "(",
    ")",
    "#",
    "=",
    "===",
    "~",
    "Title:",
    "element: shot",
    "[[element: shot]]",
    "é",
    "(cont'd)",
    ":",
    "TO:",
    "#1#",
    "^",
];

fn random_block(rng: &mut XorShift64) -> Block {
    let elements = [
        HEADING,
        E::Action,
        E::ActionLine,
        E::Character,
        E::Parenthetical,
        E::Dialogue,
        E::Transition,
        E::Shot,
        E::Centered,
        E::PageBreak,
    ];
    let element = match rng.below(24) {
        0 => {
            let kept = ["# Act", "= what", "/* a\n\nb */", "[[a\nb]]"];
            let raw = kept[rng.below(kept.len())].to_owned();
            return Block::Unknown(UnknownBlock::new(raw));
        }
        1..=3 => E::Title(TitleField::ALL[rng.below(6)]),
        4 | 5 => {
            let id = SectionId::from_uuid(Uuid::from_u128(u128::from(rng.next_u64())));
            E::SceneHeading(SectionMark::Marked(id))
        }
        _ => elements[rng.below(elements.len())],
    };
    let content = random_content(rng, WORDS);
    Block::Paragraph(Paragraph::new(ParagraphStyle::Script(element), content).unwrap())
}

#[test]
fn every_screenplay_is_read_back_as_it_was() {
    let mut rng = XorShift64::new(0x5CE1E);
    for case in 0..20_000 {
        let blocks: Vec<Block> = (0..=rng.below(6)).map(|_| random_block(&mut rng)).collect();
        let body = Body::new(SectionMark::Unmarked, blocks, LineEnding::Newline).unwrap();
        let body = body.of_script().unwrap();
        let source = write(&body, Identities::InText);
        assert_eq!(parse(&source), body, "case {case}: {source}");
        // A saved screenplay has an identity for each scene.
        if body
            .sections()
            .skip(1)
            .any(|mark| mark == SectionMark::Unmarked)
        {
            continue;
        }
        let apart = write(&body, Identities::Apart);
        let found = index::applied(&parse(&apart), &index::source(&body).unwrap());
        assert_eq!(found, Some(body), "case {case}: {apart}");
    }
}

#[test]
fn every_text_is_a_screenplay_that_stays_the_same_once_written() {
    let mut rng = XorShift64::new(0xF0F0);
    for case in 0..20_000 {
        let mut source = match case % 2 {
            0 => random_string(&mut rng, 24),
            _ => PIER.to_owned(),
        };
        for _ in 0..rng.below(4) {
            source = mutate_insert(&source, &mut rng);
            source = mutate_delete(&source, &mut rng);
            source = mutate_swap(&source, &mut rng);
        }
        let body = parse(&source);
        let written = write(&body, Identities::InText);
        assert_eq!(
            parse(&written),
            body,
            "case {case}: {source:?}\n{written:?}"
        );
    }
}

#[test]
fn an_item_file_holds_a_piece_of_a_screenplay() {
    use crate::markdown::{parse_item_body, serialise_body};
    let body = parse("INT. A\n\nELIO\nYes. ```\n\na\n");
    let source = serialise_body(&body);
    assert_eq!(source, "``` fountain\nINT. A\n\nELIO\nYes. ```\n\na\n```\n");
    assert_eq!(parse_item_body(&source), body);
    // A code block of the author is not one.
    let other = "``` fountain\n.INT. A\n```";
    assert!(matches!(
        parse_item_body(other).blocks(),
        [Block::Unknown(_)]
    ));
}

fn script(source: &str) -> ChapterDocument {
    let kind = crate::page_kind::ChapterKind::Screenplay;
    ChapterDocument::new(Uuid::from_u128(1), None, parse(source)).of_kind(kind)
}

#[test]
fn an_edit_leaves_each_element_what_it_was() {
    let written = |document: &ChapterDocument| write(document.body(), Identities::Apart);
    // A paragraph taken away whole leaves the next as it was.
    let mut document = script("Elio waits.\n\nINT. A\n\nb\n");
    document.replace(0..12, "").unwrap();
    assert_eq!(written(&document), "INT. A\n\nb\n");
    // A page break is removed like a character.
    let mut document = script("a\n\n===\n\nINT. B\n");
    document.replace(2..3, "").unwrap();
    assert_eq!(written(&document), "a\n\nINT. B\n");
    // A line feed before a heading moves the scene down, one after it writes action.
    let mut document = script("INT. A\n");
    document.replace(0..0, "\n").unwrap();
    assert_eq!(
        elements(&written(&document)),
        owned(&[(E::Action, ""), (HEADING, "INT. A")])
    );
    document.replace(7..7, "\nb").unwrap();
    assert_eq!(written(&document), "\n\nINT. A\n\nb\n");
    // Pasted under a name, a text is what the character says.
    let mut document = script("@ELIO\n");
    document.replace(4..4, "\nYes.\nNo.").unwrap();
    assert_eq!(written(&document), "ELIO\nYes.\nNo.\n");
}
