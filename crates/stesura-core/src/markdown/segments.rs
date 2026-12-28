//! The cut of a body into the source of its blocks.
//!
//! Blocks are separated by a blank line, with one exception: the blank lines
//! between the two fences of a code block belong to the block. A LitRPG box is such a
//! block (FILE-FORMAT.md), and its parts would otherwise be read as prose, breaks
//! or markers, and an edit could write among them.

/// The source of every block of `text`, in order: joining the pieces with `"\n\n"`
/// gives `text` back. Never empty; an empty text is one empty piece.
///
/// A fence that is never closed is not a code block (Pandoc reads it as text), so it
/// is cut at its blank lines like the rest.
pub(super) fn segments(text: &str) -> Vec<&str> {
    let mut pieces = Vec::new();
    let mut unclosed = Unclosed::default();
    let mut rest = text;
    // Each pass takes one block off the front of `rest`.
    loop {
        let fenced = closing_line_end(rest, &mut unclosed);
        let from = fenced.unwrap_or(0);
        let Some(blank) = rest[from..].find("\n\n") else {
            pieces.push(rest);
            return pieces;
        };
        pieces.push(&rest[..from + blank]);
        rest = &rest[from + blank + 2..];
    }
}

/// The shortest fence of each character known to have no closing line in the rest of
/// the text. What closes nothing here closes nothing further on, so a text full of
/// opening fences is still read in linear time.
#[derive(Default)]
struct Unclosed {
    backtick: Option<usize>,
    tilde: Option<usize>,
}

/// The byte where the closing fence line of the code block that opens `text` ends, or
/// `None` when no fence opens it or none closes it.
fn closing_line_end(text: &str, unclosed: &mut Unclosed) -> Option<usize> {
    let (first, _) = text.split_once('\n')?;
    let opening = opening_fence(first)?;
    let known = match opening.mark {
        '`' => &mut unclosed.backtick,
        _ => &mut unclosed.tilde,
    };
    if known.is_some_and(|shortest| opening.width >= shortest) {
        return None;
    }
    let mut start = first.len() + 1;
    for line in text[start..].split('\n') {
        if closing_fence(line).is_some_and(|closing| closing.closes(opening)) {
            return Some(start + line.len());
        }
        start += line.len() + 1;
    }
    *known = Some(opening.width);
    None
}

/// Whether no fence that one of `sources` leaves open is closed by a later one, so that
/// the blocks they spell, in this order, are read back as the same blocks.
///
/// `sources` are those of the unknown blocks and the LitRPG boxes of a body: no other
/// block spells a line that is a fence. Reading them backwards keeps the check linear.
pub(crate) fn stay_apart<'a>(sources: impl DoubleEndedIterator<Item = &'a str>) -> bool {
    // The longest closing line of each character after the source at hand.
    let mut later: Vec<Fence> = Vec::new();
    for source in sources.rev() {
        let first = source.split('\n').next().unwrap_or(source);
        let open = opening_fence(first)
            .filter(|_| closing_line_end(source, &mut Unclosed::default()).is_none());
        if open.is_some_and(|open| later.iter().any(|closing| closing.closes(open))) {
            return false;
        }
        for closing in source.split('\n').filter_map(closing_fence) {
            match later.iter_mut().find(|known| known.mark == closing.mark) {
                Some(known) => known.width = known.width.max(closing.width),
                None => later.push(closing),
            }
        }
    }
    true
}

/// A run of three or more backticks or tildes at the start of a line.
#[derive(Clone, Copy)]
struct Fence {
    mark: char,
    width: usize,
}

impl Fence {
    /// Whether a closing line with this fence ends the block `opening` opened.
    fn closes(self, opening: Fence) -> bool {
        self.mark == opening.mark && self.width >= opening.width
    }
}

/// The fence of an opening line. A backtick after the run makes the line a code span.
fn opening_fence(line: &str) -> Option<Fence> {
    let (fence, info) = fence(line)?;
    (fence.mark != '`' || !info.contains('`')).then_some(fence)
}

