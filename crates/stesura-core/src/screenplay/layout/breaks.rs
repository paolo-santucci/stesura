//! Breaks a paragraph in lines of so many characters.

use std::ops::Range;

/// The columns `c` takes: none for a mark that stands on the letter before it and for
/// a character that shows nothing.
fn columns_of(c: char) -> usize {
    let shows_nothing = matches!(c,
        '\u{ad}' | '\u{300}'..='\u{36f}' | '\u{200b}'..='\u{200f}' | '\u{2060}'
        | '\u{20d0}'..='\u{20ff}' | '\u{fe00}'..='\u{fe0f}');
    usize::from(!shows_nothing)
}

/// Whether a line can end after `c`, which stays on it.
fn ends_line(c: char) -> bool {
    matches!(c, ' ' | '\t' | '-' | '\u{2013}' | '\u{2014}')
}

/// The columns that are added before character `at`.
fn added(wider: &[(usize, usize)], at: usize) -> usize {
    let own = wider.iter().filter(|(place, _)| *place == at);
    own.map(|(_, columns)| columns).sum()
}

/// The columns of the characters `line` of `text`, without the spaces at the end.
pub(super) fn columns(text: &str, wider: &[(usize, usize)], line: &Range<usize>) -> usize {
    let (mut total, mut shown) = (0, 0);
    for (at, c) in text.chars().enumerate().skip(line.start).take(line.len()) {
        total += added(wider, at) + columns_of(c);
        if c != ' ' {
            shown = total;
        }
    }
    let end = text.chars().count();
    match added(wider, end) {
        last if last > 0 && line.end == end => total + last,
        _ => shown,
    }
}

/// The lines of `text`, none wider than `width` but for the spaces at its end: they
/// cover every character, and there is one line at least.
pub(super) fn lines_in(text: &str, wider: &[(usize, usize)], width: usize) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    // The line so far, and the last place where it can end with the columns to there.
    let (mut start, mut column) = (0, 0);
    let mut last_break: Option<(usize, usize)> = None;
    let mut len = 0;
    for (at, c) in text.chars().enumerate() {
        len = at + 1;
        let own = added(wider, at) + columns_of(c);
        // A space hangs over the edge, and the word after it goes down.
        if c != ' ' && column + own > width && at > start {
            let (end, before) = last_break.take().unwrap_or((at, column));
            lines.push(start..end);
            start = end;
            column -= before;
            // What is left of a word wider than a line can still be too wide.
            if column + own > width && at > start {
                lines.push(start..at);
                (start, column) = (at, 0);
            }
        }
        column += own;
        if ends_line(c) {
            last_break = Some((at + 1, column));
        }
    }
    if column + added(wider, len) > width {
        if let Some((end, _)) = last_break.filter(|(end, _)| *end < len) {
            lines.push(start..end);
            start = end;
        }
    }
    lines.push(start..len);
    lines
}
