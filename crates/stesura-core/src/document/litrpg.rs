//! LitRPG boxes: literal text in a monospaced block (EDT-10).
//!
//! A box is the text of a game: a status sheet, a message of the system. Spaces,
//! columns and blank lines of it count, so nothing in it is read as a mark and
//! nothing is escaped. How it is spelled in a file is `markdown/litrpg.rs`.

use crate::{Error, Result};

/// One box: one or more lines of literal text, any of them blank.
///
/// The visible text of a box is its text. A line feed in it is a character of the
/// text, as between the lines of a stanza.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LitrpgBox {
    text: Box<str>,
}

impl LitrpgBox {
    /// A box with these lines, joined by `'\n'`. The empty text is one blank line.
    ///
    /// # Errors
    ///
    /// [`Error::UnsupportedText`]: the text holds `'\r'`, NUL or U+FFFC.
    pub fn new(text: &str) -> Result<Self> {
        if text.contains(['\r', '\0', '\u{FFFC}']) {
            return Err(Error::UnsupportedText);
        }
        Ok(Self { text: text.into() })
    }

    /// The lines joined by `'\n'`.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The lines in order; at least one.
    pub fn lines(&self) -> impl Iterator<Item = &str> + '_ {
        self.text.split('\n')
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::model::{Body, ChapterDocument, Mark, ParagraphStyle};
    use crate::markdown::{parse_body, parse_chapter, serialise_chapter};
    use std::ops::Range;
    use uuid::Uuid;

    fn chapter(source: &str) -> ChapterDocument {
        let chapter = parse_chapter(Uuid::from_u128(1), None, source);
        assert_eq!(serialise_chapter(&chapter), source);
        chapter
    }

    /// The source after replacing `range`, checked to be read back as the same text
    /// with the splice in it; `None` when the edit is refused and nothing changed.
    fn replaced(source: &str, range: Range<usize>, text: &str) -> Option<String> {
        let mut edited = chapter(source);
        let before = edited.clone();
        let old: Vec<char> = before.body().visible_text().chars().collect();
        if let Err(error) = edited.replace(range.clone(), text) {
            assert!(matches!(error, Error::ProtectedContent), "{error:?}");
            assert_eq!(edited, before);
            return None;
        }
        let expected: String = old[..range.start]
            .iter()
            .chain(&text.chars().collect::<Vec<_>>())
            .chain(&old[range.end..])
            .collect();
        assert_eq!(edited.body().visible_text(), expected);
        let source = serialise_chapter(&edited);
        assert_eq!(parse_body(&source), *edited.body());
        Some(source)
    }

    #[test]
    fn a_box_takes_text_as_it_is_typed() {
        let source = "``` litrpg\nab\n\ncd\n```\n\ne";
        for (range, text, expected) in [
            (1..1, "  ", "``` litrpg\na  b\n\ncd\n```\n\ne"),
            (3..3, "*x*", "``` litrpg\nab\n*x*\ncd\n```\n\ne"),
            (6..6, "\n", "``` litrpg\nab\n\ncd\n\n```\n\ne"),
            (0..0, "\n\n", "``` litrpg\n\n\nab\n\ncd\n```\n\ne"),
            (4..4, "```", "```` litrpg\nab\n\n```cd\n````\n\ne"),
            // Deleting lines, and everything.
            (1..5, "", "``` litrpg\nad\n```\n\ne"),
            (0..6, "", "``` litrpg\n\n```\n\ne"),
        ] {
            assert_eq!(replaced(source, range, text).as_deref(), Some(expected));
        }
        assert!(chapter(source).replace(1..1, "\r").is_err());
    }

    #[test]
    fn text_that_joins_a_box_becomes_literal_and_an_atom_is_refused() {
        let boxed = "``` litrpg\nab\n```";
        let join = |after: &str| replaced(&format!("{boxed}\n\n{after}"), 2..3, "");
        assert_eq!(join("*c* \\*").as_deref(), Some("``` litrpg\nabc *\n```"));
        assert_eq!(join("| c\n| d").as_deref(), Some("``` litrpg\nabc\nd\n```"));
        assert_eq!(
            join("``` litrpg\nc\nd\n```").as_deref(),
            Some("``` litrpg\nabc\nd\n```")
        );
        for protected in ["c^[nota]", "c `code`", "***", "# titolo"] {
            assert_eq!(join(protected), None, "{protected}");
        }
        // A line feed typed over the one before a break keeps the break.
        assert_eq!(
            replaced(&format!("{boxed}\n\n***"), 1..3, "c\n").as_deref(),
            Some("``` litrpg\nac\n```\n\n***")
        );
    }

    #[test]
    fn a_deletion_that_ends_in_a_box_takes_one_line_and_leaves_the_rest_a_box() {
        let source = "*a*b\n\n``` litrpg\ncd\n  ef\ng\n```";
        for (range, text, expected) in [
            (1..4, "", "*a*d\n\n``` litrpg\n  ef\ng\n```"),
            (1..6, "", "*a*  ef\n\n``` litrpg\ng\n```"),
            (1..11, "", "*a*g"),
            (0..4, "", "``` litrpg\nd\n  ef\ng\n```"),
            (1..4, "x\ny", "*ax*\n\n``` litrpg\nyd\n  ef\ng\n```"),
        ] {
            assert_eq!(replaced(source, range, text).as_deref(), Some(expected));
        }
        assert_eq!(
            replaced("| a\n\n``` litrpg\nb\nc\n```", 1..2, "").as_deref(),
            Some("| ab\n\n``` litrpg\nc\n```")
        );
        // A selection from the start of a box into the prose leaves prose.
        assert_eq!(
            replaced("``` litrpg\nb\nc\n```\n\nd*e*", 0..5, "").as_deref(),
            Some("*e*")
        );
    }

