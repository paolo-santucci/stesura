//! Markdown emphasis written in the text (EDT-01): `*word*` is italic, `**word**`
//! bold and `***word***` both; underscores do the same.

use crate::manuscript::Mark;
use std::ops::Range;

/// Words between two delimiters, in characters of the text that was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Emphasis {
    /// The words with both delimiters.
    pub(crate) whole: Range<usize>,
    /// Characters of each delimiter.
    delimiter: usize,
}

impl Emphasis {
    /// Characters of each delimiter.
    pub(crate) fn delimiter(&self) -> usize {
        self.delimiter
    }

    /// The marks that take the place of the delimiters.
    pub(crate) fn marks(&self) -> &'static [Mark] {
        match self.delimiter {
            1 => &[Mark::Emphasis],
            2 => &[Mark::Strong],
            _ => &[Mark::Strong, Mark::Emphasis],
        }
    }
}

/// Every emphasis written in `text`, in order; none reaches over a line break.
///
/// A delimiter opens before a word and closes after one, so `2 * 3 * 4` and
/// `snake_case` have none.
pub(crate) fn written(text: &str) -> Vec<Emphasis> {
    let chars: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    // The run that could open an emphasis, until one closes it or the line ends.
    let mut open: Option<Range<usize>> = None;
    let mut at = 0;
    // Walks the runs of one delimiter character; the other characters only matter as
    // neighbours of a run.
    while at < chars.len() {
        let c = chars[at];
        if c == '\n' {
            open = None;
        }
        if !matches!(c, '*' | '_') {
            at += 1;
            continue;
        }
        let length = chars[at..].iter().take_while(|next| **next == c).count();
        let run = at..at + length;
        at = run.end;
        let before = run.start.checked_sub(1).map(|index| chars[index]);
        let after = chars.get(run.end).copied();
        let closes = open.as_ref().is_some_and(|open| {
            chars[open.start] == c && open.len() == length && before.is_some_and(is_ink)
        });
        if let Some(open) = open.take_if(|_| closes) {
            found.push(Emphasis {
                whole: open.start..run.end,
                delimiter: length,
            });
        } else if length <= 3
            && after.is_some_and(is_ink)
            && !before.is_some_and(char::is_alphanumeric)
        {
            open = Some(run);
        }
    }
    found
}

fn is_ink(c: char) -> bool {
    !c.is_whitespace()
}

/// The emphasis that the last character of `before` closes.
pub(crate) fn closed_by_last(before: &str) -> Option<Emphasis> {
    let length = before.chars().count();
    written(before)
        .pop()
        .filter(|last| last.whole.end == length)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<(Range<usize>, usize)> {
        let written = written(text).into_iter();
        written.map(|e| (e.whole.clone(), e.delimiter())).collect()
    }

    #[test]
    fn words_between_delimiters_are_found() {
        assert_eq!(
            found("un *sì* e **no** e ***oh***"),
            [(3..7, 1), (10..16, 2), (19..27, 3)]
        );
        assert_eq!(found("_è così_, __no__"), [(0..8, 1), (10..16, 2)]);
        assert_eq!(found("«*sì*»"), [(1..5, 1)]);
    }

    #[test]
    fn other_uses_of_the_characters_are_left() {
        for text in [
            "2 * 3 * 4",
            "snake_case_here",
            "*uno\ndue*",
            "**uno*",
            "***",
            "a ****b****",
            "*",
        ] {
            assert_eq!(found(text), [], "{text}");
        }
    }

    #[test]
    fn typing_closes_only_the_last_one() {
        assert_eq!(closed_by_last("**sì*"), None);
        assert!(closed_by_last("**sì**").is_some());
        assert_eq!(closed_by_last("*sì* e"), None);
        assert_eq!(closed_by_last("**sì**").unwrap().marks(), [Mark::Strong]);
    }
}