/// The fence of a closing line, which has nothing else on it.
fn closing_fence(line: &str) -> Option<Fence> {
    let (fence, rest) = fence(line)?;
    rest.trim().is_empty().then_some(fence)
}

/// The fence that begins `line`, and the text after it.
fn fence(line: &str) -> Option<(Fence, &str)> {
    let mark = line.chars().next().filter(|ch| matches!(ch, '`' | '~'))?;
    let after = line.trim_start_matches(mark);
    let width = line.len() - after.len();
    (width >= 3).then_some((Fence { mark, width }, after))
}

/// The fewest backticks of a fence.
const SHORTEST_FENCE: usize = 3;

/// The fence for a block with this text: one backtick longer than the longest run that
/// starts one of its lines, and three at least.
pub(super) fn fence_around(text: &str) -> String {
    let ticks = |line: &str| line.bytes().take_while(|byte| *byte == b'`').count();
    let longest = text.split('\n').map(ticks).max().unwrap_or(0);
    "`".repeat(SHORTEST_FENCE.max(longest + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blank_line_separates_blocks_except_between_two_fences() {
        let rows: [(&str, &[&str]); 12] = [
            ("", &[""]),
            ("a\n\nb", &["a", "b"]),
            ("a\n\n\nb\n\n", &["a", "\nb", ""]),
            (
                "a\n\n``` litrpg\nb\n\nc\n```\n\nd",
                &["a", "``` litrpg\nb\n\nc\n```", "d"],
            ),
            ("```\n\n***\n\n```", &["```\n\n***\n\n```"]),
            // A longer fence holds a shorter one, and a tilde fence a backtick one.
            ("````\n```\n\na\n````\n\nb", &["````\n```\n\na\n````", "b"]),
            ("~~~\n```\n\na\n~~~\n\nb", &["~~~\n```\n\na\n~~~", "b"]),
            // What follows the closing line without a blank line stays with the box.
            ("```\na\n\nb\n```\nc\n\nd", &["```\na\n\nb\n```\nc", "d"]),
            // Never closed: too short, with text after it, too far in, or missing.
            ("````\na\n\n```\n\nb", &["````\na", "```", "b"]),
            (
                "```\na\n\n``` x\n\n    ```",
                &["```\na", "``` x", "    ```"],
            ),
            // One line of code is not a fence, and a fence opens its block.
            ("```a```\n\nb\n\n```", &["```a```", "b", "```"]),
            ("a\n```\n\nb\n\n```", &["a\n```", "b", "```"]),
        ];
        for (text, expected) in rows {
            let pieces = segments(text);
            assert_eq!(pieces, expected, "{text:?}");
            assert_eq!(pieces.join("\n\n"), text);
        }
    }

    #[test]
    fn many_unclosed_fences_are_read_in_linear_time() {
        let text = "``` a\n\n~~~ a\n\n".repeat(100_000);
        let pieces = segments(&text);
        assert_eq!(pieces.len(), 200_001);
    }
    #[test]
    fn a_fence_left_open_may_not_meet_a_later_closing_line() {
        let rows: [(&[&str], bool); 8] = [
            (&[], true),
            (&["# a", "b\nc"], true),
            (&["```\na\n```", "```\nb\n```"], true),
            (&["```\na", "~~~\nb"], true),
            (&["```\na", "# b", "```"], false),
            (&["````\na", "```"], true),
            (&["```\na", "~~~\n`````\n~~~"], false),
            (&["```", "``` b"], true),
        ];
        for (sources, expected) in rows {
            assert_eq!(stay_apart(sources.iter().copied()), expected, "{sources:?}");
            let read_back = segments(&sources.join("\n\n")) == sources;
            assert!(sources.is_empty() || read_back == expected, "{sources:?}");
        }
    }
}