    #[test]
    fn a_chapter_can_be_cut_in_a_box() {
        let source = "``` litrpg\nab\nc\n```";
        for (offset, before, after) in [
            (0, "", source),
            (1, "``` litrpg\na\n```", "``` litrpg\nb\nc\n```"),
            (3, "``` litrpg\nab\n\n```", "``` litrpg\nc\n```"),
            (4, source, ""),
        ] {
            let (left, right) = chapter(source).split(offset).unwrap();
            assert_eq!([left, right], [parse_body(before), parse_body(after)]);
        }
    }

    #[test]
    fn a_passage_of_a_box_comes_back_where_it_was_cut() {
        let source = "x*y*\n\n``` litrpg\nab\n\ncd\n```\n\nz\n\n``` litrpg\ne\n```";
        let whole = chapter(source);
        let len = whole.body().offsets().len();
        let mut compared = 0;
        for start in 0..=len {
            for end in start..=len {
                let passage = whole.fragment(start..end).unwrap();
                let taken: Vec<char> = whole.body().visible_text().chars().collect();
                let taken: String = taken[start..end].iter().collect();
                assert_eq!(passage.visible_text(), taken);
                let mut cut = whole.clone();
                if cut.replace(start..end, "").is_err() {
                    continue;
                }
                let (back, _) = cut.with_fragment_at(start, &passage).unwrap();
                // Where prose met the box, the two stay lines of their own.
                let letters =
                    |chapter: &ChapterDocument| chapter.body().visible_text().replace('\n', "");
                assert_eq!(letters(&back), letters(&whole));
                compared += usize::from(back == whole);
            }
        }
        // A cut between the edges of blocks of one look gives the chapter back.
        assert!(compared > len * len / 4, "{compared} of {}", len * len / 2);
    }

    #[test]
    fn words_pasted_in_a_box_keep_their_lines_and_what_is_not_words_its_place() {
        let paste = |target: &str, at: usize, passage: &str| {
            let passage: Body = parse_body(passage);
            let (pasted, _) = chapter(target).with_fragment_at(at, &passage).unwrap();
            serialise_chapter(&pasted)
        };
        let target = "``` litrpg\nab\n```";
        assert_eq!(
            paste(target, 1, "*c*\n\n| d\n| e"),
            "``` litrpg\nac\nd\neb\n```"
        );
        assert_eq!(
            paste(target, 1, "``` litrpg\nc\nd\n```"),
            "``` litrpg\nac\ndb\n```"
        );
        assert_eq!(
            paste(target, 1, "c^[nota]"),
            "``` litrpg\na\n```\n\nc^[nota]\n\n``` litrpg\nb\n```"
        );
        assert_eq!(paste("", 0, target), target);
        assert_eq!(
            paste("ab", 1, "``` litrpg\nc\n```"),
            "a\n\n``` litrpg\nc\n```\n\nb"
        );
    }

    #[test]
    fn looks_turn_lines_into_a_box_and_back() {
        let source = "a\n\n[*b*]{.flush}\n\n| c\n| d\n| e\n\nf";
        let boxed = |range| {
            let (chapter, _) = chapter(source).with_box(range).unwrap().unwrap();
            serialise_chapter(&chapter)
        };
        assert_eq!(boxed(0..5), "``` litrpg\na\nb\nc\n```\n\n| d\n| e\n\nf");
        assert_eq!(
            boxed(6..6),
            "a\n\n[*b*]{.flush}\n\n| c\n\n``` litrpg\nd\n```\n\n| e\n\nf"
        );
        let lines = chapter("``` litrpg\na\n\n  b\nc\n```");
        let prose = |range| {
            let styled = lines.with_paragraph_style(range, ParagraphStyle::Flush);
            serialise_chapter(&styled.unwrap().unwrap().0)
        };
        assert_eq!(
            prose(2..4),
            "``` litrpg\na\n```\n\n[]{.flush}\n\n[&#32;&#32;b]{.flush}\n\n``` litrpg\nc\n```"
        );
        let (stanza, _) = lines.with_stanza(7..7).unwrap().unwrap();
        assert_eq!(
            serialise_chapter(&stanza),
            "``` litrpg\na\n\n  b\n```\n\n| c"
        );
        assert!(matches!(
            lines.with_stanza(2..2),
            Err(Error::ProtectedContent)
        ));
        assert!(matches!(
            chapter("a^[n]").with_box(0..0),
            Err(Error::ProtectedContent)
        ));
        // Two parts around a break are two boxes, and a box alone is no change.
        let (parts, _) = chapter("a\n\n***\n\nb").with_box(0..5).unwrap().unwrap();
        assert_eq!(
            serialise_chapter(&parts),
            "``` litrpg\na\n```\n\n***\n\n``` litrpg\nb\n```"
        );
        assert_eq!(lines.with_box(0..3).unwrap(), None);
    }

    #[test]
    fn no_mark_and_no_atom_goes_in_a_box() {
        let mixed = chapter("a\n\n``` litrpg\nb\n```\n\nc");
        assert_eq!(mixed.mark_state(2..3, Mark::Strong).unwrap(), None);
        let (marked, _) = mixed.with_mark(0..5, Mark::Strong, true).unwrap().unwrap();
        assert_eq!(
            serialise_chapter(&marked),
            "**a**\n\n``` litrpg\nb\n```\n\n**c**"
        );
        let id = crate::document::model::PlaceholderId::new();
        assert!(matches!(
            mixed.with_placeholder_at(2, id, ""),
            Err(Error::ProtectedContent)
        ));
    }
}
