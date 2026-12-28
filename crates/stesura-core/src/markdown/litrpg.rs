//! The spelling of a LitRPG box: a fenced code block with the class `litrpg`
//! (FILE-FORMAT.md, ADR-15).

use crate::document::model::LitrpgBox;

/// The fewest backticks of a fence.
const SHORTEST: usize = 3;

/// The source of a box: its text as it is between two fences, each one backtick
/// longer than the longest run of three or more that starts a line of the text.
pub(crate) fn source(boxed: &LitrpgBox) -> String {
    let ticks = |line: &str| line.bytes().take_while(|byte| *byte == b'`').count();
    let longest = boxed.lines().map(ticks).max().unwrap_or(0);
    let fence = "`".repeat(SHORTEST.max(longest + 1));
    format!("{fence} litrpg\n{}\n{fence}", boxed.text())
}

/// The box that `segment` spells, or `None` when it is not exactly what [`source`]
/// writes: another class, a longer fence or a character a box cannot hold. Such a
/// block keeps its bytes as an unknown one.
pub(super) fn read(segment: &str) -> Option<LitrpgBox> {
    let (opening, rest) = segment.split_once('\n')?;
    let fence = opening.strip_suffix(" litrpg")?;
    let text = rest.strip_suffix(fence)?.strip_suffix('\n')?;
    let boxed = LitrpgBox::new(text).ok()?;
    (source(&boxed) == segment).then_some(boxed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::model::Block;
    use crate::markdown::{parse_body, serialise_body};

    fn boxed(text: &str) -> LitrpgBox {
        LitrpgBox::new(text).unwrap()
    }

    #[test]
    fn a_box_is_read_back_as_it_is_written() {
        for (text, expected) in [
            ("", "``` litrpg\n\n```"),
            (
                "HP   10\n\n  MP\t5 ",
                "``` litrpg\nHP   10\n\n  MP\t5 \n```",
            ),
            ("\n", "``` litrpg\n\n\n```"),
            ("*a* \\ [b]", "``` litrpg\n*a* \\ [b]\n```"),
            ("``", "``` litrpg\n``\n```"),
            ("```", "```` litrpg\n```\n````"),
            ("a\n````` b\n```", "`````` litrpg\na\n````` b\n```\n``````"),
            (" ```", "``` litrpg\n ```\n```"),
            ("***", "``` litrpg\n***\n```"),
        ] {
            assert_eq!(source(&boxed(text)), expected);
            let body = parse_body(expected);
            assert_eq!(body.blocks(), [Block::Litrpg(boxed(text))], "{text:?}");
            assert_eq!(serialise_body(&body), expected);
            assert_eq!(body.visible_text(), text);
        }
    }

    #[test]
    fn another_spelling_of_a_box_keeps_its_bytes() {
        for source in [
            "``` litrpg\n```",
            "```litrpg\na\n```",
            "``` litrpg \na\n```",
            "``` litrpg\na\n````",
            "```` litrpg\na\n````",
            "~~~ litrpg\na\n~~~",
            "``` litrpg x\na\n```",
            "``` {.litrpg}\na\n```",
            "``` litrpg\na\u{FFFC}\n```",
            "``` litrpg\r\na\r\n```",
            "``` litrpg\na\n```\nb",
        ] {
            let body = parse_body(source);
            assert!(matches!(body.blocks(), [Block::Unknown(_)]), "{source:?}");
            assert_eq!(serialise_body(&body), source);
        }
    }

    #[test]
    fn a_fence_left_open_never_meets_a_box_after_it() {
        use crate::document::model::{Body, LineEnding, SectionMark};
        let open = parse_body("```\na").blocks()[0].clone();
        let blocks = vec![open, Block::Litrpg(boxed("b"))];
        assert!(Body::new(SectionMark::Unmarked, blocks.clone(), LineEnding::None).is_err());
        let after = blocks.into_iter().rev().collect();
        assert!(Body::new(SectionMark::Unmarked, after, LineEnding::None).is_ok());
    }
}
