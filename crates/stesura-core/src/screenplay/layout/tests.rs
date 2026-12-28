use super::*;
use crate::document::model::SectionMark;
use ScriptElement::{Action, Character, Dialogue, PageBreak, Parenthetical, Transition};

const HEADING: ScriptElement = ScriptElement::SceneHeading(SectionMark::Unmarked);

fn laid_out(script: &[(ScriptElement, &str)]) -> ScriptPages {
    let paragraphs: Vec<ScriptParagraph> = script
        .iter()
        .map(|(element, text)| ScriptParagraph::new(*element, *text))
        .collect();
    ScriptPages::new(&paragraphs, ScriptStyle::default())
}

/// Page and line of the first line of each paragraph.
fn places(pages: &ScriptPages, count: usize) -> Vec<(usize, usize)> {
    let place = |at| {
        let row = pages.first_row(at).expect("every paragraph has a line");
        (row.page, row.row)
    };
    (0..count).map(place).collect()
}

/// One paragraph of `count` lines, each `width` characters wide.
fn lines(count: usize, width: usize) -> String {
    vec!["x".repeat(width - 1); count].join(" ")
}

#[test]
fn a_paragraph_breaks_between_words_at_the_measure_of_its_element() {
    assert_eq!(lines_in("aaa bbb ccc", &[], 7), [0..8, 8..11]);
    assert_eq!(lines_in("aaa bbb   ", &[], 7), vec![0..10]);
    assert_eq!(lines_in("", &[], 7), vec![0..0]);
    assert_eq!(lines_in("aaaaaaaaa b", &[], 4), [0..4, 4..8, 8..11]);
    assert_eq!(lines_in("half-light", &[], 6), [0..5, 5..10]);
    assert_eq!(lines_in("a bbbbbbbbb", &[], 4), [0..2, 2..6, 6..10, 10..11]);
    // A mark on a letter takes no column.
    assert_eq!(
        lines_in("e\u{301}e\u{301}e\u{301}e\u{301}", &[], 4),
        vec![0..8]
    );
}

#[test]
fn the_words_on_a_placeholder_take_the_columns_they_show() {
    let text = "aa \u{fffc} bb";
    assert_eq!(lines_in(text, &[(3, 4)], 9), [0..5, 5..7]);
    assert_eq!(columns(text, &[(3, 4)], &(0..5)), 8);
    // An input method composes at the end of the text.
    assert_eq!(lines_in("aa bb", &[(5, 3)], 6), [0..3, 3..5]);
    assert_eq!(columns("aa bb", &[(5, 3)], &(3..5)), 5);
}

#[test]
fn every_character_has_a_line_and_none_is_wider_than_its_measure() {
    let text = "Il porto è vuoto — davvero—vuoto,  e 🌱 la luce gira/gira/gira due volte.";
    for width in 1..30 {
        let lines = lines_in(text, &[], width);
        assert_eq!(lines[0].start, 0);
        assert_eq!(
            lines.last().map(|line| line.end),
            Some(text.chars().count())
        );
        for pair in lines.windows(2) {
            assert_eq!(pair[0].end, pair[1].start);
        }
        for line in &lines {
            assert!(columns(text, &[], line) <= width, "{width}: {line:?}");
        }
    }
}

#[test]
fn the_lines_of_a_scene_stand_as_on_a_typed_page() {
    let pages = laid_out(&[
        (HEADING, "EXT. FERRY, DECK - NIGHT"),
        (Action, "The harbour lights shrink."),
        (Character, "ELIO"),
        (Parenthetical, "(not turning)"),
        (Dialogue, "I am on it."),
        (Transition, "CUT TO:"),
    ]);
    assert_eq!(
        places(&pages, 6),
        [(0, 0), (0, 2), (0, 4), (0, 5), (0, 6), (0, 8)]
    );
    let columns: Vec<usize> = pages.rows().iter().map(|row| row.column).collect();
    assert_eq!(columns, [0, 0, 22, 16, 10, 53]);
    assert_eq!((pages.page_count(), pages.number_of(0)), (1, Some(1)));
}

#[test]
fn a_heading_goes_over_the_page_with_the_start_of_its_scene() {
    let action = lines(4, 60);
    let after = |filler: usize| {
        let filler = lines(filler, 60);
        laid_out(&[
            (Action, &filler),
            (HEADING, "INT. A - DAY"),
            (Action, &action),
        ])
    };
    // One line of action would be alone under the heading.
    assert_eq!(places(&after(50), 3), [(0, 0), (1, 0), (1, 2)]);
    let pages = after(49);
    assert_eq!(places(&pages, 3), [(0, 0), (0, 50), (0, 52)]);
    let on_first = pages
        .rows()
        .iter()
        .filter(|row| row.paragraph == 2 && row.page == 0);
    assert_eq!(on_first.count(), 2);
}

