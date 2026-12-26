//! A paragraph cut into its words, each with its own marks, so that Typst can
//! count how many of them stand beside a large initial.

use super::{function, literal};
use crate::document::model::{Inline, Mark};

/// The text of `content` that reaches the page, without its marks.
pub(super) fn printed_text(content: &[Inline]) -> String {
    let mut text = String::new();
    each_run(content, &mut Vec::new(), &mut |run, _| text.push_str(run));
    text
}

/// A word and the space after it, each as Typst markup. The space is apart because
/// it is left out at the end of a line.
#[derive(Default)]
pub(super) struct Word {
    pub(super) letters: String,
    pub(super) space: String,
}

/// The words of `content`, without its first `skipped` characters and the spaces
/// that follow them. A word can hold several marks.
pub(super) fn words(content: &[Inline], skipped: usize) -> Vec<Word> {
    let mut words = vec![Word::default()];
    let mut place = 0;
    each_run(content, &mut Vec::new(), &mut |run, marks| {
        for part in run.split_inclusive(' ') {
            let length = part.chars().count();
            let start = part
                .char_indices()
                .nth(skipped.saturating_sub(place))
                .map_or(part.len(), |(at, _)| at);
            place += length;
            let letters = part[start..].trim_end_matches(' ');
            let space = &part[start + letters.len()..];
            if words.last().is_some_and(|word| !word.space.is_empty()) && !letters.is_empty() {
                words.push(Word::default());
            }
            let first = words.len() == 1;
            let Some(word) = words.last_mut() else {
                continue;
            };
            word.letters.push_str(&marked(letters, marks));
            // The initial stands apart already.
            if !(first && word.letters.is_empty()) {
                word.space.push_str(&marked(space, marks));
            }
        }
    });
    words
}

/// `text` as a literal inside `marks`, outermost first; empty for no text.
fn marked(text: &str, marks: &[Mark]) -> String {
    if text.is_empty() {
        return String::new();
    }
    marks
        .iter()
        .rev()
        .fold(format!("#{}", literal(text)), |markup, mark| {
            format!("#{}[{markup}]", function(*mark))
        })
}

/// Calls `visit` with each run of printed text and the marks around it, outermost
/// first.
fn each_run(content: &[Inline], marks: &mut Vec<Mark>, visit: &mut impl FnMut(&str, &[Mark])) {
    for inline in content {
        match inline {
            Inline::Text(text) => visit(text, marks),
            Inline::Marked(mark, children) => {
                marks.push(*mark);
                each_run(children, marks, visit);
                marks.pop();
            }
            Inline::Span(_, children) => each_run(children, marks, visit),
            Inline::Placeholder { .. } | Inline::Anchor(_) => {}
            Inline::Unknown(unknown) => visit(unknown.raw(), marks),
        }
    }
}