#[test]
fn a_speech_that_goes_on_says_so_on_both_pages() {
    let pages = laid_out(&[
        (Action, &lines(46, 60)),
        (Character, "MARTA (V.O.)"),
        (Dialogue, &lines(10, 35)),
    ]);
    // 46 lines, a blank one and the name leave six: five of speech and the remark.
    let on = |page| {
        let own = |row: &&ScriptRow| row.paragraph == 2 && row.page == page;
        pages.rows().iter().filter(own).count()
    };
    assert_eq!((on(0), on(1)), (5, 5));
    let remarks: Vec<_> = pages
        .remarks()
        .iter()
        .map(|remark| (remark.page, remark.row, remark.text.as_str()))
        .collect();
    assert_eq!(
        remarks,
        [(0, 53, "(MORE)"), (1, 0, "MARTA (V.O.) (CONT’D)")]
    );
}

#[test]
fn a_short_speech_is_not_divided() {
    let pages = laid_out(&[
        (Action, &lines(50, 60)),
        (Character, "ELIO"),
        (Dialogue, &lines(3, 35)),
    ]);
    assert_eq!(places(&pages, 3), [(0, 0), (1, 0), (1, 1)]);
    assert!(pages.remarks().is_empty());
}

#[test]
fn a_transition_never_opens_a_page() {
    let pages = laid_out(&[(Action, &lines(54, 60)), (Transition, "CUT TO:")]);
    assert_eq!(places(&pages, 2), [(0, 0), (1, 3)]);
    assert_eq!((pages.rows()[51].page, pages.rows()[52].page), (0, 1));
}

#[test]
fn who_speaks_again_in_a_scene_goes_on() {
    let script = [
        (Character, "NICOLA"),
        (Dialogue, "It has said the same thing."),
        (Action, "The needle moves."),
        (Character, "NICOLA (V.O.)"),
        (Dialogue, "Ah."),
        (HEADING, "INT. B - DAY"),
        (Character, "NICOLA"),
        (Dialogue, "New scene."),
    ];
    let shown = laid_out(&script);
    let remarks: Vec<_> = shown
        .remarks()
        .iter()
        .map(|remark| (remark.beside, remark.column))
        .collect();
    assert_eq!(remarks, [(Some(3), 36)]);
    let paragraphs: Vec<_> = script
        .iter()
        .map(|(element, text)| ScriptParagraph::new(*element, *text))
        .collect();
    let style = ScriptStyle {
        marks_continued: false,
        ..ScriptStyle::default()
    };
    let without = ScriptPages::new(&paragraphs, style);
    assert!(without.remarks().is_empty());
}

#[test]
fn a_page_break_starts_a_page() {
    let pages = laid_out(&[(Action, "One."), (PageBreak, ""), (Action, "Two.")]);
    assert_eq!(places(&pages, 3), [(0, 0), (0, 1), (1, 0)]);
    assert_eq!(pages.page_count(), 2);
}

#[test]
fn the_title_page_is_a_sheet_without_a_number() {
    use TitleField::{Author, Contact, Credit, Draft, Title};
    let title = ScriptElement::Title;
    let pages = laid_out(&[
        (title(Title), "NIGHT FERRY"),
        (title(Credit), "Written by"),
        (title(Author), "E. Marini"),
        (title(Contact), "Elena Marini"),
        (title(Contact), "Livorno"),
        (title(Draft), "Second draft"),
        (HEADING, "INT. A - DAY"),
    ]);
    assert_eq!(
        places(&pages, 7),
        [(0, 16), (0, 19), (0, 21), (0, 46), (0, 47), (0, 47), (1, 0)]
    );
    assert_eq!((pages.sheet_count(), pages.page_count()), (2, 1));
    assert_eq!((pages.number_of(0), pages.number_of(1)), (None, Some(1)));
}

#[test]
fn a_very_long_paragraph_of_any_element_takes_as_many_pages_as_it_needs() {
    for element in [
        Action,
        Dialogue,
        Parenthetical,
        Character,
        Transition,
        HEADING,
    ] {
        let text = lines(300, Measure::of(element).width);
        let pages = laid_out(&[(Character, "A"), (element, &text), (Transition, "TO:")]);
        assert!(pages.page_count() >= 6, "{element:?}");
        let rows = pages.rows();
        assert!(rows.iter().all(|row| row.row < PAGE_LINES));
        let places: Vec<_> = rows.iter().map(|row| (row.page, row.row)).collect();
        assert!(places.is_sorted_by(|a, b| a < b), "{element:?}");
    }
}
